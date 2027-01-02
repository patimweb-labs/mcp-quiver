// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Die Tools kommen vom Server (Aufgabe 37).
//!
//! Ein echter Server (auf Loopback, mit eigenem Datenordner) und ein echtes
//! Attrappen-Programm: der Client bindet sich ein, holt das Programm, prüft es
//! und startet es. Danach: eine neue Fassung, ein Entzug und die Rückkehr in
//! die Gruppe.
//!
//! Der Test setzt **kein** `QUIVER_TOOLS_DIR`: der Weg über die Ablage im
//! Profil ist genau der, den es zu prüfen gilt. Darum steht er in einer
//! eigenen Datei (ein eigener Testprozess).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use quiver_client::freigabe::Eintrag as FreigabeEintrag;
use quiver_client::{EintragSicht, Kern, KernKonfig, SpeicherTresor};
use quiver_domain::{Eintrag, EintragId, Herkunft, Laufzeit, Programm, System};
use quiver_protocol::EintragZustand;

#[path = "gemeinsam.rs"]
mod gemeinsam;

/// Wie lange auf einen Zustand gewartet wird.
const FRIST: Duration = Duration::from_secs(90);

/// Der Server, sein Programmordner und ein eingebundener Client.
struct Welt {
    ordner: PathBuf,
    daten: PathBuf,
    basis: String,
    http: reqwest::Client,
    cookie: String,
    /// Derselbe Tresor für beide Kerne: ein Neustart des Clients behält sein
    /// Geräte-Token (im Betrieb ist das die Tresor-Datei im Profil).
    tresor: Arc<SpeicherTresor>,
    kern: Kern,
    /// Die Programmliste des „offiziellen Releases“ (Attrappe auf Loopback).
    /// Ohne sie startet kein verteiltes Programm.
    freigabe: Arc<std::sync::Mutex<Vec<FreigabeEintrag>>>,
}

/// Wo das Programm auf dem Server liegt (Aufgabe 37).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ort {
    /// `<daten>/tools/<system>/<arch>/` – der Normalfall.
    SystemArch,
    /// `<daten>/tools/<system>/` – der Betreiber hat es ohne Architektur
    /// abgelegt; es gilt dann für jede Architektur dieses Systems.
    NurSystem,
}

impl Welt {
    /// `programm`: die Bytes, die als `quiver-devops` bereitliegen.
    async fn neu(programm: &[u8]) -> Self {
        Self::neu_mit(programm, Ort::SystemArch).await
    }

