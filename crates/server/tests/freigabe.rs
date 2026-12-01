// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Abnahme der Geräteanmeldung mit Bestätigung durch den Admin (Aufgabe 40).
//!
//! Der Weg läuft gegen [`quiver_server::app`] mit `tower::ServiceExt::oneshot`
//! und einem temporären Datenordner – nie gegen einen laufenden Server, nie
//! gegen Entra. Die Uhr ist gestellt, damit Frist und Mindestabstand prüfbar
//! sind.
//!
//! Geprüft werden: der glückliche Weg (mit Gruppen und Soll), Ablehnen,
//! Ablauf der Frist, doppeltes und zu schnelles Abfragen, Obergrenze und
//! Drossel, Entra (404), Rechte (403, CSRF) und die Einträge der Prüfspur.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use quiver_protocol::ApprovalPollAnswer;
use quiver_server::{app, benutzer, Konfig, Uhr};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use tower::ServiceExt;

const ROOT_EMAIL: &str = "root@example.test";
const ROOT_PASSWORT: &str = "ein-sehr-langes-testpasswort";
const OEFFENTLICH: &str = "http://127.0.0.1:8744";
const HOST: &str = "127.0.0.1:8744";
const MITARBEITER: &str = "aaaaaaaa-0000-0000-0000-000000000001";

// ---------------------------------------------------------------- Gerüst

struct Pruefung {
    ordner: PathBuf,
    router: Router,
    cookie: String,
    uhr: Uhr,
}

impl Pruefung {
    /// Eine frische Installation ohne Entra, mit gestellter Uhr.
    async fn neu() -> Self {
        let ordner = ordner("freigabe");
        let uhr = Uhr::default();
        uhr.setze(zeit(0));
        benutzer::root_setzen_auf_platte(&ordner, ROOT_EMAIL, ROOT_PASSWORT).expect("Root setzen");
        let mut konfig = Konfig::neu(&ordner);
        konfig.oeffentlich = OEFFENTLICH.to_string();
        konfig.uhr = uhr.clone();
        let router = app(konfig).await.expect("App baut");
        let mut p = Self {
            ordner,
            router,
            cookie: String::new(),
            uhr,
        };
        p.cookie = p.root_anmelden().await;
        p
    }

    /// Dieselbe Installation, aber mit eingerichtetem Entra.
    async fn mit_entra() -> Self {
        let ordner = ordner("freigabe-entra");
        let uhr = Uhr::default();
        uhr.setze(zeit(0));
        benutzer::root_setzen_auf_platte(&ordner, ROOT_EMAIL, ROOT_PASSWORT).expect("Root setzen");
        let mut konfig = Konfig::neu(&ordner);
        konfig.oeffentlich = OEFFENTLICH.to_string();
        konfig.uhr = uhr.clone();
        let authority = String::from("http://127.0.0.1:9999/tenant");
        konfig.entra = Some(quiver_server::EntraKonfig::mit_geheimnis(
            "00000000-0000-0000-0000-000000000000",
            "11111111-1111-1111-1111-111111111111",
            authority.clone(),
            format!("{OEFFENTLICH}/auth/callback"),
            "test-geheimnis",
        ));
        let router = app(konfig).await.expect("App baut");
        let mut p = Self {
            ordner,
            router,
            cookie: String::new(),
            uhr,
        };
        p.cookie = p.root_anmelden().await;
        p
    }

