// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Geräteanmeldung mit Bestätigung durch den Admin (Aufgabe 40).
//!
//! Der umgekehrte Weg zum Einmal-Code, ähnlich dem Device Flow (RFC 8628):
//! Das Gerät fragt eine Anmeldung an, zeigt einen kurzen Code an, ein Admin
//! vergleicht ihn in der Verwaltung und bestätigt **mit den Gruppen**. Erst
//! dann bekommt das Gerät sein Token – genau einmal.
//!
//! Es gibt diesen Weg **nur ohne Entra**. Mit Entra antworten alle Wege mit
//! 404 und einem Hinweis, so wie `/admin/codes`.
//!
//! Grenzen des offenen Anfrage-Endpunkts (er ist ohne Anmeldung erreichbar):
//! Drossel je Adresse, eine Obergrenze offener Anfragen, zehn Minuten Frist,
//! Größengrenzen für jedes Feld. Der `userCode` ist **kein** Geheimnis: er
//! dient dem Vergleich durch Menschen. Das `pollToken` ist das Geheimnis; in
//! der Datenbank steht nur sein Hash, im Protokoll erscheint es nie.

use std::sync::Arc;

use crate::db;
use crate::fehler::{Ergebnis, FehlerAntwort, Koerper};
use crate::hilfen;
use crate::speicher;
use crate::spur;
use crate::zustand::Zustand;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use quiver_domain::{Geraet, GeraetId, GruppeId, System};
use quiver_protocol::{
    AnmeldenAntwort, ApprovalDecision, ApprovalPoll, ApprovalPollAnswer, ApprovalRequest,
    ApprovalRequestCreated, ApprovalRequestInfo,
};

/// So viele Anfragen dürfen gleichzeitig offen sein.
///
/// Der Anfrage-Endpunkt ist offen: ohne diese Grenze könnte ein Dritter die
/// Verwaltung mit Anfragen fluten. Ist sie erreicht, antwortet der Server mit
/// 429 und schreibt einen Eintrag in die Prüfspur.
pub const ANFRAGE_MAX_OFFEN: u32 = 50;

/// So lange gilt eine Anfrage (Sekunden): zehn Minuten.
pub const ANFRAGE_SEKUNDEN: u64 = 10 * 60;

/// Mindestabstand zwischen zwei Abfragen (Sekunden).
pub const ANFRAGE_ABSTAND_SEKUNDEN: u64 = 5;

/// So viele offene Anfragen nennt die Verwaltung höchstens.
pub const ANFRAGE_LISTE_MAX: usize = 200;

/// So lang darf die Client-Fassung sein (wie in einer Meldung).
pub const CLIENT_FASSUNG_MAX: usize = crate::grenzen::MELDUNG_VERSION_MAX;

/// Ist Entra eingerichtet? Dann gibt es diesen Weg nicht.
fn ohne_entra(zustand: &Zustand) -> Ergebnis<()> {
    if zustand.oidc.is_some() {
        return Err(FehlerAntwort::nicht_gefunden(
            "dieser Server nutzt Entra; eine Geräteanmeldung per Freigabe gibt es hier nicht \
             (siehe /auth/geraet/start)",
        ));
    }
    Ok(())
}

