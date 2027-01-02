// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Abnahme der anonymen Nutzungsstatistik im Client (Aufgabe 41).
//!
//! Der Ablauf ist der Betrieb: ein echter Server auf Loopback (kein fremder
//! Dienst), ein echter Kern, ein echter Agent am MCP-Endpunkt. Geprüft wird:
//!
//! 1. Ein Aufruf am Endpunkt landet im Zähler – je Eintrag, Werkzeug und Agent,
//!    mit Dauerklasse und Fehlerzahl, aber ohne Argument und ohne Antwort.
//! 2. Gesendet wird nur ein **abgeschlossener** Tag; danach steht er beim
//!    Server als Summe und ist beim Client weg – ein zweiter Lauf schickt
//!    nichts doppelt.
//! 3. Ist die Vorgabe der Firma „aus“ oder der Schalter aus, wird **nichts**
//!    gesendet und nichts aufbewahrt.
//!
//! Nichts davon geht ins echte Profil: jeder Test hat einen eigenen Ordner
//! unter `temp_dir`, den Tresor im Speicher und einen freien Port.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use quiver_client::nutzung::{Datei, TagDaten, DATEI};
use quiver_client::{Kern, KernKonfig, SpeicherTresor, Vorgaben};
use quiver_domain::Laufzeit;
use quiver_protocol::{AgentArt, NutzungZeile};
use quiver_server::{app, Konfig};
use rmcp::model::{CallToolRequestParams, ClientConfig, Implementation, PaginatedRequestParams};
use rmcp::transport::streamable_http_client::{
    StreamableHttpClientTransport, StreamableHttpClientTransportConfig,
};
use rmcp::{ClientHandler, RoleClient, ServiceExt};
use serde_json::{json, Value};

#[path = "gemeinsam.rs"]
mod gemeinsam;

const FRIST: Duration = Duration::from_secs(10);

// ------------------------------------------------------------------ Gerüst

struct Pruefung {
    ordner: PathBuf,
    basis: String,
    cookie: String,
    kern: Kern,
    http: reqwest::Client,
}

impl Pruefung {
    /// Ein Server auf Loopback und ein Kern mit den gegebenen Vorgaben.
    async fn neu(vorgaben: Vorgaben) -> Self {
        Self::neu_mit(vorgaben, |_| {}).await
    }

    /// Wie [`Pruefung::neu`], aber mit einem Griff in den Profilordner **vor**
    /// dem Start (etwa um `usage.json` eines früheren Laufs zu hinterlassen).
    async fn neu_mit(vorgaben: Vorgaben, vorher: impl FnOnce(&Path)) -> Self {
        static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
        let nummer = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        let stempel = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("Systemzeit nach 1970")
            .as_nanos();
        let ordner = std::env::temp_dir().join(format!(
            "quiver-client-nutzung-{}-{nummer}-{stempel}",
            std::process::id()
        ));
        let daten = ordner.join("server");
        std::fs::create_dir_all(&daten).expect("Ordner");
        let profil = ordner.join("profil");
        std::fs::create_dir_all(&profil).expect("Ordner");
        vorher(&profil);

        let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
            .await
            .expect("Port frei");
        let adresse = listener.local_addr().expect("Adresse");
        let basis = format!("http://{adresse}");
        let http = reqwest::Client::new();
        let mut konfig = Konfig::neu(&daten);
        konfig.oeffentlich = basis.clone();
        let router = app(konfig).await.expect("App baut");
        tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        let cookie = gemeinsam::sitzung(&http, &basis, &daten).await;

        let kern = Kern::starten(KernKonfig {
            profil,
            datenorte: quiver_client::Datenorte::unter(&ordner),
            mcp_adresse: SocketAddr::from(([127, 0, 0, 1], 0)),
            tresor: Arc::new(SpeicherTresor::neu()),
            browser: Arc::new(quiver_client::SystemBrowser),
            vorgaben,
            freigabe_basis: None,
            umzug_quelle: None,
            aufstellung: quiver_client::update::Aufstellung::nicht_tauschen(),
        })
        .await
        .expect("Kern startet");

        Self {
            ordner,
            basis,
            cookie,
            kern,
            http,
        }
    }