    fn db(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.ordner.join("quiver.db")).expect("Datenbank")
    }

    async fn root_anmelden(&self) -> String {
        let antwort = self
            .schicken(
                "POST",
                "/api/v2/auth/root",
                None,
                None,
                Some(json!({ "email": ROOT_EMAIL, "passwort": ROOT_PASSWORT })),
                true,
            )
            .await;
        assert_eq!(antwort.status(), StatusCode::OK, "Root-Anmeldung");
        antwort
            .headers()
            .get(axum::http::header::SET_COOKIE)
            .expect("Sitzungscookie")
            .to_str()
            .expect("Text")
            .split(';')
            .next()
            .expect("Name=Wert")
            .to_string()
    }

    /// Einen Benutzer mit Rolle und Sitzung anlegen (wie nach einer Anmeldung).
    fn benutzer_anlegen(&self, oid: &str, rolle: &str) {
        let conn = self.db();
        conn.execute(
            "INSERT OR REPLACE INTO benutzer \
             (oid, tid, email, name, rolle, gesperrt, entra_json, token_stand, erstellt) \
             VALUES (?1, 'tenant', ?2, 'Test Person', ?3, 0, '[]', 'gueltig', \
             '2026-01-01T00:00:00Z')",
            rusqlite::params![oid, format!("{oid}@example.test"), rolle],
        )
        .expect("Benutzer");
    }

    fn sitzung(&self, oid: &str) -> String {
        let token = format!("token-{oid}");
        let hash = hex::encode(Sha256::digest(token.as_bytes()));
        let jetzt = self.uhr.jetzt();
        let text = |zeit: OffsetDateTime| {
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
            .expect("Sitzung");
        format!("quiver_sitzung={token}")
    }

    /// Eine Gruppe mit einem Satz und einem Eintrag – das „Soll“ des Geräts.
    async fn gruppe_mit_tool(&self, gruppe: &str) {
        let (status, _) = self
            .admin(
                "PUT",
                "/api/v2/admin/entries/wetter",
                Some(json!({
                    "id": "wetter",
                    "version": "1.0.0",
                    "title": "Wetterdienst",
                    "description": "",
                    "origin": "own",
                    "runtime": {
                        "kind": "stdio",
                        "command": "npx",
                        "arguments": ["-y", "wetter@1.0.0"],
                        "environment": {}
                    },
                    "fields": [],
                    "active": true
                })),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "Eintrag");
        let (status, _) = self
            .admin(
                "PUT",
                "/api/v2/admin/sets/basis",
                Some(json!({
                    "id": "basis",
                    "title": "Basis",
                    "priority": 0,
                    "entries": [{ "entry": "wetter" }]
                })),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "Satz");
        let (status, _) = self
            .admin(
                "PUT",
                &format!("/api/v2/admin/groups/{gruppe}"),
                Some(json!({
                    "id": gruppe,
                    "title": "Team Betrieb",
                    "sets": ["basis"],
                    "entra": []
                })),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "Gruppe");
    }

    async fn anfrage(&self, name: &str) -> (StatusCode, Value) {
        let (status, rumpf) = self.roh_anfrage(name).await;
        assert_eq!(status, StatusCode::OK, "Anfrage: {rumpf}");
        (status, rumpf)
    }

    async fn roh_anfrage(&self, name: &str) -> (StatusCode, Value) {
        let antwort = self
            .schicken(
                "POST",
                "/api/v2/device/approval-requests",
                None,
                None,
                Some(json!({
                    "deviceName": name,
                    "system": "macos",
                    "arch": "arm64",
                    "clientVersion": "0.8.2"
                })),
                false,
            )
            .await;
        auspacken(antwort).await
    }

    async fn poll(&self, token: &str) -> (StatusCode, Value) {
        let antwort = self
            .schicken(
                "POST",
                "/api/v2/device/approval-requests/poll",
                None,
                None,
                Some(json!({ "pollToken": token })),
                false,
            )
            .await;
        auspacken(antwort).await
    }

    async fn admin(&self, methode: &str, pfad: &str, rumpf: Option<Value>) -> (StatusCode, Value) {
        let antwort = self
            .schicken(methode, pfad, Some(&self.cookie), None, rumpf, true)
            .await;
        auspacken(antwort).await
    }

    /// Ein Aufruf mit vollem Weg; `csrf` steuert `X-Quiver` und `Origin`.
    async fn schicken(
        &self,
        methode: &str,
        pfad: &str,
        cookie: Option<&str>,
        extra: Option<(&str, &str)>,
        rumpf: Option<Value>,
        csrf: bool,
    ) -> axum::response::Response {
        let koerper = match rumpf {
            Some(wert) => Body::from(serde_json::to_vec(&wert).expect("JSON")),
            None => Body::empty(),
        };
        let mut bauer = Request::builder()
            .method(methode)
            .uri(pfad)
            .header("host", HOST)
            .header("content-type", "application/json");
        if let Some(cookie) = cookie {
            bauer = bauer.header("cookie", cookie);
        }
        // `Origin` und `X-Quiver` wie im Betrieb – ein `extra` darf den
        // Ursprung ersetzen (für den Test mit fremdem Ursprung).
        let eigener_ursprung = extra
            .map(|(name, _)| name.eq_ignore_ascii_case("origin"))
            .unwrap_or(false);
        if csrf {
            bauer = bauer.header("x-quiver", "1");
            if !eigener_ursprung {
                bauer = bauer.header("origin", OEFFENTLICH);
            }
        }
        if let Some((name, wert)) = extra {
            bauer = bauer.header(name, wert);
        }
        self.router
            .clone()
            .oneshot(bauer.body(koerper).expect("Anfrage"))
            .await
            .expect("Antwort")
    }

    /// Ein Geräteaufruf mit Geräte-Token.
    async fn geraet(&self, token: &str, pfad: &str) -> (StatusCode, Value) {
        let antwort = self
            .schicken(
                "GET",
                pfad,
                None,
                Some(("authorization", &format!("Bearer {token}"))),
                None,
                false,
            )
            .await;
        auspacken(antwort).await
    }
}

