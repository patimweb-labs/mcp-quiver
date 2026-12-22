// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Admin-Seite: Bibliothek pflegen, Sätze und Gruppen zuweisen, Codes, Überblick.
//!
//! Jede Schreiboperation meldet über den Änderungs-Kanal, dass die Ströme der
//! Geräte neu rechnen sollen.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use quiver_domain::{Eintrag, Geraet, Gruppe, Programm, Rolle, Satz};
use quiver_protocol::{
    Code, CodeAnlegen, GeraetAendern, GeraetStand, GruppenRolleAendern, Ueberblick,
};

use crate::fehler::{Ergebnis, FehlerAntwort, Koerper};
use crate::speicher;
use crate::zustand::Zustand;
use crate::{db, hilfen, soll_aus};

/// So lange gilt ein Einmal-Code ohne eigene Angabe (Minuten).
pub const CODE_MINUTEN_STANDARD: u32 = 60;
/// So lange darf ein Einmal-Code höchstens gelten (ein Jahr in Minuten).
pub const CODE_MINUTEN_MAX: u32 = 525_600;

/// Ergebnis einer Löschprüfung.
enum Loeschstand {
    WirdBenutzt,
    Fehlt,
    Geloescht,
}

// -------------------------------------------------- Gleichzeitiges Bearbeiten

/// Der `If-Match`-Kopf einer Anfrage, falls gesetzt.
fn if_match(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::IF_MATCH)
        .and_then(|wert| wert.to_str().ok())
        .map(str::to_string)
}

/// Paßt `If-Match` zum aktuellen Stand? `*` und ein fehlender Kopf passen.
fn etag_passt(if_match: &str, aktuell: &str) -> bool {
    let if_match = if_match.trim();
    if if_match == "*" {
        return true;
    }
    if_match.trim_matches('"') == aktuell.trim_matches('"')
}

/// Eine Antwort mit `ETag` (der Stand, den der Aufrufer gesehen hat).
fn mit_etag<T: serde::Serialize>(wert: T) -> Ergebnis<Response> {
    let etag = hilfen::etag(&wert);
    let mut antwort = Json(wert).into_response();
    antwort.headers_mut().insert(
        header::ETAG,
        HeaderValue::from_str(&etag)
            .map_err(|_| FehlerAntwort::intern("ETag nicht darstellbar"))?,
    );
    Ok(antwort)
}

/// Prüft `If-Match` gegen den gespeicherten Stand; `Err` ist der 409.
fn stand_pruefen<T: serde::Serialize>(
    headers: &HeaderMap,
    gespeichert: Option<&T>,
    was: &str,
) -> Ergebnis<()> {
    let Some(if_match) = if_match(headers) else {
        return Ok(());
    };
    let Some(gespeichert) = gespeichert else {
        return Err(FehlerAntwort::inzwischen_geaendert(was));
    };
    if etag_passt(&if_match, &hilfen::etag(gespeichert)) {
        return Ok(());
    }
    Err(FehlerAntwort::inzwischen_geaendert(was))
}

// ---------------------------------------------------------------- Einträge

pub(crate) async fn eintraege_liste(
    State(zustand): State<Arc<Zustand>>,
) -> Ergebnis<Json<Vec<Eintrag>>> {
    Ok(Json(
        db(&zustand, |conn| speicher::liste(conn, speicher::EINTRAEGE)).await?,
    ))
}

pub(crate) async fn eintrag_holen(
    State(zustand): State<Arc<Zustand>>,
    Path(id): Path<String>,
) -> Ergebnis<Response> {
    let kennung = id.clone();
    let eintrag: Eintrag = db(&zustand, move |conn| {
        speicher::hole(conn, speicher::EINTRAEGE, &kennung)
    })
    .await?
    .ok_or_else(|| FehlerAntwort::nicht_gefunden(format!("Eintrag {id} gibt es nicht")))?;
    mit_etag(eintrag)
}

pub(crate) async fn eintrag_setzen(
    State(zustand): State<Arc<Zustand>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Koerper(eintrag): Koerper<Eintrag>,
) -> Ergebnis<Response> {
    if eintrag.id.als_str() != id {
        return Err(FehlerAntwort::ungueltig(format!(
            "Kennung im Pfad ({id}) und im Rumpf ({}) stimmen nicht überein",
            eintrag.id
        )));
    }
    crate::grenzen::eintrag_pruefen(&eintrag).map_err(FehlerAntwort::unverarbeitbar)?;
    let zu_speichern = eintrag.clone();
    let kennung = id.clone();
    let konflikt = db(&zustand, move |conn| {
        let alt: Option<Eintrag> = speicher::hole(conn, speicher::EINTRAEGE, &kennung)?;
        if stand_pruefen(&headers, alt.as_ref(), &format!("Eintrag {kennung}")).is_err() {
            return Ok(true);
        }
        speicher::setze(conn, speicher::EINTRAEGE, &kennung, &zu_speichern)?;
        Ok(false)
    })
    .await?;
    if konflikt {
        return Err(FehlerAntwort::inzwischen_geaendert(&format!(
            "Eintrag {id}"
        )));
    }
    zustand.melde_aenderung();
    mit_etag(eintrag)
}