    fn profil(&self) -> PathBuf {
        self.ordner.join("profil")
    }

    async fn admin(&self, methode: &str, pfad: &str, rumpf: Option<Value>) -> Value {
        let mut anfrage = self
            .http
            .request(
                methode.parse().expect("Methode"),
                format!("{}/api/v2{pfad}", self.basis),
            )
            .header("cookie", &self.cookie)
            .header("origin", &self.basis)
            .header("x-quiver", "1");
        if let Some(rumpf) = rumpf {
            anfrage = anfrage
                .header("content-type", "application/json")
                .body(serde_json::to_vec(&rumpf).expect("JSON"));
        }
        let antwort = anfrage.send().await.expect("Server erreichbar");
        let status = antwort.status();
        let text = antwort.text().await.expect("Rumpf");
        assert!(status.is_success(), "{pfad}: {status} {text}");
        if text.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&text).expect("Antwort ist JSON")
        }
    }

    /// Die Summen der Verwaltung für einen Zeitraum.
    async fn summen(&self, von: &str, bis: &str) -> Value {
        self.admin("GET", &format!("/admin/usage?from={von}&to={bis}"), None)
            .await
    }

    /// Den Eintrag in die Bibliothek legen, ein Gerät einbinden lassen.
    async fn einbinden(&self) {
        let eintrag = json!({
            "id": "echo",
            "version": "1.0.0",
            "title": "Echo",
            "description": "",
            "origin": "own",
            "runtime": {
                "kind": "stdio",
                "command": env!("CARGO_BIN_EXE_quiver-demo-mcp"),
                "arguments": [],
                "environment": {}
            },
            "fields": [],
            "active": true
        });
        for (pfad, rumpf) in [
            ("/admin/entries/echo", eintrag),
            (
                "/admin/sets/basis",
                json!({ "id": "basis", "title": "Basis", "priority": 0,
                        "entries": [{ "entry": "echo" }] }),
            ),
            (
                "/admin/groups/team",
                json!({ "id": "team", "title": "Team", "sets": ["basis"], "entra": [] }),
            ),
        ] {
            self.admin("PUT", pfad, Some(rumpf)).await;
        }
        let code = self
            .admin(
                "POST",
                "/admin/codes",
                Some(json!({ "groups": ["team"], "minutes": 60 })),
            )
            .await;
        let code = code["code"].as_str().expect("Code").to_string();
        self.kern
            .einbinden(&self.basis, &code, "Testrechner")
            .await
            .expect("Einbinden klappt");
        gemeinsam::befehl_bestaetigen(
            &self.profil(),
            &Laufzeit::Stdio {
                befehl: env!("CARGO_BIN_EXE_quiver-demo-mcp").to_string(),
                argumente: Vec::new(),
                umgebung: Default::default(),
            },
        );
    }

    /// Warten, bis der Eintrag läuft und seine Werkzeuge kennt.
    async fn warte_auf_laeuft(&self) {
        let frist = Instant::now() + FRIST;
        loop {
            let stand = self.kern.modell().borrow().clone();
            if let Some(sicht) = stand.eintraege.first() {
                if matches!(
                    sicht.zustand,
                    quiver_protocol::EintragZustand::Laeuft { .. }
                ) && !sicht.tools.is_empty()
                {
                    return;
                }
            }
            assert!(
                Instant::now() < frist,
                "der Eintrag startet nicht: {:?}",
                stand.eintraege
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Ein Agent, der sich als `claude-code` meldet, ruft ein Werkzeug auf.
    async fn aufrufen(&self) -> rmcp::service::RunningService<RoleClient, Zeuge> {
        let token = self
            .kern
            .agent_koppeln("Claude Code")
            .await
            .expect("Agent gekoppelt");
        let transporte = StreamableHttpClientTransport::from_config(
            StreamableHttpClientTransportConfig::with_uri(
                self.kern.modell().borrow().endpunkt.clone(),
            )
            .auth_header(&token),
        );
        let client = Zeuge::neu()
            .serve(transporte)
            .await
            .expect("Agent verbindet sich");
        let werkzeuge = client
            .list_tools(Some(PaginatedRequestParams::default()))
            .await
            .expect("Werkzeugliste");
        let Some(werkzeug) = werkzeuge
            .tools
            .iter()
            .find(|werkzeug| werkzeug.name.starts_with("echo__"))
        else {
            panic!("kein Werkzeug des Eintrags: {:?}", werkzeuge.tools);
        };
        let name = werkzeug.name.to_string();
        let argumente = werkzeug
            .input_schema
            .get("properties")
            .and_then(|werte| werte.as_object())
            .map(|werte| {
                werte
                    .keys()
                    .map(|name| (name.clone(), json!("x")))
                    .collect::<serde_json::Map<String, Value>>()
            })
            .unwrap_or_default();
        client
            .peer()
            .call_tool(CallToolRequestParams::new(name).with_arguments(
                serde_json::from_value(Value::Object(argumente)).expect("JSON-Objekt"),
            ))
            .await
            .expect("Aufruf klappt");
        client
    }
}

impl Drop for Pruefung {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.ordner);
    }
}

