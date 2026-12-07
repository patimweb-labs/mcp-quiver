// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Abnahme der anonymen Nutzungsstatistik (Aufgabe 41).
//!
//! Der Weg läuft gegen [`quiver_server::app`] mit `tower::ServiceExt::oneshot`
//! und einem temporären Datenordner – nie gegen einen laufenden Server. Die Uhr
//! ist gestellt, damit „abgeschlossener Tag“ und „zu alt“ prüfbar sind.
//!
//! Geprüft werden: das Zählen (auch zweier Berichte), die Idempotenz über die
//! Kennung, ein unbekannter Eintrag, jede Ablehnung einzeln, die Drossel, die
//! Abfrage der Verwaltung samt „ungenutzt“, das Recht (403 für Mitarbeiter) –
//! und die Anonymität: **kein** Gerätebezug in der Datenbank und **kein**
//! Eintrag in der Prüfspur.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use quiver_server::{app, benutzer, Konfig, Uhr};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use tower::ServiceExt;

const ROOT_EMAIL: &str = "root@example.test";
const ROOT_PASSWORT: &str = "ein-sehr-langes-testpasswort";
const OEFFENTLICH: &str = "http://127.0.0.1:8751";
const HOST: &str = "127.0.0.1:8751";
/// Das Gerät, das berichtet – seine Kennung darf nirgends auftauchen.
const GERAET: &str = "11111111-2222-3333-4444-555555555555";
const GERAET_TOKEN: &str = "geraete-token-nur-fuer-den-test";
const MITARBEITER: &str = "aaaaaaaa-0000-0000-0000-000000000001";
/// Der gestellte Tag: 2026-12-06, 12:00 UTC.
const JETZT: i64 = 1_796_558_400;

fn zeit(tag_offset: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(JETZT + tag_offset * 86_400).expect("Zeitpunkt")
}

// ---------------------------------------------------------------- Gerüst

struct Pruefung {
    ordner: PathBuf,
    router: Router,
    cookie: String,
}

impl Pruefung {
    /// Eine frische Installation, ein Gerät und ein Eintrag in der Bibliothek.
    async fn neu() -> Self {
        static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
        let nummer = ZAEHLER.fetch_add(1, Ordering::Relaxed);
        let ordner = std::env::temp_dir().join(format!(
            "quiver-nutzung-{}-{nummer}-{}",
            std::process::id(),
            quiver_server::spur::ART.len()
        ));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("Ordner");
        benutzer::root_setzen_auf_platte(&ordner, ROOT_EMAIL, ROOT_PASSWORT).expect("Root setzen");
        let mut konfig = Konfig::neu(&ordner);
        konfig.oeffentlich = OEFFENTLICH.to_string();
        let uhr = Uhr::default();
        uhr.setze(zeit(0));
        konfig.uhr = uhr;
        let router = app(konfig).await.expect("App baut");
        let mut p = Self {
            ordner,
            router,
            cookie: String::new(),
        };
        p.cookie = p.root_anmelden().await;
        p.eintrag_anlegen("abap");
        p.eintrag_anlegen("devops");
        p.geraet_anlegen();
        p.benutzer_anlegen(MITARBEITER, "benutzer");
        p
    }

