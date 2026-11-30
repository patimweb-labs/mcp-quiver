// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Die Mitarbeiter-Sicht: das eigene Profil, eigene Gruppen, eigene Tools,
//! eigene Geräte (Aufgabe 24).
//!
//! Bewusst **eigene Antworttypen** ([`MeinProfil`], [`MeineGruppe`],
//! [`MeinTool`], [`MeinGeraet`]) und nicht die Verwaltungs-Typen mit
//! weggelassenen Feldern: was hier nicht steht, kann auch nicht versehentlich
//! mitgehen. Ein Mitarbeiter sieht nie
//!
//! - Befehle, Argumente, Umgebung, Werte, Vorgaben oder Felder eines Eintrags,
//! - andere Benutzer, andere Geräte, andere Gruppen.
//!
//! Fremde Kennungen antworten wie unbekannte: **404**, ohne Wirkung. Das ist
//! keine Höflichkeit, sondern der einzige Weg, aus dem Antworttext nicht
//! ablesen zu können, ob es eine Kennung gibt.
//!
//! Jede Funktion hier setzt voraus, dass [`crate::zugriff::wache`] das Recht
//! schon geprüft hat (`EigenesSehen` bzw. `EigeneGeraete`).

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use quiver_domain::{EintragId, Geraet, GruppeId, Soll};
use quiver_protocol::{MeinGeraet, MeinGeraetAendern, MeinProfil, MeinTool, MeineGruppe};

use crate::db;
use crate::fehler::{Ergebnis, FehlerAntwort, Koerper};
use crate::sitzung::SitzungKontext;
use crate::speicher::{self, Benutzer};
use crate::zustand::Zustand;

/// `GET /api/v1/mir/profil`: eigenes Profil, eigene Gruppen, Zähler.
pub(crate) async fn profil(
    State(zustand): State<Arc<Zustand>>,
    axum::Extension(kontext): axum::Extension<SitzungKontext>,
) -> Ergebnis<Json<MeinProfil>> {
    let kennung = kontext.benutzer.oid.clone();
    let rolle = kontext.benutzer.rolle;
    let herkunft = kontext.herkunft.clone();
    let profil = db(&zustand, move |conn| {
        let Some(benutzer) = speicher::benutzer_holen(conn, &kennung)? else {
            return Ok(None);
        };
        let gruppen = meine_gruppen(conn, &benutzer)?;
        let geraete = speicher::geraete_von_user(conn, &kennung)?.len();
        let tools = meine_tools(conn, &benutzer)?.len();
        Ok(Some(MeinProfil {
            oid: benutzer.oid.clone(),
            email: benutzer.email.clone(),
            name: benutzer.name.clone(),
            rolle,
            rolle_herkunft: herkunft,
            gruppen,
            geraete: u32::try_from(geraete).unwrap_or(u32::MAX),
            tools: u32::try_from(tools).unwrap_or(u32::MAX),
        }))
    })
    .await?
    .ok_or_else(|| FehlerAntwort::nicht_angemeldet("Benutzer gibt es nicht mehr"))?;
    Ok(Json(profil))
}

/// `GET /api/v1/mir/tools`: die eigenen zugewiesenen Tools – **nur** Kennung,
/// Titel und Beschreibung.
pub(crate) async fn tools(
    State(zustand): State<Arc<Zustand>>,
    axum::Extension(kontext): axum::Extension<SitzungKontext>,
) -> Ergebnis<Json<Vec<MeinTool>>> {
    let kennung = kontext.benutzer.oid.clone();
    let liste = db(&zustand, move |conn| {
        let Some(benutzer) = speicher::benutzer_holen(conn, &kennung)? else {
            return Ok(Vec::new());
        };
        meine_tools(conn, &benutzer)
    })
    .await?;
    Ok(Json(liste))
}

/// `GET /api/v1/mir/geraete`: die eigenen Geräte.
pub(crate) async fn geraete(
    State(zustand): State<Arc<Zustand>>,
    axum::Extension(kontext): axum::Extension<SitzungKontext>,
) -> Ergebnis<Json<Vec<MeinGeraet>>> {
    let kennung = kontext.benutzer.oid.clone();
    let liste = db(&zustand, move |conn| meine_geraete(conn, &kennung)).await?;
    let verbunden = zustand.verbundene();
    let liste = liste
        .into_iter()
        .map(|mut geraet| {
            geraet.verbunden = verbunden.contains(&geraet.id);
            geraet
        })
        .collect();
    Ok(Json(liste))
}