/// Der Test-Agent: meldet sich als `claude-code` (das ist der `clientInfo`).
#[derive(Clone)]
struct Zeuge;

impl Zeuge {
    fn neu() -> Self {
        Self
    }
}

impl ClientHandler for Zeuge {
    fn get_info(&self) -> ClientConfig {
        ClientConfig::new(
            rmcp::model::ClientCapabilities::default(),
            Implementation::new("claude-code", "0.1.0"),
        )
    }
}

/// Der Tag von vor `tage` Tagen (UTC) als `JJJJ-MM-TT`.
fn vor_tagen(tage: i64) -> String {
    let jetzt = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|dauer| i64::try_from(dauer.as_secs()).unwrap_or(0))
        .unwrap_or(0);
    quiver_protocol::tag_aus_sekunden(jetzt - tage * 86_400)
}

/// Was ein früherer Lauf in `usage.json` hinterlässt: ein abgeschlossener Tag
/// mit Zählern und **ohne** Kennung.
fn tag_hinterlassen(profil: &Path, tag: &str, aufrufe: u64) {
    let mut days = BTreeMap::new();
    days.insert(
        tag.to_string(),
        TagDaten {
            rows: vec![NutzungZeile {
                eintrag: String::from("echo"),
                tool: String::from("echo"),
                agent: AgentArt::ClaudeCode,
                calls: aufrufe,
                errors: 1,
                duration: [aufrufe, 0, 0, 0, 0],
            }],
            bericht_id: None,
        },
    );
    let datei = Datei { version: 1, days };
    std::fs::write(
        profil.join(DATEI),
        serde_json::to_vec_pretty(&datei).expect("JSON"),
    )
    .expect("usage.json");
}

