// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Der Abgleich beim Start (Aufgabe 43) – von außen gesehen.
//!
//! Die Regeln selbst prüft `crates/server/src/abgleich.rs`; hier geht es um
//! den Weg: das Abbild bringt eine `ENTRIES.json` neben den Programmen mit, der
//! Server liest sie beim Start, ersetzt einen veralteten eigenen Eintrag, legt
//! **keinen** neuen an, lässt `aktiv = false` stehen und schreibt die
//! Prüfspur. Alles nur mit Testordnern und einer Datenbank im Temp-Verzeichnis.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use quiver_server::{app, benutzer, Konfig};
use serde_json::{json, Value};
use tower::ServiceExt;

const ROOT_EMAIL: &str = "root@example.test";
const ROOT_PASSWORT: &str = "ein-sehr-langes-testpasswort";
const OEFFENTLICH: &str = "http://127.0.0.1:8740";
const HOST: &str = "127.0.0.1:8740";

/// Ein Ordner im Temp-Verzeichnis, der beim Fallenlassen verschwindet.
struct Ort(PathBuf);

impl Drop for Ort {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Ort {
    fn neu(name: &str) -> Self {
        static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
        let nummer = ZAEHLER.fetch_add(1, Ordering::Relaxed);
        let ordner = std::env::temp_dir().join(format!(
            "quiver-abgleich-test-{name}-{}-{nummer}",
            std::process::id()
        ));
        std::fs::create_dir_all(&ordner).expect("Testordner");
        Self(ordner)
    }

    fn daten(&self) -> PathBuf {
        self.0.join("data")
    }

    fn programme(&self) -> PathBuf {
        let ordner = self.0.join("tools");
        std::fs::create_dir_all(&ordner).expect("Programmordner");
        ordner
    }

