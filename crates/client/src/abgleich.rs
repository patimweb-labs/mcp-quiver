// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Der Abgleich mit dem Server (SPEC.md §7, Aufgabe 04):
//!
//! 1. eingebunden → `GET /geraet/soll`, dann `GET /geraet/ereignisse` offen halten,
//! 2. neue Revision → `GET /geraet/soll` → [`quiver_domain::abgleichen`] → Aktionen,
//! 3. Verbindung weg → `Getrennt`, der letzte Soll läuft weiter, neu verbinden
//!    mit Backoff 1 s … 30 s.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use futures_util::StreamExt;
use quiver_domain::{Soll, System};
use quiver_protocol::{
    v2, AnmeldeGrund, Anmelden, AnmeldenAntwort, ApprovalPoll, ApprovalPollAnswer, ApprovalRequest,
    ApprovalRequestCreated, Fehler, Meldung, EREIGNIS_DESIRED,
};

use crate::netz;
use crate::sse;
use crate::{anwenden, Innen, Verbindung};

/// Wie lange der Ereignis-Strom schweigen darf, bevor wir die Verbindung
/// für tot halten. Der Server schickt alle 15 s ein Keep-Alive.
const STROM_STILLE: Duration = crate::netz::STROM_FRIST;

/// So oft wird der Soll-Zustand zusätzlich geholt, auch wenn der Server
/// nichts meldet (Paket 3): ± Streuung, damit viele Clients nicht im Takt
/// anfragen.
const NACHFRAGE_ABSTAND: Duration = Duration::from_secs(5 * 60);
/// Die Streuung um [`NACHFRAGE_ABSTAND`].
const NACHFRAGE_STREUUNG: Duration = Duration::from_secs(30);

/// Wie der Ereignis-Strom endet.
enum StromEnde {
    /// Der Kern fährt herunter.
    Abgebrochen,
    /// Neu eingebunden – sofort wieder verbinden.
    NeuVerbinden,
    /// Verbindung weg.
    Fehler(anyhow::Error),
}

/// Die Aufsicht über die Server-Verbindung.
pub(crate) async fn lauf(innen: Arc<Innen>) {
    let mut backoff = 1u64;
    loop {
        if innen.ende.ist_abgebrochen() {
            return;
        }
        let (server, token) = innen.zugang();
        let (Some(server), Some(token)) = (server, token) else {
            innen.verbindung_setzen(Verbindung::NichtEingebunden);
            tokio::select! {
                _ = innen.ende.warten() => return,
                _ = innen.erneut.notified() => continue,
            }
        };

        innen.verbindung_setzen(Verbindung::Verbindet {
            server: server.clone(),
        });
        innen.fortschritt_setzen(crate::Fortschritt::Verbindet);
        match soll_holen(&innen.http, &server, &token, &innen.system).await {
            Ok(soll) => {
                innen.server_zu_alt_setzen(false);
                // Zwischen Holen und Anwenden kann sich abgemeldet oder neu
                // angemeldet worden sein — dann gehört dieses Ergebnis zu
                // einem alten Token und wird verworfen (Aufgabe 22).
                if !gilt_noch(&innen, &token) {
                    continue;
                }
                innen.verbunden_setzen(&server);
                anwenden(&innen, soll).await;
                backoff = 1;
                match strom(&innen, &server, &token).await {
                    StromEnde::Abgebrochen => return,
                    StromEnde::NeuVerbinden => continue,
                    StromEnde::Fehler(fehler) if ist_abgelehnt(&fehler) => {
                        if !gilt_noch(&innen, &token) {
                            continue;
                        }
                        if nach_ablehnung_warten(&innen, &server, &fehler).await {
                            return;
                        }
                        continue;
                    }
                    StromEnde::Fehler(fehler) => {
                        if !gilt_noch(&innen, &token) {
                            continue;
                        }
                        if ist_server_zu_alt(&fehler) {
                            innen.server_zu_alt_setzen(true);
                            innen.verbindung_setzen(Verbindung::Getrennt {
                                server: server.clone(),
                                fehler: quiver_protocol::v2::SERVER_ZU_ALT.to_string(),
                            });
                            // Warten und erneut versuchen, wie unten.
                        } else {
                            // Das Ende des Stroms ist ein Anlass nachzufragen, kein
                            // Grund zu warten: der Entzug hängt nicht am Ereignis.
                            match nachfragen(&innen, &server, &token).await {
                                Ok(true) => {}
                                Ok(false) => continue,
                                Err(neuer) if ist_abgelehnt(&neuer) => {
                                    if nach_ablehnung_warten(&innen, &server, &neuer).await {
                                        return;
                                    }
                                    continue;
                                }
                                Err(neuer) => {
                                    tracing::warn!("Nachfrage am Ende des Stroms: {neuer:#}");
                                }
                            }
                            let text = format!("{fehler:#}");
                            tracing::warn!("Ereignis-Strom weg: {text}");
                            innen.verbindung_setzen(Verbindung::Getrennt {
                                server: server.clone(),
                                fehler: text,
                            });
                        }
                    }
                }
            }
            Err(fehler) if ist_abgelehnt(&fehler) => {
                if !gilt_noch(&innen, &token) {
                    continue;
                }
                if nach_ablehnung_warten(&innen, &server, &fehler).await {
                    return;
                }
                continue;
            }
            Err(fehler) if ist_server_zu_alt(&fehler) => {
                if !gilt_noch(&innen, &token) {
                    continue;
                }
                // Laufende Tools laufen weiter, das Profil bleibt unberührt.
                // Der nächste Versuch kommt nach dem Warten unten.
                innen.server_zu_alt_setzen(true);
                innen.verbindung_setzen(Verbindung::Getrennt {
                    server: server.clone(),
                    fehler: quiver_protocol::v2::SERVER_ZU_ALT.to_string(),
                });
            }
            Err(fehler) => {
                if !gilt_noch(&innen, &token) {
                    continue;
                }
                let text = format!("{fehler:#}");
                tracing::warn!("Soll nicht abholbar: {text}");
                innen.verbindung_setzen(Verbindung::Getrennt {
                    server: server.clone(),
                    fehler: text,
                });
            }
        }

        tokio::select! {
            _ = innen.ende.warten() => return,
            _ = innen.erneut.notified() => {}
            _ = tokio::time::sleep(Duration::from_secs(backoff)) => {
                backoff = (backoff * 2).min(30);
            }
        }
    }
}