/// `PUT /api/v1/mir/geraete/{id}`: das eigene Gerät umbenennen.
///
/// Ein fremdes Gerät ist **nicht gefunden** (404) und wird nicht angefasst.
pub(crate) async fn geraet_setzen(
    State(zustand): State<Arc<Zustand>>,
    axum::Extension(kontext): axum::Extension<SitzungKontext>,
    Path(id): Path<String>,
    Koerper(aenderung): Koerper<MeinGeraetAendern>,
) -> Ergebnis<Json<MeinGeraet>> {
    let name = aenderung.name.trim().to_string();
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
    let oid = kontext.benutzer.oid.clone();
    let stand = db(&zustand, move |conn| {
        let Some(zeile) = speicher::hole_geraet(conn, &kennung)? else {
            return Ok(Err(fremd(&kennung)));
        };
        if zeile.oid.as_deref() != Some(oid.as_str()) {
            // Fremdes Gerät: wie unbekannt behandeln (404, keine Wirkung).
            return Ok(Err(fremd(&kennung)));
        }
        let geraet = Geraet {
            name: name.clone(),
            ..zeile.geraet.clone()
        };
        speicher::aendere_geraet(conn, &geraet)?;
        Ok(Ok(mein_geraet(&zeile, &geraet)))
    })
    .await??;
    zustand.melde_aenderung();
    let mut stand = stand;
    stand.verbunden = zustand.verbundene().contains(&stand.id);
    Ok(Json(stand))
}

/// `DELETE /api/v1/mir/geraete/{id}`: das eigene Gerät abmelden.
///
/// Danach ist sein Token ungültig (die Zeile ist weg); das Gerät muss sich neu
/// einbinden. Ein fremdes Gerät ist 404 und bleibt stehen.
pub(crate) async fn geraet_abmelden(
    State(zustand): State<Arc<Zustand>>,
    axum::Extension(kontext): axum::Extension<SitzungKontext>,
    Path(id): Path<String>,
) -> Ergebnis<Response> {
    let kennung = id.clone();
    let oid = kontext.benutzer.oid.clone();
    let weg = db(&zustand, move |conn| {
        let Some(zeile) = speicher::hole_geraet(conn, &kennung)? else {
            return Ok(Err(fremd(&kennung)));
        };
        if zeile.oid.as_deref() != Some(oid.as_str()) {
            return Ok(Err(fremd(&kennung)));
        }
        Ok(Ok(speicher::loesche_geraet(conn, &kennung)?))
    })
    .await??;
    if !weg {
        return Err(fremd(&id));
    }
    zustand.melde_aenderung();
    Ok(StatusCode::NO_CONTENT.into_response())
}

fn fremd(id: &str) -> FehlerAntwort {
    FehlerAntwort::nicht_gefunden(format!("Gerät {id} gibt es nicht"))
}

// ------------------------------------------------------------------ Rechnen

/// Die eigenen wirksamen Gruppen – Kennung und Titel, sonst nichts.
fn meine_gruppen(
    conn: &rusqlite::Connection,
    benutzer: &Benutzer,
) -> anyhow::Result<Vec<MeineGruppe>> {
    let ids = speicher::wirksame_gruppen_benutzer(conn, &benutzer.oid)?;
    let gruppen: Vec<quiver_domain::Gruppe> = speicher::liste(conn, speicher::GRUPPEN)?;
    let mut aus: Vec<MeineGruppe> = gruppen
        .iter()
        .filter(|gruppe| ids.contains(&gruppe.id))
        .map(|gruppe| MeineGruppe {
            gruppe: gruppe.id.als_str().to_string(),
            titel: gruppe.titel.clone(),
        })
        .collect();
    aus.sort_by(|a, b| {
        a.titel
            .to_lowercase()
            .cmp(&b.titel.to_lowercase())
            .then_with(|| a.gruppe.cmp(&b.gruppe))
    });
    Ok(aus)
}

