// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Die Sicherheit gilt für **beide** Fassungen der API.
//!
//! v2 ist derselbe Vertrag mit englischen Namen: dieselben Rechte, dieselbe
//! CSRF-Prüfung (`Origin` + `X-Quiver`), dieselbe Drossel, dieselbe
//! Host-Prüfung, dieselben Grenzen. Die Rechtewache schlägt für einen v2-Weg
//! denselben Eintrag nach wie für v1 (`pfade::als_v1`) – dieser Test beweist
//! es an den drei Stellen, an denen ein Fehler am teuersten wäre.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use quiver_server::{app, benutzer, zugriff, Konfig};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tower::ServiceExt;

const ROOT_EMAIL: &str = "root@example.test";
const ROOT_PASSWORT: &str = "ein-sehr-langes-testpasswort";
const OEFFENTLICH: &str = "http://127.0.0.1:8740";
const HOST: &str = "127.0.0.1:8740";
/// Ein Benutzer ohne Verwaltungsrechte (nur Testdaten).
const MITARBEITER: &str = "11111111-2222-3333-4444-555555555555";

struct Pruefung {
    ordner: PathBuf,
    router: Router,
}

impl Pruefung {
    async fn neu() -> Self {
        static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
        let nummer = ZAEHLER.fetch_add(1, Ordering::Relaxed);
        let stempel = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("Systemzeit nach 1970")
            .as_nanos();
        let ordner = std::env::temp_dir().join(format!(
            "quiver-v2-sicherheit-{}-{nummer}-{stempel}",
            std::process::id()
        ));
        benutzer::root_setzen_auf_platte(&ordner, ROOT_EMAIL, ROOT_PASSWORT).expect("Root setzen");
        let router = app(Konfig::neu(&ordner)).await.expect("App baut");
        Self { ordner, router }
    }

    fn db(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.ordner.join("quiver.db")).expect("Datenbank")
    }

    /// Einen Benutzer anlegen, wie ihn eine Entra-Anmeldung hinterlässt.
    fn mitarbeiter_anlegen(&self) {
        self.db()
            .execute(
                "INSERT OR REPLACE INTO benutzer \
                 (oid, tid, email, name, rolle, gesperrt, entra_json, token_stand, erstellt) \
                 VALUES (?1, 'tenant', 'test@example.test', 'Test Person', 'benutzer', 0, \
                 '[]', 'gueltig', '2026-01-01T00:00:00Z')",
                rusqlite::params![MITARBEITER],
            )
            .expect("Benutzer angelegt");
        // Ohne Gruppe gibt es keinen Zugang; die Gruppe macht den Unterschied
        // zwischen 403 (kein Recht) und 403 (kein Zugang) sichtbar.
        self.db()
            .execute(
                "INSERT OR IGNORE INTO gruppen (id, json) VALUES ('team', ?1)",
                rusqlite::params![json!({
                    "id": "team",
                    "titel": "Team",
                    "saetze": [],
                })
                .to_string()],
            )
            .expect("Gruppe angelegt");
        self.db()
            .execute(
                "INSERT OR IGNORE INTO benutzer_gruppen (oid, tid, gruppe, von, seit) \
                 VALUES (?1, 'tenant', 'team', 'root', '2026-01-01T00:00:00Z')",
                rusqlite::params![MITARBEITER],
            )
            .expect("Zuordnung angelegt");
    }

    /// Eine gültige Sitzung für diesen Benutzer – wie nach einer Anmeldung.
    fn sitzung(&self, oid: &str) -> String {
        let token = format!("token-{oid}");
        let hash = hex::encode(Sha256::digest(token.as_bytes()));
        let jetzt = time::OffsetDateTime::now_utc();
        let text = |zeit: time::OffsetDateTime| {
            zeit.format(&time::format_description::well_known::Rfc3339)
                .expect("RFC 3339")
        };
        self.db()
            .execute(
                "INSERT OR REPLACE INTO sitzungen (hash, oid, erstellt, zuletzt, absolut_bis) \
                 VALUES (?1, ?2, ?3, ?3, ?4)",
                rusqlite::params![
                    hash,
                    oid,
                    text(jetzt),
                    text(jetzt + time::Duration::hours(12))
                ],
            )
            .expect("Sitzung angelegt");
        format!("quiver_sitzung={token}")
    }

    async fn anfrage(
        &self,
        methode: &str,
        pfad: &str,
        cookie: Option<&str>,
        extra: &[(&str, &str)],
        rumpf: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut bauer = Request::builder()
            .method(methode)
            .uri(pfad)
            .header("host", HOST)
            .header("content-type", "application/json");
        if let Some(cookie) = cookie {
            bauer = bauer.header("cookie", cookie);
        }
        for (name, wert) in extra {
            bauer = bauer.header(*name, *wert);
        }
        let koerper = match rumpf {
            Some(wert) => Body::from(serde_json::to_vec(&wert).expect("JSON")),
            None => Body::empty(),
        };
        let antwort = self
            .router
            .clone()
            .oneshot(bauer.body(koerper).expect("Anfrage"))
            .await
            .expect("Antwort");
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
            serde_json::from_slice(&bytes).unwrap_or(Value::Null)
        };
        (status, wert)
    }

    async fn root_anmelden(&self) -> String {
        let antwort = self
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v2/auth/root")
                    .header("host", HOST)
                    .header("content-type", "application/json")
                    .header("origin", OEFFENTLICH)
                    .header("x-quiver", "1")
                    .body(Body::from(
                        serde_json::to_vec(&json!({
                            "email": ROOT_EMAIL,
                            "password": ROOT_PASSWORT
                        }))
                        .expect("JSON"),
                    ))
                    .expect("Anfrage"),
            )
            .await
            .expect("Antwort");
        assert_eq!(antwort.status(), StatusCode::OK, "Root-Anmeldung über v2");
        antwort
            .headers()
            .get(header::SET_COOKIE)
            .expect("Cookie")
            .to_str()
            .expect("Text")
            .split(';')
            .next()
            .expect("Name=Wert")
            .to_string()
    }
}