pub(crate) async fn eintrag_loeschen(
    State(zustand): State<Arc<Zustand>>,
    Path(id): Path<String>,
) -> Ergebnis<StatusCode> {
    let kennung = id.clone();
    let stand = db(&zustand, move |conn| {
        if speicher::eintrag_benutzt(conn, &kennung)? {
            return Ok(Loeschstand::WirdBenutzt);
        }
        let weg = speicher::loesche(conn, speicher::EINTRAEGE, &kennung)?;
        Ok(if weg {
            Loeschstand::Geloescht
        } else {
            Loeschstand::Fehlt
        })
    })
    .await?;
    match stand {
        Loeschstand::WirdBenutzt => Err(FehlerAntwort::konflikt(format!(
            "Eintrag {id} wird noch von einem Satz benutzt"
        ))),
        Loeschstand::Fehlt => Err(FehlerAntwort::nicht_gefunden(format!(
            "Eintrag {id} gibt es nicht"
        ))),
        Loeschstand::Geloescht => {
            zustand.melde_aenderung();
            Ok(StatusCode::NO_CONTENT)
        }
    }
}

pub(crate) async fn eintrag_importieren(
    State(zustand): State<Arc<Zustand>>,
    Koerper(server_json): Koerper<serde_json::Value>,
) -> Ergebnis<Json<Eintrag>> {
    let eintrag = quiver_bibliothek::importieren(&server_json)
        .map_err(|fehler| FehlerAntwort::ungueltig(format!("server.json: {fehler}")))?;
    crate::grenzen::eintrag_pruefen(&eintrag).map_err(FehlerAntwort::unverarbeitbar)?;
    let zu_speichern = eintrag.clone();
    let vorhanden = db(&zustand, move |conn| {
        let kennung = zu_speichern.id.als_str();
        if speicher::hole::<Eintrag>(conn, speicher::EINTRAEGE, kennung)?.is_some() {
            return Ok(true);
        }
        speicher::setze(conn, speicher::EINTRAEGE, kennung, &zu_speichern)?;
        Ok(false)
    })
    .await?;
    if vorhanden {
        return Err(FehlerAntwort::konflikt(format!(
            "Eintrag {} gibt es schon",
            eintrag.id
        )));
    }
    zustand.melde_aenderung();
    Ok(Json(eintrag))
}

// ------------------------------------------------------------------- Sätze

/// Werte von Schalterfeldern eines Satzes als Wahrheitswert führen.
///
/// Alte Daten (0.7.0) schreiben `"an"`/`"aus"`; gelesen wird daraus
/// `true`/`false`, damit v2 nie einen Wahrheitswert als Text zeigt.
fn schalter_normalisieren(satz: &mut Satz, eintraege: &[Eintrag]) {
    for satz_eintrag in &mut satz.eintraege {
        if let Some(eintrag) = eintraege
            .iter()
            .find(|eintrag| eintrag.id == satz_eintrag.eintrag)
        {
            eintrag.schalter_normalisieren(&mut satz_eintrag.werte);
        }
    }
}

pub(crate) async fn saetze_liste(State(zustand): State<Arc<Zustand>>) -> Ergebnis<Json<Vec<Satz>>> {
    let eintraege: Vec<Eintrag> =
        db(&zustand, |conn| speicher::liste(conn, speicher::EINTRAEGE)).await?;
    let mut saetze: Vec<Satz> =
        db(&zustand, |conn| speicher::liste(conn, speicher::SAETZE)).await?;
    for satz in &mut saetze {
        schalter_normalisieren(satz, &eintraege);
    }
    Ok(Json(saetze))
}

pub(crate) async fn satz_holen(
    State(zustand): State<Arc<Zustand>>,
    Path(id): Path<String>,
) -> Ergebnis<Response> {
    let kennung = id.clone();
    let mut satz: Satz = db(&zustand, move |conn| {
        speicher::hole(conn, speicher::SAETZE, &kennung)
    })
    .await?
    .ok_or_else(|| FehlerAntwort::nicht_gefunden(format!("Satz {id} gibt es nicht")))?;
    let eintraege: Vec<Eintrag> =
        db(&zustand, |conn| speicher::liste(conn, speicher::EINTRAEGE)).await?;
    schalter_normalisieren(&mut satz, &eintraege);
    mit_etag(satz)
}