impl Drop for Pruefung {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.ordner);
    }
}

fn ordner(was: &str) -> PathBuf {
    static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
    let nummer = ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let stempel = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("Systemzeit nach 1970")
        .as_nanos();
    let pfad = std::env::temp_dir().join(format!(
        "quiver-{was}-{}-{nummer}-{stempel}",
        std::process::id()
    ));
    std::fs::create_dir_all(&pfad).expect("Ordner");
    pfad
}

/// Eine feste Zeit; Tests rechnen in Sekunden ab hier.
fn zeit(sekunden: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(1_790_000_000 + sekunden).expect("Zeit")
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
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, wert)
}

fn feld<'a>(wert: &'a Value, name: &str) -> &'a Value {
    wert.get(name).unwrap_or(&Value::Null)
}

fn text(wert: &Value, name: &str) -> String {
    feld(wert, name).as_str().unwrap_or_default().to_string()
}

/// Die Nutzlast einer Abfrage als Summentyp – so prüft der Test denselben
/// Vertrag, den der Client liest.
fn stand(wert: &Value) -> ApprovalPollAnswer {
    serde_json::from_value(wert.clone()).expect("Antwort der Abfrage passt zum Vertrag")
}

// ---------------------------------------------------------------- Tests

#[tokio::test]
async fn der_glueckliche_weg_bestaetigt_mit_gruppen() {
    let p = Pruefung::neu().await;
    p.gruppe_mit_tool("team").await;

    let (_, anfrage) = p.anfrage("Arbeitsplatz 01").await;
    let user_code = text(&anfrage, "userCode");
    let poll_token = text(&anfrage, "pollToken");
    assert_eq!(user_code.len(), 9, "Code in der Form XXXX-XXXX");
    assert_eq!(text(&anfrage, "userCode"), user_code);
    assert_eq!(feld(&anfrage, "expiresIn"), &json!(600));
    assert_eq!(feld(&anfrage, "interval"), &json!(5));
    assert!(poll_token.len() >= 64, "pollToken ist 32 Byte hexadezimal");

    // Die Verwaltung sieht die Anfrage mit allem, was sie zum Vergleichen
    // braucht.
    let (status, liste) = p
        .admin("GET", "/api/v2/admin/approval-requests", None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let liste = liste.as_array().expect("Liste").clone();
    assert_eq!(liste.len(), 1);
    let eintrag = &liste[0];
    assert_eq!(text(eintrag, "userCode"), user_code);
    assert_eq!(text(eintrag, "deviceName"), "Arbeitsplatz 01");
    assert_eq!(text(eintrag, "system"), "macos");
    assert_eq!(text(eintrag, "arch"), "arm64");
    assert_eq!(text(eintrag, "clientVersion"), "0.8.2");
    assert_eq!(text(eintrag, "status"), "pending");
    assert!(!text(eintrag, "ip").is_empty());
    let id = text(eintrag, "id");

    // Vor der Entscheidung: offen.
    let (status, antwort) = p.poll(&poll_token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(stand(&antwort), ApprovalPollAnswer::Pending);

    // Bestätigen mit der Gruppe.
    p.uhr.setze(zeit(10));
    let (status, entschieden) = p
        .admin(
            "POST",
            &format!("/api/v2/admin/approval-requests/{id}/approve"),
            Some(json!({ "groups": ["team"] })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{entschieden}");
    assert_eq!(text(&entschieden, "status"), "approved");

    // Nach dem Mindestabstand: das Gerät bekommt sein Token, genau einmal.
    p.uhr.setze(zeit(20));
    let (status, antwort) = p.poll(&poll_token).await;
    assert_eq!(status, StatusCode::OK);
    let ApprovalPollAnswer::Approved { anmeldung } = stand(&antwort) else {
        panic!("nicht bestätigt: {antwort}");
    };
    assert_eq!(anmeldung.geraet.name, "Arbeitsplatz 01");
    assert_eq!(
        anmeldung.geraet.gruppen,
        vec![quiver_domain::GruppeId::neu("team")]
    );
    assert!(anmeldung.token.len() >= 64);

    // Das Soll dieser Gruppe – genau das bekommt das Gerät.
    let (status, soll) = p.geraet(&anmeldung.token, "/api/v2/device/desired").await;
    assert_eq!(status, StatusCode::OK, "{soll}");
    let eintraege = feld(&soll, "entries").as_array().expect("Einträge");
    assert_eq!(eintraege.len(), 1);
    assert_eq!(text(&eintraege[0]["entry"], "id"), "wetter");

    // Ein zweites Abfragen bekommt kein zweites Token.
    p.uhr.setze(zeit(30));
    let (_, antwort) = p.poll(&poll_token).await;
    assert_eq!(stand(&antwort), ApprovalPollAnswer::Expired);

    // Die Anfrage ist verbraucht: die Liste ist leer.
    let (_, liste) = p
        .admin("GET", "/api/v2/admin/approval-requests", None)
        .await;
    assert_eq!(liste.as_array().map(Vec::len), Some(0));

    // Die Prüfspur nennt Code, Gerät, IP und Ergebnis.
    let (status, spur) = p.admin("GET", "/api/v2/admin/audit?limit=100", None).await;
    assert_eq!(status, StatusCode::OK);
    let texte: Vec<String> = spur
        .as_array()
        .expect("Spur")
        .iter()
        .map(|eintrag| text(eintrag, "text"))
        .collect();
    assert!(
        texte
            .iter()
            .any(|text| text.contains("Geräteanmeldung bestätigt")
                && text.contains(&user_code)
                && text.contains("Arbeitsplatz 01")),
        "Bestätigung steht nicht in der Spur: {texte:?}"
    );
    assert!(
        texte
            .iter()
            .any(|text| text.contains("nach Bestätigung eingebunden") && text.contains(&user_code)),
        "Einbindung steht nicht in der Spur: {texte:?}"
    );
}

#[tokio::test]
async fn ablehnen_und_die_antwort_ist_abgelehnt() {
    let p = Pruefung::neu().await;
    let (_, anfrage) = p.anfrage("Rechner").await;
    let poll_token = text(&anfrage, "pollToken");
    let (_, liste) = p
        .admin("GET", "/api/v2/admin/approval-requests", None)
        .await;
    let id = text(&liste[0], "id");

    let (status, entschieden) = p
        .admin(
            "POST",
            &format!("/api/v2/admin/approval-requests/{id}/deny"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{entschieden}");
    assert_eq!(text(&entschieden, "status"), "denied");

    p.uhr.setze(zeit(10));
    let (status, antwort) = p.poll(&poll_token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(stand(&antwort), ApprovalPollAnswer::Denied);

    // Nichts mehr offen; ein zweites Ablehnen findet nichts.
    let (_, liste) = p
        .admin("GET", "/api/v2/admin/approval-requests", None)
        .await;
    assert_eq!(liste.as_array().map(Vec::len), Some(0));
    let (status, _) = p
        .admin(
            "POST",
            &format!("/api/v2/admin/approval-requests/{id}/deny"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn die_frist_laeuft_nach_zehn_minuten_ab() {
    let p = Pruefung::neu().await;
    let (_, anfrage) = p.anfrage("Rechner").await;
    let poll_token = text(&anfrage, "pollToken");

    p.uhr.setze(zeit(10 * 60 + 1));
    let (status, antwort) = p.poll(&poll_token).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(stand(&antwort), ApprovalPollAnswer::Expired);

    // Abgelaufene Anfragen räumt der Server auf.
    let (_, liste) = p
        .admin("GET", "/api/v2/admin/approval-requests", None)
        .await;
    assert_eq!(liste.as_array().map(Vec::len), Some(0));
    let zeilen: i64 = p
        .db()
        .query_row("SELECT COUNT(*) FROM approval_requests", [], |zeile| {
            zeile.get(0)
        })
        .expect("Zähler");
    assert_eq!(zeilen, 0, "abgelaufene Anfragen sind entfernt");
}

#[tokio::test]
async fn zu_schnelles_abfragen_bekommt_slow_down() {
    let p = Pruefung::neu().await;
    let (_, anfrage) = p.anfrage("Rechner").await;
    let poll_token = text(&anfrage, "pollToken");

    let (_, antwort) = p.poll(&poll_token).await;
    assert_eq!(stand(&antwort), ApprovalPollAnswer::Pending);

    // Gleiche Sekunde: zu schnell.
    let (status, antwort) = p.poll(&poll_token).await;
    assert_eq!(status, StatusCode::OK);
    let ApprovalPollAnswer::SlowDown { retry_after } = stand(&antwort) else {
        panic!("kein slowDown: {antwort}");
    };
    assert!(retry_after > 0 && retry_after <= 5, "{retry_after}");

    // Nach dem Mindestabstand geht es weiter.
    p.uhr.setze(zeit(5));
    let (_, antwort) = p.poll(&poll_token).await;
    assert_eq!(stand(&antwort), ApprovalPollAnswer::Pending);
}

#[tokio::test]
async fn obergrenze_offener_anfragen_und_drossel_je_adresse() {
    let p = Pruefung::neu().await;

    // Obergrenze: 50 offene Anfragen, die 51. wird abgewiesen (429) und
    // steht in der Prüfspur.
    let conn = p.db();
    for i in 0..quiver_server::ANFRAGE_MAX_OFFEN {
        conn.execute(
            "INSERT INTO approval_requests (id, user_code, poll_hash, device_name, system, \
             arch, client_version, ip, created_at, expires_at, status) \
             VALUES (?1, ?2, ?3, 'Rechner', 'linux', 'x64', '0.8.2', '10.0.0.1', ?4, ?5, \
             'pending')",
            rusqlite::params![
                format!("id-{i}"),
                format!("CODE-{i:04}"),
                hex::encode(Sha256::digest(format!("token-{i}").as_bytes())),
                "2026-01-01T00:00:00Z",
                "2026-12-31T00:00:00Z",
            ],
        )
        .expect("Anfrage");
    }
    drop(conn);
    let (status, rumpf) = p.roh_anfrage("Zuviel").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{rumpf}");
    let (status, spur) = p.admin("GET", "/api/v2/admin/audit?limit=100", None).await;
    assert_eq!(status, StatusCode::OK, "pruefspur: {spur}");
    let texte: Vec<String> = spur
        .as_array()
        .expect("Spur")
        .iter()
        .map(|eintrag| text(eintrag, "text"))
        .collect();
    assert!(
        texte
            .iter()
            .any(|text| text.contains("Anfrage abgewiesen") && text.contains("50 offene Anfragen")),
        "Obergrenze steht nicht in der Spur: {texte:?}"
    );

    // Drossel je Adresse: eine frische Installation, viele Anfragen von
    // derselben Adresse. Nach 30 freien kommt 429.
    let frisch = Pruefung::neu().await;
    for i in 0..quiver_server::ANFRAGE_MAX_OFFEN {
        let (status, rumpf) = frisch.roh_anfrage(&format!("Rechner {i}")).await;
        if status == StatusCode::TOO_MANY_REQUESTS {
            assert!(i >= 30, "die Drossel greift zu früh ({i}): {rumpf}");
            return;
        }
        assert_eq!(status, StatusCode::OK, "{rumpf}");
    }
    panic!("die Drossel hat nie gegriffen");
}

#[tokio::test]
async fn mit_entra_gibt_es_diesen_weg_nicht() {
    let p = Pruefung::mit_entra().await;

    let (status, rumpf) = p.roh_anfrage("Rechner").await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{rumpf}");
    assert!(text(&rumpf, "error").contains("Entra"));

    let antwort = p
        .schicken(
            "POST",
            "/api/v2/device/approval-requests/poll",
            None,
            None,
            Some(json!({ "pollToken": "00" })),
            false,
        )
        .await;
    let (status, rumpf) = auspacken(antwort).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{rumpf}");

    let (status, rumpf) = p
        .admin("GET", "/api/v2/admin/approval-requests", None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{rumpf}");

    // Und ohne Entra meldet `sign-in-methods` den Weg.
    let antwort = p
        .schicken("GET", "/api/v2/sign-in-methods", None, None, None, false)
        .await;
    let (_, rumpf) = auspacken(antwort).await;
    assert_eq!(feld(&rumpf, "approval"), &json!(false));

    let ohne = Pruefung::neu().await;
    let antwort = ohne
        .schicken("GET", "/api/v2/sign-in-methods", None, None, None, false)
        .await;
    let (_, rumpf) = auspacken(antwort).await;
    assert_eq!(feld(&rumpf, "approval"), &json!(true));
}

#[tokio::test]
async fn rechte_und_csrf_gelten_wie_bei_codes() {
    let p = Pruefung::neu().await;
    p.benutzer_anlegen(MITARBEITER, "user");
    let mitarbeiter = p.sitzung(MITARBEITER);
    let (_, _anfrage) = p.anfrage("Rechner").await;
    let (_, liste) = p
        .admin("GET", "/api/v2/admin/approval-requests", None)
        .await;
    let id = text(&liste[0], "id");

    // Ohne Sitzung: 401.
    let antwort = p
        .schicken(
            "GET",
            "/api/v2/admin/approval-requests",
            None,
            None,
            None,
            true,
        )
        .await;
    assert_eq!(antwort.status(), StatusCode::UNAUTHORIZED);

    // Mitarbeiter: 403 (die Rolle darf nicht verwalten).
    let antwort = p
        .schicken(
            "GET",
            "/api/v2/admin/approval-requests",
            Some(&mitarbeiter),
            None,
            None,
            true,
        )
        .await;
    assert_eq!(antwort.status(), StatusCode::FORBIDDEN);

    // Bestätigen ohne CSRF-Kopf: 403.
    let antwort = p
        .schicken(
            "POST",
            &format!("/api/v2/admin/approval-requests/{id}/approve"),
            Some(&p.cookie),
            None,
            Some(json!({ "groups": [] })),
            false,
        )
        .await;
    assert_eq!(antwort.status(), StatusCode::FORBIDDEN);

    // Fremder Ursprung: 403.
    let antwort = p
        .schicken(
            "POST",
            &format!("/api/v2/admin/approval-requests/{id}/approve"),
            Some(&p.cookie),
            Some(("origin", "https://boese.example.test")),
            Some(json!({ "groups": [] })),
            true,
        )
        .await;
    assert_eq!(antwort.status(), StatusCode::FORBIDDEN);

    // Unbekannte Kennung: 404 (auch mit Recht).
    let (status, _) = p
        .admin(
            "POST",
            "/api/v2/admin/approval-requests/gibt-es-nicht/approve",
            Some(json!({ "groups": [] })),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// Eine 0.8-Datenbank (Schema 8) öffnet sich ohne Verlust: die neue Tabelle
/// kommt dazu, alles andere bleibt.
#[tokio::test]
async fn eine_datenbank_aus_0_8_bleibt_erhalten() {
    let ordner = ordner("freigabe-migration");
    // Eine Datei im Stand von 0.8.2 (user_version 8) mit einem Gerät.
    let conn = rusqlite::Connection::open(ordner.join("quiver.db")).expect("Datenbank");
    conn.execute_batch(
        "CREATE TABLE geraete (
             id TEXT PRIMARY KEY, json TEXT NOT NULL, token_hash TEXT NOT NULL UNIQUE,
             zuletzt_gesehen TEXT, meldung_json TEXT, oid TEXT, tid TEXT,
             manuell_json TEXT NOT NULL DEFAULT '[]', token_erstellt TEXT,
             token_zuletzt TEXT);
         CREATE TABLE pruefspur (
             id INTEGER PRIMARY KEY AUTOINCREMENT, zeit TEXT NOT NULL, art TEXT NOT NULL,
             akteur TEXT NOT NULL, text TEXT NOT NULL, anzahl INTEGER NOT NULL DEFAULT 1,
             kette TEXT NOT NULL DEFAULT '');
         PRAGMA user_version = 8;",
    )
    .expect("Schema 8");
    conn.execute(
        "INSERT INTO geraete (id, json, token_hash, manuell_json) VALUES \
         ('alt', '{\"id\":\"alt\",\"name\":\"Altgerät\",\"groups\":[],\"locked\":false}', \
         'hash', '[]')",
        [],
    )
    .expect("Gerät");
    drop(conn);

    let mut konfig = Konfig::neu(&ordner);
    konfig.oeffentlich = OEFFENTLICH.to_string();
    let _router = app(konfig).await.expect("App baut auf der alten Datenbank");

    let conn = rusqlite::Connection::open(ordner.join("quiver.db")).expect("Datenbank");
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |zeile| zeile.get(0))
        .expect("Version");
    assert_eq!(version, quiver_server::SCHEMA_VERSION);
    let name: String = conn
        .query_row("SELECT id FROM geraete WHERE id = 'alt'", [], |zeile| {
            zeile.get(0)
        })
        .expect("Altgerät ist noch da");
    assert_eq!(name, "alt");
    let _: i64 = conn
        .query_row("SELECT COUNT(*) FROM approval_requests", [], |zeile| {
            zeile.get(0)
        })
        .expect("die neue Tabelle ist da");
    drop(conn);
    let _ = std::fs::remove_dir_all(&ordner);
}