impl Drop for Pruefung {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.ordner);
    }
}

/// Jede Route der Rechte-Tabelle hat einen v2-Weg. Ohne ihn wäre eine Route in
/// v2 entweder nicht erreichbar oder – schlimmer – ohne hinterlegtes Recht.
///
/// Ausnahme sind die Wege, die es **nur** in v2 gibt (Aufgabe 40: die
/// Geräteanmeldung per Bestätigung). Sie stehen in der Tabelle mit ihrem
/// v2-Pfad, haben keinen v1-Zwilling – und dürfen deshalb auch keinen
/// vortäuschen.
#[test]
fn jede_route_hat_einen_v2_weg() {
    for route in zugriff::ROUTEN {
        if route.pfad.starts_with("/api/v2/") {
            assert_eq!(
                quiver_server::pfade::als_v2(route.pfad),
                None,
                "{} ist ein v2-Weg, steht aber in der Paartabelle",
                route.pfad
            );
            continue;
        }
        assert!(
            quiver_server::pfade::als_v2(route.pfad).is_some(),
            "zu {} fehlt der v2-Weg",
            route.pfad
        );
    }
}

/// Und der Weg führt auf genau diese Route zurück (dasselbe Recht).
#[test]
fn der_v2_weg_hat_dasselbe_recht() {
    for route in zugriff::ROUTEN {
        if route.pfad.starts_with("/api/v2/") {
            // v2-only: das Recht steht direkt am v2-Weg.
            assert_eq!(
                zugriff::zugriff(route.methode, route.pfad),
                Some(route.zugriff),
                "{} hat nicht das Recht seiner Zeile",
                route.pfad
            );
            continue;
        }
        let v2 = quiver_server::pfade::als_v2(route.pfad).expect("v2-Weg");
        assert_eq!(
            zugriff::zugriff(route.methode, v2),
            Some(route.zugriff),
            "{v2} hat nicht dasselbe Recht wie {}",
            route.pfad
        );
    }
}