    fn db(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.ordner.join("quiver.db")).expect("Datenbank")
    }

    /// Ein Eintrag der Bibliothek – „bekannt“ für das Zählen.
    fn eintrag_anlegen(&self, id: &str) {
        let eintrag = json!({
            "id": id,
            "version": "1.0.0",
            "title": id,
            "description": "",
            "origin": "own",
            "runtime": { "kind": "stdio", "command": "npx", "arguments": [], "environment": {} },
            "fields": [],
            "active": true
        });
        self.db()
            .execute(
                "INSERT OR REPLACE INTO eintraege (id, json) VALUES (?1, ?2)",
                rusqlite::params![id, eintrag.to_string()],
            )
            .expect("Eintrag");
    }

    /// Ein Gerät mit bekanntem Token (in der Datenbank steht nur der Hash).
    fn geraet_anlegen(&self) {
        let hash = hex::encode(Sha256::digest(GERAET_TOKEN.as_bytes()));
        let geraet = json!({
            "id": GERAET,
            "name": "Testrechner",
            "groups": [],
            "locked": false
        });
        let jetzt = zeit(0)
            .format(&time::format_description::well_known::Rfc3339)
            .expect("RFC 3339");
        self.db()
            .execute(
                "INSERT OR REPLACE INTO geraete \
                 (id, json, token_hash, zuletzt_gesehen, meldung_json, oid, tid, manuell_json, \
                  token_erstellt, token_zuletzt) \
                 VALUES (?1, ?2, ?3, NULL, NULL, NULL, NULL, '[]', ?4, ?4)",
                rusqlite::params![GERAET, geraet.to_string(), hash, jetzt],
            )
            .expect("Gerät");
    }

    fn benutzer_anlegen(&self, oid: &str, rolle: &str) {
        self.db()
            .execute(
                "INSERT OR REPLACE INTO benutzer \
                 (oid, tid, email, name, rolle, gesperrt, entra_json, token_stand, erstellt) \
                 VALUES (?1, 'tenant', ?2, 'Test Person', ?3, 0, '[]', 'gueltig', \
                 '2026-01-01T00:00:00Z')",
                rusqlite::params![oid, format!("{oid}@example.test"), rolle],
            )
            .expect("Benutzer");
    }

    /// Eine gültige Sitzung für diesen Benutzer (wie nach einer Anmeldung).
    fn sitzung(&self, oid: &str) -> String {
        let token = format!("token-{oid}");
        let hash = hex::encode(Sha256::digest(token.as_bytes()));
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
                    text(zeit(0)),
                    text(zeit(1) + time::Duration::hours(12))
                ],
            )
            .expect("Sitzung");
        format!("quiver_sitzung={token}")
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

    /// Ein Bericht mit **einer** Zeile.
    fn bericht(kennung: &str, tag: &str, eintrag: &str, aufrufe: u64) -> Value {
        json!({
            "reportId": kennung,
            "day": tag,
            "rows": [{
                "entry": eintrag,
                "tool": "abap_read",
                "agent": "claude-code",
                "calls": aufrufe,
                "errors": 1,
                "duration": [aufrufe, 0, 0, 0, 0],
            }],
        })
    }

    /// Einen Bericht als Gerät schicken.
    async fn schicken_bericht(&self, bericht: Value) -> (StatusCode, Value) {
        let antwort = self
            .schicken(
                "POST",
                "/api/v2/device/usage",
                None,
                Some(GERAET_TOKEN),
                Some(bericht),
                false,
            )
            .await;
        auspacken(antwort).await
    }

    /// Die Abfrage der Verwaltung.
    async fn abfrage(&self, cookie: &str, abfrage: &str) -> (StatusCode, Value) {
        let antwort = self
            .schicken(
                "GET",
                &format!("/api/v2/admin/usage?{abfrage}"),
                Some(cookie),
                None,
                None,
                true,
            )
            .await;
        auspacken(antwort).await
    }

    async fn schicken(
        &self,
        methode: &str,
        pfad: &str,
        cookie: Option<&str>,
        token: Option<&str>,
        rumpf: Option<Value>,
        csrf: bool,
    ) -> axum::response::Response {
        let mut bauer = Request::builder()
            .method(methode)
            .uri(pfad)
            .header("host", HOST)
            .header("content-type", "application/json");
        if let Some(cookie) = cookie {
            bauer = bauer.header("cookie", cookie);
        }
        if let Some(token) = token {
            bauer = bauer.header("authorization", format!("Bearer {token}"));
        }
        if csrf {
            bauer = bauer.header("origin", OEFFENTLICH).header("x-quiver", "1");
        }
        let koerper = match rumpf {
            Some(wert) => Body::from(serde_json::to_vec(&wert).expect("JSON")),
            None => Body::empty(),
        };
        self.router
            .clone()
            .oneshot(bauer.body(koerper).expect("Anfrage"))
            .await
            .expect("Antwort")
    }

    /// Ein Rumpf, der als Text geschickt wird (für die Größenprüfung).
    async fn schicken_text(&self, pfad: &str, text: String) -> StatusCode {
        let antwort = self
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(pfad)
                    .header("host", HOST)
                    .header("content-type", "application/json")
                    .header("authorization", format!("Bearer {GERAET_TOKEN}"))
                    .body(Body::from(text))
                    .expect("Anfrage"),
            )
            .await
            .expect("Antwort");
        antwort.status()
    }
}