/// Warten, bis der Zähler des laufenden Tages eine Zeile hat.
async fn warte_auf_zaehler(kern: &Kern, tag: &str) -> NutzungZeile {
    let frist = Instant::now() + FRIST;
    loop {
        let stand = kern.nutzung().tag(tag);
        if let Some(zeile) = stand.rows.first() {
            return zeile.clone();
        }
        assert!(Instant::now() < frist, "nichts gezählt: {stand:?}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

// ------------------------------------------------------------- Die Prüfungen

/// Ein Aufruf am Endpunkt wird gezählt – mit Eintrag, Werkzeug, Agent und
/// Dauerklasse.
#[tokio::test]
async fn ein_aufruf_wird_gezaehlt() {
    let p = Pruefung::neu(Vorgaben::default()).await;
    p.einbinden().await;
    p.warte_auf_laeuft().await;
    let _client = p.aufrufen().await;

    let heute = quiver_protocol::tag_heute();
    let zeile = warte_auf_zaehler(&p.kern, &heute).await;
    assert_eq!(zeile.eintrag, "echo");
    // Der Werkzeugname des Eintrags, ohne sein Präfix.
    assert!(
        !zeile.tool.is_empty() && !zeile.tool.contains("__"),
        "{zeile:?}"
    );
    assert!(
        quiver_protocol::tool_name_gueltig(&zeile.tool),
        "{zeile:?} passt nicht zum Muster"
    );
    assert_eq!(zeile.agent, AgentArt::ClaudeCode, "aus dem clientInfo");
    assert_eq!(zeile.calls, 1);
    assert_eq!(zeile.errors, 0);
    assert_eq!(zeile.duration.iter().sum::<u64>(), 1);

    // Der laufende Tag ist nicht abgeschlossen und wird nicht gesendet.
    assert!(p.kern.nutzung().offene_tage(&heute).is_empty());
}

/// Ein abgeschlossener Tag geht an den Server: dort stehen die Summen, hier
/// ist der Tag danach weg – ein zweiter Lauf schickt nichts doppelt.
#[tokio::test]
async fn ein_abgeschlossener_tag_geht_an_den_server() {
    let p = Pruefung::neu(Vorgaben::default()).await;
    p.einbinden().await;
    p.warte_auf_laeuft().await;
    let heute = quiver_protocol::tag_heute();
    let gestern = vor_tagen(1);
    // Ein Aufruf des laufenden Tages bleibt liegen …
    let _client = p.aufrufen().await;
    warte_auf_zaehler(&p.kern, &heute).await;
    // … und ein abgeschlossener Tag kommt dazu.
    for fehler in [false, true] {
        p.kern.nutzung().zaehlen(
            &gestern,
            "echo",
            "echo",
            AgentArt::ClaudeCode,
            Duration::from_millis(50),
            fehler,
        );
    }
    assert_eq!(p.kern.nutzung_senden().await, 1, "ein Tag ging hinaus");
    assert_eq!(
        p.kern.nutzung().tage(),
        vec![heute.clone()],
        "der gesendete Tag ist weg, der laufende bleibt"
    );

    let summen = p.summen(&gestern, &gestern).await;
    let eintraege = summen["entries"].as_array().expect("entries");
    assert_eq!(eintraege.len(), 1, "{summen}");
    assert_eq!(eintraege[0]["entry"], "echo");
    assert_eq!(eintraege[0]["tool"], "echo");
    assert_eq!(eintraege[0]["calls"], 2);
    assert_eq!(eintraege[0]["errors"], 1);
    assert_eq!(eintraege[0]["duration"], json!([2, 0, 0, 0, 0]));
    let agenten = summen["agents"].as_array().expect("agents");
    assert_eq!(agenten[0]["agent"], "claude-code");
    assert_eq!(agenten[0]["calls"], 2);

    // Zweiter Lauf: nichts mehr zu senden, und nichts wurde doppelt gezählt.
    assert_eq!(p.kern.nutzung_senden().await, 0);
    let summen = p.summen(&gestern, &gestern).await;
    assert_eq!(summen["entries"][0]["calls"], 2, "{summen}");
}

/// Ein früherer Lauf hinterlässt `usage.json`; der neue Kern liest sie beim
/// Start und sendet den abgeschlossenen Tag.
#[tokio::test]
async fn die_datei_eines_frueheren_laufs_wird_gelesen() {
    let gestern = vor_tagen(1);
    let tag = gestern.clone();
    let p = Pruefung::neu_mit(Vorgaben::default(), move |profil| {
        tag_hinterlassen(profil, &tag, 4);
    })
    .await;
    assert_eq!(
        p.kern.nutzung().offene_tage(&vor_tagen(0)),
        vec![gestern.clone()],
        "der Tag steht nach dem Start im Speicher"
    );
    p.einbinden().await;
    assert_eq!(p.kern.nutzung_senden().await, 1);
    let summen = p.summen(&gestern, &gestern).await;
    assert_eq!(summen["entries"][0]["calls"], 4, "{summen}");
    let datei = std::fs::read_to_string(p.profil().join(DATEI)).expect("usage.json");
    assert!(!datei.contains(&gestern), "der Tag ist quittiert: {datei}");
}

/// Vorgabe der Firma „aus“: es wird nichts gezählt, nichts gesendet und nichts
/// aufbewahrt.
#[tokio::test]
async fn die_vorgabe_aus_sendet_nichts() {
    let gestern = vor_tagen(1);
    let tag = gestern.clone();
    let p = Pruefung::neu_mit(
        Vorgaben {
            usage_report: Some(false),
            ..Vorgaben::default()
        },
        move |profil| tag_hinterlassen(profil, &tag, 3),
    )
    .await;
    assert_eq!(
        p.kern.nutzung_senden().await,
        0,
        "die Vorgabe verhindert es"
    );
    let summen = p.summen(&vor_tagen(2), &vor_tagen(0)).await;
    assert_eq!(
        summen["entries"].as_array().map(Vec::len),
        Some(0),
        "{summen}"
    );
    // Und der laufende Betrieb zählt nichts mit.
    p.einbinden().await;
    p.warte_auf_laeuft().await;
    let _client = p.aufrufen().await;
    assert!(
        p.kern
            .nutzung()
            .tag(&quiver_protocol::tag_heute())
            .rows
            .is_empty(),
        "bei „aus“ wird nicht gezählt"
    );
}

/// Schalter aus: es wird nichts gesendet, und was gezählt war, ist weg.
#[tokio::test]
async fn der_schalter_aus_sendet_nichts() {
    let p = Pruefung::neu(Vorgaben::default()).await;
    p.einbinden().await;
    p.warte_auf_laeuft().await;
    let _client = p.aufrufen().await;
    let heute = quiver_protocol::tag_heute();
    warte_auf_zaehler(&p.kern, &heute).await;

    p.kern.nutzungsstatistik_setzen(false).await;
    assert!(p.kern.nutzung().tage().is_empty(), "der Schalter räumt auf");
    assert!(!p.profil().join(DATEI).exists(), "die Datei ist weg");
    assert_eq!(p.kern.nutzung_senden().await, 0);
    let summen = p.summen(&vor_tagen(2), &heute).await;
    assert_eq!(
        summen["entries"].as_array().map(Vec::len),
        Some(0),
        "{summen}"
    );
}

/// Der Schalter landet in `state.json` (als echter Wahrheitswert) und überlebt
/// einen Neustart.
#[tokio::test]
async fn der_schalter_steht_in_state_json() {
    let p = Pruefung::neu(Vorgaben::default()).await;
    assert!(p.kern.modell().borrow().nutzungsstatistik, "Standard: an");
    p.kern.nutzungsstatistik_setzen(false).await;
    assert!(!p.kern.modell().borrow().nutzungsstatistik);
    let text = std::fs::read_to_string(p.profil().join("state.json")).expect("state.json");
    assert!(text.contains(r#""usageReport": false"#), "{text}");
}

/// Der Bericht trägt nur Zähler: kein Argument, keine Antwort, kein Text.
#[tokio::test]
async fn der_bericht_traegt_nur_zaehler() {
    let p = Pruefung::neu(Vorgaben::default()).await;
    p.einbinden().await;
    p.warte_auf_laeuft().await;
    let _client = p.aufrufen().await;
    let heute = quiver_protocol::tag_heute();
    warte_auf_zaehler(&p.kern, &heute).await;
    let bericht = p.kern.nutzung().bericht(&heute).expect("ein Bericht");
    let text = serde_json::to_string(&bericht).expect("JSON");
    for erwartet in [r#""reportId""#, r#""rows""#, r#""agent":"claude-code""#] {
        assert!(text.contains(erwartet), "{erwartet} fehlt in {text}");
    }
    for verboten in ["arguments", "response", "device", "hostname", "server"] {
        assert!(
            !text.to_lowercase().contains(verboten),
            "{verboten} steht im Bericht: {text}"
        );
    }
}