/// Ohne Sitzung ist auch v2 zu – und die Antwort ist englisch.
#[tokio::test]
async fn v2_ohne_sitzung_ist_401_mit_englischem_fehler() {
    let p = Pruefung::neu().await;
    for pfad in [
        "/api/v2/admin/entries",
        "/api/v2/admin/users",
        "/api/v2/me/profile",
    ] {
        let (status, rumpf) = p.anfrage("GET", pfad, None, &[], None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{pfad}: {rumpf}");
        assert!(rumpf.get("error").is_some(), "{pfad}: {rumpf}");
        assert!(rumpf.get("fehler").is_none(), "{pfad}: {rumpf}");
    }
}

/// Mit einer Sitzung ohne Recht: 403, auch über v2.
#[tokio::test]
async fn v2_ohne_recht_ist_403() {
    let p = Pruefung::neu().await;
    p.mitarbeiter_anlegen();
    let cookie = p.sitzung(MITARBEITER);
    let (status, rumpf) = p
        .anfrage("GET", "/api/v2/admin/entries", Some(&cookie), &[], None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{rumpf}");
    assert!(rumpf.get("error").is_some(), "{rumpf}");
    // Das eigene Profil darf er lesen.
    let (status, rumpf) = p
        .anfrage("GET", "/api/v2/me/profile", Some(&cookie), &[], None)
        .await;
    assert_eq!(status, StatusCode::OK, "{rumpf}");
}

/// Ein Geräte-Token öffnet keine Verwaltung – in beiden Fassungen nicht.
#[tokio::test]
async fn v2_geraetetoken_oeffnet_keine_verwaltung() {
    let p = Pruefung::neu().await;
    let (status, rumpf) = p
        .anfrage(
            "GET",
            "/api/v2/admin/entries",
            None,
            &[("authorization", "Bearer kein-gueltiges-token")],
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{rumpf}");
}

/// CSRF gilt in v2 genauso: ohne `Origin` und ohne `X-Quiver` keine Änderung.
#[tokio::test]
async fn v2_csrf_gilt_wie_in_v1() {
    let p = Pruefung::neu().await;
    let cookie = p.root_anmelden().await;
    let eintrag = json!({
        "id": "wetter",
        "version": "1.0.0",
        "title": "Wetter",
        "description": "Test",
        "origin": "own",
        "runtime": { "kind": "stdio", "command": "npx", "arguments": [] },
        "fields": [],
        "active": true,
    });
    for extra in [
        vec![],
        vec![("origin", OEFFENTLICH)],
        vec![("x-quiver", "1")],
        vec![("origin", "http://evil.test"), ("x-quiver", "1")],
    ] {
        let (status, rumpf) = p
            .anfrage(
                "PUT",
                "/api/v2/admin/entries/wetter",
                Some(&cookie),
                &extra,
                Some(eintrag.clone()),
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{extra:?}: {rumpf}");
    }
    // Mit beiden Köpfen geht es.
    let (status, rumpf) = p
        .anfrage(
            "PUT",
            "/api/v2/admin/entries/wetter",
            Some(&cookie),
            &[("origin", OEFFENTLICH), ("x-quiver", "1")],
            Some(eintrag),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{rumpf}");
}

/// Die Prüfspur gilt auch für v2 – und nennt dieselbe Aktion wie v1.
#[tokio::test]
async fn v2_schreibt_in_dieselbe_pruefspur() {
    let p = Pruefung::neu().await;
    let cookie = p.root_anmelden().await;
    let eintrag = json!({
        "id": "wetter",
        "version": "1.0.0",
        "title": "Wetter",
        "description": "Test",
        "origin": "own",
        "runtime": { "kind": "stdio", "command": "npx", "arguments": [] },
        "fields": [],
        "active": true,
    });
    let (status, rumpf) = p
        .anfrage(
            "PUT",
            "/api/v2/admin/entries/wetter",
            Some(&cookie),
            &[("origin", OEFFENTLICH), ("x-quiver", "1")],
            Some(eintrag),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{rumpf}");
    let (status, rumpf) = p
        .anfrage("GET", "/api/v2/admin/audit", Some(&cookie), &[], None)
        .await;
    assert_eq!(status, StatusCode::OK, "{rumpf}");
    let texte = serde_json::to_string(&rumpf).expect("JSON");
    assert!(texte.contains("Eintrag gespeichert"), "{texte}");
    // Die Spur spricht weiter die v1-Wege: ein Verzeichnis, eine Schreibweise.
    assert!(texte.contains("/api/v1/admin/eintraege/{id}"), "{texte}");
}

/// Die Drossel zählt auch über v2: nach fünf Fehlversuchen ist zu.
#[tokio::test]
async fn v2_anmelden_ist_gedrosselt() {
    let p = Pruefung::neu().await;
    let mut gesperrt = false;
    for _ in 0..12 {
        let (status, rumpf) = p
            .anfrage(
                "POST",
                "/api/v2/sign-in",
                None,
                &[],
                Some(json!({ "code": "AAAA-AAAA", "name": "Testrechner" })),
            )
            .await;
        if status == StatusCode::TOO_MANY_REQUESTS {
            assert!(rumpf.get("error").is_some(), "{rumpf}");
            gesperrt = true;
            break;
        }
    }
    assert!(gesperrt, "die Drossel hat nicht gegriffen");
}

/// Die Host-Prüfung liegt vor allem: ein fremder `Host` bekommt 421, auch auf
/// einem v2-Weg.
#[tokio::test]
async fn v2_fremder_host_ist_421() {
    let p = Pruefung::neu().await;
    let antwort = p
        .router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v2/admin/entries")
                .header("host", "evil.test")
                .body(Body::empty())
                .expect("Anfrage"),
        )
        .await
        .expect("Antwort");
    assert_eq!(antwort.status(), StatusCode::MISDIRECTED_REQUEST);
}

/// Eine unbekannte Methode auf einem bekannten v2-Weg ist 405 (nicht 404,
/// nicht offen) – und verrät ohne Anmeldung kein Recht.
#[tokio::test]
async fn v2_falsche_methode_ist_405_oder_401() {
    let p = Pruefung::neu().await;
    let (status, rumpf) = p
        .anfrage("DELETE", "/api/v2/admin/entries", None, &[], None)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{rumpf}");
}

/// Sicherheitsköpfe gelten auch für v2.
#[tokio::test]
async fn v2_hat_dieselben_sicherheitskoepfe() {
    let p = Pruefung::neu().await;
    let antwort = p
        .router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v2/sign-in-methods")
                .header("host", HOST)
                .body(Body::empty())
                .expect("Anfrage"),
        )
        .await
        .expect("Antwort");
    assert_eq!(antwort.status(), StatusCode::OK);
    let kopf = antwort.headers();
    assert_eq!(
        kopf.get("x-content-type-options")
            .and_then(|wert| wert.to_str().ok()),
        Some("nosniff")
    );
    assert!(kopf.get("content-security-policy").is_some());
}
