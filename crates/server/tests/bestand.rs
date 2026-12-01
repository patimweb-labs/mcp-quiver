// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Der Bestand einer Installation aus **0.7.0** wird vollständig gelesen.
//!
//! Seit 0.8 schreiben die Typen englische JSON-Namen. Was in der Datenbank
//! liegt, ist aber deutsch geschrieben (`art`, `titel`, `quelle`,
//! `gueltig_bis`, …). Dieser Test füllt die Tabellen mit dem, was 0.7.0
//! geschrieben hat, startet den heutigen Server darauf und prüft, dass
//! Bibliothek, Sätze, Gruppen und Geräte vollständig da sind – inklusive
//! Schalter, Auswahl, Anmeldung, Einrichtung und Mehrfach-Liste.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use quiver_domain::{FeldArt, Quelle};
use quiver_server::{app, benutzer, Konfig};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tower::ServiceExt;

const ROOT_EMAIL: &str = "root@example.test";
const ROOT_PASSWORT: &str = "ein-sehr-langes-testpasswort";
const OEFFENTLICH: &str = "http://127.0.0.1:8740";
const HOST: &str = "127.0.0.1:8740";
const GERAETE_TOKEN: &str = "token-aus-0-7-0";

/// Das deutsche JSON, das 0.7.0 in die Tabellen geschrieben hat.
const BESTAND: &str = include_str!("daten/stand-0.7.0.sql");

/// Der Text eines Wertes (ein Text bleibt Text, ein Wahrheitswert wird
/// `true`/`false`).
fn als_text<T: AsRef<str>>(wert: &T) -> &str {
    wert.as_ref()
}

fn ordner() -> PathBuf {
    static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
    let nummer = ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let stempel = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("Systemzeit nach 1970")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "quiver-bestand-{}-{nummer}-{stempel}",
        std::process::id()
    ))
}

async fn auspacken(antwort: axum::response::Response) -> (StatusCode, Value) {
    let status = antwort.status();
    let bytes = antwort
        .into_body()
        .collect()
        .await
        .expect("Rumpf")
        .to_bytes();
    let wert = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("JSON")
    };
    (status, wert)
}

async fn root_anmelden(router: &Router) -> String {
    let antwort = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth/root")
                .header("host", HOST)
                .header("content-type", "application/json")
                .header("origin", OEFFENTLICH)
                .header("x-quiver", "1")
                .body(Body::from(
                    serde_json::to_vec(&serde_json::json!({
                        "email": ROOT_EMAIL,
                        "passwort": ROOT_PASSWORT
                    }))
                    .expect("JSON"),
                ))
                .expect("Anfrage"),
        )
        .await
        .expect("Antwort");
    assert_eq!(antwort.status(), StatusCode::OK, "Root-Anmeldung");
    antwort
        .headers()
        .get(axum::http::header::SET_COOKIE)
        .expect("Cookie")
        .to_str()
        .expect("Text")
        .split(';')
        .next()
        .expect("Name=Wert")
        .to_string()
}

async fn admin(router: &Router, cookie: &str, pfad: &str) -> (StatusCode, Value) {
    let antwort = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1{pfad}"))
                .header("host", HOST)
                .header("cookie", cookie)
                .header("origin", OEFFENTLICH)
                .header("x-quiver", "1")
                .body(Body::empty())
                .expect("Anfrage"),
        )
        .await
        .expect("Antwort");
    auspacken(antwort).await
}