    async fn neu_mit(programm: &[u8], ort: Ort) -> Self {
        // Prozessnummer **und** Zähler: ein Testordner ist eindeutig, auch
        // wenn zwei Tests im selben Augenblick beginnen. Die Zeit allein
        // reicht unter macOS nicht (Mikrosekunden).
        static ZAEHLER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let nummer = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let ordner = std::env::temp_dir().join(format!(
            "quiver-tools-server-{}-{nummer}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("Ordner");
        let daten = ordner.join("server");
        let tresor = Arc::new(SpeicherTresor::neu());
        // Zuerst das „offizielle Release“: der Kern braucht seine Adresse beim
        // Start.
        let (freigabe_basis, freigabe) = freigabe_attrappe().await;
        let mut welt = Self {
            ordner: ordner.clone(),
            daten: daten.clone(),
            basis: String::new(),
            http: reqwest::Client::new(),
            cookie: String::new(),
            kern: starte_kern(&ordner, tresor.clone(), Some(freigabe_basis)).await,
            tresor,
            freigabe,
        };
        let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
            .await
            .expect("Port frei");
        let basis = format!("http://{}", listener.local_addr().expect("Adresse"));
        let mut konfig = quiver_server::Konfig::neu(&daten);
        konfig.oeffentlich = basis.clone();
        // Nur der Ordner dieses Tests: was sonst auf dem Rechner liegt (etwa
        // aus einem Abbild), gehört nicht in den Test.
        konfig.programme = vec![daten.join("tools")];
        let router = quiver_server::app(konfig).await.expect("App baut");
        tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        welt.basis = basis;
        welt.cookie = gemeinsam::sitzung(&welt.http, &welt.basis, &welt.daten).await;
        welt.ablage_leeren();
        match ort {
            Ort::SystemArch => welt.ablegen(programm),
            Ort::NurSystem => welt.ablegen_ohne_arch(programm),
        }
        welt.einrichten("devops", "quiver-devops").await;
        let code = welt.code("team").await;
        welt.kern
            .einbinden(&welt.basis, &code, "Testrechner")
            .await
            .expect("Einbinden klappt");
        welt
    }

    fn ablage_leeren(&self) {
        std::fs::remove_dir_all(self.daten.join("tools")).ok();
    }

    /// Ein Programm in die Ablage des Servers legen – und dieselbe Datei in
    /// die Programmliste des „offiziellen Releases“ aufnehmen.
    fn ablegen(&self, inhalt: &[u8]) {
        self.ablegen_fassung(inhalt, FASSUNG);
    }

    /// Dasselbe mit einer anderen Tools-Fassung: eine neue Fassung ist ein
    /// neues Release, und nur dafür gibt es eine neue Programmliste.
    fn ablegen_fassung(&self, inhalt: &[u8], fassung: &str) {
        let system = System::dieses();
        let ordner = self
            .daten
            .join("tools")
            .join(&system.system)
            .join(&system.arch);
        std::fs::create_dir_all(&ordner).expect("Ordner");
        self.liste_schreiben(&ordner, fassung);
        let ziel = ordner.join("quiver-devops");
        std::fs::write(&ziel, inhalt).expect("Programm");
        rechte_setzen(&ziel);
        self.freigeben(inhalt, fassung);
    }

    /// Ein Programm ohne Architektur in die Ablage des Servers legen.
    fn ablegen_ohne_arch(&self, inhalt: &[u8]) {
        let system = System::dieses();
        let ordner = self.daten.join("tools").join(&system.system);
        std::fs::create_dir_all(&ordner).expect("Ordner");
        self.liste_schreiben(&ordner, FASSUNG);
        let ziel = ordner.join("quiver-devops");
        std::fs::write(&ziel, inhalt).expect("Programm");
        rechte_setzen(&ziel);
        self.freigeben(inhalt, FASSUNG);
    }

    /// Die Fassung, die der Server aus `LISTE.json` liest.
    fn liste_schreiben(&self, ordner: &Path, fassung: &str) {
        std::fs::write(
            ordner.join("LISTE.json"),
            serde_json::json!({
                "version": fassung,
                "programme": [{"name": "quiver-devops", "version": fassung}]
            })
            .to_string(),
        )
        .expect("LISTE.json");
    }

    /// Dieselben Bytes in die Programmliste des Releases aufnehmen.
    fn freigeben(&self, inhalt: &[u8], fassung: &str) {
        let system = System::dieses();
        let eintrag = FreigabeEintrag {
            name: "quiver-devops".to_string(),
            version: fassung.to_string(),
            system: system.system,
            arch: system.arch,
            groesse: inhalt.len() as u64,
            sha256: hex::encode(<sha2::Sha256 as sha2::Digest>::digest(inhalt)),
        };
        let mut liste = self.freigabe.lock().expect("Liste");
        liste.retain(|alt| alt.name != eintrag.name);
        liste.push(eintrag);
    }

    /// Ein Programm für das System dieses Rechners, wie es der Server nennt.
    fn programm(&self, inhalt: &[u8]) -> Programm {
        let system = System::dieses();
        Programm {
            name: "quiver-devops".into(),
            version: "1.0.0".into(),
            groesse: inhalt.len() as u64,
            sha256: hex::encode(<sha2::Sha256 as sha2::Digest>::digest(inhalt)),
            system: system.system,
            arch: system.arch,
        }
    }

    /// Eintrag, Satz und Gruppe anlegen.
    async fn einrichten(&self, id: &str, befehl: &str) {
        self.eintrag_anlegen(id, befehl).await;
        self.anstossen_mit_id("basis", &[id]).await;
        self.anstossen().await;
    }

    /// Nur den Eintrag anlegen (ohne ihn zuzuweisen).
    async fn eintrag_anlegen(&self, id: &str, befehl: &str) {
        let eintrag = Eintrag {
            id: EintragId::neu(id),
            version: "1.0.0".into(),
            titel: "DevOps".into(),
            beschreibung: "Arbeitselemente lesen.".into(),
            herkunft: Herkunft::Eigen,
            laufzeit: Laufzeit::Stdio {
                befehl: befehl.to_string(),
                argumente: Vec::new(),
                umgebung: quiver_domain::werte_aus_strings([(
                    "QUIVER_DEMO_TOOLS".to_string(),
                    "lesen=Liest ein Arbeitselement".to_string(),
                )]),
            },
            felder: Vec::new(),
            aktiv: true,
            anmeldung: None,
            einrichtung: None,
            mehrfach: None,
            verbindungstest: Vec::new(),
        };
        let antwort = self
            .admin(
                "PUT",
                format!("/admin/eintraege/{id}"),
                serde_json::to_value(&eintrag).expect("JSON"),
            )
            .await;
        assert!(antwort.status().is_success(), "{}", antwort.status());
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

    async fn code(&self, gruppe: &str) -> String {
        let antwort = self
            .admin(
                "POST",
                "/admin/codes".to_string(),
                serde_json::json!({"gruppen": [gruppe], "minuten": 60}),
            )
            .await;
        let rumpf: serde_json::Value = antwort.json().await.expect("Code");
        rumpf["code"].as_str().expect("Code").to_string()
    }

    /// Die Gruppe „team“ neu schreiben: dasselbe Ergebnis, aber ein Anlass für
    /// den Abgleich (der Server meldet eine Änderung).
    async fn anstossen(&self) {
        let antwort = self
            .admin(
                "PUT",
                "/admin/gruppen/team".to_string(),
                serde_json::json!({"id": "team", "titel": "Team", "saetze": ["basis"]}),
            )
            .await;
        assert!(antwort.status().is_success());
    }

    /// Den Satz „basis“ mit genau diesen Einträgen schreiben: ein Anlass für
    /// den Abgleich, ohne dass sich etwas anderes ändert.
    async fn anstossen_mit_id(&self, satz: &str, ids: &[&str]) {
        let eintraege: Vec<serde_json::Value> = ids
            .iter()
            .map(|id| serde_json::json!({"eintrag": id, "werte": {}}))
            .collect();
        let antwort = self
            .admin(
                "PUT",
                format!("/admin/saetze/{satz}"),
                serde_json::json!({"id": satz, "titel": "Basis", "prioritaet": 0,
                    "eintraege": eintraege}),
            )
            .await;
        assert!(antwort.status().is_success(), "{}", antwort.status());
    }

    /// Die Gruppe „team“ leer machen: der Zugang ist entzogen.
    async fn entziehen(&self) {
        let antwort = self
            .admin(
                "PUT",
                "/admin/gruppen/team".to_string(),
                serde_json::json!({"id": "team", "titel": "Team", "saetze": []}),
            )
            .await;
        assert!(antwort.status().is_success());
    }

    fn sicht(&self, id: &EintragId) -> Option<EintragSicht> {
        self.kern
            .modell()
            .borrow()
            .eintraege
            .iter()
            .find(|eintrag| &eintrag.id == id)
            .cloned()
    }

    /// Warten, bis der Eintrag läuft und seine Werkzeuge kennt.
    async fn warte_auf_laeuft(&self, id: &EintragId) -> EintragSicht {
        let frist = Instant::now() + FRIST;
        loop {
            if let Some(sicht) = self.sicht(id) {
                if matches!(sicht.zustand, EintragZustand::Laeuft { .. }) && !sicht.tools.is_empty()
                {
                    return sicht;
                }
            }
            assert!(
                Instant::now() < frist,
                "der Eintrag startet nicht: {:?}",
                self.sicht(id)
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Warten, bis die Karte eine Bestätigung für ihren Befehl verlangt, und
    /// sie geben – derselbe Weg wie der Knopf im Fenster.
    async fn befehl_bestaetigen(&self, id: &EintragId) -> quiver_client::FreigabeSicht {
        let frist = Instant::now() + FRIST;
        loop {
            if let Some(hinweis) = self.sicht(id).and_then(|sicht| sicht.freigabe) {
                assert_eq!(hinweis.art, quiver_client::FreigabeArt::Befehl);
                assert!(!hinweis.befehl.is_empty(), "der Befehl steht auf der Karte");
                self.kern
                    .befehl_vertrauen(id)
                    .await
                    .expect("die Bestätigung aus dem Fenster");
                return hinweis;
            }
            assert!(
                Instant::now() < frist,
                "keine Bestätigung verlangt: {:?}",
                self.sicht(id)
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Warten, bis eine Bedingung im Modell gilt.
    async fn warte_auf(&self, was: &str, bedingung: impl Fn(&Self) -> bool) {
        let frist = Instant::now() + FRIST;
        while !bedingung(self) {
            assert!(Instant::now() < frist, "nicht erreicht: {was}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Liegt die Fassung dieses Programms im Profil?
    /// Der Pfad des Programms: seit dem Vertrag „Schlüssel vom Client“ liegt
    /// die Ablage im Datenordner (`Datenorte::unter(&ordner)`), nicht im Profil.
    fn programm_pfad(&self, programm: &Programm) -> PathBuf {
        self.ordner
            .join("tools")
            .join(&programm.name)
            .join(&programm.sha256)
            .join(format!("{}{}", programm.name, std::env::consts::EXE_SUFFIX))
    }
}

impl Drop for Welt {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.ordner);
    }
}

/// Die Fassung der Tools im Test.
const FASSUNG: &str = "1.0.0";
/// Eine neue Tools-Fassung: neue Bytes, neue Prüfsumme, neue Liste.
const FASSUNG_NEU: &str = "1.0.1";

/// Eine Attrappe des offiziellen Releases auf Loopback: sie liefert die
/// Programmliste der Fassung. Kein echtes GitHub, kein Netz.
async fn freigabe_attrappe() -> (String, Arc<std::sync::Mutex<Vec<FreigabeEintrag>>>) {
    use axum::routing::get;
    let liste: Arc<std::sync::Mutex<Vec<FreigabeEintrag>>> =
        Arc::new(std::sync::Mutex::new(Vec::new()));
    let router = axum::Router::new().route(
        "/v{version}/PROGRAMME.json",
        get({
            let liste = liste.clone();
            move |axum::extract::Path(version): axum::extract::Path<String>| {
                let liste = liste.clone();
                async move {
                    let programme = liste.lock().expect("Liste").clone();
                    serde_json::to_string(&quiver_client::freigabe::Liste { version, programme })
                        .expect("JSON")
                }
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .expect("Port frei");
    let basis = format!("http://{}", listener.local_addr().expect("Adresse"));
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    (basis, liste)
}

async fn starte_kern(
    ordner: &Path,
    tresor: Arc<SpeicherTresor>,
    freigabe_basis: Option<String>,
) -> Kern {
    Kern::starten(KernKonfig {
        profil: ordner.join("profil"),
        datenorte: quiver_client::Datenorte::unter(ordner),
        mcp_adresse: SocketAddr::from(([127, 0, 0, 1], 0)),
        tresor,
        browser: Arc::new(quiver_client::SystemBrowser),
        vorgaben: quiver_client::Vorgaben::default(),
        freigabe_basis,
        umzug_quelle: None,
        aufstellung: quiver_client::update::Aufstellung::nicht_tauschen(),
    })
    .await
    .expect("Kern startet")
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

/// Ein Programm dieser Kiste, das sich als MCP-Server ausgibt (die Attrappe).
fn attrappe(name: &str) -> Vec<u8> {
    let pfad = match name {
        "demo" => env!("CARGO_BIN_EXE_quiver-demo-mcp"),
        "echo" => env!("CARGO_BIN_EXE_quiver-echo-mcp"),
        anderes => panic!("unbekannte Attrappe: {anderes}"),
    };
    std::fs::read(pfad).expect("Attrappe lesbar")
}

/// Anmeldung lädt das Programm vom Server, prüft es und startet es.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn das_programm_kommt_vom_server() {
    let inhalt = attrappe("demo");
    let welt = Welt::neu(&inhalt).await;
    let id = EintragId::neu("devops");

    let laeuft = welt.warte_auf_laeuft(&id).await;
    assert!(
        laeuft.tools.iter().any(|tool| tool == "lesen"),
        "die Werkzeuge des geladenen Programms fehlen: {:?}",
        laeuft.tools
    );
    assert_eq!(laeuft.nicht_installiert, None);
    assert!(!laeuft.nicht_fuer_system);

    // Die Ablage im Datenordner: tools/<name>/<sha256>/<programm>, 0700.
    let programm = welt.programm(&inhalt);
    let pfad = welt.programm_pfad(&programm);
    assert!(pfad.is_file(), "{} fehlt", pfad.display());
    assert_eq!(std::fs::read(&pfad).expect("Programm"), inhalt);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let rechte = std::fs::metadata(&pfad).expect("Rechte").permissions();
        assert_eq!(rechte.mode() & 0o777, 0o700, "nur der Benutzer");
        let ordner = pfad.parent().expect("Ordner");
        let rechte = std::fs::metadata(ordner).expect("Rechte").permissions();
        assert_eq!(rechte.mode() & 0o777, 0o700, "der Ordner auch");
    }
    // Zwischendateien bleiben nicht liegen.
    let ordner = pfad.parent().expect("Ordner");
    let reste: Vec<_> = std::fs::read_dir(ordner)
        .expect("Ordner")
        .flatten()
        .filter(|eintrag| eintrag.file_name().to_string_lossy().starts_with(".laden-"))
        .collect();
    assert!(reste.is_empty(), "Zwischendatei liegt noch da");

    welt.kern.beenden().await;
}

/// Eine neue Fassung auf dem Server wird geholt und gestartet; die alte fällt
/// nach dem erfolgreichen Start weg.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn eine_neue_fassung_wird_geholt() {
    let alt = attrappe("demo");
    let welt = Welt::neu(&alt).await;
    let id = EintragId::neu("devops");
    welt.warte_auf_laeuft(&id).await;

    // Eine andere Fassung: ein anderes Programm mit anderen Werkzeugen.
    let neu = attrappe("echo");
    assert_ne!(alt, neu);
    welt.ablage_leeren();
    welt.ablegen_fassung(&neu, FASSUNG_NEU);
    // Der Server rechnet die Revision bei der nächsten Frage neu; ein Anlass
    // (eine Änderung in der Verwaltung) weckt die Geräte.
    welt.anstossen().await;

    // Der Eintrag meldet sich mit den Werkzeugen der neuen Fassung.
    welt.warte_auf("die neue Fassung läuft", |welt| {
        welt.sicht(&id)
            .is_some_and(|sicht| sicht.tools.iter().any(|tool| tool == "echo"))
    })
    .await;

    // Die neue Fassung liegt im Profil, die alte ist nach dem Start weg.
    welt.warte_auf("die alte Fassung ist gelöscht", |welt| {
        !welt.programm_pfad(&welt.programm(&alt)).exists()
    })
    .await;
    assert!(welt.programm_pfad(&welt.programm(&neu)).is_file());

    welt.kern.beenden().await;
}

/// Zwei Einträge starten dasselbe Programm: es wird einmal geladen, und beim
/// Tausch laufen **beide** danach mit der neuen Fassung – nicht nur einer.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_programm_zwei_eintraege_werden_beide_getauscht() {
    let alt = attrappe("demo");
    let welt = Welt::neu(&alt).await;
    let erster = EintragId::neu("devops");
    let zweiter = EintragId::neu("devops-zwei");
    welt.warte_auf_laeuft(&erster).await;
    welt.eintrag_anlegen("devops-zwei", "quiver-devops").await;
    welt.anstossen_mit_id("basis", &["devops", "devops-zwei"])
        .await;
    welt.warte_auf_laeuft(&zweiter).await;

    let neu = attrappe("echo");
    welt.ablage_leeren();
    welt.ablegen_fassung(&neu, FASSUNG_NEU);
    welt.anstossen().await;
    for id in [&erster, &zweiter] {
        welt.warte_auf("beide laufen mit der neuen Fassung", |welt| {
            welt.sicht(id)
                .is_some_and(|sicht| sicht.tools.iter().any(|tool| tool == "echo"))
        })
        .await;
    }
    welt.warte_auf("die alte Fassung ist gelöscht", |welt| {
        !welt.programm_pfad(&welt.programm(&alt)).exists()
    })
    .await;

    // Verliert nur einer seinen Eintrag, bleibt das Programm für den anderen.
    welt.anstossen_mit_id("basis", &["devops"]).await;
    welt.warte_auf("der zweite Eintrag ist weg", |welt| {
        welt.sicht(&zweiter).is_none()
    })
    .await;
    assert!(welt.programm_pfad(&welt.programm(&neu)).is_file());
    welt.warte_auf_laeuft(&erster).await;

    welt.kern.beenden().await;
}

/// Der Server hat das Programm (kurz) nicht und das Gerät auch nicht: die
/// Karte sagt es. Kommt es später dazu, startet der Eintrag **von selbst** –
/// ohne Neustart des Clients. (Hat das Gerät noch eine Fassung, bleibt sie:
/// `ein_leerer_tools_ordner_auf_dem_server_loescht_nichts`.)
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_spaeter_bereitgelegtes_programm_startet_von_selbst() {
    let inhalt = attrappe("demo");
    let welt = Welt::neu(&inhalt).await;
    let id = EintragId::neu("devops");
    welt.warte_auf_laeuft(&id).await;

    // Erst entziehen (das Gerät löscht das Programm), dann ohne Programm auf
    // dem Server wieder zuweisen.
    welt.entziehen().await;
    welt.warte_auf("das Programm ist gelöscht", |welt| {
        !welt.programm_pfad(&welt.programm(&inhalt)).exists()
    })
    .await;
    welt.ablage_leeren();
    welt.anstossen().await;
    welt.warte_auf("der Eintrag läuft nicht mehr", |welt| {
        welt.sicht(&id)
            .is_some_and(|sicht| !matches!(sicht.zustand, EintragZustand::Laeuft { .. }))
            && !welt.programm_pfad(&welt.programm(&inhalt)).exists()
    })
    .await;
    // Der Zustand ist zur Ruhe gekommen (kein Versuch mehr unterwegs).
    tokio::time::sleep(Duration::from_millis(300)).await;

    welt.ablegen(&inhalt);
    welt.anstossen().await;
    let laeuft = welt.warte_auf_laeuft(&id).await;
    assert!(laeuft.tools.iter().any(|tool| tool == "lesen"));
    welt.kern.beenden().await;
}

/// Entzug: das Programm wird gelöscht, die Konfiguration bleibt. Zurück in der
/// Gruppe läuft es ohne neue Angaben wieder.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn entzug_loescht_das_programm_und_behaelt_die_konfiguration() {
    let inhalt = attrappe("demo");
    let welt = Welt::neu(&inhalt).await;
    let id = EintragId::neu("devops");
    welt.warte_auf_laeuft(&id).await;
    let programm = welt.programm(&inhalt);
    assert!(welt.programm_pfad(&programm).is_file());
    // Die Daten des Werkzeugs (Anmeldungen, Schlüssel) liegen unter
    // `data/<eintrag_id>` – neben dem Profil, nicht darin.
    let daten = welt.ordner.join("data").join("devops");
    std::fs::create_dir_all(&daten).expect("Datenordner");
    std::fs::write(daten.join("anmeldung.json"), b"{}").expect("Daten");

    welt.entziehen().await;
    // Das Gerät verliert den Eintrag; das Programm **und** die Daten
    // verschwinden.
    welt.warte_auf("das Programm ist gelöscht", |welt| {
        !welt.programm_pfad(&programm).exists()
    })
    .await;
    welt.warte_auf("die Daten des Werkzeugs sind gelöscht", |_| {
        !daten.exists()
    })
    .await;
    welt.warte_auf("der Eintrag ist aus dem Soll", |welt| {
        welt.sicht(&id).is_none()
    })
    .await;

    // Zurück in die Gruppe: dasselbe Gerät, keine neuen Angaben, es läuft.
    welt.anstossen().await;
    let laeuft = welt.warte_auf_laeuft(&id).await;
    assert!(laeuft.tools.iter().any(|tool| tool == "lesen"));

    welt.kern.beenden().await;
}

/// Ein schiefgegangener Deploy (Tools-Ordner auf dem Server leer) löscht auf
/// dem Gerät nichts: der Eintrag ist weiter zugewiesen, also bleibt die
/// bisherige Fassung liegen und läuft weiter. Kommt das Programm zurück, gibt
/// es nichts nachzuladen.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_leerer_tools_ordner_auf_dem_server_loescht_nichts() {
    let inhalt = attrappe("demo");
    let welt = Welt::neu(&inhalt).await;
    let id = EintragId::neu("devops");
    welt.warte_auf_laeuft(&id).await;
    let programm = welt.programm(&inhalt);
    assert!(welt.programm_pfad(&programm).is_file());

    // Der Server hat keine Programme mehr; zugleich kommt ein zweiter Eintrag
    // dazu – an ihm sieht der Test, dass das neue Soll angekommen ist.
    welt.ablage_leeren();
    welt.eintrag_anlegen("fremd", "gibtsnicht-4711").await;
    welt.anstossen_mit_id("basis", &["devops", "fremd"]).await;
    welt.anstossen().await;
    welt.warte_auf("das neue Soll ist angekommen", |welt| {
        welt.sicht(&EintragId::neu("fremd")).is_some()
    })
    .await;

    // Etwas Zeit für ein (falsches) Löschen und Stoppen.
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(
        welt.programm_pfad(&programm).is_file(),
        "das Programm muss bleiben, solange der Eintrag zugewiesen ist"
    );
    let sicht = welt.sicht(&id).expect("Eintrag");
    assert!(
        matches!(sicht.zustand, EintragZustand::Laeuft { .. }),
        "läuft weiter: {:?}",
        sicht.zustand
    );

    // Der Server hat es wieder: dieselbe Fassung, nichts zu tun, es läuft.
    welt.ablegen(&inhalt);
    welt.anstossen_mit_id("basis", &["devops"]).await;
    welt.warte_auf("der zweite Eintrag ist weg", |welt| {
        welt.sicht(&EintragId::neu("fremd")).is_none()
    })
    .await;
    let laeuft = welt.warte_auf_laeuft(&id).await;
    assert!(laeuft.tools.iter().any(|tool| tool == "lesen"));
    assert!(welt.programm_pfad(&programm).is_file());

    welt.kern.beenden().await;
}

/// Ein Programm, das der Server für dieses System nicht hat, ist kein Fehler:
/// die Karte sagt „Für dieses System gibt es das Tool nicht.“ Ein fremdes
/// Programm, das hier fehlt, wird weiter als „nicht installiert“ gemeldet.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_programm_ohne_system_und_ein_fremdes_programm() {
    let inhalt = attrappe("demo");
    let welt = Welt::neu(&inhalt).await;
    // Ein zweiter Eintrag, den der Server nicht verteilt.
    welt.einrichten("fremd", "gibtsnicht-4711").await;
    welt.anstossen_mit_id("basis", &["devops", "fremd"]).await;

    let verteilt = EintragId::neu("devops");
    welt.warte_auf_laeuft(&verteilt).await;

    // Ein Eintrag, dessen Programm es für dieses System nicht gibt: der
    // Eintrag nennt ein Programm, das der Server nicht hat.
    welt.einrichten("ohne", "quiver-gibtsnicht").await;
    welt.anstossen_mit_id("basis", &["devops", "ohne", "fremd"])
        .await;
    welt.warte_auf("„für dieses System gibt es das nicht“", |welt| {
        welt.sicht(&EintragId::neu("ohne"))
            .is_some_and(|sicht| sicht.nicht_fuer_system)
    })
    .await;
    let ohne = welt.sicht(&EintragId::neu("ohne")).expect("Eintrag");
    assert_eq!(ohne.nicht_installiert, None);
    assert!(
        !matches!(ohne.zustand, EintragZustand::Laeuft { .. }),
        "startet nicht: {:?}",
        ohne.zustand
    );

    welt.warte_auf("das fremde Programm fehlt", |welt| {
        welt.sicht(&EintragId::neu("fremd"))
            .is_some_and(|sicht| sicht.nicht_installiert.is_some())
    })
    .await;

    welt.kern.beenden().await;
}

// ------------------------------------------------------- Altbestand: fester Pfad

/// Ein Eintrag mit **festem Pfad** auf ein verteiltes Programm bekommt sein
/// Programm vom Server (Aufgabe 37): es zählt der Name, nicht der Pfad – auch
/// bei einem Pfad eines anderen Rechners und auch mit `C:\…\…​.exe`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_altbestand_mit_festem_pfad_bekommt_das_programm_vom_server() {
    let inhalt = attrappe("demo");
    let welt = Welt::neu(&inhalt).await;
    let id = EintragId::neu("devops");
    welt.warte_auf_laeuft(&id).await;

    // Der Eintrag steht noch mit dem Pfad einer Entwicklermaschine da.
    welt.einrichten("devops", "/pfad/auf/anderem/rechner/quiver-devops")
        .await;
    welt.anstossen().await;
    let laeuft = welt.warte_auf_laeuft(&id).await;
    assert!(
        laeuft.tools.iter().any(|tool| tool == "lesen"),
        "das Programm kommt vom Server: {:?}",
        laeuft.tools
    );
    assert!(!laeuft.nicht_fuer_system);

    // Dasselbe mit einem Windows-Pfad und einem zweiten Eintrag: beide starten
    // dasselbe Programm (ein Programm, mehrere Einträge).
    welt.einrichten("win", r"C:\Programme\quiver-tools\quiver-devops.exe")
        .await;
    welt.anstossen_mit_id("basis", &["devops", "win"]).await;
    let win = EintragId::neu("win");
    let laeuft = welt.warte_auf_laeuft(&win).await;
    assert!(
        laeuft.tools.iter().any(|tool| tool == "lesen"),
        "{:?}",
        laeuft.tools
    );
    assert!(
        !laeuft.nicht_fuer_system,
        "der Windows-Pfad ist kein »gibt es hier nicht«"
    );
    // Beide Einträge laufen mit demselben Programm aus der Ablage im Datenordner.
    let programm = welt.programm(&inhalt);
    assert!(welt.programm_pfad(&programm).is_file());
    welt.kern.beenden().await;
}

/// Führt der Server das Programm **nicht**, läuft ein vorhandener fester Pfad
/// wie bisher: das eigene Programm des Betreibers (Aufgabe 37).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_eigenes_programm_laeuft_am_festen_pfad() {
    let inhalt = attrappe("demo");
    let welt = Welt::neu(&inhalt).await;
    // Ein eigenes Programm, das der Server nicht verteilt.
    let eigen = welt.ordner.join("eigen").join("quiver-eigen");
    std::fs::create_dir_all(eigen.parent().expect("Ordner")).expect("Ordner");
    std::fs::write(&eigen, &inhalt).expect("Programm");
    rechte_setzen(&eigen);

    welt.einrichten("eigen", &eigen.to_string_lossy()).await;
    welt.anstossen().await;
    let id = EintragId::neu("eigen");
    // Ein fremder Befehl startet erst nach einer Bestätigung im Fenster – die
    // Karte zeigt dabei den vollständigen Befehl.
    let hinweis = welt.befehl_bestaetigen(&id).await;
    assert!(
        hinweis.befehl.contains("quiver-eigen"),
        "der vollständige Befehl steht auf der Karte: {}",
        hinweis.befehl
    );
    let laeuft = welt.warte_auf_laeuft(&id).await;
    assert!(
        laeuft.tools.iter().any(|tool| tool == "lesen"),
        "{:?}",
        laeuft.tools
    );
    // Es liegt nichts im Profil: das Programm bleibt, wo es ist.
    assert!(!welt.ordner.join("tools").join("quiver-eigen").exists());
    welt.kern.beenden().await;
}

// ------------------------------------------------- Ordner ohne Architektur

/// Liegt das Programm in `<daten>/tools/<system>/` (ohne Architektur), gilt es
/// für jede Architektur dieses Systems: der Client fragt mit `arch=x64` und
/// bekommt es, statt in ein 400 zu laufen (Aufgabe 37).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_programm_ohne_architektur_gilt_fuer_diese() {
    let inhalt = attrappe("demo");
    let welt = Welt::neu_mit(&inhalt, Ort::NurSystem).await;
    let id = EintragId::neu("devops");
    let laeuft = welt.warte_auf_laeuft(&id).await;
    assert!(
        laeuft.tools.iter().any(|tool| tool == "lesen"),
        "{:?}",
        laeuft.tools
    );
    assert!(!laeuft.nicht_fuer_system);
    let programm = welt.programm(&inhalt);
    assert!(welt.programm_pfad(&programm).is_file());
    welt.kern.beenden().await;
}

// ------------------------------------------------------ zwei Abgleiche zugleich

/// Zwei Abgleiche zugleich (etwa zwei Klicks auf „Tools aktualisieren“) laden
/// dasselbe Programm **einmal**, lassen keine Zwischendatei liegen und starten
/// den Eintrag mit der neuen Fassung (Aufgabe 37).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn zwei_abgleiche_zugleich_laden_das_programm_einmal() {
    let alt = attrappe("demo");
    let welt = Welt::neu(&alt).await;
    let id = EintragId::neu("devops");
    welt.warte_auf_laeuft(&id).await;

    let neu = attrappe("echo");
    welt.ablage_leeren();
    welt.ablegen_fassung(&neu, FASSUNG_NEU);
    welt.anstossen().await;
    // Drei Anfragen, ohne auf die vorige zu warten.
    for _ in 0..3 {
        welt.kern
            .tools_aktualisieren()
            .expect("die Anfrage wird angenommen");
    }

    welt.warte_auf("die neue Fassung läuft", |welt| {
        welt.sicht(&id)
            .is_some_and(|sicht| sicht.tools.iter().any(|tool| tool == "echo"))
    })
    .await;

    // Genau eine Fassung im Profil (die alte fällt nach dem Start weg), und
    // keine Zwischendatei daneben.
    let ordner = welt.ordner.join("tools").join("quiver-devops");
    let namen = |ordner: &Path| -> Vec<String> {
        std::fs::read_dir(ordner)
            .expect("Ordner")
            .flatten()
            .map(|eintrag| eintrag.file_name().to_string_lossy().to_string())
            .collect()
    };
    let neue = welt.programm(&neu);
    welt.warte_auf("nur die neue Fassung liegt im Profil", |_| {
        namen(&ordner) == [neue.sha256.clone()]
    })
    .await;
    assert_eq!(
        namen(&ordner.join(&neue.sha256)),
        [format!("quiver-devops{}", std::env::consts::EXE_SUFFIX)],
        "eine Zwischendatei liegt noch da"
    );
    welt.kern.beenden().await;
}

// --------------------------------------------------- Entzug während des Ladens

/// Der Zugang wird entzogen, **während** das Programm geladen wird: danach
/// liegt nichts im Profil, und der Eintrag ist aus dem Soll (Aufgabe 37).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn entzug_waehrend_des_ladens_laesst_nichts_zurueck() {
    // Ein großes Programm: das Laden dauert lange genug, um dazwischen zu
    // entziehen. Es muss nicht laufen – geprüft wird, was liegen bleibt.
    let inhalt = vec![0u8; 32 * 1024 * 1024];
    let welt = Welt::neu(&inhalt).await;
    let id = EintragId::neu("devops");

    // Warten, bis der Client lädt (die Karte steht noch nicht im Modell, die
    // Anzeige am Kopf schon).
    let frist = Instant::now() + FRIST;
    loop {
        let laedt = matches!(
            welt.kern.modell().borrow().fortschritt,
            quiver_client::Fortschritt::Laedt { .. }
        );
        if laedt {
            break;
        }
        assert!(Instant::now() < frist, "der Client lädt gar nicht");
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    welt.entziehen().await;

    // Der Eintrag verschwindet, das Programm bleibt nicht im Profil.
    welt.warte_auf("der Eintrag ist aus dem Soll", |welt| {
        welt.sicht(&id).is_none()
    })
    .await;
    let programm = welt.programm(&inhalt);
    let ordner = welt.ordner.join("tools").join("quiver-devops");
    welt.warte_auf("das Programm ist gelöscht", |_| !ordner.exists())
        .await;
    assert!(!welt.programm_pfad(&programm).exists());
    let reste: Vec<String> = std::fs::read_dir(welt.ordner.join("tools"))
        .map(|leser| {
            leser
                .flatten()
                .map(|eintrag| eintrag.file_name().to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    assert!(
        !reste.iter().any(|name| name.starts_with(".laden-")),
        "{reste:?}"
    );
    welt.kern.beenden().await;
}

// ------------------------------------------------------ Rechte nach Neustart

/// Nach einem Neustart des Clients sind die Ordner der Ablage 0700 und die
/// Programme ausführbar: das Werkzeug läuft wieder, ohne neu zu laden
/// (Aufgabe 37).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn nach_einem_neustart_laeuft_das_programm_weiter() {
    let inhalt = attrappe("demo");
    let mut welt = Welt::neu(&inhalt).await;
    let id = EintragId::neu("devops");
    welt.warte_auf_laeuft(&id).await;
    let programm = welt.programm(&inhalt);
    let pfad = welt.programm_pfad(&programm);
    assert!(pfad.is_file());

    welt.kern.beenden().await;

    // Was eine alte Fassung hinterlassen hätte: offene Ordner, ein Programm
    // ohne Ausführungsrecht.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for offen in [
            welt.ordner.join("tools"),
            welt.ordner.join("tools").join("quiver-devops"),
            pfad.parent().expect("Ordner").to_path_buf(),
        ] {
            std::fs::set_permissions(&offen, std::fs::Permissions::from_mode(0o755))
                .expect("Rechte");
        }
        std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o644)).expect("Rechte");
    }

    // Neustart auf demselben Profil.
    let tresor = welt.tresor.clone();
    welt.kern = starte_kern(&welt.ordner, tresor, None).await;
    let laeuft = welt.warte_auf_laeuft(&id).await;
    assert!(
        laeuft.tools.iter().any(|tool| tool == "lesen"),
        "{:?}",
        laeuft.tools
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let modus =
            |pfad: &Path| std::fs::metadata(pfad).expect("Datei").permissions().mode() & 0o777;
        assert_eq!(modus(&pfad), 0o700, "das Programm ist wieder ausführbar");
        assert_eq!(
            modus(pfad.parent().expect("Ordner")),
            0o700,
            "der Ordner ist wieder dicht"
        );
    }
    welt.kern.beenden().await;
}
