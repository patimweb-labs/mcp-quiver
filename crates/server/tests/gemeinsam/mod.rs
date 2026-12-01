// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

#![allow(dead_code)]

//! Das gemeinsame Gerüst der Abnahmeprüfungen für **beide** Fassungen der API.
//!
//! Dieselben Szenarien laufen über v1 (deutsch, unverändert) und v2
//! (englisch). Was sich unterscheidet, steht in [`Fassung`]: der Weg, die
//! Schreibweise des Anfragekörpers und der Ordner der goldenen Abzüge. Die
//! Szenarien selbst sind **einmal** geschrieben – so kann keine Fassung etwas
//! vergessen, was die andere prüft.
//!
//! Anfragen an v1 sind deutsche JSON-Rümpfe (so senden alte Clients und die
//! alte Verwaltung). Für v2 wird derselbe Rumpf über die Übersetzungstabelle
//! ins Englische gehoben; damit prüfen beide Läufe zugleich, dass die Tabelle
//! eine Umkehrung hat.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use quiver_server::{app, benutzer, Konfig};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tower::ServiceExt;

const ROOT_EMAIL: &str = "root@example.test";
const ROOT_PASSWORT: &str = "ein-sehr-langes-testpasswort";
const OEFFENTLICH: &str = "http://127.0.0.1:8740";
const HOST: &str = "127.0.0.1:8740";
/// Ein Benutzer ohne Verwaltungsrechte (nur Testdaten).
const MITARBEITER: &str = "11111111-2222-3333-4444-555555555555";
/// Ein zweiter Benutzer, an dem die Verwaltung ändert (nur Testdaten).
const ZIEL: &str = "66666666-7777-8888-9999-000000000000";

/// Welche Fassung der API geprüft wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fassung {
    /// Deutsch, unverändert für bereits ausgerollte Clients.
    V1,
    /// Englisch, ab 0.8.
    V2,
}

impl Fassung {
    fn ordner(self) -> &'static str {
        match self {
            Fassung::V1 => "v1",
            Fassung::V2 => "v2",
        }
    }

    fn praefix(self) -> &'static str {
        match self {
            Fassung::V1 => quiver_protocol::PRAEFIX,
            Fassung::V2 => quiver_protocol::PRAEFIX_V2,
        }
    }

    /// Die Wege der Anmeldung liegen nicht unter `/api`.
    fn browser(self, v1: &'static str, v2: &'static str) -> &'static str {
        match self {
            Fassung::V1 => v1,
            Fassung::V2 => v2,
        }
    }

    /// Den Anfragekörper so schreiben, wie diese Fassung ihn erwartet.
    ///
    /// v1 bekommt den deutschen Rumpf (so senden alte Clients), v2 denselben
    /// Inhalt mit englischen Namen. Beides muss derselbe Aufruf sein.
    fn rumpf(self, wert: Value) -> Value {
        match self {
            Fassung::V1 => wert,
            Fassung::V2 => quiver_server::uebersetzung::nach_englisch(wert),
        }
    }
}

/// Wohin die Abzüge gehören (neben diesem Test).
fn datenordner(fassung: Fassung) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/daten")
        .join(fassung.ordner())
}

/// Ein v1-Weg (relativ zu `/api/v1`) als Weg dieser Fassung. Eine Abfrage
/// (`?system=…`) bleibt, wie sie ist.
fn weg(fassung: Fassung, v1: &str) -> String {
    let (pfad, abfrage) = match v1.split_once('?') {
        Some((pfad, abfrage)) => (pfad, format!("?{abfrage}")),
        None => (v1, String::new()),
    };
    match fassung {
        Fassung::V1 => format!("{}{pfad}{abfrage}", fassung.praefix()),
        Fassung::V2 => format!("{}{}{abfrage}", fassung.praefix(), v2_weg(pfad)),
    }
}

/// Der v2-Weg zu einem v1-Weg: das passende Muster aus `pfade::PFADE`, mit den
/// Kennungen aus dem Pfad.
fn v2_weg(v1: &str) -> String {
    for (alt, neu) in quiver_server::pfade::PFADE {
        let alt = alt.trim_start_matches("/api/v1");
        let neu = neu.trim_start_matches("/api/v2");
        if let Some(werte) = pfad_passt(alt, v1) {
            return einsetzen(neu, &werte);
        }
    }
    panic!("zu {v1} gibt es keinen v2-Weg in pfade::PFADE");
}

/// Passt der Pfad auf das Muster? Dann die Werte der Platzhalter.
fn pfad_passt(muster: &str, pfad: &str) -> Option<Vec<(String, String)>> {
    let muster: Vec<&str> = muster.split('/').collect();
    let pfad: Vec<&str> = pfad.split('/').collect();
    if muster.len() != pfad.len() {
        return None;
    }
    let mut werte = Vec::new();
    for (teil, wert) in muster.iter().zip(&pfad) {
        if let Some(name) = teil.strip_prefix('{').and_then(|r| r.strip_suffix('}')) {
            werte.push((name.to_string(), (*wert).to_string()));
        } else if teil != wert {
            return None;
        }
    }
    Some(werte)
}