/// `POST /api/v2/device/approval-requests`: eine Anmeldung anfragen.
pub(crate) async fn anfragen(
    State(zustand): State<Arc<Zustand>>,
    req: axum::extract::Request,
) -> Ergebnis<Json<ApprovalRequestCreated>> {
    ohne_entra(&zustand)?;
    let ip = crate::sitzung::aufrufer(&req, &zustand);
    let jetzt = zustand.uhr.jetzt();
    // Drossel je Adresse, vor allem anderen: der Weg ist offen.
    if let Some(sekunden) = zustand.drossel.treffer(
        &format!("freigabe-ip:{}", crate::drossel::ip_schluessel(ip)),
        jetzt,
    ) {
        return Err(FehlerAntwort::neu(
            StatusCode::TOO_MANY_REQUESTS,
            format!("zu viele Anfragen; bitte {sekunden} Sekunden warten"),
        ));
    }

    let (_, rumpf) = req.into_parts();
    let bytes = axum::body::to_bytes(rumpf, crate::RUMPF_STANDARD)
        .await
        .map_err(|fehler| {
            if let Some(quelle) = std::error::Error::source(&fehler) {
                if quelle.is::<http_body_util::LengthLimitError>() {
                    return FehlerAntwort::zu_gross();
                }
            }
            if crate::fehler::ursache_ist::<tower_http::timeout::TimeoutError>(&fehler) {
                return FehlerAntwort::zeitlimit();
            }
            FehlerAntwort::ungueltig("Rumpf nicht lesbar")
        })?;
    let anfrage: ApprovalRequest = serde_json::from_slice(&bytes).map_err(|_| {
        FehlerAntwort::ungueltig(
            "Rumpf ist kein JSON mit deviceName, system, arch und clientVersion",
        )
    })?;
    let anfrage = pruefen(anfrage)?;

    let ip_text = ip
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| String::from("unbekannt"));
    let angelegt = db(&zustand, move |conn| {
        speicher::anfragen_aufraeumen(conn, jetzt)?;
        if speicher::anfragen_offen(conn, jetzt)? >= ANFRAGE_MAX_OFFEN {
            speicher::pruefspur_schreiben(
                conn,
                jetzt,
                "geraet",
                "Freigabe",
                &format!("Anfrage abgewiesen: {ANFRAGE_MAX_OFFEN} offene Anfragen (IP {ip_text})"),
            )?;
            return Ok(Angelegt::ZuViele);
        }
        // Der Code muss unter den offenen Anfragen eindeutig sein; bei
        // Gleichstand wird neu gewürfelt (acht Versuche reichen immer).
        let mut code = None;
        for _ in 0..8 {
            let anzeige = hilfen::code_erzeugen();
            if speicher::anfrage_code_frei(conn, &anzeige, jetzt)? {
                code = Some(anzeige);
                break;
            }
        }
        let Some(user_code) = code else {
            anyhow::bail!("kein freier Code gefunden");
        };
        let poll_token = hilfen::token_erzeugen();
        let ablauf = hilfen::als_text(jetzt.saturating_add(time::Duration::seconds(
            i64::try_from(ANFRAGE_SEKUNDEN).unwrap_or(i64::MAX),
        )));
        speicher::anfrage_anlegen(
            conn,
            &speicher::AnmeldeAnfrage {
                id: hilfen::geraet_id_erzeugen(),
                user_code: user_code.clone(),
                poll_hash: hilfen::hash(&poll_token),
                device_name: anfrage.device_name.clone(),
                system: anfrage.system.clone(),
                arch: anfrage.arch.clone(),
                client_version: anfrage.client_version.clone(),
                ip: ip_text.clone(),
                erstellt: hilfen::als_text(jetzt),
                ablauf,
                letzte_abfrage: None,
                stand: String::from("pending"),
                gruppen: Vec::new(),
            },
        )?;
        Ok(Angelegt::Fertig(ApprovalRequestCreated {
            user_code,
            poll_token,
            expires_in: ANFRAGE_SEKUNDEN,
            interval: ANFRAGE_ABSTAND_SEKUNDEN,
        }))
    })
    .await?;

    match angelegt {
        Angelegt::Fertig(antwort) => Ok(Json(antwort)),
        Angelegt::ZuViele => Err(FehlerAntwort::neu(
            StatusCode::TOO_MANY_REQUESTS,
            format!(
                "gerade warten {ANFRAGE_MAX_OFFEN} offene Anfragen; bitte später erneut versuchen"
            ),
        )),
    }
}

enum Angelegt {
    Fertig(ApprovalRequestCreated),
    ZuViele,
}

/// Grenzen prüfen: jedes Feld ist eine Eingabe eines Fremden.
fn pruefen(anfrage: ApprovalRequest) -> Ergebnis<ApprovalRequest> {
    let name = anfrage.device_name.trim().to_string();
    if name.is_empty() {
        return Err(FehlerAntwort::ungueltig("deviceName fehlt"));
    }
    if name.chars().count() > crate::grenzen::NAME_MAX {
        return Err(FehlerAntwort::unverarbeitbar(format!(
            "deviceName ist zu lang (höchstens {} Zeichen)",
            crate::grenzen::NAME_MAX
        )));
    }
    if name.chars().any(char::is_control) {
        return Err(FehlerAntwort::unverarbeitbar(
            "deviceName enthält Steuerzeichen",
        ));
    }
    let Some(system) = System::aus_teilen(&anfrage.system, &anfrage.arch) else {
        return Err(FehlerAntwort::ungueltig(
            "system und arch sind unbekannt (windows|macos|linux, x64|arm64)",
        ));
    };
    let mut version: String = anfrage
        .client_version
        .chars()
        .take(CLIENT_FASSUNG_MAX)
        .collect();
    version.retain(|zeichen| !zeichen.is_control());
    Ok(ApprovalRequest {
        device_name: name,
        system: system.system,
        arch: system.arch,
        client_version: version,
    })
}