/// Gilt das Token dieses Durchlaufs noch? Nach Abmelden oder Neu-Anmelden
/// nicht mehr; dann darf ein altes Ergebnis nichts überschreiben.
fn gilt_noch(innen: &Arc<Innen>, token: &str) -> bool {
    innen.zugang().1.as_deref() == Some(token)
}

/// Eine Ablehnung des Geräts behandeln und auf den nächsten Anlass warten.
///
/// `true` heißt: der Kern fährt herunter, der Aufrufer soll zurückkehren.
async fn nach_ablehnung_warten(innen: &Arc<Innen>, server: &str, fehler: &anyhow::Error) -> bool {
    tracing::warn!("{fehler:#} – alle Tools gestoppt");
    innen.ablehnung_behandeln(server, fehler).await;
    tokio::select! {
        _ = innen.ende.warten() => true,
        _ = innen.erneut.notified() => false,
    }
}

/// Den Soll-Zustand nachfragen und anwenden, wenn er sich geändert hat.
///
/// Ein Entzug darf nicht von einem einzelnen Ereignis abhängen: deshalb fragt
/// der Client direkt nach dem Öffnen und am Ende des Ereignis-Stroms nach. Ein
/// Ereignis, das niemand hörte (der Strom war noch nicht offen), ist damit
/// folgenlos; ein 403 kommt hier an und stoppt sofort alle Werkzeuge.
///
/// `Ok(false)` heißt: das Geräte-Token gilt nicht mehr (abgemeldet oder neu
/// angemeldet) – der Durchlauf ist überholt.
async fn nachfragen(innen: &Arc<Innen>, server: &str, token: &str) -> anyhow::Result<bool> {
    let letzte = innen.stand().soll.revision.clone();
    let soll = soll_holen(&innen.http, server, token, &innen.system).await?;
    if !gilt_noch(innen, token) {
        return Ok(false);
    }
    if soll.revision != letzte {
        anwenden(innen, soll).await;
    }
    Ok(true)
}