impl Drop for Pruefung {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.ordner);
    }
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

/// Ein Feld aus einer Antwort (v2 nennt es englisch).
fn feld<'a>(wert: &'a Value, name: &str) -> &'a Value {
    wert.get(name).unwrap_or(&Value::Null)
}

// ------------------------------------------------------------- Die Prüfungen

/// Ein Bericht wird gezählt; derselbe Bericht ein zweites Mal nicht.
#[tokio::test]
async fn ein_bericht_zaehlt_einmal() {
    let p = Pruefung::neu().await;
    let bericht = Pruefung::bericht("9f8c1b2e-1111", "2026-12-05", "abap", 12);
    let (status, _) = p.schicken_bericht(bericht.clone()).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    // Zweiter Versand mit derselben Kennung: 204, aber nichts wird addiert.
    let (status, _) = p.schicken_bericht(bericht).await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, rumpf) = p
        .abfrage(&p.cookie.clone(), "from=2026-12-01&to=2026-12-06")
        .await;
    assert_eq!(status, StatusCode::OK, "{rumpf}");
    let eintraege = feld(&rumpf, "entries").as_array().expect("entries");
    assert_eq!(eintraege.len(), 1, "{rumpf}");
    assert_eq!(feld(&eintraege[0], "entry"), "abap");
    assert_eq!(feld(&eintraege[0], "calls"), 12);
    assert_eq!(feld(&eintraege[0], "errors"), 1);
    assert_eq!(feld(&eintraege[0], "duration"), &json!([12, 0, 0, 0, 0]));
}

/// Zwei Berichte desselben Tages werden addiert – auch über zwei Tage.
#[tokio::test]
async fn zwei_berichte_werden_addiert() {
    let p = Pruefung::neu().await;
    for (kennung, tag, aufrufe) in [
        ("9f8c1b2e-2222", "2026-12-04", 5),
        ("9f8c1b2e-3333", "2026-12-05", 7),
    ] {
        let (status, _) = p
            .schicken_bericht(Pruefung::bericht(kennung, tag, "abap", aufrufe))
            .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    let (_, rumpf) = p
        .abfrage(&p.cookie.clone(), "from=2026-12-01&to=2026-12-06")
        .await;
    let eintraege = feld(&rumpf, "entries").as_array().expect("entries");
    assert_eq!(feld(&eintraege[0], "calls"), 12, "{rumpf}");
    // Der Verlauf je Tag steht dabei, aufsteigend.
    let tage = feld(&eintraege[0], "days").as_array().expect("days");
    assert_eq!(tage.len(), 2, "{rumpf}");
    assert_eq!(feld(&tage[0], "day"), "2026-12-04");
    assert_eq!(feld(&tage[0], "calls"), 5);
    assert_eq!(feld(&tage[1], "day"), "2026-12-05");
    assert_eq!(feld(&tage[1], "calls"), 7);
    // Und je Agent.
    let agenten = feld(&rumpf, "agents").as_array().expect("agents");
    assert_eq!(feld(&agenten[0], "agent"), "claude-code");
    assert_eq!(feld(&agenten[0], "calls"), 12);
}

/// Ein unbekannter Eintrag fällt weg, der Rest des Berichts wird gezählt.
#[tokio::test]
async fn unbekannter_eintrag_wird_verworfen() {
    let p = Pruefung::neu().await;
    let mut bericht = Pruefung::bericht("9f8c1b2e-4444", "2026-12-05", "gibtsnicht", 9);
    bericht["rows"].as_array_mut().expect("rows").push(json!({
        "entry": "abap",
        "tool": "abap_read",
        "agent": "pi",
        "calls": 2,
        "errors": 0,
        "duration": [2, 0, 0, 0, 0],
    }));
    let (status, _) = p.schicken_bericht(bericht).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, rumpf) = p
        .abfrage(&p.cookie.clone(), "from=2026-12-01&to=2026-12-06")
        .await;
    let eintraege = feld(&rumpf, "entries").as_array().expect("entries");
    assert_eq!(eintraege.len(), 1, "nur der bekannte Eintrag: {rumpf}");
    assert_eq!(feld(&eintraege[0], "entry"), "abap");
    assert_eq!(feld(&eintraege[0], "calls"), 2);
    // Ein Eintrag ohne Aufruf ist „ungenutzt“.
    let ungenutzt = feld(&rumpf, "unused").as_array().expect("unused");
    assert_eq!(ungenutzt, &vec![json!("devops")], "{rumpf}");
}

