// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Die zweite Quelle und ein hängender Server.
//!
//! Geprüft wird das Verhalten an der Naht zwischen Client, Server und dem
//! offiziellen Release – mit Attrappen auf Loopback, ohne echtes Netz:
//!
//! * Ein Programm, das nicht im Release steht, wird **nicht** geladen; die
//!   Karte nennt Name, Fassung und kurze Prüfsumme, und erst eine Bestätigung
//!   im Fenster lässt es laufen.
//! * Ein hängender Programm-Download hält keinen anderen Eintrag an und lässt
//!   sich sofort abbrechen.
//!
//! Der Server selbst ist ein echter quiver-Server mit eigenem Datenordner;
//! davor steht eine Attrappe, die genau einen Pfad hängen lässt.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderName, HeaderValue, Request, StatusCode};
use axum::response::Response;
use quiver_client::freigabe::Eintrag as FreigabeEintrag;
use quiver_client::{EintragSicht, Kern, KernKonfig, SpeicherTresor};
use quiver_domain::{Eintrag, EintragId, Herkunft, Laufzeit, System, Werte};
use quiver_protocol::EintragZustand;

#[path = "gemeinsam.rs"]
mod gemeinsam;

/// Wie lange auf einen Zustand gewartet wird.
const FRIST: Duration = Duration::from_secs(60);
/// Was „sofort“ heißt: ein abgebrochenes Laden und ein zweiter Eintrag
/// brauchen keine Sekunden.
#[cfg_attr(not(unix), allow(dead_code))] // nur im Unix-Test benutzt
const SCHNELL: Duration = Duration::from_secs(2);

/// Die Fassung der Tools im Test.
const FASSUNG: &str = "1.0.0";

// ------------------------------------------------------------------ Gerüst

struct Welt {
    ordner: PathBuf,
    profil: PathBuf,
    basis: String,
    http: reqwest::Client,
    cookie: String,
    kern: Kern,
    /// Schaltet den hängenden Pfad der Attrappe ein.
    #[cfg_attr(not(unix), allow(dead_code))] // nur im Unix-Test benutzt
    haengt: Arc<std::sync::atomic::AtomicBool>,
}