fn einsetzen(muster: &str, werte: &[(String, String)]) -> String {
    muster
        .split('/')
        .map(|teil| {
            teil.strip_prefix('{')
                .and_then(|r| r.strip_suffix('}'))
                .and_then(|name| {
                    werte
                        .iter()
                        .find(|(n, _)| n == name)
                        .map(|(_, wert)| wert.clone())
                })
                .unwrap_or_else(|| teil.to_string())
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Sollen die Abzüge neu geschrieben werden? Nur beim Erzeugen, nie im CI.
fn schreiben() -> bool {
    std::env::var("QUIVER_GOLDEN_SCHREIBEN").is_ok_and(|wert| wert == "1")
}

// --------------------------------------------------------------- Gerüst

struct Pruefung {
    fassung: Fassung,
    ordner: PathBuf,
    router: Router,
    cookie: String,
    /// Echte Zufallswerte → Platzhalter.
    ersetzungen: Vec<(String, String)>,
    abzuege: BTreeMap<String, Value>,
    fehler: Vec<String>,
}

impl Pruefung {
    async fn neu(fassung: Fassung) -> Self {
        static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
        let nummer = ZAEHLER.fetch_add(1, Ordering::Relaxed);
        let stempel = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("Systemzeit nach 1970")
            .as_nanos();
        let ordner = std::env::temp_dir().join(format!(
            "quiver-v1-vertrag-{}-{nummer}-{stempel}",
            std::process::id()
        ));
        std::fs::create_dir_all(&ordner).expect("Ordner");
        benutzer::root_setzen_auf_platte(&ordner, ROOT_EMAIL, ROOT_PASSWORT).expect("Root setzen");
        let mut konfig = Konfig::neu(&ordner);
        konfig.programme = vec![ordner.join("tools")];
        let router = app(konfig).await.expect("App baut");
        let mut p = Self {
            fassung,
            ordner,
            router,
            cookie: String::new(),
            ersetzungen: Vec::new(),
            abzuege: BTreeMap::new(),
            fehler: Vec::new(),
        };
        p.cookie = p.root_anmelden().await;
        p
    }

    /// Ein Programm in die Ablage legen: `<daten>/tools/<system>/<arch>/`.
    fn programm_ablegen(&self, name: &str, system: &str, arch: &str, inhalt: &[u8]) {
        let ordner = self.ordner.join("tools").join(system).join(arch);
        std::fs::create_dir_all(&ordner).expect("Ordner");
        std::fs::write(ordner.join(name), inhalt).expect("Programm");
    }

    fn db(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.ordner.join("quiver.db")).expect("Datenbank")
    }

    /// Einen Benutzer anlegen, wie ihn eine Entra-Anmeldung hinterlässt.
    fn benutzer_anlegen(&self, oid: &str) {
        self.db()
            .execute(
                "INSERT OR REPLACE INTO benutzer \
                 (oid, tid, email, name, rolle, gesperrt, entra_json, token_stand, erstellt) \
                 VALUES (?1, 'tenant', 'test@example.test', 'Test Person', 'benutzer', 0, \
                 '[]', 'gueltig', '2026-01-01T00:00:00Z')",
                rusqlite::params![oid],
            )
            .expect("Benutzer angelegt");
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

    async fn root_anmelden(&mut self) -> String {
        let anfrage = Request::builder()
            .method("POST")
            .uri(weg(self.fassung, "/auth/root"))
            .header("host", HOST)
            .header("content-type", "application/json")
            .header("origin", OEFFENTLICH)
            .header("x-quiver", "1")
            .body(Body::from(
                serde_json::to_vec(&json!({
                    "email": ROOT_EMAIL,
                    "passwort": ROOT_PASSWORT
                }))
                .expect("JSON"),
            ))
            .expect("Anfrage");
        let antwort = self.router.clone().oneshot(anfrage).await.expect("Antwort");
        let status = antwort.status();
        assert_eq!(status, StatusCode::OK, "Root-Anmeldung");
        let set = antwort
            .headers()
            .get(header::SET_COOKIE)
            .expect("Sitzungscookie")
            .to_str()
            .expect("Cookie ist Text")
            .to_string();
        let (paar, eigenschaften) = set.split_once(';').expect("Cookie mit Eigenschaften");
        let token = paar.split_once('=').expect("Name=Wert").1.to_string();
        self.ersetze(&token, "<sitzungstoken>");
        let mut abzug = eigenschaften.to_string();
        for (echt, platzhalter) in &self.ersetzungen {
            abzug = abzug.replace(echt, platzhalter);
        }
        self.merken(
            "auth_root_anmeldung",
            json!({
                "status": 200,
                "set_cookie": format!("{paar}{abzug}").replace(&token, "<sitzungstoken>"),
            }),
        );
        paar.to_string()
    }

    /// Einen echten Zufallswert durch einen Platzhalter ersetzen.
    fn ersetze(&mut self, echt: &str, platzhalter: &str) {
        if !echt.is_empty() {
            self.ersetzungen
                .push((echt.to_string(), platzhalter.to_string()));
        }
    }

    /// Alle bekannten Zufallswerte und Zeitstempel ersetzen.
    fn normalisieren(&self, wert: &mut Value) {
        match wert {
            Value::String(text) => {
                for (echt, platzhalter) in &self.ersetzungen {
                    if text.contains(echt.as_str()) {
                        *text = text.replace(echt.as_str(), platzhalter);
                    }
                }
                if ist_zeit(text) {
                    *text = "<zeit>".to_string();
                }
                // Eine zufällige Fehlerkennung („Kennung 1a2b3c4d“) ist kein
                // Vertrag, sondern ein Griff ins Log.
                if let Some(stelle) = text.find("Kennung ") {
                    let rest = text[stelle + "Kennung ".len()..].to_string();
                    if let Some(ende) = rest.find(')') {
                        *text =
                            format!("{}Kennung <kennung>){}", &text[..stelle], &rest[ende + 1..]);
                    }
                }
            }
            Value::Array(liste) => {
                for eintrag in liste {
                    self.normalisieren(eintrag);
                }
            }
            Value::Object(karte) => {
                for (schluessel, inhalt) in karte.iter_mut() {
                    if ist_zeitfeld(schluessel) && matches!(inhalt, Value::String(_)) {
                        *inhalt = Value::String("<zeit>".to_string());
                        continue;
                    }
                    // Die eigene Version des Servers steigt mit jedem Release;
                    // der Vertrag ist nur, dass das Feld da ist und Text trägt.
                    if matches!(schluessel.as_str(), "server_version" | "serverVersion")
                        && matches!(inhalt, Value::String(_))
                    {
                        *inhalt = Value::String("<version>".to_string());
                        continue;
                    }
                    // Revisionen sind Fingerabdrücke über die serialisierte
                    // Form. Sie ändern sich mit den Feldnamen – das ist ihr
                    // Zweck – und sind für den Client undurchsichtig; nur
                    // ihre Gleichheit zählt.
                    if matches!(inhalt, Value::String(text) if ist_hash(text))
                        && (ist_revisionsfeld(schluessel) || schluessel == "data")
                    {
                        *inhalt = Value::String("<revision>".to_string());
                        continue;
                    }
                    self.normalisieren(inhalt);
                }
            }
            _ => {}
        }
    }

    fn merken(&mut self, name: &str, mut wert: Value) {
        self.normalisieren(&mut wert);
        if self.abzuege.insert(name.to_string(), wert).is_some() {
            self.fehler.push(format!("Abzug {name} doppelt"));
        }
    }

    /// Ein Aufruf ohne Anmeldung (Geräte-Token, offene Wege).
    async fn anfrage(
        &mut self,
        methode: &str,
        pfad: &str,
        token: Option<&str>,
        rumpf: Option<Value>,
    ) -> (StatusCode, Value) {
        let rumpf = rumpf.map(|wert| self.fassung.rumpf(wert));
        let mut bauer = Request::builder()
            .method(methode)
            .uri(weg(self.fassung, pfad))
            .header("host", HOST)
            .header("content-type", "application/json");
        if let Some(token) = token {
            bauer = bauer.header("authorization", format!("Bearer {token}"));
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
        auspacken(antwort).await
    }

    /// Ein Aufruf auf einem Weg, den es **nur** in v2 gibt (Aufgabe 40).
    ///
    /// `pfad` ist der volle v2-Weg; es wird nicht übersetzt und nicht
    /// umgeschrieben. `cookie` und `token` sind wahlweise gesetzt.
    async fn nur_v2(
        &mut self,
        methode: &str,
        pfad: &str,
        cookie: Option<&str>,
        rumpf: Option<Value>,
    ) -> (StatusCode, Value) {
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
            bauer = bauer
                .header("cookie", cookie)
                .header("origin", OEFFENTLICH)
                .header("x-quiver", "1");
        }
        let antwort = self
            .router
            .clone()
            .oneshot(bauer.body(koerper).expect("Anfrage"))
            .await
            .expect("Antwort");
        auspacken(antwort).await
    }

    /// Ein Verwaltungsaufruf mit Sitzung, Origin und `X-Quiver: 1`.
    async fn admin(
        &mut self,
        methode: &str,
        pfad: &str,
        rumpf: Option<Value>,
    ) -> (StatusCode, Value) {
        self.admin_mit(&self.cookie.clone(), methode, pfad, None, rumpf)
            .await
    }

    async fn admin_mit(
        &mut self,
        cookie: &str,
        methode: &str,
        pfad: &str,
        extra: Option<(&str, &str)>,
        rumpf: Option<Value>,
    ) -> (StatusCode, Value) {
        let rumpf = rumpf.map(|wert| self.fassung.rumpf(wert));
        let koerper = match rumpf {
            Some(wert) => Body::from(serde_json::to_vec(&wert).expect("JSON")),
            None => Body::empty(),
        };
        let mut bauer = Request::builder()
            .method(methode)
            .uri(weg(self.fassung, pfad))
            .header("host", HOST)
            .header("content-type", "application/json")
            .header("cookie", cookie)
            .header("origin", OEFFENTLICH)
            .header("x-quiver", "1");
        if let Some((name, wert)) = extra {
            bauer = bauer.header(name, wert);
        }
        let antwort = self
            .router
            .clone()
            .oneshot(bauer.body(koerper).expect("Anfrage"))
            .await
            .expect("Antwort");
        auspacken(antwort).await
    }

    /// Ein Aufruf, der Status, Rumpf **und** ausgewählte Köpfe festhält.
    async fn abzug_mit_kopf(
        &mut self,
        name: &str,
        methode: &str,
        pfad: &str,
        token: Option<&str>,
        extra: Option<(&str, &str)>,
    ) {
        let mut bauer = Request::builder()
            .method(methode)
            .uri(weg(self.fassung, pfad))
            .header("host", HOST)
            .header("content-type", "application/json");
        if let Some(token) = token {
            bauer = bauer.header("authorization", format!("Bearer {token}"));
        }
        if let Some((kopf, wert)) = extra {
            bauer = bauer.header(kopf, wert);
        }
        let antwort = self
            .router
            .clone()
            .oneshot(bauer.body(Body::empty()).expect("Anfrage"))
            .await
            .expect("Antwort");
        let status = antwort.status().as_u16();
        let mut koepfe = serde_json::Map::new();
        for kopf in [
            "content-type",
            "content-length",
            "etag",
            "cache-control",
            "x-accel-buffering",
        ] {
            if let Some(wert) = antwort
                .headers()
                .get(kopf)
                .and_then(|wert| wert.to_str().ok())
            {
                koepfe.insert(kopf.to_string(), Value::String(wert.to_string()));
            }
        }
        let bytes = antwort
            .into_body()
            .collect()
            .await
            .expect("Rumpf")
            .to_bytes();
        let rumpf = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        self.merken(
            name,
            json!({
                "status": status,
                "headers": Value::Object(koepfe),
                "bytes": bytes.len(),
                "sha256": hex::encode(Sha256::digest(&bytes)),
                "body": rumpf,
            }),
        );
    }

    /// Das erste SSE-Ereignis lesen: Name und Nutzlast.
    async fn ereignis_lesen(&mut self, name: &str, token: &str) {
        let anfrage = Request::builder()
            .uri(weg(self.fassung, "/geraet/ereignisse"))
            .header("host", HOST)
            .header("authorization", format!("Bearer {token}"))
            .body(Body::empty())
            .expect("Anfrage");
        let antwort = self.router.clone().oneshot(anfrage).await.expect("Antwort");
        let status = antwort.status().as_u16();
        let mut koepfe = serde_json::Map::new();
        for kopf in ["content-type", "cache-control", "x-accel-buffering"] {
            if let Some(wert) = antwort.headers().get(kopf) {
                koepfe.insert(
                    kopf.to_string(),
                    Value::String(wert.to_str().unwrap_or_default().to_string()),
                );
            }
        }
        let mut strom = antwort.into_body();
        let mut puffer = String::new();
        let block = loop {
            let frist = tokio::time::Instant::now() + Duration::from_secs(5);
            let rahmen = tokio::time::timeout(
                frist.saturating_duration_since(tokio::time::Instant::now()),
                strom.frame(),
            )
            .await
            .expect("Ereignis kommt")
            .expect("Rahmen")
            .expect("Rahmen lesbar");
            if let Ok(daten) = rahmen.into_data() {
                puffer.push_str(&String::from_utf8_lossy(&daten));
            }
            if let Some(ende) = puffer.find("\n\n") {
                let block = puffer[..ende].to_string();
                break block;
            }
        };
        let mut ereignis = String::new();
        let mut daten = String::new();
        for zeile in block.lines() {
            if let Some(wert) = zeile.strip_prefix("event:") {
                ereignis = wert.trim().to_string();
            }
            if let Some(wert) = zeile.strip_prefix("data:") {
                daten.push_str(wert.trim_start());
            }
        }
        self.merken(
            name,
            json!({
                "status": status,
                "headers": Value::Object(koepfe),
                "event": ereignis,
                // Die Nutzlast ist die Revision (undurchsichtig).
                "data": if daten.len() == 64 { "<revision>" } else { &daten },
            }),
        );
    }

    /// Alle aufgenommenen Abzüge mit den Dateien vergleichen (oder schreiben).
    fn abschliessen(mut self) {
        // v2 ist englisch: kein Strukturschlüssel und kein Tag-Wert darf ein
        // deutsches Wort aus der Übersetzungstabelle sein. (Benutzerdaten und
        // Fehlertexte sind keine Struktur und bleiben, wie sie sind.)
        if self.fassung == Fassung::V2 {
            for (name, wert) in &self.abzuege {
                let deutsch = quiver_server::uebersetzung::deutsche_woerter(wert);
                if !deutsch.is_empty() {
                    self.fehler.push(format!(
                        "Abzug {name} ist nicht englisch: {}",
                        deutsch.join(", ")
                    ));
                }
                let texte = wahrheitswert_als_text(wert);
                if !texte.is_empty() {
                    self.fehler.push(format!(
                        "Abzug {name} schreibt einen Wahrheitswert als Text: {}",
                        texte.join(", ")
                    ));
                }
            }
        }
        let ordner = datenordner(self.fassung);
        if schreiben() {
            std::fs::create_dir_all(&ordner).expect("Ordner");
        }
        let mut gesehen = Vec::new();
        for (name, wert) in &self.abzuege {
            let pfad = ordner.join(format!("{name}.json"));
            gesehen.push(pfad.clone());
            let text = serde_json::to_string_pretty(wert).expect("JSON") + "\n";
            if schreiben() {
                std::fs::write(&pfad, text).expect("Abzug schreiben");
                continue;
            }
            let gespeichert = std::fs::read_to_string(&pfad).unwrap_or_else(|fehler| {
                panic!(
                    "Abzug {name} fehlt ({}): {fehler}\n\tMit QUIVER_GOLDEN_SCHREIBEN=1 erzeugen",
                    pfad.display()
                )
            });
            let mut gespeichert: Value =
                serde_json::from_str(&gespeichert).expect("Abzug ist JSON");
            // Dieselbe Normalisierung auf beiden Seiten: gespeicherte
            // Zeitstempel und Revisionen bleiben so vergleichbar.
            self.normalisieren(&mut gespeichert);
            if &gespeichert != wert {
                println!(
                    "Abzug {name} weicht ab.\n  gespeichert: {}\n  jetzt:       {}",
                    serde_json::to_string(&gespeichert).expect("JSON"),
                    serde_json::to_string(wert).expect("JSON")
                );
                self.fehler.push(format!("Abzug {name} weicht ab"));
            }
        }
        // Was in der Ablage liegt und nicht mehr aufgenommen wird, ist ein
        // stiller Verlust: der Test soll auch das sagen.
        if let Ok(eintraege) = std::fs::read_dir(&ordner) {
            for eintrag in eintraege.flatten() {
                let pfad = eintrag.path();
                if pfad.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue;
                }
                if !gesehen.contains(&pfad) {
                    self.fehler.push(format!(
                        "Abzug {} wird nicht mehr geprüft",
                        pfad.file_name().unwrap_or_default().to_string_lossy()
                    ));
                }
            }
        }
        assert!(
            self.fehler.is_empty(),
            "goldene Abzüge nicht in Ordnung:\n{}",
            self.fehler.join("\n")
        );
    }
}

impl Drop for Pruefung {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.ordner);
    }
}