/// Jede Ablehnung des Vertrags einzeln – immer 400.
#[tokio::test]
async fn jede_ablehnung_ist_400() {
    let p = Pruefung::neu().await;
    let gueltig = Pruefung::bericht("9f8c1b2e-5555", "2026-12-05", "abap", 3);

    let mut faelle: Vec<(&str, Value)> = Vec::new();
    // Tag in der Zukunft.
    let mut fall = gueltig.clone();
    fall["day"] = json!("2026-12-07");
    faelle.push(("Zukunft", fall));
    // Tag älter als sieben Tage.
    let mut fall = gueltig.clone();
    fall["day"] = json!("2026-11-28");
    faelle.push(("zu alt", fall));
    // Kein Datum.
    let mut fall = gueltig.clone();
    fall["day"] = json!("06.12.2026");
    faelle.push(("kein Datum", fall));
    // Mehr als 2000 Zeilen.
    let mut fall = gueltig.clone();
    let zeile = fall["rows"][0].clone();
    fall["rows"] = Value::Array(vec![zeile; 2001]);
    faelle.push(("zu viele Zeilen", fall));
    // Werkzeugname außerhalb des Musters.
    let mut fall = gueltig.clone();
    fall["rows"][0]["tool"] = json!("Abap-Read");
    faelle.push(("Werkzeugname", fall));
    // Mehr Fehler als Aufrufe.
    let mut fall = gueltig.clone();
    fall["rows"][0]["errors"] = json!(4);
    faelle.push(("errors", fall));
    // Die Dauerklassen ergeben nicht die Aufrufe.
    let mut fall = gueltig.clone();
    fall["rows"][0]["duration"] = json!([1, 1, 0, 0, 0]);
    faelle.push(("Dauer", fall));
    // Keine gültige Kennung.
    let mut fall = gueltig.clone();
    fall["reportId"] = json!("KEINE");
    faelle.push(("Kennung", fall));
    // Unbekannter Agent (kein freier Text).
    let mut fall = gueltig.clone();
    fall["rows"][0]["agent"] = json!("mein-agent");
    faelle.push(("Agent", fall));

    for (name, fall) in faelle {
        let (status, rumpf) = p.schicken_bericht(fall).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{name}: {rumpf}");
        assert!(
            !feld(&rumpf, "error").as_str().unwrap_or("").is_empty(),
            "{name}"
        );
    }

    // Ein Rumpf über 256 KiB ist ebenfalls 400 (nicht 413): so steht es im
    // Vertrag, und der Client weiß, dass er zu viel schickt.
    let gross = format!(
        r#"{{"reportId":"9f8c1b2e-6666","day":"2026-12-05","rows":[],"füll":{:?}}}"#,
        "x".repeat(quiver_protocol::NUTZUNG_RUMPF_BYTES)
    );
    assert_eq!(
        p.schicken_text("/api/v2/device/usage", gross).await,
        StatusCode::BAD_REQUEST
    );

    // Nach all dem ist nichts gezählt worden.
    let (_, rumpf) = p
        .abfrage(&p.cookie.clone(), "from=2026-12-01&to=2026-12-06")
        .await;
    assert_eq!(
        feld(&rumpf, "entries").as_array().map(Vec::len),
        Some(0),
        "{rumpf}"
    );
}