/// Der Ereignis-Strom: sofort die aktuelle Revision, danach bei jeder Änderung.
///
/// Zusätzlich wird der Soll-Zustand alle [`NACHFRAGE_ABSTAND`] (± Streuung)
/// nachgefragt (Paket 3): ein verlorenes Ereignis – etwa weil der Server neu
/// gestartet ist oder eine Meldung unterging – fällt dann spätestens nach
/// fünf Minuten auf.
async fn strom(innen: &Arc<Innen>, server: &str, token: &str) -> StromEnde {
    let anfrage = innen
        .http
        .get(format!("{server}{}", v2::DEVICE_EVENTS))
        .query(&[
            ("system", innen.system.system.as_str()),
            ("arch", innen.system.arch.as_str()),
        ])
        .bearer_auth(token)
        .header(reqwest::header::ACCEPT, "text/event-stream");
    let antwort = match anfrage.send().await {
        Ok(antwort) => antwort,
        Err(fehler) => return StromEnde::Fehler(fehler.into()),
    };
    let antwort = match pruefen(antwort).await {
        Ok(antwort) => antwort,
        Err(fehler) => return StromEnde::Fehler(fehler),
    };
    // Direkt nach dem Öffnen nachfragen. Der Strom, der eben entstanden ist,
    // kann für ein Ereignis zu spät kommen: was zwischen dem letzten Soll und
    // diesem Abonnement passiert ist, hat niemand gehört – und die Revision
    // bleibt dabei gleich, weil der Server sie aus dem gespeicherten Stand des
    // Geräts rechnet. Ein entzogener Zugang wäre dann unsichtbar.
    match nachfragen(innen, server, token).await {
        Ok(true) => {}
        Ok(false) => return StromEnde::NeuVerbinden,
        Err(fehler) => return StromEnde::Fehler(fehler),
    }

    let mut koerper = antwort.bytes_stream();
    let mut leser = sse::Leser::default();
    let mut gemeldet_verworfen = 0u64;
    let mut nachfrage = tokio::time::interval(nachfrage_abstand());
    nachfrage.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    nachfrage.tick().await;
    loop {
        let stueck = tokio::select! {
            _ = innen.ende.warten() => return StromEnde::Abgebrochen,
            _ = innen.erneut.notified() => return StromEnde::NeuVerbinden,
            _ = tokio::time::sleep(STROM_STILLE) => {
                return StromEnde::Fehler(anyhow::anyhow!("Der Ereignis-Strom schweigt"));
            }
            _ = nachfrage.tick() => {
                // Von selbst nachfragen: nur, wenn sich die Revision ändert,
                // wird etwas angewendet.
                match nachfragen(innen, server, token).await {
                    Ok(true) => {}
                    Ok(false) => return StromEnde::NeuVerbinden,
                    Err(fehler) => return StromEnde::Fehler(fehler),
                }
                continue;
            }
            stueck = koerper.next() => match stueck {
                Some(Ok(stueck)) => stueck,
                Some(Err(fehler)) => return StromEnde::Fehler(fehler.into()),
                None => return StromEnde::Fehler(anyhow::anyhow!("Der Ereignis-Strom ist zu")),
            },
        };

        let ereignisse = leser.schieben(&String::from_utf8_lossy(&stueck));
        // Eine Zeile über 64 KB wird verworfen (Paket 3): sagen, nicht
        // stillschweigend schlucken.
        if leser.verworfene_zeilen() > gemeldet_verworfen {
            gemeldet_verworfen = leser.verworfene_zeilen();
            tracing::warn!(
                "Eine Zeile des Ereignis-Stroms war länger als 64 KB und wurde verworfen"
            );
        }
        for ereignis in ereignisse {
            if ereignis.name != EREIGNIS_DESIRED {
                continue;
            }
            // Nach Abmelden oder Neu-Anmelden gehört dieses Ereignis zu einem
            // alten Token (Aufgabe 22).
            if !gilt_noch(innen, token) {
                return StromEnde::NeuVerbinden;
            }
            let letzte = innen.stand().soll.revision.clone();
            if ereignis.daten == letzte {
                continue;
            }
            match soll_holen(&innen.http, server, token, &innen.system).await {
                Ok(soll) if gilt_noch(innen, token) => anwenden(innen, soll).await,
                Ok(_) => return StromEnde::NeuVerbinden,
                Err(fehler) => return StromEnde::Fehler(fehler),
            }
        }
    }
}