/// Wahrheitswerte, die in v2 noch als Text (`"an"`, `"aus"`, `"ja"`,
/// `"nein"`) dastehen. Betroffen sind Wertkarten (Feldwerte) und der Standard
/// eines Schalters.
fn wahrheitswert_als_text(wert: &Value) -> Vec<String> {
    fn alt(text: &str) -> bool {
        matches!(
            text.trim().to_ascii_lowercase().as_str(),
            "an" | "aus" | "ja" | "nein"
        )
    }
    fn sammle(wert: &Value, fund: &mut Vec<String>) {
        match wert {
            Value::Object(karte) => {
                // Der Standard eines Schalters ist ein Wahrheitswert.
                if karte.get("kind").and_then(Value::as_str) == Some("switch") {
                    if let Some(Value::String(text)) = karte.get("default") {
                        if alt(text) {
                            fund.push(format!("default={text}"));
                        }
                    }
                }
                for (name, inhalt) in karte {
                    if matches!(
                        name.as_str(),
                        "values" | "fixed" | "suggestion" | "environment"
                    ) {
                        if let Value::Object(werte) = inhalt {
                            for (feld, w) in werte {
                                if let Value::String(text) = w {
                                    if alt(text) {
                                        fund.push(format!("{name}.{feld}={text}"));
                                    }
                                }
                            }
                        }
                    }
                    sammle(inhalt, fund);
                }
            }
            Value::Array(liste) => {
                for eintrag in liste {
                    sammle(eintrag, fund);
                }
            }
            _ => {}
        }
    }
    let mut fund = Vec::new();
    sammle(wert, &mut fund);
    fund
}