/// Höchstens 20 Berichte je Gerät und Tag; danach 429.
#[tokio::test]
async fn hoechstens_zwanzig_berichte_je_tag() {
    let p = Pruefung::neu().await;
    for nummer in 0..quiver_server::NUTZUNG_BERICHTE_JE_TAG {
        let kennung = format!("9f8c1b2e-{nummer:04}");
        let (status, rumpf) = p
            .schicken_bericht(Pruefung::bericht(&kennung, "2026-12-05", "abap", 1))
            .await;
        assert_eq!(status, StatusCode::NO_CONTENT, "Bericht {nummer}: {rumpf}");
    }
    let (status, rumpf) = p
        .schicken_bericht(Pruefung::bericht("9f8c1b2e-9999", "2026-12-05", "abap", 1))
        .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{rumpf}");
}

/// Die Verwaltung fragt einen Zeitraum ab; was außerhalb liegt, zählt nicht.
#[tokio::test]
async fn die_abfrage_haelt_sich_an_den_zeitraum() {
    let p = Pruefung::neu().await;
    for (kennung, tag) in [
        ("9f8c1b2e-aaaa", "2026-12-04"),
        ("9f8c1b2e-bbbb", "2026-12-05"),
    ] {
        let (status, _) = p
            .schicken_bericht(Pruefung::bericht(kennung, tag, "abap", 4))
            .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    let (status, rumpf) = p
        .abfrage(&p.cookie.clone(), "from=2026-12-05&to=2026-12-06")
        .await;
    assert_eq!(status, StatusCode::OK, "{rumpf}");
    assert_eq!(feld(&rumpf, "start"), "2026-12-05");
    assert_eq!(feld(&rumpf, "end"), "2026-12-06");
    let eintraege = feld(&rumpf, "entries").as_array().expect("entries");
    assert_eq!(feld(&eintraege[0], "calls"), 4, "{rumpf}");

    // Ohne Angabe: die letzten 30 Tage, bis heute.
    let (status, rumpf) = p.abfrage(&p.cookie.clone(), "").await;
    assert_eq!(status, StatusCode::OK, "{rumpf}");
    assert_eq!(feld(&rumpf, "end"), "2026-12-06");
    assert_eq!(feld(&rumpf, "start"), "2026-11-07");

    // Unsinnige Zeiträume sind 400.
    for abfrage in [
        "from=2026-12-06&to=2026-12-01",
        "from=2026-13-01&to=2026-12-06",
        "to=06.12.2026",
        "from=2020-01-01&to=2026-12-06",
    ] {
        let (status, rumpf) = p.abfrage(&p.cookie.clone(), abfrage).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{abfrage}: {rumpf}");
    }
}

/// Ein Mitarbeiter kommt an die Summen nicht heran – und ein Gerät auch nicht.
#[tokio::test]
async fn nur_die_verwaltung_sieht_die_summen() {
    let p = Pruefung::neu().await;
    let mitarbeiter = p.sitzung(MITARBEITER);
    let (status, rumpf) = p
        .abfrage(&mitarbeiter, "from=2026-12-01&to=2026-12-06")
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{rumpf}");

    // Ohne Sitzung: 401.
    let antwort = p
        .schicken(
            "GET",
            "/api/v2/admin/usage?from=2026-12-01&to=2026-12-06",
            None,
            None,
            None,
            false,
        )
        .await;
    assert_eq!(antwort.status(), StatusCode::UNAUTHORIZED);

    // Ein Geräte-Token ist keine Verwaltungssitzung: 401.
    let antwort = p
        .schicken(
            "GET",
            "/api/v2/admin/usage?from=2026-12-01&to=2026-12-06",
            None,
            Some(GERAET_TOKEN),
            None,
            false,
        )
        .await;
    assert_eq!(antwort.status(), StatusCode::UNAUTHORIZED);
}

/// **Anonym:** Die neuen Tabellen haben genau die Spalten aus dem Vertrag, und
/// in keiner Zeile steht etwas, das auf das Gerät zeigt – nicht die Kennung,
/// nicht der Name, nicht der Hash des Tokens.
#[tokio::test]
async fn in_der_datenbank_steht_kein_geraet() {
    let p = Pruefung::neu().await;
    let (status, _) = p
        .schicken_bericht(Pruefung::bericht("9f8c1b2e-cccc", "2026-12-05", "abap", 6))
        .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let conn = p.db();
    let spalten = |tabelle: &str| -> Vec<String> {
        let mut stmt = conn
            .prepare(&format!("SELECT name FROM pragma_table_info('{tabelle}')"))
            .expect("Abfrage");
        let namen = stmt
            .query_map([], |zeile| zeile.get::<_, String>(0))
            .expect("Spalten")
            .collect::<rusqlite::Result<Vec<_>>>()
            .expect("Spalten");
        namen
    };
    assert_eq!(
        spalten("nutzung"),
        vec!["day", "entry", "tool", "agent", "calls", "errors", "d0", "d1", "d2", "d3", "d4",],
        "die Tabelle der Summen hat genau diese Spalten"
    );
    assert_eq!(
        spalten("nutzung_berichte"),
        vec!["report_id", "day"],
        "die Tabelle der Kennungen hat genau diese Spalten"
    );

    // Alle Werte aller Zeilen: keiner darf das Gerät nennen.
    let hash = hex::encode(Sha256::digest(GERAET_TOKEN.as_bytes()));
    let verboten = [
        GERAET.to_string(),
        String::from(GERAET_TOKEN),
        String::from("Testrechner"),
        hash,
    ];
    for tabelle in ["nutzung", "nutzung_berichte"] {
        let namen = spalten(tabelle);
        let abfrage = format!(
            "SELECT {} FROM {tabelle}",
            namen
                .iter()
                .map(|name| format!("CAST({name} AS TEXT)"))
                .collect::<Vec<_>>()
                .join(" || '|' || ")
        );
        let mut stmt = conn.prepare(&abfrage).expect("Abfrage");
        let zeilen = stmt
            .query_map([], |zeile| zeile.get::<_, String>(0))
            .expect("Zeilen")
            .collect::<rusqlite::Result<Vec<_>>>()
            .expect("Zeilen");
        assert!(!zeilen.is_empty(), "{tabelle} hat Zeilen");
        for zeile in zeilen {
            for wert in &verboten {
                assert!(
                    !zeile.contains(wert.as_str()),
                    "{tabelle} nennt das Gerät: {zeile}"
                );
            }
        }
    }
}

/// **Keine Prüfspur:** Ein Bericht ist keine Verwaltungsänderung. Die Spur
/// bleibt, wie sie war, und nennt das Gerät nicht.
#[tokio::test]
async fn ein_bericht_schreibt_nicht_in_die_pruefspur() {
    let p = Pruefung::neu().await;
    let spur = || -> Vec<String> {
        let conn = p.db();
        let mut stmt = conn
            .prepare("SELECT text FROM pruefspur ORDER BY id")
            .expect("Abfrage");
        stmt.query_map([], |zeile| zeile.get::<_, String>(0))
            .expect("Zeilen")
            .collect::<rusqlite::Result<Vec<_>>>()
            .expect("Zeilen")
    };
    let vorher = spur();
    for (kennung, tag) in [
        ("9f8c1b2e-dddd", "2026-12-04"),
        ("9f8c1b2e-eeee", "2026-12-05"),
    ] {
        let (status, _) = p
            .schicken_bericht(Pruefung::bericht(kennung, tag, "abap", 2))
            .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    }
    let nachher = spur();
    assert_eq!(vorher, nachher, "die Prüfspur bleibt unverändert");
    for zeile in &nachher {
        assert!(!zeile.contains(GERAET), "die Spur nennt das Gerät: {zeile}");
    }
}