/// Der Abstand der zusätzlichen Nachfrage (für Prüfungen).
#[cfg(test)]
pub(crate) fn nachfrage_abstand_fuer_test() -> Duration {
    nachfrage_abstand()
}

/// Der Abstand der zusätzlichen Nachfrage: fünf Minuten ± Streuung.
fn nachfrage_abstand() -> Duration {
    use rand::Rng;
    let streuung = rand::rng().random_range(0..=NACHFRAGE_STREUUNG.as_secs());
    NACHFRAGE_ABSTAND + Duration::from_secs(streuung)
}

/// Gerät mit Einmal-Code beim Server einbinden.
pub(crate) async fn anmelden(
    client: &reqwest::Client,
    server: &str,
    code: &str,
    name: &str,
) -> anyhow::Result<AnmeldenAntwort> {
    let antwort = netz::frist(
        client
            .post(format!("{server}{}", v2::SIGN_IN))
            .json(&Anmelden {
                code: code.to_string(),
                name: name.to_string(),
            }),
    )
    .send()
    .await
    .context("Server nicht erreichbar")?;
    let antwort = pruefen(antwort).await?;
    netz::json_begrenzt(antwort, netz::ANTWORT_BYTES)
        .await
        .context("Antwort der Anmeldung")
}

/// Eine Anmeldung beim Server anfragen (Aufgabe 40).
///
/// Der Server antwortet mit dem kurzen Code (für Menschen) und dem geheimen
/// `pollToken`. Nur ohne Entra; mit Entra antwortet er 404.
pub(crate) async fn freigabe_anfragen(
    client: &reqwest::Client,
    server: &str,
    name: &str,
) -> anyhow::Result<ApprovalRequestCreated> {
    let system = quiver_domain::System::dieses();
    let antwort = netz::frist(
        client
            .post(format!("{server}{}", v2::DEVICE_APPROVAL_REQUEST))
            .json(&ApprovalRequest {
                device_name: name.to_string(),
                system: system.system,
                arch: system.arch,
                client_version: env!("CARGO_PKG_VERSION").to_string(),
            }),
    )
    .send()
    .await
    .context("Server nicht erreichbar")?;
    let antwort = pruefen(antwort).await?;
    netz::json_begrenzt(antwort, netz::ANTWORT_BYTES)
        .await
        .context("Antwort der Anfrage")
}

/// Den Stand einer Anfrage abfragen (Aufgabe 40).
pub(crate) async fn freigabe_abfragen(
    client: &reqwest::Client,
    server: &str,
    poll_token: &str,
) -> anyhow::Result<ApprovalPollAnswer> {
    let antwort = netz::frist(
        client
            .post(format!("{server}{}", v2::DEVICE_APPROVAL_POLL))
            .json(&ApprovalPoll {
                poll_token: poll_token.to_string(),
            }),
    )
    .send()
    .await
    .context("Server nicht erreichbar")?;
    let antwort = pruefen(antwort).await?;
    netz::json_begrenzt(antwort, netz::ANTWORT_BYTES)
        .await
        .context("Antwort der Abfrage")
}

impl crate::Kern {
    /// Nur auf Wunsch abrufen und niemals an ein anderes Profil weiterreichen.
    pub async fn app_katalog(&self) -> anyhow::Result<Vec<String>> {
        let (Some(server), Some(token)) = self.innen.zugang() else {
            anyhow::bail!("Gerät nicht eingebunden");
        };
        let antwort = netz::frist(
            self.innen
                .http
                .get(format!("{server}{}", v2::DEVICE_APPS))
                .bearer_auth(&token),
        )
        .send()
        .await?;
        let pakete = netz::json_begrenzt(pruefen(antwort).await?, v2::APP_CATALOG_BYTES).await?;
        anyhow::ensure!(
            self.innen.zugang() == (Some(server), Some(token)),
            "Anmeldung geändert"
        );
        Ok(pakete)
    }
}