/// Ein Feld aus einer Antwort: v1 und v2 nennen es vielleicht anders.
fn antwort_feld<'a>(wert: &'a Value, v1: &str, v2: &str) -> &'a Value {
    static LEER: Value = Value::Null;
    wert.get(v1).or_else(|| wert.get(v2)).unwrap_or(&LEER)
}

/// Sieht der Text wie ein RFC-3339-Zeitstempel aus?
fn ist_zeit(text: &str) -> bool {
    text.len() >= 20
        && text.as_bytes().get(4) == Some(&b'-')
        && text.as_bytes().get(7) == Some(&b'-')
        && text.contains('T')
        && (text.ends_with('Z') || text.contains("+00:00"))
}

/// Sieht der Text wie ein SHA-256 aus (klein, hexadezimal)?
fn ist_hash(text: &str) -> bool {
    text.len() == 64
        && text
            .chars()
            .all(|zeichen| zeichen.is_ascii_hexdigit() && !zeichen.is_ascii_uppercase())
}

/// Felder, die einen Fingerabdruck tragen (undurchsichtig, ändert sich mit
/// den Feldnamen).
fn ist_revisionsfeld(name: &str) -> bool {
    matches!(name, "revision" | "soll_revision" | "desiredRevision")
}

/// Felder, die immer einen Zeitstempel tragen.
fn ist_zeitfeld(name: &str) -> bool {
    matches!(
        name,
        "gueltig_bis"
            | "zuletzt"
            | "zuletzt_gesehen"
            | "seit"
            | "zeit"
            | "ablauf"
            | "name_entra_am"
            | "zuletzt_geprueft"
            | "createdAt"
            | "expiresAt"
    )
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

// ------------------------------------------------------------- Testdaten

/// Ein Eintrag, wie ihn die alte Verwaltung sendet – deutsch, mit allen
/// Feldarten, festen Vorgaben und einem Link.
fn eintrag_wetter() -> Value {
    json!({
        "id": "wetter",
        "version": "1.0.0",
        "titel": "Wetterdienst",
        "beschreibung": "Wetterdaten über MCP",
        "herkunft": "eigen",
        "laufzeit": {
            "art": "stdio",
            "befehl": "npx",
            "argumente": ["-y", "wetter@1.0.0"],
            "umgebung": { "WETTER_MODUS": "${MODUS}" }
        },
        "felder": [
            {
                "name": "PFAD",
                "beschreibung": "Ordner für die Daten",
                "quelle": "server",
                "pflicht": true,
                "art": "text",
                "link": { "text": "Doku", "url": "https://example.test/${PFAD}/hilfe" }
            },
            {
                "name": "PORT",
                "beschreibung": "Port",
                "quelle": "server",
                "pflicht": true,
                "titel": "Anschluss",
                "art": "zahl"
            },
            {
                "name": "SCHREIBEN",
                "beschreibung": "Darf geschrieben werden?",
                "quelle": "client",
                "pflicht": false,
                "standard": "aus",
                "art": "schalter"
            },
            {
                "name": "MODUS",
                "beschreibung": "Betriebsart",
                "quelle": "client",
                "pflicht": false,
                "standard": "schnell",
                "art": { "auswahl": { "optionen": [
                    { "wert": "schnell", "anzeige": "Schnell" },
                    { "wert": "genau", "anzeige": "Genau" }
                ] } }
            }
        ],
        "aktiv": true
    })
}

fn eintrag_devops() -> Value {
    json!({
        "id": "devops",
        "version": "2.0.0",
        "titel": "DevOps",
        "beschreibung": "Werkzeuge für die Lieferkette",
        "herkunft": "eigen",
        "laufzeit": { "art": "stdio", "befehl": "quiver-devops", "argumente": [] },
        "felder": [],
        "aktiv": true,
        "anmeldung": { "anmelden": ["anmelden"], "status": ["status"], "abmelden": ["abmelden"] },
        "einrichtung": { "einrichten": ["einrichten"] }
    })
}

fn satz_basis() -> Value {
    json!({
        "id": "basis",
        "titel": "Grundausstattung",
        "prioritaet": 10,
        "eintraege": [
            {
                "eintrag": "wetter",
                "werte": { "PFAD": "/srv/wetter", "PORT": "8080", "SCHREIBEN": "aus" },
                "fest": ["PFAD"]
            },
            { "eintrag": "devops" }
        ]
    })
}

fn gruppe_team() -> Value {
    json!({
        "id": "team",
        "titel": "Team Betrieb",
        "saetze": ["basis"],
        "entra": ["00000000-0000-0000-0000-000000000001"]
    })
}

/// Die Meldung eines Geräts, wie ein alter Client sie sendet.
fn meldung(revision: &str) -> Value {
    json!({
        "revision": revision,
        "client_version": "0.7.0",
        "eintraege": [
            ["wetter", { "zustand": "laeuft", "tools": 4 }],
            ["devops", { "zustand": "wartet-auf-werte", "felder": ["token"] }]
        ],
        "programme": []
    })
}

// ---------------------------------------------------------------- Der Test

/// Dieselben Szenarien für beide Fassungen: Status, Rumpf und die Köpfe des
/// Programm-Downloads; am Ende der Vergleich mit `tests/daten/<fassung>/`.
pub async fn szenario(fassung: Fassung) {
    let mut p = Pruefung::neu(fassung).await;
    p.benutzer_anlegen(MITARBEITER);
    p.benutzer_anlegen(ZIEL);
    let programm_inhalt = b"#!programm\n" as &[u8];
    let programm_etag = hex::encode(Sha256::digest(programm_inhalt));
    p.programm_ablegen("quiver-devops", "linux", "x64", programm_inhalt);
    let mitarbeiter_cookie = p.sitzung(MITARBEITER);

    // ---------------------------------------------------------- offene Wege

    let (status, rumpf) = p.anfrage("GET", "/anmeldearten", None, None).await;
    p.merken(
        "offen_anmeldearten",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let anfrage = Request::builder()
        .uri(p.fassung.browser("/auth/stand", "/auth/status"))
        .header("host", HOST)
        .body(Body::empty())
        .expect("Anfrage");
    let antwort = p.router.clone().oneshot(anfrage).await.expect("Antwort");
    let (status, rumpf) = auspacken(antwort).await;
    p.merken(
        "offen_auth_stand",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // ---------------------------------------------------------- Bibliothek

    let (status, rumpf) = p
        .admin("PUT", "/admin/eintraege/wetter", Some(eintrag_wetter()))
        .await;
    p.merken(
        "admin_eintrag_put",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );
    let (status, rumpf) = p
        .admin("PUT", "/admin/eintraege/devops", Some(eintrag_devops()))
        .await;
    p.merken(
        "admin_eintrag_put_zweiter",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p.admin("GET", "/admin/eintraege", None).await;
    p.merken(
        "admin_eintraege_liste",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p.admin("GET", "/admin/eintraege/wetter", None).await;
    p.merken(
        "admin_eintrag_holen",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Ein Rumpf, der nicht zum Pfad passt: 400.
    let mut falsch = eintrag_wetter();
    falsch["id"] = json!("anderer");
    let (status, rumpf) = p
        .admin("PUT", "/admin/eintraege/wetter", Some(falsch))
        .await;
    p.merken(
        "admin_eintrag_put_falsche_kennung",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Ein Rumpf, der gar nicht passt: 400.
    let (status, rumpf) = p
        .admin(
            "PUT",
            "/admin/eintraege/wetter",
            Some(json!({"quatsch": 1})),
        )
        .await;
    p.merken(
        "admin_eintrag_put_kaputt",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Ein Eintrag, den es nicht gibt: 404.
    let (status, rumpf) = p.admin("GET", "/admin/eintraege/gibtsnicht", None).await;
    p.merken(
        "admin_eintrag_404",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Gleichzeitiges Bearbeiten: falsches If-Match → 409.
    let (status, rumpf) = p
        .admin_mit(
            &p.cookie.clone(),
            "PUT",
            "/admin/eintraege/wetter",
            Some(("if-match", "\"veraltet\"")),
            Some(eintrag_wetter()),
        )
        .await;
    p.merken(
        "admin_eintrag_konflikt",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Import aus server.json.
    let server_json = json!({
        "name": "io.github.jemand/wetterdienst",
        "title": "Wetterdienst",
        "description": "Wetterdaten über MCP",
        "version": "1.2.3",
        "packages": [{
            "registryType": "npm",
            "identifier": "@jemand/wetterdienst",
            "version": "1.2.3",
            "transport": { "type": "stdio" }
        }]
    });
    let (status, rumpf) = p
        .admin("POST", "/admin/eintraege/import", Some(server_json.clone()))
        .await;
    p.merken(
        "admin_eintrag_import",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );
    let (status, rumpf) = p
        .admin("POST", "/admin/eintraege/import", Some(server_json))
        .await;
    p.merken(
        "admin_eintrag_import_vorhanden",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Ein unbenutzter Eintrag lässt sich löschen: 204 ohne Rumpf.
    let (status, rumpf) = p
        .admin("DELETE", "/admin/eintraege/wetterdienst", None)
        .await;
    p.merken(
        "admin_eintrag_loeschen",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // ---------------------------------------------------------- Sätze

    let (status, rumpf) = p
        .admin("PUT", "/admin/saetze/basis", Some(satz_basis()))
        .await;
    p.merken(
        "admin_satz_put",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );
    let (status, rumpf) = p.admin("GET", "/admin/saetze", None).await;
    p.merken(
        "admin_saetze_liste",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );
    let (status, rumpf) = p.admin("GET", "/admin/saetze/basis", None).await;
    p.merken(
        "admin_satz_holen",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );
    let (status, rumpf) = p.admin("GET", "/admin/saetze/gibtsnicht", None).await;
    p.merken(
        "admin_satz_404",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Eine Vorbelegung, die nicht taugt: 422 mit Namen.
    let mut verboten = satz_basis();
    verboten["eintraege"][0]["werte"]["SCHREIBEN"] = json!("an");
    let (status, rumpf) = p
        .admin("PUT", "/admin/saetze/verboten", Some(verboten))
        .await;
    p.merken(
        "admin_satz_put_schalter_422",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // ---------------------------------------------------------- Gruppen

    let (status, rumpf) = p
        .admin("PUT", "/admin/gruppen/team", Some(gruppe_team()))
        .await;
    p.merken(
        "admin_gruppe_put",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );
    let (status, rumpf) = p.admin("GET", "/admin/gruppen", None).await;
    p.merken(
        "admin_gruppen_liste",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );
    let (status, rumpf) = p.admin("GET", "/admin/gruppen/team", None).await;
    p.merken(
        "admin_gruppe_holen",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Jetzt hängen Eintrag und Satz an der Gruppe: Löschen ist 409.
    let (status, rumpf) = p.admin("DELETE", "/admin/eintraege/wetter", None).await;
    p.merken(
        "admin_eintrag_loeschen_409",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );
    let (status, rumpf) = p.admin("DELETE", "/admin/saetze/basis", None).await;
    p.merken(
        "admin_satz_loeschen_409",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Eine eigene Gruppe für die Rollenprobe (die Gruppe des Geräts bleibt
    // ohne Rolle, sonst wäre jeder ihres Mitglieds Admin).
    let (status, rumpf) = p
        .admin(
            "PUT",
            "/admin/gruppen/leitung",
            Some(json!({ "id": "leitung", "titel": "Leitung", "saetze": [], "entra": [] })),
        )
        .await;
    p.merken(
        "admin_gruppe_put_leitung",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Eine Rolle gilt für alle Mitglieder: ohne Rückfrage 409.
    let (status, rumpf) = p
        .admin(
            "PUT",
            "/admin/gruppen/leitung/rolle",
            Some(json!({ "rolle": "admin", "selbst_bestaetigt": false })),
        )
        .await;
    p.merken(
        "admin_gruppe_rolle_409",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );
    let (status, rumpf) = p
        .admin(
            "PUT",
            "/admin/gruppen/leitung/rolle",
            Some(json!({ "rolle": "admin", "selbst_bestaetigt": true })),
        )
        .await;
    p.merken(
        "admin_gruppe_rolle",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // ---------------------------------------------------------- Codes

    let (status, rumpf) = p
        .admin(
            "POST",
            "/admin/codes",
            Some(json!({ "gruppen": ["team"], "minuten": 60 })),
        )
        .await;
    let code = rumpf["code"].as_str().expect("Code").to_string();
    p.ersetze(&code, "<code>");
    p.merken(
        "admin_code_anlegen",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .admin(
            "POST",
            "/admin/codes",
            Some(json!({ "gruppen": ["team"], "unbegrenzt": true })),
        )
        .await;
    let code_unbegrenzt = rumpf["code"].as_str().expect("Code").to_string();
    p.ersetze(&code_unbegrenzt, "<code-unbegrenzt>");
    p.merken(
        "admin_code_anlegen_unbegrenzt",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // ---------------------------------------------------------- Gerät

    let (status, rumpf) = p
        .anfrage(
            "POST",
            "/anmelden",
            None,
            Some(json!({ "code": code.clone(), "name": "Testrechner" })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "Anmelden: {rumpf}");
    let token = rumpf["token"].as_str().expect("Token").to_string();
    // v1 nennt das Gerät `geraet`, v2 `device`.
    let geraet = antwort_feld(&rumpf, "geraet", "device")["id"]
        .as_str()
        .expect("Geräte-Id")
        .to_string();
    p.ersetze(&token, "<geraetetoken>");
    p.ersetze(&geraet, "<geraete-id>");
    p.merken(
        "geraet_anmelden",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Ein Code ist einmalig: derselbe noch einmal → 400.
    let (status, rumpf) = p
        .anfrage(
            "POST",
            "/anmelden",
            None,
            Some(json!({ "code": code, "name": "Zweitrechner" })),
        )
        .await;
    p.merken(
        "geraet_anmelden_code_benutzt",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Ein zu langer Name: 422.
    let (status, rumpf) = p
        .anfrage(
            "POST",
            "/anmelden",
            None,
            Some(json!({ "code": "<code-unbegrenzt>", "name": "x".repeat(200) })),
        )
        .await;
    p.merken(
        "geraet_anmelden_name_zu_lang",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p.anfrage("GET", "/geraet/soll", Some(&token), None).await;
    let revision = rumpf["revision"].as_str().expect("Revision").to_string();
    p.merken(
        "geraet_soll",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .anfrage(
            "GET",
            "/geraet/soll?system=linux&arch=x64",
            Some(&token),
            None,
        )
        .await;
    p.merken(
        "geraet_soll_mit_system",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .anfrage(
            "GET",
            "/geraet/soll?system=beos&arch=x64",
            Some(&token),
            None,
        )
        .await;
    p.merken(
        "geraet_soll_unbekanntes_system",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .anfrage(
            "POST",
            "/geraet/meldung",
            Some(&token),
            Some(meldung(&revision)),
        )
        .await;
    p.merken(
        "geraet_meldung",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Eine Meldung mit einem fremden Zustand wird nicht abgelehnt.
    let (status, rumpf) = p
        .anfrage(
            "POST",
            "/geraet/meldung",
            Some(&token),
            Some(json!({
                "revision": revision,
                "client_version": "0.7.0",
                "eintraege": [["wetter", { "zustand": "von-morgen", "was": 1 }]]
            })),
        )
        .await;
    p.merken(
        "geraet_meldung_fremder_zustand",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    p.ereignis_lesen("geraet_ereignisse", &token).await;

    p.abzug_mit_kopf(
        "geraet_tools",
        "GET",
        "/geraet/tools/quiver-devops?system=linux&arch=x64",
        Some(&token),
        None,
    )
    .await;
    p.abzug_mit_kopf(
        "geraet_tools_304",
        "GET",
        "/geraet/tools/quiver-devops?system=linux&arch=x64",
        Some(&token),
        Some(("if-none-match", &format!("\"{programm_etag}\""))),
    )
    .await;
    p.abzug_mit_kopf(
        "geraet_tools_nicht_zugeteilt",
        "GET",
        "/geraet/tools/quiver-nix?system=linux&arch=x64",
        Some(&token),
        None,
    )
    .await;
    p.abzug_mit_kopf(
        "geraet_tools_falsches_system",
        "GET",
        "/geraet/tools/quiver-devops?system=macos&arch=arm64",
        Some(&token),
        None,
    )
    .await;

    let (status, rumpf) = p
        .anfrage("GET", "/geraet/updates", Some(&token), None)
        .await;
    p.merken(
        "geraet_updates",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Ohne Token: 401.
    let (status, rumpf) = p.anfrage("GET", "/geraet/soll", None, None).await;
    p.merken(
        "geraet_ohne_token",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Ein Gerät, das es nicht gibt: 401.
    let (status, rumpf) = p.anfrage("GET", "/geraet/soll", Some("falsch"), None).await;
    p.merken(
        "geraet_falsches_token",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // ---------------------------------------------------------- Verwaltung

    let (status, rumpf) = p.admin("GET", "/admin/geraete", None).await;
    p.merken(
        "admin_geraete_liste",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .admin(
            "PUT",
            &format!("/admin/geraete/{geraet}"),
            Some(json!({ "name": "Testrechner 2", "gruppen": ["team"], "gesperrt": false })),
        )
        .await;
    p.merken(
        "admin_geraet_put",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .admin(
            "PUT",
            "/admin/geraete/gibtsnicht",
            Some(json!({ "name": "Nirgends", "gruppen": [], "gesperrt": false })),
        )
        .await;
    p.merken(
        "admin_geraet_put_404",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p.admin("GET", "/admin/ueberblick", None).await;
    p.merken(
        "admin_ueberblick",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p.admin("GET", "/admin/programme", None).await;
    p.merken(
        "admin_programme",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p.admin("GET", "/admin/updates", None).await;
    p.merken(
        "admin_updates",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p.admin("GET", "/admin/entra-schluessel", None).await;
    p.merken(
        "admin_entra_schluessel",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p.admin("GET", "/admin/entra-gruppen", None).await;
    p.merken(
        "admin_entra_gruppen",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .admin(
            "PUT",
            "/admin/entra-gruppen/00000000-0000-0000-0000-000000000009",
            Some(json!({ "anzeigename": "Neue Gruppe", "aufnehmen": true })),
        )
        .await;
    p.merken(
        "admin_entra_gruppe_put_404",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p.admin("GET", "/admin/pruefspur", None).await;
    p.merken(
        "admin_pruefspur",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p.admin("GET", "/admin/pruefspur/stand", None).await;
    p.merken(
        "admin_pruefspur_stand",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // ---------------------------------------------------------- Benutzer

    let (status, rumpf) = p.admin("GET", "/admin/benutzer", None).await;
    p.merken(
        "admin_benutzer_liste",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .admin(
            "PUT",
            &format!("/admin/benutzer/{ZIEL}"),
            Some(json!({ "rolle": "admin", "gesperrt": false, "selbst_bestaetigt": true })),
        )
        .await;
    p.merken(
        "admin_benutzer_put",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .admin(
            "PUT",
            &format!("/admin/benutzer/{ZIEL}/gruppen/team"),
            Some(json!({ "vorhanden": true, "selbst_bestaetigt": false })),
        )
        .await;
    p.merken(
        "admin_benutzer_gruppe_put",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .admin("GET", &format!("/admin/benutzer/{ZIEL}/gruppen"), None)
        .await;
    p.merken(
        "admin_benutzer_gruppen",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Den Mitarbeiter in die Gruppe des Geräts aufnehmen: ohne Gruppe gibt es
    // keinen Zugang, und die Mitarbeiter-Sicht bliebe verschlossen.
    let (status, rumpf) = p
        .admin(
            "PUT",
            &format!("/admin/benutzer/{MITARBEITER}/gruppen/team"),
            Some(json!({ "vorhanden": true, "selbst_bestaetigt": false })),
        )
        .await;
    p.merken(
        "admin_benutzer_gruppe_put_mitarbeiter",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p.admin("GET", "/admin/gruppen/team/mitglieder", None).await;
    p.merken(
        "admin_gruppe_mitglieder",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .admin(
            "PUT",
            &format!("/admin/gruppen/team/mitglieder/{ZIEL}"),
            Some(json!({ "vorhanden": false, "selbst_bestaetigt": false })),
        )
        .await;
    p.merken(
        "admin_gruppe_mitglied_put",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .admin("POST", &format!("/admin/benutzer/{ZIEL}/pruefen"), None)
        .await;
    p.merken(
        "admin_benutzer_pruefen_ohne_entra",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // ------------------------------------------------- Sitzung und Recht

    let (status, rumpf) = p.admin("GET", "/auth/ich", None).await;
    p.merken(
        "auth_ich",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .admin_mit(&mitarbeiter_cookie, "GET", "/auth/ich", None, None)
        .await;
    p.merken(
        "auth_ich_mitarbeiter",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Eine Sitzung ohne Verwaltungsrecht: 403.
    let (status, rumpf) = p
        .admin_mit(&mitarbeiter_cookie, "GET", "/admin/eintraege", None, None)
        .await;
    p.merken(
        "admin_ohne_recht_403",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // Ohne Sitzung: 401.
    let anfrage = Request::builder()
        .uri(weg(p.fassung, "/admin/eintraege"))
        .header("host", HOST)
        .body(Body::empty())
        .expect("Anfrage");
    let antwort = p.router.clone().oneshot(anfrage).await.expect("Antwort");
    let (status, rumpf) = auspacken(antwort).await;
    p.merken(
        "admin_ohne_sitzung_401",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // ---------------------------------------------------------- Mein Bereich

    let (status, rumpf) = p.admin("GET", "/mir/profil", None).await;
    p.merken(
        "mir_profil",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p.admin("GET", "/mir/tools", None).await;
    p.merken(
        "mir_tools",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p.admin("GET", "/mir/geraete", None).await;
    p.merken(
        "mir_geraete",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .admin(
            "PUT",
            &format!("/mir/geraete/{geraet}"),
            Some(json!({ "name": "Meins" })),
        )
        .await;
    p.merken(
        "mir_geraet_put_404",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .admin("DELETE", &format!("/mir/geraete/{geraet}"), None)
        .await;
    p.merken(
        "mir_geraet_loeschen_404",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .admin_mit(&mitarbeiter_cookie, "GET", "/mir/profil", None, None)
        .await;
    p.merken(
        "mir_profil_mitarbeiter",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p
        .admin_mit(&mitarbeiter_cookie, "GET", "/mir/geraete", None, None)
        .await;
    p.merken(
        "mir_geraete_mitarbeiter",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    // ------------------------------- Geräteanmeldung per Bestätigung (v2)

    // Aufgabe 40: den Weg gibt es nur in v2. Die Abzüge stehen deshalb nur
    // in `tests/daten/v2`.
    if fassung == Fassung::V2 {
        use quiver_protocol::v2;

        let anfrage = |name: &str| {
            json!({
                "deviceName": name,
                "system": "linux",
                "arch": "x64",
                "clientVersion": "0.8.2"
            })
        };

        // Eine Anfrage stellen: kurzer Code, geheimes Poll-Token.
        let (status, rumpf) = p
            .nur_v2(
                "POST",
                v2::DEVICE_APPROVAL_REQUEST,
                None,
                Some(anfrage("Vertragstest")),
            )
            .await;
        let code = rumpf["userCode"].as_str().unwrap_or_default().to_string();
        let poll = rumpf["pollToken"].as_str().unwrap_or_default().to_string();
        p.ersetze(&code, "<freigabecode>");
        p.ersetze(&poll, "<polltoken>");
        p.merken(
            "freigabe_anfrage",
            json!({ "status": status.as_u16(), "body": rumpf }),
        );

        // Die Verwaltung sieht sie.
        let (status, liste) = p
            .nur_v2(
                "GET",
                v2::ADMIN_APPROVAL_REQUESTS,
                Some(&p.cookie.clone()),
                None,
            )
            .await;
        let id = liste[0]["id"].as_str().unwrap_or_default().to_string();
        p.ersetze(&id, "<freigabe-id>");
        p.merken(
            "freigabe_liste",
            json!({ "status": status.as_u16(), "body": liste }),
        );

        // Offen, dann zu schnell.
        let (status, rumpf) = p
            .nur_v2(
                "POST",
                v2::DEVICE_APPROVAL_POLL,
                None,
                Some(json!({ "pollToken": poll })),
            )
            .await;
        p.merken(
            "freigabe_poll_offen",
            json!({ "status": status.as_u16(), "body": rumpf }),
        );
        let (status, rumpf) = p
            .nur_v2(
                "POST",
                v2::DEVICE_APPROVAL_POLL,
                None,
                Some(json!({ "pollToken": poll })),
            )
            .await;
        p.merken(
            "freigabe_poll_zu_schnell",
            json!({ "status": status.as_u16(), "body": rumpf }),
        );

        // Ablehnen – und das Gerät erfährt es.
        let (status, rumpf) = p
            .nur_v2(
                "POST",
                &format!("{}/{id}/deny", v2::ADMIN_APPROVAL_REQUESTS),
                Some(&p.cookie.clone()),
                None,
            )
            .await;
        p.merken(
            "freigabe_ablehnen",
            json!({ "status": status.as_u16(), "body": rumpf }),
        );
        let (status, rumpf) = p
            .nur_v2(
                "POST",
                v2::DEVICE_APPROVAL_POLL,
                None,
                Some(json!({ "pollToken": poll })),
            )
            .await;
        p.merken(
            "freigabe_poll_abgelehnt",
            json!({ "status": status.as_u16(), "body": rumpf }),
        );

        // Ohne CSRF-Kopf ändert die Verwaltung nichts.
        let (status, rumpf) = p
            .nur_v2("GET", v2::ADMIN_APPROVAL_REQUESTS, None, None)
            .await;
        p.merken(
            "freigabe_liste_ohne_sitzung",
            json!({ "status": status.as_u16(), "body": rumpf }),
        );

        // Eine zweite Anfrage: bestätigen **vor** der ersten Abfrage, damit
        // die Abfrage das Token bekommt (sonst greift der Mindestabstand).
        let (_, rumpf) = p
            .nur_v2(
                "POST",
                v2::DEVICE_APPROVAL_REQUEST,
                None,
                Some(anfrage("Zweitgeraet")),
            )
            .await;
        let poll = rumpf["pollToken"].as_str().unwrap_or_default().to_string();
        let code = rumpf["userCode"].as_str().unwrap_or_default().to_string();
        p.ersetze(&poll, "<polltoken-2>");
        p.ersetze(&code, "<freigabecode-2>");
        let (_, liste) = p
            .nur_v2(
                "GET",
                v2::ADMIN_APPROVAL_REQUESTS,
                Some(&p.cookie.clone()),
                None,
            )
            .await;
        let id = liste[0]["id"].as_str().unwrap_or_default().to_string();
        p.ersetze(&id, "<freigabe-id-2>");
        let (status, rumpf) = p
            .nur_v2(
                "POST",
                &format!("{}/{id}/approve", v2::ADMIN_APPROVAL_REQUESTS),
                Some(&p.cookie.clone()),
                Some(json!({ "groups": ["team"] })),
            )
            .await;
        p.merken(
            "freigabe_bestaetigen",
            json!({ "status": status.as_u16(), "body": rumpf }),
        );

        let (status, rumpf) = p
            .nur_v2(
                "POST",
                v2::DEVICE_APPROVAL_POLL,
                None,
                Some(json!({ "pollToken": poll })),
            )
            .await;
        let token = rumpf["token"].as_str().unwrap_or_default().to_string();
        let geraet = rumpf["device"]["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        p.ersetze(&token, "<geraetetoken>");
        p.ersetze(&geraet, "<geraete-id>");
        p.merken(
            "freigabe_poll_bestaetigt",
            json!({ "status": status.as_u16(), "body": rumpf }),
        );

        // Genau einmal: das zweite Abfragen bekommt kein zweites Token.
        let (status, rumpf) = p
            .nur_v2(
                "POST",
                v2::DEVICE_APPROVAL_POLL,
                None,
                Some(json!({ "pollToken": poll })),
            )
            .await;
        p.merken(
            "freigabe_poll_verbraucht",
            json!({ "status": status.as_u16(), "body": rumpf }),
        );
    }

    // ---------------------------------------------------------- Abmelden

    let (status, rumpf) = p
        .anfrage("POST", "/geraet/abmelden", Some(&token), None)
        .await;
    p.merken(
        "geraet_abmelden",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    let (status, rumpf) = p.anfrage("GET", "/geraet/soll", Some(&token), None).await;
    p.merken(
        "geraet_nach_abmelden_401",
        json!({ "status": status.as_u16(), "body": rumpf }),
    );

    p.abschliessen();
}