/// `POST /api/v2/device/approval-requests/poll`: steht die Entscheidung?
///
/// Die ganze Abfrage liegt in **einer** Datenbankarbeit: Lesen, Takt,
/// Gerät anlegen und Anfrage verbrauchen. So kann kein zweiter Aufruf
/// dasselbe Token ein zweites Mal bekommen.
pub(crate) async fn abfragen(
    State(zustand): State<Arc<Zustand>>,
    Koerper(anfrage): Koerper<ApprovalPoll>,
) -> Ergebnis<Json<ApprovalPollAnswer>> {
    ohne_entra(&zustand)?;
    // Ein pollToken ist 32 Byte hexadezimal; was länger ist, kann keins sein.
    if anfrage.poll_token.len() > 128 {
        return Err(FehlerAntwort::ungueltig("pollToken passt nicht zur Form"));
    }
    let jetzt = zustand.uhr.jetzt();
    let hash = hilfen::hash(&anfrage.poll_token);
    let abstand = i64::try_from(ANFRAGE_ABSTAND_SEKUNDEN).unwrap_or(i64::MAX);
    let antwort = db(&zustand, move |conn| {
        let stand = speicher::anfrage_abfragen(conn, &hash, jetzt, abstand)?;
        let antwort = match stand {
            speicher::AnfrageStand::Unbekannt | speicher::AnfrageStand::Abgelaufen => {
                ApprovalPollAnswer::Expired
            }
            speicher::AnfrageStand::ZuSchnell(sekunden) => ApprovalPollAnswer::SlowDown {
                retry_after: u64::try_from(sekunden).unwrap_or(1),
            },
            speicher::AnfrageStand::Abgelehnt => ApprovalPollAnswer::Denied,
            speicher::AnfrageStand::Offen => ApprovalPollAnswer::Pending,
            speicher::AnfrageStand::Bestaetigt(gruppen) => {
                let Some(anfrage) = speicher::anfrage_per_hash(conn, &hash)? else {
                    return Ok(ApprovalPollAnswer::Expired);
                };
                let token = hilfen::token_erzeugen();
                let geraet = Geraet {
                    id: GeraetId::neu(hilfen::geraet_id_erzeugen()),
                    name: anfrage.device_name.clone(),
                    gruppen,
                    gesperrt: false,
                };
                speicher::lege_geraet_an(conn, &geraet, &hilfen::hash(&token), None, None, None)?;
                speicher::anfrage_verbrauchen(conn, &anfrage.id, jetzt)?;
                speicher::pruefspur_schreiben(
                    conn,
                    jetzt,
                    "geraet",
                    "Freigabe",
                    &format!(
                        "Gerät {} nach Bestätigung eingebunden (Code {}, IP {})",
                        geraet.id, anfrage.user_code, anfrage.ip
                    ),
                )?;
                ApprovalPollAnswer::Approved {
                    anmeldung: AnmeldenAntwort {
                        geraet,
                        token,
                        benutzer: None,
                    },
                }
            }
        };
        Ok(antwort)
    })
    .await?;
    // Ein neues Gerät: die Verwaltung soll es sofort sehen.
    if matches!(antwort, ApprovalPollAnswer::Approved { .. }) {
        zustand.melde_aenderung();
    }
    Ok(Json(antwort))
}

/// `GET /api/v2/admin/approval-requests`: die offenen Anfragen.
pub(crate) async fn liste(
    State(zustand): State<Arc<Zustand>>,
) -> Ergebnis<Json<Vec<ApprovalRequestInfo>>> {
    ohne_entra(&zustand)?;
    let jetzt = zustand.uhr.jetzt();
    let anfragen = db(&zustand, move |conn| {
        speicher::anfragen_aufraeumen(conn, jetzt)?;
        speicher::anfragen_liste(conn, jetzt, ANFRAGE_LISTE_MAX)
    })
    .await?;
    Ok(Json(anfragen.iter().map(info).collect()))
}

fn info(anfrage: &speicher::AnmeldeAnfrage) -> ApprovalRequestInfo {
    ApprovalRequestInfo {
        id: anfrage.id.clone(),
        user_code: anfrage.user_code.clone(),
        device_name: anfrage.device_name.clone(),
        system: anfrage.system.clone(),
        arch: anfrage.arch.clone(),
        client_version: anfrage.client_version.clone(),
        ip: anfrage.ip.clone(),
        created_at: anfrage.erstellt.clone(),
        expires_at: anfrage.ablauf.clone(),
        status: anfrage.stand.clone(),
    }
}