/// Den Soll-Zustand des eigenen Geräts holen.
///
/// Das System und die Architektur gehen mit (Aufgabe 37): nur so nennt der
/// Server die Programme, die es für **dieses** Gerät gibt.
pub(crate) async fn soll_holen(
    client: &reqwest::Client,
    server: &str,
    token: &str,
    system: &System,
) -> anyhow::Result<Soll> {
    let antwort = netz::frist(
        client
            .get(format!("{server}{}", v2::DEVICE_DESIRED))
            .query(&[
                ("system", system.system.as_str()),
                ("arch", system.arch.as_str()),
            ])
            .bearer_auth(token),
    )
    .send()
    .await
    .context("Soll nicht abholbar")?;
    let antwort = pruefen(antwort).await?;
    // Der Soll-Zustand darf größer sein als andere Antworten (viele Einträge,
    // viele Werte), aber nicht unbegrenzt.
    netz::json_begrenzt(antwort, netz::SOLL_BYTES)
        .await
        .context("Antwort des Solls")
}

/// Das eigene Gerät am Server löschen (Aufgabe 22: „Abmelden“).
///
/// Der Server löscht es; danach gilt das Token nicht mehr. Ist der Server
/// nicht erreichbar, bleibt das Gerät dort stehen — der Aufrufer sagt das.
pub(crate) async fn geraet_abmelden(
    client: &reqwest::Client,
    server: &str,
    token: &str,
) -> anyhow::Result<()> {
    let antwort = netz::frist(
        client
            .post(format!("{server}{}", v2::DEVICE_SIGN_OUT))
            .bearer_auth(token),
    )
    .send()
    .await
    .context("Server nicht erreichbar")?;
    pruefen(antwort).await?;
    Ok(())
}

/// Den eigenen Stand an den Server melden.
pub(crate) async fn meldung_senden(
    client: &reqwest::Client,
    server: &str,
    token: &str,
    meldung: &Meldung,
) -> anyhow::Result<()> {
    let antwort = netz::frist(
        client
            .post(format!("{server}{}", v2::DEVICE_REPORT))
            .bearer_auth(token)
            .json(meldung),
    )
    .send()
    .await
    .context("Meldung nicht zustellbar")?;
    pruefen(antwort).await?;
    Ok(())
}

/// Der Server nimmt das Gerät nicht (mehr) an: 401 oder 403 auf eine
/// Geräte-Anfrage. Dann läuft kein Tool mehr, bis das Gerät neu eingebunden ist.
///
/// Seit Aufgabe 20 trägt `grund` den maschinenlesbaren Grund mit (`gesperrt`,
/// `neu-anmelden`, `kein-zugriff`). Der Client entscheidet daran, ob das
/// Geräte-Token bleibt (nur bei `neu-anmelden`).
#[derive(Debug, thiserror::Error)]
#[error("Der Server nimmt dieses Gerät nicht mehr an ({status}): {meldung}")]
pub(crate) struct GeraetAbgelehnt {
    status: reqwest::StatusCode,
    meldung: String,
    grund: Option<AnmeldeGrund>,
}

/// Ist dieser Fehler eine Ablehnung des Geräts?
pub(crate) fn ist_abgelehnt(fehler: &anyhow::Error) -> bool {
    fehler.chain().any(|teil| teil.is::<GeraetAbgelehnt>())
}

/// Der Server kennt einen v2-Weg nicht (404): er ist älter als dieser Client.
///
/// Kein stiller Rückfall auf v1 – die Geräte laufen mit dem letzten Soll
/// weiter, das Profil bleibt unberührt, und der Client versucht es später
/// erneut. Der Text steht in [`quiver_protocol::v2::SERVER_ZU_ALT`].
#[derive(Debug, thiserror::Error)]
#[error("{}", quiver_protocol::v2::SERVER_ZU_ALT)]
pub(crate) struct ServerZuAlt;

/// Ist dieser Fehler „der Server ist zu alt“?
pub(crate) fn ist_server_zu_alt(fehler: &anyhow::Error) -> bool {
    fehler.chain().any(|teil| teil.is::<ServerZuAlt>())
}

/// Der Status einer Geräte-Ablehnung (401 oder 403).
pub(crate) fn status_von(fehler: &anyhow::Error) -> Option<reqwest::StatusCode> {
    fehler
        .chain()
        .find_map(|teil| teil.downcast_ref::<GeraetAbgelehnt>())
        .map(|abgelehnt| abgelehnt.status)
}

/// Der maschinenlesbare Grund einer Geräte-Ablehnung, falls der Server einen
/// genannt hat. Ein unbekannter Grund bleibt `None` und wird wie
/// `neu-anmelden` behandelt.
pub(crate) fn grund_von(fehler: &anyhow::Error) -> Option<AnmeldeGrund> {
    fehler
        .chain()
        .find_map(|teil| teil.downcast_ref::<GeraetAbgelehnt>())
        .and_then(|abgelehnt| abgelehnt.grund)
}