    /// Eine `ENTRIES.json` neben die Programme legen.
    fn eintraege(&self, eintraege: &[Value]) {
        let inhalt = json!({ "version": "0.9.0", "entries": eintraege });
        std::fs::write(
            self.programme().join("ENTRIES.json"),
            serde_json::to_vec(&inhalt).expect("JSON"),
        )
        .expect("ENTRIES.json");
    }
}

async fn lesen(antwort: axum::response::Response) -> (StatusCode, Value) {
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
                    serde_json::to_vec(&json!({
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

async fn anfrage(
    router: &Router,
    cookie: &str,
    methode: &str,
    pfad: &str,
    koerper: Option<Value>,
) -> (StatusCode, Value) {
    let mut bauer = Request::builder()
        .method(methode)
        .uri(format!("/api/v1{pfad}"))
        .header("host", HOST)
        .header("cookie", cookie)
        .header("origin", OEFFENTLICH)
        .header("x-quiver", "1");
    let rumpf = match koerper {
        Some(wert) => {
            bauer = bauer.header("content-type", "application/json");
            Body::from(serde_json::to_vec(&wert).expect("JSON"))
        }
        None => Body::empty(),
    };
    let antwort = router
        .clone()
        .oneshot(bauer.body(rumpf).expect("Anfrage"))
        .await
        .expect("Antwort");
    lesen(antwort).await
}

/// Ein Eintrag in der Form, die die Verwaltung importiert (`server.json` mit
/// dem vollständigen Eintrag unter `_meta`).
fn server_json(id: &str, version: &str, herkunft: &str) -> Value {
    let eintrag = json!({
        "id": id,
        "version": version,
        "titel": format!("Werkzeug {id}"),
        "beschreibung": "Erster Import",
        "herkunft": herkunft,
        "laufzeit": {
            "kind": "stdio",
            "befehl": format!("quiver-{id}"),
            "argumente": ["mcp"],
        },
        "felder": [],
        "aktiv": true,
    });
    mit_meta(id, version, eintrag)
}

/// Ein Eintrag, wie ihn das neue Release mitbringt: mit `connectionTest` und
/// dem Schalter `execute`.
fn eintrag_des_abbilds(id: &str, version: &str) -> Value {
    let eintrag = json!({
        "id": id,
        "version": version,
        "titel": format!("Werkzeug {id}"),
        "beschreibung": "Aus dem Abbild",
        "herkunft": "eigen",
        "laufzeit": {
            "kind": "stdio",
            "befehl": format!("quiver-{id}"),
            "argumente": ["mcp"],
        },
        "felder": [{
            "name": "execute",
            "beschreibung": "Schreibende Aufrufe erlauben",
            "quelle": "server",
            "pflicht": false,
            "kind": "schalter",
            "default": false
        }],
        "aktiv": true,
        "connectionTest": ["testen"]
    });
    mit_meta(id, version, eintrag)
}

fn mit_meta(id: &str, version: &str, eintrag: Value) -> Value {
    let mut meta = serde_json::Map::new();
    meta.insert(quiver_bibliothek::META_SCHLUESSEL.to_string(), eintrag);
    let mut objekt = serde_json::Map::new();
    objekt.insert("name".to_string(), json!(format!("example.test/{id}")));
    objekt.insert("version".to_string(), json!(version));
    objekt.insert("_meta".to_string(), Value::Object(meta));
    Value::Object(objekt)
}

fn konfig(ort: &Ort) -> Konfig {
    let mut konfig = Konfig::neu(ort.daten());
    // Nur dieser Ordner gilt: kein Blick in das /opt/quiver/tools des Rechners.
    konfig.programme = vec![ort.programme()];
    konfig
}

async fn eintraege(router: &Router, cookie: &str) -> Vec<quiver_domain::Eintrag> {
    let (status, wert) = anfrage(router, cookie, "GET", "/admin/eintraege", None).await;
    assert_eq!(status, StatusCode::OK, "{wert}");
    serde_json::from_value(wert).expect("Einträge")
}

/// Ein Eintrag kommt hereingeschrieben und wird vom Admin abgeschaltet.
async fn alten_eintrag_anlegen(ort: &Ort, id: &str) -> String {
    benutzer::root_setzen_auf_platte(&ort.daten(), ROOT_EMAIL, ROOT_PASSWORT).expect("Root");
    let router = app(konfig(ort)).await.expect("App baut");
    let cookie = root_anmelden(&router).await;
    let (status, wert) = anfrage(
        &router,
        &cookie,
        "POST",
        "/admin/eintraege/import",
        Some(server_json(id, "0.1.0", "eigen")),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{wert}");
    let mut liste = eintraege(&router, &cookie).await;
    let mut abgeschaltet = liste.remove(0);
    abgeschaltet.aktiv = false;
    let (status, wert) = anfrage(
        &router,
        &cookie,
        "PUT",
        &format!("/admin/eintraege/{id}"),
        Some(serde_json::to_value(&abgeschaltet).expect("Eintrag")),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{wert}");
    cookie
}

/// Der ganze Weg: alter Eintrag in der Datenbank, neues Abbild, Neustart.
#[tokio::test]
async fn beim_start_werden_veraltete_eigene_eintraege_ersetzt() {
    let ort = Ort::neu("ersetzt");
    let _ = alten_eintrag_anlegen(&ort, "abap").await;

    // Das neue Abbild bringt 0.9.0 mit – und ein Werkzeug, das es hier nicht
    // gibt.
    ort.eintraege(&[
        eintrag_des_abbilds("abap", "0.9.0"),
        eintrag_des_abbilds("neu", "0.9.0"),
    ]);

    // Zweiter Start: der Abgleich läuft.
    let router = app(konfig(&ort)).await.expect("App baut");
    let cookie = root_anmelden(&router).await;
    let liste = eintraege(&router, &cookie).await;
    assert_eq!(liste.len(), 1, "kein Eintrag wird angelegt");
    let abap = &liste[0];
    assert_eq!(abap.id.als_str(), "abap");
    assert_eq!(abap.version, "0.9.0", "die Fassung des Abbilds");
    assert_eq!(abap.beschreibung, "Aus dem Abbild");
    assert_eq!(abap.verbindungstest, vec!["testen".to_string()]);
    assert!(
        abap.felder.iter().any(|feld| feld.name == "execute"),
        "der neue Schalter kommt an: {:?}",
        abap.felder
    );
    // Abschalten ist eine Entscheidung des Admins und bleibt.
    assert!(!abap.aktiv, "aktiv bleibt false");
    assert_eq!(abap.herkunft, quiver_domain::Herkunft::Eigen);

    // Die Prüfspur nennt den Abgleich.
    let (status, wert) = anfrage(&router, &cookie, "GET", "/admin/pruefspur", None).await;
    assert_eq!(status, StatusCode::OK, "{wert}");
    let spur = wert.as_array().expect("Liste");
    let eintrag = spur
        .iter()
        .find(|zeile| zeile["art"] == json!("abgleich"))
        .unwrap_or_else(|| panic!("kein Abgleich in der Prüfspur: {wert}"));
    assert_eq!(eintrag["akteur"], json!("server"));
    let text = eintrag["text"].as_str().expect("Text");
    assert!(text.contains("abap"), "{text}");
    assert!(text.contains("0.1.0 → 0.9.0"), "{text}");
    assert!(text.contains("quiver-tools 0.9.0"), "{text}");
}

/// Eine kaputte Datei und ein fehlendes Abbild halten den Start nicht auf.
#[tokio::test]
async fn ohne_brauchbare_datei_startet_der_server_trotzdem() {
    let ort = Ort::neu("ohne");
    let _ = alten_eintrag_anlegen(&ort, "abap").await;

    // Eine Datei, die kein JSON ist: der Start läuft trotzdem.
    std::fs::write(ort.programme().join("ENTRIES.json"), b"kein JSON").expect("Datei");
    let router = app(konfig(&ort)).await.expect("App baut");
    let cookie = root_anmelden(&router).await;
    let liste = eintraege(&router, &cookie).await;
    assert_eq!(liste.len(), 1);
    assert_eq!(liste[0].version, "0.1.0", "nichts wurde angefasst");
    drop(router);

    // Und ohne Datei ebenfalls nicht.
    std::fs::remove_file(ort.programme().join("ENTRIES.json")).expect("weg");
    let router = app(konfig(&ort)).await.expect("App baut");
    let cookie = root_anmelden(&router).await;
    assert_eq!(eintraege(&router, &cookie).await[0].version, "0.1.0");
}

/// Ein Eintrag im Abbild, den es hier nicht gibt, wird nicht angelegt; ein
/// fremder Eintrag bleibt, wie er ist.
#[tokio::test]
async fn fremde_und_unbekannte_eintraege_bleiben_unangetastet() {
    let ort = Ort::neu("fremd");
    benutzer::root_setzen_auf_platte(&ort.daten(), ROOT_EMAIL, ROOT_PASSWORT).expect("Root");
    let router = app(konfig(&ort)).await.expect("App baut");
    let cookie = root_anmelden(&router).await;
    let (status, wert) = anfrage(
        &router,
        &cookie,
        "POST",
        "/admin/eintraege/import",
        Some(server_json("fremd", "0.1.0", "fremd")),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{wert}");
    drop(router);

    ort.eintraege(&[
        eintrag_des_abbilds("fremd", "0.9.0"),
        eintrag_des_abbilds("gibtsnicht", "0.9.0"),
    ]);
    let router = app(konfig(&ort)).await.expect("App baut");
    let cookie = root_anmelden(&router).await;
    let liste = eintraege(&router, &cookie).await;
    assert_eq!(liste.len(), 1, "nur der eine, der schon da war");
    assert_eq!(liste[0].id.als_str(), "fremd");
    assert_eq!(liste[0].version, "0.1.0");
    assert_eq!(liste[0].herkunft, quiver_domain::Herkunft::Fremd);
    assert!(liste[0].verbindungstest.is_empty());
}

/// Die Datei wird dort gesucht, wo die Programme liegen – nicht im
/// Datenordner (den beschreibt der Dienst selbst).
#[tokio::test]
async fn die_datei_im_datenordner_gilt_nicht() {
    let ort = Ort::neu("datenordner");
    let _ = alten_eintrag_anlegen(&ort, "abap").await;

    let inhalt = json!({"version": "0.9.0", "entries": [eintrag_des_abbilds("abap", "0.9.0")]});
    std::fs::write(
        ort.daten().join("ENTRIES.json"),
        serde_json::to_vec(&inhalt).expect("JSON"),
    )
    .expect("Datei");

    let router = app(konfig(&ort)).await.expect("App baut");
    let cookie = root_anmelden(&router).await;
    assert_eq!(
        eintraege(&router, &cookie).await[0].version,
        "0.1.0",
        "der Datenordner ist keine Quelle"
    );
}