#[tokio::test]
async fn bestand_aus_0_7_0_wird_vollstaendig_gelesen() {
    let ordner = ordner();
    benutzer::root_setzen_auf_platte(&ordner, ROOT_EMAIL, ROOT_PASSWORT).expect("Root setzen");
    // Der erste Start legt das Schema an.
    let _ = app(Konfig::neu(&ordner)).await.expect("App baut");

    // Den deutschen Bestand einfüllen. Das Token wird gehasht abgelegt, wie
    // es der Server tut.
    let token_hash = hex::encode(Sha256::digest(GERAETE_TOKEN.as_bytes()));
    let conn = rusqlite::Connection::open(ordner.join("quiver.db")).expect("Datenbank");
    let jetzt = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .expect("RFC 3339");
    conn.execute_batch(
        &BESTAND
            .replace("__TOKEN_HASH__", &token_hash)
            .replace("__JETZT__", &jetzt),
    )
    .expect("Bestand eingefüllt");
    drop(conn);

    let router = app(Konfig::neu(&ordner)).await.expect("App baut");
    let cookie = root_anmelden(&router).await;

    // ---------------------------------------------------------- Bibliothek
    let (status, rumpf) = admin(&router, &cookie, "/admin/eintraege").await;
    assert_eq!(status, StatusCode::OK, "{rumpf}");
    let eintraege: Vec<quiver_domain::Eintrag> = serde_json::from_value(rumpf).expect("Einträge");
    assert_eq!(eintraege.len(), 2, "beide Einträge sind da");
    let wetter = eintraege
        .iter()
        .find(|e| e.id.als_str() == "wetter")
        .expect("wetter");
    assert_eq!(wetter.titel, "Wetterdienst");
    assert_eq!(wetter.herkunft, quiver_domain::Herkunft::Eigen);
    match &wetter.laufzeit {
        quiver_domain::Laufzeit::Stdio {
            befehl,
            argumente,
            umgebung,
        } => {
            assert_eq!(befehl, "npx");
            assert_eq!(argumente, &["-y", "wetter@1.0.0"]);
            assert_eq!(umgebung.get("WETTER_MODUS").map(als_text), Some("${MODUS}"));
        }
        andere => panic!("Laufzeit: {andere:?}"),
    }
    let felder: Vec<&quiver_domain::Feld> = wetter.felder.iter().collect();
    assert_eq!(felder.len(), 4, "alle Felder samt geheimem");
    assert_eq!(felder[1].art, FeldArt::Schalter);
    // Der Schalter stand in 0.7.0 als `"an"` in den Daten; gelesen wird er als
    // Wahrheitswert.
    assert_eq!(felder[1].standard, Some(quiver_domain::Wert::Bool(true)));
    assert!(matches!(
        felder[2].art,
        FeldArt::Auswahl { ref optionen } if optionen.len() == 1
    ));
    assert_eq!(felder[3].quelle, Quelle::Geheim);
    let anmeldung = wetter.anmeldung.as_ref().expect("Anmeldung");
    assert_eq!(anmeldung.anmelden, ["anmelden"]);
    assert_eq!(anmeldung.abmelden, ["abmelden"]);
    let einrichtung = wetter.einrichtung.as_ref().expect("Einrichtung");
    assert_eq!(einrichtung.einrichten, ["einrichten"]);
    let mehrfach = wetter.mehrfach.as_ref().expect("Mehrfach");
    assert_eq!(mehrfach.titel, "Verbindungen");
    assert_eq!(mehrfach.einzahl, "Verbindung");
    assert_eq!(mehrfach.felder.len(), 1);

    let docs = eintraege
        .iter()
        .find(|e| e.id.als_str() == "docs")
        .expect("docs");
    assert_eq!(docs.herkunft, quiver_domain::Herkunft::Fremd);
    match &docs.laufzeit {
        quiver_domain::Laufzeit::Remote { url, kopfzeilen } => {
            assert_eq!(url, "https://example.test/mcp");
            assert_eq!(
                kopfzeilen.get("Authorization").map(als_text),
                Some("${Authorization}")
            );
        }
        andere => panic!("Laufzeit: {andere:?}"),
    }

    // ---------------------------------------------------------- Sätze
    let (status, rumpf) = admin(&router, &cookie, "/admin/saetze").await;
    assert_eq!(status, StatusCode::OK, "{rumpf}");
    let saetze: Vec<quiver_domain::Satz> = serde_json::from_value(rumpf).expect("Sätze");
    assert_eq!(saetze.len(), 1);
    assert_eq!(saetze[0].titel, "Grundausstattung");
    assert_eq!(saetze[0].prioritaet, 10);
    assert_eq!(saetze[0].eintraege.len(), 2);
    assert_eq!(
        saetze[0].eintraege[0].werte.get("PFAD").map(als_text),
        Some("/srv/wetter")
    );
    assert!(saetze[0].eintraege[0].fest.contains("PFAD"));
    // Der Schalterwert stand in 0.7.0 als `"an"` in der Datenbank; gelesen
    // wird er als Wahrheitswert. Über v1 kommt er wieder als `"an"` heraus –
    // beides ist wahr.
    assert_eq!(
        saetze[0].eintraege[0]
            .werte
            .get("SCHREIBEN")
            .map(|wert| wert.ist_wahr()),
        Some(true)
    );

    // v2 zeigt denselben Satz mit einem echten Wahrheitswert – die alten
    // `"an"`/`"aus"` werden beim Lesen übersetzt.
    let antwort = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v2/admin/sets")
                .header("host", HOST)
                .header("cookie", &cookie)
                .header("origin", OEFFENTLICH)
                .header("x-quiver", "1")
                .body(Body::empty())
                .expect("Anfrage"),
        )
        .await
        .expect("Antwort");
    let (status, rumpf) = auspacken(antwort).await;
    assert_eq!(status, StatusCode::OK, "{rumpf}");
    assert_eq!(
        rumpf[0]["entries"][0]["values"]["SCHREIBEN"],
        Value::Bool(true),
        "{rumpf}"
    );

    // ---------------------------------------------------------- Gruppen
    let (status, rumpf) = admin(&router, &cookie, "/admin/gruppen").await;
    assert_eq!(status, StatusCode::OK, "{rumpf}");
    let gruppen: Vec<quiver_domain::Gruppe> = serde_json::from_value(rumpf).expect("Gruppen");
    assert_eq!(gruppen.len(), 1);
    assert_eq!(gruppen[0].titel, "Team Betrieb");
    assert_eq!(gruppen[0].saetze.len(), 1);
    assert_eq!(gruppen[0].entra.len(), 1);
    assert_eq!(gruppen[0].rolle, Some(quiver_domain::Rolle::Benutzer));

    // ---------------------------------------------------------- Geräte
    let (status, rumpf) = admin(&router, &cookie, "/admin/geraete").await;
    assert_eq!(status, StatusCode::OK, "{rumpf}");
    let geraete: Vec<quiver_protocol::GeraetStand> = serde_json::from_value(rumpf).expect("Geräte");
    assert_eq!(geraete.len(), 1);
    assert_eq!(geraete[0].geraet.name, "Rechner aus 0.7.0");
    assert_eq!(geraete[0].geraet.gruppen.len(), 1);
    assert_eq!(geraete[0].geraet.gruppen[0].als_str(), "team");

    // ---------------------------------------------------------- Soll
    let antwort = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/geraet/soll")
                .header("host", HOST)
                .header("authorization", format!("Bearer {GERAETE_TOKEN}"))
                .body(Body::empty())
                .expect("Anfrage"),
        )
        .await
        .expect("Antwort");
    let (status, rumpf) = auspacken(antwort).await;
    assert_eq!(status, StatusCode::OK, "{rumpf}");
    let soll: quiver_domain::Soll = serde_json::from_value(rumpf).expect("Soll");
    assert_eq!(soll.eintraege.len(), 2, "beide Einträge im Soll");
    let wetter = soll
        .eintraege
        .iter()
        .find(|e| e.eintrag.id.als_str() == "wetter")
        .expect("wetter im Soll");
    assert_eq!(wetter.werte.get("PFAD").map(als_text), Some("/srv/wetter"));

    // Geheime Felder gibt der Server nie vor: der Feldname steht im Eintrag,
    // ein Wert steht nirgends im Soll.
    assert!(!wetter.werte.contains_key("TOKEN"));

    let _ = std::fs::remove_dir_all(&ordner);
}