/// Die Kennungen der Einträge, die diesem Benutzer zugewiesen sind.
///
/// Der Weg ist der des Solls: eigene Geräte → ihre Gruppen → Sätze → Einträge.
/// Ohne Gerät zählen die Sätze der wirksamen Gruppen, damit ein neuer Benutzer
/// schon vor dem ersten Gerät sieht, was er bekommt.
fn meine_eintraege(
    conn: &rusqlite::Connection,
    benutzer: &Benutzer,
) -> anyhow::Result<Vec<EintragId>> {
    let bestand = speicher::bestand(conn)?;
    let mut ids: Vec<EintragId> = Vec::new();
    for zeile in speicher::geraete_von_user(conn, &benutzer.oid)? {
        let soll: Soll = quiver_domain::soll_berechnen(
            &zeile.geraet,
            &bestand.gruppen,
            &bestand.saetze,
            &bestand.eintraege,
        )
        .map_err(|fehler| anyhow::anyhow!(fehler))?;
        for eintrag in soll.eintraege {
            if !ids.contains(&eintrag.eintrag.id) {
                ids.push(eintrag.eintrag.id.clone());
            }
        }
    }
    if ids.is_empty() {
        for gruppe_id in speicher::wirksame_gruppen_benutzer(conn, &benutzer.oid)? {
            let ids_aus_satz = |id: &GruppeId| -> Vec<EintragId> {
                let Some(gruppe) = bestand.gruppen.iter().find(|g| &g.id == id) else {
                    return Vec::new();
                };
                gruppe
                    .saetze
                    .iter()
                    .filter_map(|satz_id| bestand.saetze.iter().find(|s| &s.id == satz_id))
                    .flat_map(|satz| satz.eintraege.iter().map(|e| e.eintrag.clone()))
                    .collect()
            };
            for id in ids_aus_satz(&gruppe_id) {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
    }
    ids.sort();
    Ok(ids)
}

/// Titel und Beschreibung der eigenen Einträge – sonst nichts.
fn meine_tools(conn: &rusqlite::Connection, benutzer: &Benutzer) -> anyhow::Result<Vec<MeinTool>> {
    let ids = meine_eintraege(conn, benutzer)?;
    let eintraege: Vec<quiver_domain::Eintrag> = speicher::liste(conn, speicher::EINTRAEGE)?;
    Ok(ids
        .into_iter()
        .filter_map(|id| {
            eintraege
                .iter()
                .find(|eintrag| eintrag.id == id)
                .map(|eintrag| MeinTool {
                    id: eintrag.id.clone(),
                    titel: eintrag.titel.clone(),
                    beschreibung: eintrag.beschreibung.clone(),
                })
        })
        .collect())
}

fn mein_geraet(zeile: &speicher::GeraetZeile, geraet: &Geraet) -> MeinGeraet {
    MeinGeraet {
        id: geraet.id.clone(),
        name: geraet.name.clone(),
        gesperrt: geraet.gesperrt,
        verbunden: false,
        zuletzt_gesehen: zeile.zuletzt_gesehen.clone(),
        tools: laufende_tools(zeile),
    }
}

/// Wie viele Tools liefen bei der letzten Meldung? Kein Fehler, kein Wert.
fn laufende_tools(zeile: &speicher::GeraetZeile) -> u32 {
    let Some(meldung) = &zeile.meldung else {
        return 0;
    };
    let anzahl = meldung
        .eintraege
        .iter()
        .filter(|(_, zustand)| matches!(zustand, quiver_protocol::EintragZustand::Laeuft { .. }))
        .count();
    u32::try_from(anzahl).unwrap_or(u32::MAX)
}

fn meine_geraete(conn: &rusqlite::Connection, oid: &str) -> anyhow::Result<Vec<MeinGeraet>> {
    Ok(speicher::geraete_von_user(conn, oid)?
        .iter()
        .map(|zeile| mein_geraet(zeile, &zeile.geraet))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ohne_meldung_keine_laufenden_tools() {
        let zeile = speicher::GeraetZeile {
            geraet: Geraet {
                id: quiver_domain::GeraetId::neu("g1"),
                name: String::from("Rechner"),
                gruppen: Vec::new(),
                gesperrt: false,
            },
            oid: None,
            tid: None,
            manuell: Vec::new(),
            meldung: None,
            zuletzt_gesehen: None,
            token_erstellt: None,
            token_zuletzt: None,
        };
        assert_eq!(laufende_tools(&zeile), 0);
        let sicht = mein_geraet(&zeile, &zeile.geraet);
        assert_eq!(sicht.name, "Rechner");
        assert!(!sicht.verbunden);
    }
}