#[derive(Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Wirkung {
    gained: usize,
    lost: usize,
    changed: usize,
    conflicts: usize,
}

/// Gleiche Soll-Berechnung wie beim Abgleich. Nur Geräte zählen, keine
/// konfigurierten Werte oder Benutzerinformationen an den Browser senden.
pub(crate) async fn satz_vorschau(
    State(zustand): State<Arc<Zustand>>,
    Path(id): Path<String>,
    Koerper(mut satz): Koerper<Satz>,
) -> Ergebnis<Json<Wirkung>> {
    if satz.id.als_str() != id {
        return Err(FehlerAntwort::ungueltig("Falsche Satzkennung".to_string()));
    }
    let (bestand, geraete) = db(&zustand, |conn| {
        Ok((speicher::bestand(conn)?, speicher::alle_geraete(conn)?))
    })
    .await?;
    crate::grenzen::satz_pruefen(&satz, &bestand.eintraege)
        .map_err(FehlerAntwort::unverarbeitbar)?;
    schalter_normalisieren(&mut satz, &bestand.eintraege);
    let mut neu = bestand.saetze.clone();
    if let Some(alt) = neu.iter_mut().find(|s| s.id == satz.id) {
        *alt = satz;
    } else {
        neu.push(satz);
    }
    let mut anzahl = Wirkung::default();
    for zeile in geraete {
        let g = &zeile.geraet;
        if !bestand.gruppen.iter().any(|gruppe| {
            g.gruppen.contains(&gruppe.id) && gruppe.saetze.iter().any(|s| s.als_str() == id)
        }) {
            continue;
        }
        let alt = soll_aus(&bestand, g);
        let Ok(neu) = quiver_domain::soll_berechnen(g, &bestand.gruppen, &neu, &bestand.eintraege)
        else {
            anzahl.conflicts += 1;
            continue;
        };
        let Ok(alt) = alt else {
            anzahl.changed += 1;
            continue;
        };
        if alt.revision == neu.revision {
            continue;
        }
        anzahl.changed += 1;
        let ids = |s: &quiver_domain::Soll| {
            s.eintraege
                .iter()
                .map(|e| e.eintrag.id.clone())
                .collect::<std::collections::BTreeSet<_>>()
        };
        let (vorher, nachher) = (ids(&alt), ids(&neu));
        anzahl.gained += usize::from(!nachher.is_subset(&vorher));
        anzahl.lost += usize::from(!vorher.is_subset(&nachher));
    }
    Ok(Json(anzahl))
}

pub(crate) async fn satz_setzen(
    State(zustand): State<Arc<Zustand>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Koerper(satz): Koerper<Satz>,
) -> Ergebnis<Response> {
    if satz.id.als_str() != id {
        return Err(FehlerAntwort::ungueltig(format!(
            "Kennung im Pfad ({id}) und im Rumpf ({}) stimmen nicht überein",
            satz.id
        )));
    }
    // Die Vorbelegung wird gegen die Einträge geprüft: Geheimes lässt sich
    // nicht vorgeben, ein Schalter nur auf „aus“ festlegen (Aufgabe 36).
    let eintraege: Vec<Eintrag> =
        db(&zustand, |conn| speicher::liste(conn, speicher::EINTRAEGE)).await?;
    crate::grenzen::satz_pruefen(&satz, &eintraege).map_err(FehlerAntwort::unverarbeitbar)?;
    // Werte von Schalterfeldern als Wahrheitswert speichern: alte Clients
    // schicken `"an"`/`"aus"`, v2 schreibt `true`/`false`.
    let mut zu_speichern = satz.clone();
    schalter_normalisieren(&mut zu_speichern, &eintraege);
    let kennung = id.clone();
    let antwort = zu_speichern.clone();
    let (unbekannt, konflikt) = db(&zustand, move |conn| {
        let alt: Option<Satz> = speicher::hole(conn, speicher::SAETZE, &kennung)?;
        if stand_pruefen(&headers, alt.as_ref(), &format!("Satz {kennung}")).is_err() {
            return Ok((Vec::new(), true));
        }
        let unbekannt = speicher::unbekannte_eintraege(conn, &zu_speichern)?;
        if unbekannt.is_empty() {
            speicher::setze(conn, speicher::SAETZE, &kennung, &zu_speichern)?;
        }
        Ok((unbekannt, false))
    })
    .await?;
    if konflikt {
        return Err(FehlerAntwort::inzwischen_geaendert(&format!("Satz {id}")));
    }
    if !unbekannt.is_empty() {
        let liste = unbekannt
            .iter()
            .map(|e| e.als_str())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(FehlerAntwort::unverarbeitbar(format!(
            "Satz {id} verweist auf unbekannte Einträge: {liste}"
        )));
    }
    zustand.melde_aenderung();
    // Die Antwort zeigt, was gespeichert wurde (Schalter als Wahrheitswert).
    mit_etag(antwort)
}