impl Welt {
    /// `programme`: welche Einträge der Server verteilt (Name → Datei).
    /// `freigeben`: welche Prüfsummen im „Release“ stehen.
    async fn neu(programme: &[(&str, Vec<u8>)], freigeben: &[&str]) -> Self {
        static ZAEHLER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let nummer = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let ordner =
            std::env::temp_dir().join(format!("quiver-freigabe-{}-{nummer}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("Ordner");
        let daten = ordner.join("server");
        let profil = ordner.join("profil");

        // Die Ablage des Servers füllen.
        let system = System::dieses();
        for (name, inhalt) in programme {
            let ziel = daten
                .join("tools")
                .join(&system.system)
                .join(&system.arch)
                .join(name);
            std::fs::create_dir_all(ziel.parent().expect("Ordner")).expect("Ordner");
            std::fs::write(&ziel, inhalt).expect("Programm");
            rechte_setzen(&ziel);
        }
        std::fs::write(
            daten
                .join("tools")
                .join(&system.system)
                .join(&system.arch)
                .join("LISTE.json"),
            serde_json::json!({
                "version": FASSUNG,
                "programme": programme
                    .iter()
                    .map(|(name, _)| serde_json::json!({"name": name, "version": FASSUNG}))
                    .collect::<Vec<_>>()
            })
            .to_string(),
        )
        .expect("LISTE.json");

        // Das „offizielle Release“.
        let freigabe_basis = freigabe_attrappe(programme, freigeben).await;

        // Der echte Server – und davor die Attrappe: ein Pfad hängt, alles
        // andere geht durch. Die Attrappe ist die Adresse, die der Client
        // kennt (der Server hört auf denselben Ursprung).
        let server_listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
            .await
            .expect("Port frei");
        let server_basis = format!("http://{}", server_listener.local_addr().expect("Adresse"));
        let (weiter, proxy_listener, weiter_zustand) =
            weiterleitung(&server_basis, "/geraet/tools/quiver-langsam").await;

        let mut konfig = quiver_server::Konfig::neu(&daten);
        konfig.oeffentlich = weiter.clone();
        konfig.programme = vec![daten.join("tools")];
        let router = quiver_server::app(konfig).await.expect("App baut");
        tokio::spawn(async move {
            let _ = axum::serve(server_listener, router).await;
        });
        let haengt = weiter_zustand.haengt.clone();
        tokio::spawn(async move {
            let _ = axum::serve(proxy_listener, weiter_router(weiter_zustand)).await;
        });
        let http = reqwest::Client::new();
        let cookie = gemeinsam::sitzung(&http, &weiter, &daten).await;

        let kern = Kern::starten(KernKonfig {
            profil: profil.clone(),
            datenorte: quiver_client::Datenorte::unter(&profil),
            mcp_adresse: SocketAddr::from(([127, 0, 0, 1], 0)),
            tresor: Arc::new(SpeicherTresor::neu()),
            browser: Arc::new(quiver_client::SystemBrowser),
            vorgaben: quiver_client::Vorgaben::default(),
            freigabe_basis: Some(freigabe_basis),
            umzug_quelle: None,
            aufstellung: quiver_client::update::Aufstellung::nicht_tauschen(),
        })
        .await
        .expect("Kern startet");
        let mut welt = Self {
            ordner,
            profil,
            basis: weiter.clone(),
            http,
            cookie,
            kern,
            haengt,
        };
        welt.einrichten(programme).await;
        let code = welt.code().await;
        welt.kern
            .einbinden(&weiter, &code, "Testrechner")
            .await
            .expect("Einbinden klappt");
        welt
    }

    /// Alle Einträge anlegen und zuweisen.
    async fn einrichten(&mut self, programme: &[(&str, Vec<u8>)]) {
        for (name, _) in programme {
            let titel = titel_zu(name);
            self.eintrag_anlegen(&titel, name, Vec::new()).await;
        }
        let ids: Vec<String> = programme.iter().map(|(name, _)| titel_zu(name)).collect();
        self.anstossen(&ids).await;
    }

    async fn eintrag_anlegen(&self, id: &str, befehl: &str, argumente: Vec<String>) {
        let eintrag = Eintrag {
            id: EintragId::neu(id),
            version: "1.0.0".into(),
            titel: format!("Titel {id}"),
            beschreibung: "Werkzeug für den Test.".into(),
            herkunft: Herkunft::Eigen,
            laufzeit: Laufzeit::Stdio {
                befehl: befehl.to_string(),
                argumente,
                umgebung: Werte::new(),
            },
            felder: Vec::new(),
            aktiv: true,
            anmeldung: None,
            einrichtung: None,
            mehrfach: None,
            verbindungstest: Vec::new(),
        };
        gemeinsam::eintrag_bestaetigen(&self.profil, &eintrag);
        let antwort = self
            .admin(
                "PUT",
                format!("/admin/eintraege/{id}"),
                serde_json::to_value(&eintrag).expect("JSON"),
            )
            .await;
        assert!(
            antwort.status().is_success(),
            "Eintrag {id}: {} {}",
            antwort.status(),
            antwort.text().await.unwrap_or_default()
        );
    }

    async fn anstossen(&self, ids: &[String]) {
        for (pfad, rumpf) in [
            (
                "/admin/saetze/basis".to_string(),
                serde_json::json!({"id": "basis", "titel": "Basis", "prioritaet": 0,
                    "eintraege": ids
                        .iter()
                        .map(|id| serde_json::json!({"eintrag": id, "werte": {}}))
                        .collect::<Vec<_>>()}),
            ),
            (
                "/admin/gruppen/team".to_string(),
                serde_json::json!({"id": "team", "titel": "Team", "saetze": ["basis"]}),
            ),
        ] {
            let antwort = self.admin("PUT", pfad.clone(), rumpf).await;
            assert!(
                antwort.status().is_success(),
                "{pfad}: {} {}",
                antwort.status(),
                antwort.text().await.unwrap_or_default()
            );
        }
    }

    async fn admin(
        &self,
        methode: &str,
        pfad: String,
        rumpf: serde_json::Value,
    ) -> reqwest::Response {
        self.http
            .request(
                methode.parse().expect("Methode"),
                format!("{}/api/v1{pfad}", self.basis),
            )
            .header("cookie", &self.cookie)
            .header("origin", &self.basis)
            .header("x-quiver", "1")
            .json(&rumpf)
            .send()
            .await
            .expect("Server erreichbar")
    }

    async fn code(&self) -> String {
        let antwort = self
            .admin(
                "POST",
                "/admin/codes".to_string(),
                serde_json::json!({"gruppen": ["team"], "minuten": 60}),
            )
            .await;
        let rumpf: serde_json::Value = antwort.json().await.expect("Code");
        rumpf["code"].as_str().expect("Code").to_string()
    }

    fn sicht(&self, id: &str) -> Option<EintragSicht> {
        self.kern
            .modell()
            .borrow()
            .eintraege
            .iter()
            .find(|eintrag| eintrag.id == EintragId::neu(id))
            .cloned()
    }

    async fn warte_auf(&self, was: &str, bedingung: impl Fn(&Self) -> bool) {
        let frist = Instant::now() + FRIST;
        while !bedingung(self) {
            assert!(
                Instant::now() < frist,
                "nicht erreicht: {was}; Einträge: {:?}",
                self.kern.modell().borrow().eintraege
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

impl Drop for Welt {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.ordner);
    }
}

#[cfg(unix)]
fn rechte_setzen(pfad: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mut rechte = std::fs::metadata(pfad).expect("Rechte").permissions();
    rechte.set_mode(0o755);
    std::fs::set_permissions(pfad, rechte).expect("Rechte setzen");
}

#[cfg(not(unix))]
fn rechte_setzen(_pfad: &Path) {}

/// Der Eintragsname zu einem Programm: `quiver-devops` → `devops`.
fn titel_zu(name: &str) -> String {
    name.trim_start_matches("quiver-").to_string()
}

/// Die Programmliste des „offiziellen Releases“ auf Loopback.
async fn freigabe_attrappe(programme: &[(&str, Vec<u8>)], freigeben: &[&str]) -> String {
    use axum::routing::get;
    let system = System::dieses();
    let liste: Vec<FreigabeEintrag> = programme
        .iter()
        .filter(|(name, _)| freigeben.contains(name))
        .map(|(name, inhalt)| FreigabeEintrag {
            name: (*name).to_string(),
            version: FASSUNG.to_string(),
            system: system.system.clone(),
            arch: system.arch.clone(),
            groesse: inhalt.len() as u64,
            sha256: hex::encode(<sha2::Sha256 as sha2::Digest>::digest(inhalt)),
        })
        .collect();
    let router = axum::Router::new().route(
        "/v{version}/PROGRAMME.json",
        get(
            move |axum::extract::Path(version): axum::extract::Path<String>| {
                let liste = liste.clone();
                async move {
                    serde_json::to_string(&quiver_client::freigabe::Liste {
                        version,
                        programme: liste,
                    })
                    .expect("JSON")
                }
            },
        ),
    );
    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .expect("Port frei");
    let basis = format!("http://{}", listener.local_addr().expect("Adresse"));
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    basis
}

#[derive(Clone)]
struct Weiter {
    ziel: String,
    http: reqwest::Client,
    /// Dieser Pfadteil hängt (und antwortet nie), wenn `haengt` an ist.
    pfad: String,
    #[cfg_attr(not(unix), allow(dead_code))] // nur im Unix-Test benutzt
    haengt: Arc<std::sync::atomic::AtomicBool>,
}

/// Eine Weiterleitung vor dem Server: alles geht durch, ein Pfad hängt.
async fn weiterleitung(server: &str, pfad: &str) -> (String, tokio::net::TcpListener, Weiter) {
    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .expect("Port frei");
    let adresse = format!("http://{}", listener.local_addr().expect("Adresse"));
    let zustand = Weiter {
        ziel: server.to_string(),
        http: reqwest::Client::new(),
        pfad: pfad.to_string(),
        #[cfg_attr(not(unix), allow(dead_code))] // nur im Unix-Test benutzt
        haengt: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    (adresse, listener, zustand)
}

fn weiter_router(zustand: Weiter) -> axum::Router {
    axum::Router::new()
        .fallback(weitergeben)
        .with_state(zustand)
}

async fn weitergeben(
    State(weiter): State<Weiter>,
    anfrage: Request<Body>,
) -> Result<Response, StatusCode> {
    let pfad = anfrage.uri().path().to_string();
    if weiter.haengt.load(std::sync::atomic::Ordering::Relaxed)
        && pfad.contains(weiter.pfad.as_str())
    {
        // Nie antworten: der Client soll hier warten – und sich abbrechen
        // lassen.
        std::future::pending::<()>().await;
    }
    let methode = anfrage.method().clone();
    let abfrage = anfrage
        .uri()
        .query()
        .map(|q| format!("?{q}"))
        .unwrap_or_default();
    let mut ziel = weiter.http.request(
        reqwest::Method::from_bytes(methode.as_str().as_bytes()).expect("Methode"),
        format!("{}{pfad}{abfrage}", weiter.ziel),
    );
    for (name, wert) in anfrage.headers() {
        // `Host` bleibt der des Clients: der Server prüft ihn gegen seine
        // veröffentlichte Adresse (die Attrappe).
        if matches!(name.as_str(), "content-length" | "connection") {
            continue;
        }
        ziel = ziel.header(name.as_str(), wert.as_bytes());
    }
    let rumpf = axum::body::to_bytes(anfrage.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap_or_default();
    if !rumpf.is_empty() {
        ziel = ziel.body(rumpf.to_vec());
    }
    let antwort = ziel.send().await.map_err(|_| StatusCode::BAD_GATEWAY)?;
    let status = antwort.status();
    let mut bauer =
        Response::builder().status(StatusCode::from_u16(status.as_u16()).expect("Status"));
    for (name, wert) in antwort.headers() {
        if matches!(
            name.as_str(),
            "content-length" | "transfer-encoding" | "connection"
        ) {
            continue;
        }
        if let (Ok(name), Ok(wert)) = (
            HeaderName::from_bytes(name.as_str().as_bytes()),
            HeaderValue::from_bytes(wert.as_bytes()),
        ) {
            bauer = bauer.header(name, wert);
        }
    }
    let strom = antwort.bytes_stream();
    Ok(bauer
        .body(Body::from_stream(strom))
        .expect("Antwort baubar"))
}

// ------------------------------------------------------------------- Tests

/// Ein Programm, das nicht im offiziellen Release steht, wird nicht geladen
/// und nicht gestartet. Die Karte sagt es, und erst die Bestätigung hilft.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_programm_ohne_release_wartet_auf_bestaetigung() {
    let inhalt = attrappe();
    let welt = Welt::neu(&[("quiver-devops", inhalt)], &[]).await;
    let id = "devops";

    // Die Karte nennt Name, Fassung und die kurze Prüfsumme.
    welt.warte_auf("die Karte fragt nach", |welt| {
        welt.sicht(id)
            .and_then(|sicht| sicht.freigabe)
            .is_some_and(|freigabe| {
                freigabe.art == quiver_client::FreigabeArt::Programm
                    && freigabe.name == "quiver-devops"
                    && freigabe.version == FASSUNG
                    && freigabe.sha256_kurz().len() == 16
            })
    })
    .await;
    let sicht = welt.sicht(id).expect("Eintrag");
    assert!(
        !matches!(sicht.zustand, EintragZustand::Laeuft { .. }),
        "nichts läuft: {:?}",
        sicht.zustand
    );
    assert!(
        !welt.profil.join("tools").join("quiver-devops").exists(),
        "nichts wurde geladen"
    );

    // Bestätigen (der Weg des Knopfes im Fenster) – danach läuft es.
    welt.kern
        .programm_vertrauen(&EintragId::neu(id))
        .await
        .expect("bestätigt");
    welt.warte_auf("der Eintrag läuft nach der Bestätigung", |welt| {
        welt.sicht(id)
            .is_some_and(|sicht| matches!(sicht.zustand, EintragZustand::Laeuft { .. }))
    })
    .await;
    welt.kern.beenden().await;
}

/// Ein hängender Programm-Download hält keinen anderen Eintrag an und lässt
/// sich sofort abbrechen.
///
/// Nur unter Unix: der Test löscht die Datei eines **laufenden** Programms,
/// was Windows nicht zulässt. Die geprüfte Logik (Laden außerhalb der Sperre,
/// Abbruch) ist auf allen Systemen dieselbe.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_haengendes_laden_haelt_andere_eintraege_nicht_an() {
    let inhalt = attrappe();
    // Beide Programme liegen auf dem Server und laufen zuerst.
    let welt = Welt::neu(
        &[
            ("quiver-devops", inhalt.clone()),
            ("quiver-langsam", inhalt.clone()),
        ],
        &["quiver-devops", "quiver-langsam"],
    )
    .await;
    for id in ["devops", "langsam"] {
        welt.warte_auf("beide laufen", |welt| {
            welt.sicht(id)
                .is_some_and(|sicht| matches!(sicht.zustand, EintragZustand::Laeuft { .. }))
        })
        .await;
    }

    // Die Datei des zweiten geht verloren und der Server hängt beim nächsten
    // Laden. Den Anlass gibt hier der Knopf „Tools aktualisieren“ – die
    // Ereignisquelle des Servers läuft durch die Attrappe und ist nicht
    // Gegenstand dieses Tests.
    std::fs::remove_dir_all(welt.profil.join("tools").join("quiver-langsam"))
        .expect("Datei entfernt");
    welt.haengt
        .store(true, std::sync::atomic::Ordering::Relaxed);
    welt.kern.tools_aktualisieren().expect("Anlass");
    welt.warte_auf("der zweite lädt", |welt| {
        welt.sicht("langsam").is_some_and(|sicht| {
            matches!(
                sicht.zustand,
                EintragZustand::WirdGeladen | EintragZustand::Startet
            )
        })
    })
    .await;

    // Ein anderer Eintrag startet trotzdem – und zwar sofort, nicht erst nach
    // dem hängenden Laden.
    let beginn = Instant::now();
    welt.kern
        .eintrag_neu_starten(&EintragId::neu("devops"))
        .await
        .expect("neu gestartet");
    welt.warte_auf("der erste läuft wieder", |welt| {
        welt.sicht("devops")
            .is_some_and(|sicht| matches!(sicht.zustand, EintragZustand::Laeuft { .. }))
    })
    .await;
    assert!(
        beginn.elapsed() < SCHNELL,
        "der Start hing am Laden: {:?}",
        beginn.elapsed()
    );

    // Abbrechen wirkt sofort: danach ist der Kern in zwei Sekunden fertig,
    // obwohl die Anfrage des hängenden Downloads nie geantwortet hat.
    welt.kern
        .eintrag_schalten(&EintragId::neu("langsam"), false)
        .await
        .expect("abgeschaltet");
    let beginn = Instant::now();
    welt.kern.beenden().await;
    assert!(
        beginn.elapsed() < SCHNELL,
        "das Beenden hing am Laden: {:?}",
        beginn.elapsed()
    );
}

/// Ein Programm dieser Kiste, das sich als MCP-Server ausgibt (die Attrappe).
fn attrappe() -> Vec<u8> {
    std::fs::read(env!("CARGO_BIN_EXE_quiver-demo-mcp")).expect("Attrappe lesbar")
}
