// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Testhilfe: Root anlegen und eine Verwaltungssitzung holen.
//!
//! Seit Aufgabe 20 gibt es keinen Admin-Schlüssel mehr. Die Verwaltung meldet
//! sich mit einem Root-Benutzer an; genau das macht diese Hilfe, damit die
//! Tests der Verwaltung und des Clients weiterlaufen.

use std::path::Path;

use quiver_domain::{Eintrag, Laufzeit, Werte};

/// Einen fremden Befehl im Profil bestätigen: derselbe Schritt, den der Knopf
/// „Diesem Befehl vertrauen“ im Fenster auslöst.
///
/// Ein Test, der einen Eintrag starten will, kommt nicht daran vorbei – die
/// Bestätigung ist Absicht, kein Hindernis.
#[allow(dead_code)]
pub fn befehl_bestaetigen(profil: &Path, laufzeit: &Laufzeit) {
    quiver_client::freigabe::Vertrauen::neu(profil)
        .befehl_bestaetigen(laufzeit)
        .expect("Befehl bestätigt");
}

/// Alle fremden Befehle eines Eintrags bestätigen: den Start, die Umgebung der
/// Zugänge (sie kommt erst beim Start dazu) und die Befehle von Anmeldung,
/// Einrichtung und Verbindungstest.
#[allow(dead_code)]
pub fn eintrag_bestaetigen(profil: &Path, eintrag: &Eintrag) {
    let Laufzeit::Stdio {
        befehl,
        argumente,
        umgebung,
    } = &eintrag.laufzeit
    else {
        return;
    };
    let mut start_umgebung: Werte = umgebung.clone();
    if eintrag.mehrfach.is_some() {
        start_umgebung.insert(
            "QUIVER_ZUGAENGE".to_string(),
            quiver_domain::Wert::Text("[]".to_string()),
        );
    }
    befehl_bestaetigen(
        profil,
        &Laufzeit::Stdio {
            befehl: befehl.clone(),
            argumente: argumente.clone(),
            umgebung: start_umgebung,
        },
    );
    let mut befehle: Vec<Vec<String>> = Vec::new();
    if let Some(anmeldung) = &eintrag.anmeldung {
        befehle.push(anmeldung.anmelden.clone());
        befehle.push(anmeldung.status.clone());
        befehle.push(anmeldung.abmelden.clone());
    }
    if let Some(einrichtung) = &eintrag.einrichtung {
        befehle.push(einrichtung.einrichten.clone());
    }
    if !eintrag.verbindungstest.is_empty() {
        // Der Test geht denselben Weg wie die Laufzeit (Aufgabe 42).
        befehle.push(eintrag.verbindungstest.clone());
    }
    for argumente in befehle {
        befehl_bestaetigen(
            profil,
            &Laufzeit::Stdio {
                befehl: befehl.clone(),
                argumente,
                umgebung: umgebung.clone(),
            },
        );
    }
}

use serde_json::json;

pub const ROOT_EMAIL: &str = "root@example.test";
pub const ROOT_PASSWORT: &str = "ein-sehr-langes-testpasswort";

/// Argon2 läuft höchstens zweimal gleichzeitig; Tests melden sich nacheinander an.
static ROOT_SPERRE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Root setzen und anmelden; liefert den Cookie-Kopf (`Name=Wert`).
pub async fn sitzung(http: &reqwest::Client, basis: &str, daten: &Path) -> String {
    let _wache = ROOT_SPERRE.lock().await;
    quiver_server::benutzer::root_setzen_auf_platte(daten, ROOT_EMAIL, ROOT_PASSWORT)
        .expect("Root setzen");
    let antwort = http
        .post(format!("{basis}/api/v1/auth/root"))
        .header("content-type", "application/json")
        .header("origin", basis)
        .header("x-quiver", "1")
        .body(
            serde_json::to_vec(&json!({
                "email": ROOT_EMAIL,
                "passwort": ROOT_PASSWORT
            }))
            .expect("JSON"),
        )
        .send()
        .await
        .expect("Server erreichbar");
    let status = antwort.status();
    let set = antwort
        .headers()
        .get(reqwest::header::SET_COOKIE)
        .and_then(|wert| wert.to_str().ok())
        .map(str::to_string);
    assert_eq!(status, reqwest::StatusCode::OK, "Root-Anmeldung: {set:?}");
    set.expect("Sitzungscookie")
        .split(';')
        .next()
        .expect("Name=Wert")
        .to_string()
}
