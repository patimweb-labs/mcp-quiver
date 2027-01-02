// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Rundlauf über **alle** Dateien, die der Client schreibt (Auftrag B):
//!
//! - JSON-Schlüssel sind camelCase (`localValues`, `disabledOnDevice`,
//!   `logForAgents`, `durationMs`, `responseSize`, `disabledOnDevice` im
//!   Export).
//! - Ein Wahrheitswert ist überall ein JSON-`true`/`false` – nirgends
//!   `"an"`, `"aus"`, `"ja"` oder `"nein"`.
//!
//! Geprüft werden `state.json`, `trust.json`, `update-pending.json`,
//! `update-restart.json`, `logs/calls-*.jsonl`, `logs/processes-*.jsonl` und
//! das Exportformat `mcp-quiver/settings` v2. Dazu der alte Textwert `"an"`:
//! er wird beim Laden und beim neuen Soll zu Bool.

use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{header, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use quiver_client::protokoll::{Aufzeichnung, Protokoll, Status};
use quiver_client::{Kern, KernKonfig, SpeicherTresor, Tresor};
use quiver_domain::{
    Eintrag, EintragId, Feld, FeldArt, Herkunft, Laufzeit, Quelle, Soll, SollEintrag, Wert, Werte,
};
use serde_json::{json, Value};

const FRIST: Duration = Duration::from_secs(10);

fn eintrag() -> Eintrag {
    Eintrag {
        id: EintragId::neu("echo"),
        version: "1.0.0".into(),
        titel: "Echo".into(),
        beschreibung: "Nur für den Test.".into(),
        herkunft: Herkunft::Eigen,
        laufzeit: Laufzeit::Remote {
            url: "http://127.0.0.1:9/mcp".into(),
            kopfzeilen: Werte::new(),
        },
        felder: vec![
            Feld {
                name: "schalter".into(),
                beschreibung: String::new(),
                quelle: Quelle::Client,
                pflicht: false,
                standard: None,
                link: None,
                art: FeldArt::Schalter,
                titel: None,
            },
            Feld {
                name: "pfad".into(),
                beschreibung: String::new(),
                quelle: Quelle::Client,
                pflicht: false,
                standard: None,
                link: None,
                art: FeldArt::Text,
                titel: None,
            },
        ],
        aktiv: true,
        anmeldung: None,
        einrichtung: None,
        mehrfach: None,
        verbindungstest: Vec::new(),
    }
}

async fn server(soll: Soll) -> String {
    let router = Router::new()
        .route(
            "/api/v2/device/desired",
            get(move || {
                let soll = soll.clone();
                async move { Json(soll) }
            }),
        )
        // Ein offener, stiller Ereignis-Strom: der Client bleibt verbunden.
        .route(
            "/api/v2/device/events",
            get(|| async {
                let koerper = futures_util::stream::pending::<Result<Vec<u8>, std::io::Error>>();
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "text/event-stream")
                    .body(Body::from_stream(koerper))
                    .expect("Antwort")
            }),
        )
        .route(
            "/api/v2/device/report",
            post(|| async { StatusCode::NO_CONTENT }),
        )
        .route(
            "/api/v2/device/updates",
            get(|| async {
                Json(json!({
                    "currentVersion": quiver_client::CLIENT_VERSION,
                    "latestVersion": null,
                    "packages": [],
                }))
            }),
        )
        .route(
            "/api/v2/device/tools/{name}",
            get(|| async { StatusCode::NOT_FOUND }),
        );
    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .expect("Port frei");
    let adresse = listener.local_addr().expect("Adresse");
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    format!("http://{adresse}")
}