/// Ein Fehlertext des Servers ist Fremdtext für unsere Oberfläche: er wird von
/// Steuerzeichen befreit und gekürzt, bevor er in Karte, Protokoll oder
/// Zustand steht. Ein langer Text sagt nichts mehr, was weiterhilft.
const SERVER_TEXT_MAX: usize = 300;

pub(crate) fn server_text(text: &str) -> String {
    crate::protokoll::anzeige_zeichen(text)
        .chars()
        .take(SERVER_TEXT_MAX)
        .collect()
}

/// Erfolg durchlassen, sonst den Fehlertext des Servers weitergeben.
pub(crate) async fn pruefen(antwort: reqwest::Response) -> anyhow::Result<reqwest::Response> {
    let status = antwort.status();
    if status.is_success() {
        return Ok(antwort);
    }
    // 404 auf einem v2-Weg heißt: dieser Server ist älter als der Client.
    // v1 wird **nicht** heimlich versucht (siehe `ServerZuAlt`).
    if status == reqwest::StatusCode::NOT_FOUND {
        return Err(ServerZuAlt.into());
    }
    // Auch der Fehlertext ist begrenzt: ein Server darf hier nicht beliebig
    // viel schicken.
    let bytes = netz::rumpf_begrenzt(antwort, 64 * 1024)
        .await
        .unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes).to_string();
    let (meldung, grund) = fehler_aus_text(&text);
    let meldung = server_text(&meldung);
    if matches!(
        status,
        reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN
    ) {
        return Err(GeraetAbgelehnt {
            status,
            meldung,
            grund,
        }
        .into());
    }
    anyhow::bail!("Server antwortet mit {status}: {meldung}")
}

/// Den Fehlertext des Servers lesen. Ein unbekannter `grund` lässt die
/// **ganze** Antwort unlesbar werden – dann gilt `None`, und der Client
/// behandelt das wie `neu-anmelden` (Aufgabe 22: „Unbekannter Grund →
/// wie neu_anmelden“).
fn fehler_aus_text(text: &str) -> (String, Option<AnmeldeGrund>) {
    match serde_json::from_str::<Fehler>(text) {
        Ok(fehler) => (fehler.fehler, fehler.grund),
        Err(_) => (text.to_string(), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ein Fehlertext des Servers ist Fremdtext: Steuerzeichen weg, höchstens
    /// 300 Zeichen.
    #[test]
    fn ein_serverfehlertext_wird_gekuerzt_und_gesaeubert() {
        let lang = format!("{}\u{202e}ende", "x".repeat(1000));
        let text = server_text(&lang);
        assert_eq!(text.chars().count(), SERVER_TEXT_MAX);
        assert!(!text.contains('\u{202e}'), "kein Richtungszeichen");
        assert_eq!(server_text("kurz und gut"), "kurz und gut");
        assert_eq!(server_text(""), "");
    }

    #[test]
    fn der_grund_wird_gelesen_und_ein_unbekannter_bleibt_neutral() {
        assert_eq!(
            fehler_aus_text(r#"{"fehler":"gesperrt","grund":"gesperrt"}"#),
            ("gesperrt".to_string(), Some(AnmeldeGrund::Gesperrt))
        );
        assert_eq!(
            fehler_aus_text(r#"{"fehler":"neu","grund":"neu-anmelden"}"#),
            ("neu".to_string(), Some(AnmeldeGrund::NeuAnmelden))
        );
        // Unbekannt: die Antwort ist nicht lesbar, kein Grund. Der Aufrufer
        // behandelt das wie `neu-anmelden`.
        assert_eq!(
            fehler_aus_text(r#"{"fehler":"x","grund":"erfunden"}"#),
            (r#"{"fehler":"x","grund":"erfunden"}"#.to_string(), None)
        );
        // Alter Server ohne `grund`.
        assert_eq!(
            fehler_aus_text(r#"{"fehler":"weg"}"#),
            ("weg".to_string(), None)
        );
        // Kein JSON.
        assert_eq!(fehler_aus_text("kaputt"), ("kaputt".to_string(), None));
    }
}