pub(crate) async fn satz_loeschen(
    State(zustand): State<Arc<Zustand>>,
    Path(id): Path<String>,
) -> Ergebnis<StatusCode> {
    let kennung = id.clone();
    let stand = db(&zustand, move |conn| {
        if speicher::satz_benutzt(conn, &kennung)? {
            return Ok(Loeschstand::WirdBenutzt);
        }
        let weg = speicher::loesche(conn, speicher::SAETZE, &kennung)?;
        Ok(if weg {
            Loeschstand::Geloescht
        } else {
            Loeschstand::Fehlt
        })
    })
    .await?;
    match stand {
        Loeschstand::WirdBenutzt => Err(FehlerAntwort::konflikt(format!(
            "Satz {id} wird noch von einer Gruppe benutzt"
        ))),
        Loeschstand::Fehlt => Err(FehlerAntwort::nicht_gefunden(format!(
            "Satz {id} gibt es nicht"
        ))),
        Loeschstand::Geloescht => {
            zustand.melde_aenderung();
            Ok(StatusCode::NO_CONTENT)
        }
    }
}

// ----------------------------------------------------------------- Gruppen

pub(crate) async fn gruppen_liste(
    State(zustand): State<Arc<Zustand>>,
) -> Ergebnis<Json<Vec<Gruppe>>> {
    Ok(Json(
        db(&zustand, |conn| speicher::liste(conn, speicher::GRUPPEN)).await?,
    ))
}

pub(crate) async fn gruppe_holen(
    State(zustand): State<Arc<Zustand>>,
    Path(id): Path<String>,
) -> Ergebnis<Response> {
    let kennung = id.clone();
    let gruppe: Gruppe = db(&zustand, move |conn| {
        speicher::hole(conn, speicher::GRUPPEN, &kennung)
    })
    .await?
    .ok_or_else(|| FehlerAntwort::nicht_gefunden(format!("Gruppe {id} gibt es nicht")))?;
    mit_etag(gruppe)
}

pub(crate) async fn gruppe_setzen(
    State(zustand): State<Arc<Zustand>>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Koerper(gruppe): Koerper<Gruppe>,
) -> Ergebnis<Response> {
    if gruppe.id.als_str() != id {
        return Err(FehlerAntwort::ungueltig(format!(
            "Kennung im Pfad ({id}) und im Rumpf ({}) stimmen nicht überein",
            gruppe.id
        )));
    }
    let mut gruppe = gruppe;
    for id in &mut gruppe.entra {
        if !crate::config::ist_guid(id) {
            return Err(FehlerAntwort::ungueltig(format!(
                "Gruppe {id}: entra enthält keine Objekt-Id (GUID)"
            )));
        }
        *id = id.to_ascii_lowercase();
    }
    if gruppe.rolle == Some(Rolle::Root) {
        return Err(FehlerAntwort::unverarbeitbar(
            "eine Gruppe trägt nie Root: der Notzugang wird nicht über eine \
             Mitgliedschaft vergeben",
        ));
    }
    crate::grenzen::gruppe_pruefen(&gruppe).map_err(FehlerAntwort::unverarbeitbar)?;
    let zu_speichern = gruppe.clone();
    let kennung = id.clone();
    let (unbekannt, konflikt, rolle_geaendert) = db(&zustand, move |conn| {
        let alt: Option<Gruppe> = speicher::hole(conn, speicher::GRUPPEN, &kennung)?;
        if stand_pruefen(&headers, alt.as_ref(), &format!("Gruppe {kennung}")).is_err() {
            return Ok((Vec::new(), true, false));
        }
        // Eine Rolle gilt für alle Mitglieder: sie ändert sich nur über
        // `PUT /admin/gruppen/{id}/rolle` mit Rückfrage (Aufgabe 24). Ein
        // stilles Übernehmen aus dem normalen Speichern wäre eine Rolle ohne
        // Rückfrage – und beim **Anlegen** sogar eine, die niemand bestätigt
        // hat.
        let alte_rolle = alt.as_ref().and_then(|gruppe| gruppe.rolle);
        if alte_rolle != zu_speichern.rolle {
            return Ok((Vec::new(), false, true));
        }
        // Unbekannte Sätze werden benannt und abgelehnt (422) – eine Gruppe,
        // die auf nichts zeigt, wäre still wirkungslos.
        let unbekannt = speicher::unbekannte_saetze(conn, &zu_speichern)?;
        if unbekannt.is_empty() {
            speicher::setze(conn, speicher::GRUPPEN, &kennung, &zu_speichern)?;
        }
        Ok((unbekannt, false, false))
    })
    .await?;
    if konflikt {
        return Err(FehlerAntwort::inzwischen_geaendert(&format!("Gruppe {id}")));
    }
    if rolle_geaendert {
        return Err(FehlerAntwort::unverarbeitbar(format!(
            "die Rolle einer Gruppe setzt nur PUT /admin/gruppen/{id}/rolle \
             (mit Rückfrage und Zahl der Betroffenen)"
        )));
    }
    if !unbekannt.is_empty() {
        return Err(FehlerAntwort::unverarbeitbar(format!(
            "Gruppe {id} verweist auf unbekannte Sätze: {}",
            unbekannt.join(", ")
        )));
    }
    zustand.melde_aenderung();
    mit_etag(gruppe)
}