/// Jede Zeichenkette in einem JSON-Wert, die wie ein alter Schalterwert
/// aussieht, ist ein Fehler.
fn keine_alten_schalterwerte(wert: &Value, datei: &str) {
    match wert {
        Value::String(text) => assert!(
            !matches!(text.as_str(), "an" | "aus" | "ja" | "nein"),
            "{datei}: Wahrheitswert als Text geschrieben: {text:?}"
        ),
        Value::Array(liste) => {
            for eintrag in liste {
                keine_alten_schalterwerte(eintrag, datei);
            }
        }
        Value::Object(karte) => {
            for (name, wert) in karte {
                assert!(
                    !name.contains('_'),
                    "{datei}: Schlüssel ist nicht camelCase: {name}"
                );
                keine_alten_schalterwerte(wert, datei);
            }
        }
        _ => {}
    }
}

fn json_datei(pfad: &std::path::Path) -> Value {
    let text = std::fs::read_to_string(pfad).expect("Datei lesbar");
    let wert: Value = serde_json::from_str(&text).expect("Datei ist JSON");
    keine_alten_schalterwerte(&wert, &pfad.display().to_string());
    wert
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn alle_dateien_sind_camel_case_und_schreiben_bool() {
    let ordner = tempfile::tempdir().expect("Ordner");
    let profil = ordner.path().join("profil");
    std::fs::create_dir_all(&profil).expect("Ordner");

    let id = EintragId::neu("echo");
    let soll = Soll::neu(vec![SollEintrag {
        eintrag: eintrag(),
        werte: Werte::new(),
        fest: BTreeSet::new(),
    }]);
    let basis = server(soll).await;

    // Ein alter 0.7-Stand: deutsche Namen für die Schalterwerte.
    std::fs::write(
        profil.join("state.json"),
        format!(
            r#"{{"serverUrl":"{basis}","logForAgents":false,
                "localValues":{{"echo":{{"schalter":"an","pfad":"/alt"}}}}}}"#
        ),
    )
    .expect("schreibbar");
    let tresor = Arc::new(SpeicherTresor::neu());
    tresor.schreiben("geraet-token", "token").expect("Tresor");

    let kern = Kern::starten(KernKonfig {
        profil: profil.clone(),
        datenorte: quiver_client::Datenorte::unter(&profil),
        mcp_adresse: SocketAddr::from(([127, 0, 0, 1], 0)),
        tresor: tresor.clone(),
        browser: Arc::new(quiver_client::SystemBrowser),
        vorgaben: quiver_client::Vorgaben::default(),
        freigabe_basis: None,
        umzug_quelle: None,
        aufstellung: quiver_client::update::Aufstellung::nicht_tauschen(),
    })
    .await
    .expect("Kern startet");

    // Warten, bis der Soll-Zustand da ist (der Eintrag erscheint).
    let frist = Instant::now() + FRIST;
    while kern.modell().borrow().eintraege.is_empty() {
        assert!(Instant::now() < frist, "der Soll-Zustand kommt nicht");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // Der Eintrag startet nicht (er zeigt auf einen toten Port); abschalten,
    // dann Werte setzen – wie der Dialog es täte.
    kern.eintrag_schalten(&id, false)
        .await
        .expect("abschaltbar");
    let mut lokal = Werte::new();
    lokal.insert("schalter".into(), Wert::Bool(true));
    lokal.insert("pfad".into(), Wert::Text("/tmp/neu".into()));
    kern.werte_setzen(&id, lokal, Werte::new())
        .await
        .expect("Werte setzbar");

    // Warten, bis der Stand geschrieben ist.
    let zustand_pfad = profil.join("state.json");
    let frist = Instant::now() + FRIST;
    loop {
        if let Ok(text) = std::fs::read_to_string(&zustand_pfad) {
            if text.contains("localValues") {
                break;
            }
        }
        assert!(Instant::now() < frist, "state.json wird nicht geschrieben");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // --- trust.json
    quiver_client::freigabe::Vertrauen::neu(&profil)
        .programm_bestaetigen("quiver-devops", &"a".repeat(64))
        .expect("Vertrauen");
    // --- update-pending.json und update-restart.json
    quiver_client::update::tausch::marke_schreiben(
        &profil,
        &profil.join("quiver"),
        &profil.join("quiver.alt"),
    )
    .expect("Marke");
    quiver_client::update::tausch::neustart_vormerken(&profil, &profil.join("quiver"))
        .expect("Neustart");
    // --- logs/calls-*.jsonl und logs/processes-*.jsonl
    let protokoll = Protokoll::neu(&profil);
    protokoll.aufruf_schreiben(Aufzeichnung {
        eintrag: &id,
        tool: "echo__echo",
        agent: "pi",
        dauer: Duration::from_millis(12),
        status: Status::Ok,
        fehler: None,
        argumente: None,
        antwort: Some("hallo"),
    });
    protokoll.zeile_schreiben(&id, "gestartet");
    // --- Exportformat v2
    let export = profil.join("export.json");
    kern.einstellungen_exportieren(&export, None)
        .expect("Export");

    // --- state.json
    let stand = json_datei(&zustand_pfad);
    assert_eq!(stand["localValues"]["echo"]["schalter"], json!(true));
    assert_eq!(stand["localValues"]["echo"]["pfad"], json!("/tmp/neu"));
    assert_eq!(stand["disabledOnDevice"][0], "echo");
    assert!(stand.get("local_values").is_none(), "{stand}");

    // --- trust.json
    let vertrauen = json_datei(&profil.join("trust.json"));
    assert!(
        vertrauen["programs"]["quiver-devops"].is_array(),
        "{vertrauen}"
    );
    assert!(vertrauen.get("programme").is_none(), "{vertrauen}");

    // --- update-pending.json / update-restart.json
    let marke = json_datei(&profil.join("update-pending.json"));
    assert!(marke["target"].is_string(), "{marke}");
    assert!(marke["backup"].is_string(), "{marke}");
    assert_eq!(marke["attempts"], json!(0));
    let neustart = json_datei(&profil.join("update-restart.json"));
    assert!(neustart.is_string(), "{neustart}");

    // --- logs
    let mut gesehen = Vec::new();
    for eintrag in std::fs::read_dir(profil.join("logs")).expect("logs") {
        let eintrag = eintrag.expect("Eintrag");
        let name = eintrag.file_name().to_string_lossy().to_string();
        gesehen.push(name.clone());
        if !name.ends_with(".jsonl") {
            continue;
        }
        let text = std::fs::read_to_string(eintrag.path()).expect("lesbar");
        for zeile in text.lines() {
            let wert: Value = serde_json::from_str(zeile).expect("JSONL");
            keine_alten_schalterwerte(&wert, &name);
        }
        if name.starts_with("calls-") {
            let wert: Value =
                serde_json::from_str(text.lines().next().expect("Zeile")).expect("JSONL");
            assert!(wert["durationMs"].is_number(), "{wert}");
            assert!(wert["time"].is_string(), "{wert}");
            assert!(wert.get("duration_ms").is_none(), "{wert}");
        }
        if name.starts_with("processes-") {
            let wert: Value =
                serde_json::from_str(text.lines().next().expect("Zeile")).expect("JSONL");
            assert_eq!(wert["entry"], json!("echo"));
            assert!(wert["time"].is_string(), "{wert}");
        }
    }
    assert!(
        gesehen.iter().any(|name| name.starts_with("calls-")),
        "{gesehen:?}"
    );
    assert!(
        gesehen.iter().any(|name| name.starts_with("processes-")),
        "{gesehen:?}"
    );

    // --- Export
    let export = json_datei(&export);
    assert_eq!(export["format"], "mcp-quiver/settings");
    assert_eq!(export["version"], json!(2));
    assert_eq!(export["entries"]["echo"]["disabledOnDevice"], json!(true));
    assert_eq!(
        export["entries"]["echo"]["values"]["schalter"],
        json!(true),
        "{export}"
    );

    kern.beenden().await;
}