/// `POST /api/v2/admin/approval-requests/{id}/approve`: bestätigen.
pub(crate) async fn bestaetigen(
    State(zustand): State<Arc<Zustand>>,
    Path(id): Path<String>,
    Koerper(entscheidung): Koerper<ApprovalDecision>,
) -> Ergebnis<Response> {
    ohne_entra(&zustand)?;
    let jetzt = zustand.uhr.jetzt();
    let gruppen: Vec<GruppeId> = entscheidung.groups;
    let anzahl = gruppen.len();
    let kennung = id.clone();
    let anfrage = db(&zustand, move |conn| {
        speicher::anfrage_bestaetigen(conn, &kennung, &gruppen, jetzt)
    })
    .await?;
    let Some(anfrage) = anfrage else {
        return Err(FehlerAntwort::nicht_gefunden(format!(
            "Anfrage {id} gibt es nicht mehr oder sie ist entschieden"
        )));
    };
    let mut antwort = Json(info(&anfrage)).into_response();
    spur::ziel_setzen(
        &mut antwort,
        format!(
            "Code {}, Gerät {}, IP {}, bestätigt ({} Gruppen)",
            anfrage.user_code, anfrage.device_name, anfrage.ip, anzahl
        ),
    );
    Ok(antwort)
}

/// `POST /api/v2/admin/approval-requests/{id}/deny`: ablehnen.
pub(crate) async fn ablehnen(
    State(zustand): State<Arc<Zustand>>,
    Path(id): Path<String>,
) -> Ergebnis<Response> {
    ohne_entra(&zustand)?;
    let jetzt = zustand.uhr.jetzt();
    let kennung = id.clone();
    let anfrage = db(&zustand, move |conn| {
        speicher::anfrage_ablehnen(conn, &kennung, jetzt)
    })
    .await?;
    let Some(anfrage) = anfrage else {
        return Err(FehlerAntwort::nicht_gefunden(format!(
            "Anfrage {id} gibt es nicht mehr oder sie ist entschieden"
        )));
    };
    let mut antwort = Json(info(&anfrage)).into_response();
    spur::ziel_setzen(
        &mut antwort,
        format!(
            "Code {}, Gerät {}, IP {}, abgelehnt",
            anfrage.user_code, anfrage.device_name, anfrage.ip
        ),
    );
    Ok(antwort)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grenzen_der_anfrage() {
        // Zehn Minuten Frist und ein Mindestabstand, der kleiner ist als die
        // Frist – sonst käme keine Abfrage durch.
        const {
            assert!(ANFRAGE_SEKUNDEN == 600, "zehn Minuten");
            assert!(
                ANFRAGE_ABSTAND_SEKUNDEN > 0 && ANFRAGE_ABSTAND_SEKUNDEN < ANFRAGE_SEKUNDEN,
                "der Mindestabstand liegt innerhalb der Frist"
            );
            assert!(ANFRAGE_MAX_OFFEN >= 1, "mindestens eine offene Anfrage");
        }
    }

    #[test]
    fn ein_fremder_name_wird_geprueft() {
        let gut = pruefen(ApprovalRequest {
            device_name: "  Rechner-01 ".into(),
            system: "macos".into(),
            arch: "arm64".into(),
            client_version: "0.8.2".into(),
        })
        .expect("gültig");
        assert_eq!(gut.device_name, "Rechner-01");
        assert_eq!(gut.system, "macos");

        for (name, system, arch) in [
            (String::new(), "linux", "x64"),
            ("x".repeat(crate::grenzen::NAME_MAX + 1), "linux", "x64"),
            ("Rechner".into(), "beos", "x64"),
            ("Rechner".into(), "linux", "mips"),
        ] {
            assert!(pruefen(ApprovalRequest {
                device_name: name,
                system: system.into(),
                arch: arch.into(),
                client_version: "0.8.2".into(),
            })
            .is_err());
        }
    }

    /// Ein Steuerzeichen im Namen wird abgelehnt; eine lange Fassung wird
    /// gekürzt statt abgelehnt (sie ist nur Anzeige).
    #[test]
    fn steuerzeichen_und_lange_fassungen() {
        assert!(pruefen(ApprovalRequest {
            device_name: "Rech\nner".into(),
            system: "linux".into(),
            arch: "x64".into(),
            client_version: "0.8".into(),
        })
        .is_err());
        let lang = pruefen(ApprovalRequest {
            device_name: "Rechner".into(),
            system: "linux".into(),
            arch: "x64".into(),
            client_version: "9".repeat(500),
        })
        .expect("gekürzt");
        assert_eq!(lang.client_version.chars().count(), CLIENT_FASSUNG_MAX);
    }
}