pub(crate) async fn gruppe_loeschen(
    State(zustand): State<Arc<Zustand>>,
    Path(id): Path<String>,
) -> Ergebnis<StatusCode> {
    let jetzt = zustand.uhr.jetzt();
    let kennung = id.clone();
    let weg = db(&zustand, move |conn| {
        let gruppe: Option<Gruppe> = speicher::hole(conn, speicher::GRUPPEN, &kennung)?;
        let weg = speicher::loesche(conn, speicher::GRUPPEN, &kennung)?;
        if weg {
            // Zuordnungen von Hand verschwinden mit der Gruppe (Aufgabe 33):
            // eine Zugehörigkeit zu einer Gruppe, die es nicht gibt, wäre eine
            // Zeile, die nichts bewirkt und beim nächsten Anlegen falsch wirkt.
            speicher::handzuordnungen_zu_gruppe_loeschen(conn, &kennung)?;
        }
        if let (true, Some(gruppe)) = (weg, gruppe) {
            // Eine automatisch angelegte Gruppe bleibt gelöscht: die Id wird
            // gemerkt, bis der Admin sie wieder aufnimmt (Aufgabe 23).
            if !gruppe.entra.is_empty() {
                speicher::entra_gruppe_loeschen_merken(conn, &gruppe.entra, jetzt)?;
            }
        }
        Ok(weg)
    })
    .await?;
    if !weg {
        return Err(FehlerAntwort::nicht_gefunden(format!(
            "Gruppe {id} gibt es nicht"
        )));
    }
    zustand.melde_aenderung();
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /admin/gruppen/{id}/rolle` (Aufgabe 24): die Rolle, die Mitglieder
/// dieser Gruppe bekommen.
///
/// Eine Rolle gilt für **alle** Mitglieder; deshalb verlangt sie eine
/// Rückfrage, und die nennt die Zahl der betroffenen Benutzer. Wer die Zahl
/// gesehen hat, bestätigt mit `selbst_bestaetigt`.
pub(crate) async fn gruppe_rolle_setzen(
    State(zustand): State<Arc<Zustand>>,
    axum::Extension(akteur): axum::Extension<crate::sitzung::SitzungKontext>,
    Path(id): Path<String>,
    Koerper(aenderung): Koerper<GruppenRolleAendern>,
) -> Ergebnis<Response> {
    if aenderung.rolle == Some(Rolle::Root) {
        return Err(FehlerAntwort::unverarbeitbar(
            "eine Gruppe trägt nie Root: der Notzugang wird nicht über eine \
             Mitgliedschaft vergeben",
        ));
    }
    let jetzt = zustand.uhr.jetzt();
    let wer = akteur
        .benutzer
        .email
        .clone()
        .or_else(|| akteur.benutzer.name.clone())
        .unwrap_or_else(|| akteur.benutzer.oid.clone());
    let kennung = id.clone();
    // Die neue Rolle für die Spur festhalten, bevor der Rumpf in die Aufgabe
    // wandert.
    let neue_rolle = aenderung
        .rolle
        .map(|rolle| rolle.als_str())
        .unwrap_or("keine");
    let (gruppe, _betroffene) = db(&zustand, {
        let wer = wer.clone();
        move |conn| {
            let Some(mut gruppe): Option<Gruppe> =
                speicher::hole(conn, speicher::GRUPPEN, &kennung)?
            else {
                return Ok(Err(FehlerAntwort::nicht_gefunden(format!(
                    "Gruppe {kennung} gibt es nicht"
                ))));
            };
            let betroffene = crate::zuordnung::mitglieder_sicht(conn, &gruppe)?.len();
            let alte = gruppe.rolle;
            if alte == aenderung.rolle {
                // Nichts zu ändern – keine Rückfrage, kein Spureintrag.
                return Ok(Ok((gruppe, betroffene)));
            }
            if !aenderung.selbst_bestaetigt {
                return Ok(Err(FehlerAntwort::konflikt(format!(
                    "die Rolle {} gilt für {betroffene} Benutzer der Gruppe {}; \
                     bitte mit selbst_bestaetigt bestätigen",
                    aenderung
                        .rolle
                        .map(|rolle| rolle.als_str())
                        .unwrap_or("keine"),
                    gruppe.titel
                ))));
            }
            gruppe.rolle = aenderung.rolle;
            speicher::setze(conn, speicher::GRUPPEN, &kennung, &gruppe)?;
            speicher::pruefspur_schreiben(
                conn,
                jetzt,
                "rolle",
                &wer,
                &format!(
                    "Gruppe {}: Rolle {} → {} (gilt für {betroffene} Benutzer)",
                    gruppe.id,
                    alte.map(|rolle| rolle.als_str()).unwrap_or("keine"),
                    gruppe.rolle.map(|rolle| rolle.als_str()).unwrap_or("keine")
                ),
            )?;
            Ok(Ok((gruppe, betroffene)))
        }
    })
    .await??;
    zustand.melde_aenderung();
    let mut antwort = mit_etag(gruppe)?;
    // Das Ziel dieser Änderung ist die neue Rolle – nur der Handler kennt sie.
    crate::spur::ziel_setzen(&mut antwort, format!("Rolle={neue_rolle}"));
    Ok(antwort)
}

// ----------------------------------------------------------------- Geräte

/// Der Besitzer zum Anzeigen; die Objekt-Id bleibt der Schlüssel.
fn besitzer_von(conn: &rusqlite::Connection, oid: Option<&str>) -> anyhow::Result<Option<String>> {
    let Some(oid) = oid else {
        return Ok(None);
    };
    Ok(Some(match speicher::benutzer_holen(conn, oid)? {
        Some(benutzer) => benutzer
            .email
            .or(benutzer.name)
            .unwrap_or_else(|| oid.to_string()),
        None => oid.to_string(),
    }))
}

pub(crate) async fn geraete_liste(
    State(zustand): State<Arc<Zustand>>,
) -> Ergebnis<Json<Vec<GeraetStand>>> {
    let mit_soll = db(&zustand, |conn| {
        let bestand = speicher::bestand(conn)?;
        let mut aus = Vec::new();
        for zeile in speicher::alle_geraete(conn)? {
            let besitzer = besitzer_von(conn, zeile.oid.as_deref())?;
            let soll = soll_aus(&bestand, &zeile.geraet)?;
            aus.push((
                GeraetStand {
                    besitzer,
                    soll_revision: String::new(),
                    geraet: zeile.geraet,
                    meldung: zeile.meldung,
                    zuletzt_gesehen: zeile.zuletzt_gesehen,
                    verbunden: false,
                },
                soll,
            ));
        }
        Ok(aus)
    })
    .await?;
    let mut staende = mit_revision(&zustand, mit_soll).await?;
    let verbunden = zustand.verbundene();
    for stand in &mut staende {
        stand.verbunden = verbunden.contains(&stand.geraet.id);
    }
    Ok(Json(staende))
}

/// Setzt in jedem Stand die Soll-Revision so, wie das Gerät sie bekommt: mit
/// den Programmen für sein System. Die Prüfsummen der Programme rechnet die
/// Ablage beim ersten Mal über viele Megabyte – das gehört nicht in die
/// Datenbank-Sperre, sondern auf eine eigene blockierende Aufgabe.
async fn mit_revision(
    zustand: &Arc<Zustand>,
    mit_soll: Vec<(GeraetStand, quiver_domain::Soll)>,
) -> Ergebnis<Vec<GeraetStand>> {
    let ablage = zustand.programme.clone();
    tokio::task::spawn_blocking(move || {
        mit_soll
            .into_iter()
            .map(|(mut stand, soll)| {
                stand.soll_revision =
                    crate::soll_revision_fuer_geraet(soll, stand.meldung.as_ref(), &ablage);
                stand
            })
            .collect()
    })
    .await
    .map_err(|fehler| FehlerAntwort::intern_mit_kennung(&fehler))
}

/// Darf dieser Rechtesatz Rollen vergeben? (Eine Rolle ist eine Menge von
/// Rechten – „Verwalten“ allein genügt hier nicht.)
fn darf_rollen_vergeben(rechte: &[quiver_domain::Recht]) -> bool {
    rechte.contains(&quiver_domain::Recht::RollenVergeben)
}

/// Bringt diese Änderung der manuellen Gruppen eine Gruppe **mit Rolle** an das
/// Gerät, die vorher nicht dort war?
fn zuordnung_aendert_rolle(
    conn: &rusqlite::Connection,
    alt: &[quiver_domain::GruppeId],
    neu: &[quiver_domain::GruppeId],
) -> anyhow::Result<bool> {
    for id in neu.iter().filter(|id| !alt.contains(id)) {
        let gruppe: Option<Gruppe> = speicher::hole(conn, speicher::GRUPPEN, id.als_str())?;
        if gruppe.and_then(|gruppe| gruppe.rolle).is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) async fn geraet_setzen(
    State(zustand): State<Arc<Zustand>>,
    axum::Extension(akteur): axum::Extension<crate::sitzung::SitzungKontext>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Koerper(aenderung): Koerper<GeraetAendern>,
) -> Ergebnis<Json<GeraetStand>> {
    let name = aenderung.name.trim();
    if name.is_empty() {
        return Err(FehlerAntwort::unverarbeitbar("Name fehlt"));
    }
    if name.chars().count() > crate::grenzen::NAME_MAX {
        return Err(FehlerAntwort::unverarbeitbar(format!(
            "Name ist zu lang (höchstens {} Zeichen)",
            crate::grenzen::NAME_MAX
        )));
    }
    let kennung = id.clone();
    let stand = db(&zustand, move |conn| {
        let Some(zeile) = speicher::hole_geraet(conn, &kennung)? else {
            return Ok(Err(FehlerAntwort::nicht_gefunden(format!(
                "Gerät {kennung} gibt es nicht"
            ))));
        };
        // Gleichzeitiges Bearbeiten: der Stand der Geräte-Daten (Name, Gruppen,
        // Sperre) ist der Vergleichswert.
        if stand_pruefen(&headers, Some(&zeile.geraet), &format!("Gerät {kennung}")).is_err() {
            return Ok(Err(FehlerAntwort::inzwischen_geaendert(&format!(
                "Gerät {kennung}"
            ))));
        }
        let manuell = aenderung.gruppen.clone();
        // Eine Gruppe mit Rolle wirkt über das Gerät auf die Rolle seines
        // Besitzers. Sie an ein Gerät zu hängen ist deshalb ein Rollenwechsel
        // und verlangt dasselbe Recht wie jeder andere.
        if !darf_rollen_vergeben(akteur.benutzer.rolle.rechte())
            && zuordnung_aendert_rolle(conn, &zeile.manuell, &manuell)?
        {
            return Ok(Err(FehlerAntwort::verboten(format!(
                "eine Gruppe mit Rolle an ein Gerät zu hängen verlangt das Recht \
                 rollen-vergeben (Gruppe {kennung})"
            ))));
        }
        let entra = match zeile.oid.as_deref() {
            Some(oid) => speicher::benutzer_holen(conn, oid)?
                .map(|benutzer| benutzer.entra)
                .unwrap_or_default(),
            None => Vec::new(),
        };
        let wirksam = speicher::wirksame_gruppen(conn, zeile.oid.as_deref(), &manuell, &entra)?;
        let geraet = Geraet {
            id: zeile.geraet.id,
            name: aenderung.name,
            gruppen: wirksam,
            gesperrt: aenderung.gesperrt,
        };
        speicher::setze_manuell(conn, geraet.id.als_str(), &geraet, &manuell)?;
        let bestand = speicher::bestand(conn)?;
        let soll = soll_aus(&bestand, &geraet)?;
        let besitzer = besitzer_von(conn, zeile.oid.as_deref())?;
        Ok(Ok((
            GeraetStand {
                besitzer,
                soll_revision: String::new(),
                geraet,
                meldung: zeile.meldung,
                zuletzt_gesehen: zeile.zuletzt_gesehen,
                verbunden: false,
            },
            soll,
        )))
    })
    .await??;
    let stand = mit_revision(&zustand, vec![stand])
        .await?
        .pop()
        .expect("ein Gerät hinein, ein Gerät heraus");
    zustand.melde_aenderung();
    let mut stand = stand;
    stand.verbunden = zustand.verbundene().contains(&stand.geraet.id);
    Ok(Json(stand))
}

pub(crate) async fn geraet_loeschen(
    State(zustand): State<Arc<Zustand>>,
    Path(id): Path<String>,
) -> Ergebnis<StatusCode> {
    let kennung = id.clone();
    let weg = db(&zustand, move |conn| {
        speicher::loesche_geraet(conn, &kennung)
    })
    .await?;
    if !weg {
        return Err(FehlerAntwort::nicht_gefunden(format!(
            "Gerät {id} gibt es nicht"
        )));
    }
    zustand.melde_aenderung();
    Ok(StatusCode::NO_CONTENT)
}

// ------------------------------------------------------------ Codes, Rest

pub(crate) async fn code_anlegen(
    State(zustand): State<Arc<Zustand>>,
    Koerper(anfrage): Koerper<CodeAnlegen>,
) -> Ergebnis<Json<Code>> {
    if zustand.oidc.is_some() {
        return Err(FehlerAntwort::nicht_gefunden(
            "dieser Server nutzt Entra; Einmal-Codes gibt es hier nicht",
        ));
    }
    let gueltig_bis = if anfrage.unbegrenzt {
        None
    } else {
        let minuten = anfrage.minuten.unwrap_or(CODE_MINUTEN_STANDARD);
        if !(1..=CODE_MINUTEN_MAX).contains(&minuten) {
            return Err(FehlerAntwort::unverarbeitbar(format!(
                "minuten liegt zwischen 1 und {CODE_MINUTEN_MAX} (ein Jahr); \
                 ohne Ablauf gilt unbegrenzt"
            )));
        }
        // `saturating_add`: die Grenze oben schließt den Überlauf aus, und
        // selbst ein falscher Wert darf den Handler nicht beenden.
        Some(hilfen::als_text(
            hilfen::jetzt().saturating_add(time::Duration::minutes(i64::from(minuten))),
        ))
    };
    let gruppen = anfrage.gruppen;
    let bis = gueltig_bis
        .clone()
        .unwrap_or_else(|| speicher::UNBEGRENZT.to_string());
    let code = db(&zustand, move |conn| {
        for _ in 0..8 {
            let anzeige = hilfen::code_erzeugen();
            let normal =
                hilfen::code_normalisieren(&anzeige).expect("ein erzeugter Code ist immer gültig");
            if speicher::code_existiert(conn, &normal)? {
                continue;
            }
            speicher::lege_code_an(conn, &normal, &gruppen, &bis)?;
            return Ok(anzeige);
        }
        anyhow::bail!("kein freier Code gefunden");
    })
    .await?;
    zustand.melde_aenderung();
    Ok(Json(Code { code, gueltig_bis }))
}

pub(crate) async fn ueberblick(State(zustand): State<Arc<Zustand>>) -> Ergebnis<Json<Ueberblick>> {
    let (eintraege, saetze, gruppen, geraete) = db(&zustand, |conn| {
        Ok((
            speicher::anzahl(conn, speicher::EINTRAEGE)?,
            speicher::anzahl(conn, speicher::SAETZE)?,
            speicher::anzahl(conn, speicher::GRUPPEN)?,
            speicher::anzahl(conn, speicher::GERAETE)?,
        ))
    })
    .await?;
    Ok(Json(Ueberblick {
        eintraege,
        saetze,
        gruppen,
        geraete,
        geraete_verbunden: u32::try_from(zustand.verbundene().len()).unwrap_or(u32::MAX),
        server_version: env!("CARGO_PKG_VERSION").to_string(),
    }))
}

/// `GET /admin/programme` (Aufgabe 37): welche Programme der Server für welche
/// Systeme bereithält und in welcher Fassung.
///
/// Die Verwaltung zeigt damit je Eintrag, ob sein Programm bereitliegt, und je
/// Gerät, welche Fassung dort läuft (aus der Meldung des Geräts). Geändert wird
/// hier nichts: was gilt, entscheiden die Dateien im Ordner (nur root am
/// Server) – so kann keine Weboberfläche ein Programm unterschieben.
pub(crate) async fn programme(
    State(zustand): State<Arc<Zustand>>,
) -> Ergebnis<Json<Vec<Programm>>> {
    Ok(Json(zustand.programme.alle()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use quiver_domain::Recht;

    /// Eine Teil-Rolle mit **nur** `Verwalten` darf keine Rolle vergeben – dazu
    /// gehört `rollen-vergeben`, und das ist eine eigene Entscheidung.
    #[test]
    fn eine_teil_rolle_ohne_rollen_vergeben_darf_keine_rolle_geben() {
        let teil_rolle: Vec<Recht> = vec![Recht::Verwalten];
        assert!(!darf_rollen_vergeben(&teil_rolle));
        assert!(!darf_rollen_vergeben(&[]));
        assert!(!darf_rollen_vergeben(&[
            Recht::Verwalten,
            Recht::BenutzerVerwalten,
        ]));

        // Mit dem Recht geht es – und die Rollen, die es heute gibt, haben es.
        let teil_rolle: Vec<Recht> = vec![Recht::Verwalten, Recht::RollenVergeben];
        assert!(darf_rollen_vergeben(&teil_rolle));
        for rolle in Rolle::ALLE {
            if rolle.darf(Recht::Verwalten) {
                assert!(
                    darf_rollen_vergeben(rolle.rechte()),
                    "{rolle:?} darf verwalten, aber keine Rolle vergeben"
                );
            }
        }
    }

    /// Ein Einmal-Code gilt zwischen einer Minute und einem Jahr.
    #[test]
    fn die_grenzen_eines_einmal_codes() {
        const {
            assert!(CODE_MINUTEN_MAX == 525_600, "ein Jahr in Minuten");
            assert!(CODE_MINUTEN_STANDARD >= 1 && CODE_MINUTEN_STANDARD <= CODE_MINUTEN_MAX);
        }
    }
}
