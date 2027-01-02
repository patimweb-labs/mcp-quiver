// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! „Verbindung testen“ im Client (Aufgabe 42, ausgeführt für
//! `docs/aufgaben/42-verbindungstest.md`).
//!
//! Der Ablauf ist der aus der Aufgabe:
//! 1. Ein Eintrag trägt `connectionTest`; `Kern::verbindung_testen` führt genau
//!    diesen Befehl aus – dasselbe Programm, dieselbe Umgebung, dieselben
//!    `${feld}`-Platzhalter wie beim Start (hier die Attrappe
//!    `quiver-anmelde-attrappe`, Modus `testen`).
//! 2. Getestet werden die Werte **im Formular**, auch wenn sie noch nicht
//!    gespeichert sind; bei Geheimnissen der eingegebene Wert, sonst der
//!    gespeicherte.
//! 3. Bei Einträgen mit mehreren Zugängen enthält die Umgebung **nur** den
//!    geprüften Zugang.
//! 4. Exit 0 → grün mit den ersten drei Zeilen von stdout; sonst rot mit den
//!    ersten drei Zeilen von stderr (ersatzweise stdout) – jeder Geheimwert
//!    im Text ist geschwärzt.
//! 5. Ohne `connectionTest` gibt es keinen Aufruf; ein zweiter Klick während
//!    eines Laufs tut nichts; das Beenden des Clients bricht ihn ab.
//!
//! Kein Test spricht mit einem echten Dienst: die Attrappe ist ein Programm
//! aus diesem Kasten, der Server läuft auf Loopback.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use quiver_client::verbindungstest::{TestZustand, Testformular, GESCHWAERZT};
use quiver_client::{EintragSicht, Kern, KernKonfig, SpeicherTresor};
use quiver_domain::{
    Eintrag, EintragId, Feld, Gruppe, GruppeId, Herkunft, Laufzeit, Mehrfach, Quelle, Satz,
    SatzEintrag, SatzId, Wert, Werte,
};
use quiver_protocol::EintragZustand;
use quiver_server::{app, Konfig};
use serde_json::{json, Value};

#[path = "gemeinsam.rs"]
mod gemeinsam;

/// Wie lange auf einen Zustand gewartet wird.
const FRIST: Duration = Duration::from_secs(10);

// ------------------------------------------------------------------ Gerüst

struct Pruefung {
    ordner: PathBuf,
    /// `http://127.0.0.1:<port>`
    basis: String,
    /// Sitzungscookie der Verwaltung.
    cookie: String,
    kern: Kern,
    http: reqwest::Client,
    /// Wohin der Demo-Server jede Zeile schreibt.
    protokoll: PathBuf,
    /// Der Zustand der Anmelde-Attrappe.
    ablage: PathBuf,
}

impl Pruefung {
    async fn neu() -> Self {
        static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
        let nummer = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        let stempel = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("Systemzeit nach 1970")
            .as_nanos();
        let ordner = std::env::temp_dir().join(format!(
            "quiver-client-verbindungstest-{}-{nummer}-{stempel}",
            std::process::id()
        ));
        let daten = ordner.join("server");
        std::fs::create_dir_all(&daten).expect("Ordner");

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
            profil: ordner.join("profil"),
            datenorte: quiver_client::Datenorte::unter(&ordner),
            mcp_adresse: SocketAddr::from(([127, 0, 0, 1], 0)),
            tresor: std::sync::Arc::new(SpeicherTresor::neu()),
            browser: std::sync::Arc::new(quiver_client::SystemBrowser),
            vorgaben: quiver_client::Vorgaben::default(),
            freigabe_basis: None,
            umzug_quelle: None,
            aufstellung: quiver_client::update::Aufstellung::nicht_tauschen(),
        })
        .await
        .expect("Kern startet");

        Self {
            protokoll: ordner.join("protokoll.log"),
            ablage: ordner.join("anmeldung.stand"),
            ordner,
            basis,
            cookie,
            kern,
            http,
        }
    }

    async fn admin(&self, methode: &str, pfad: &str, rumpf: Option<Value>) -> Value {
        let mut anfrage = self
            .http
            .request(
                methode.parse().expect("Methode"),
                format!("{}/api/v1{pfad}", self.basis),
            )
            .header("cookie", &self.cookie)
            .header("origin", &self.basis)
            .header("x-quiver", "1")
            .header("content-type", "application/json");
        if let Some(rumpf) = rumpf {
            anfrage = anfrage.body(serde_json::to_vec(&rumpf).expect("JSON"));
        }
        let antwort = anfrage.send().await.expect("Server erreichbar");
        let status = antwort.status();
        let text = antwort.text().await.expect("Rumpf");
        assert!(status.is_success(), "Admin {pfad}: {status} {text}");
        if text.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&text).expect("Antwort ist JSON")
        }
    }

    /// Die Pflichtangaben des Eintrags hinterlegen (host + Geheimnis).
    async fn werte_hinterlegen(&self, id: &EintragId) {
        self.kern
            .werte_setzen(
                id,
                werte(&[("host", "alt.example.test")]),
                werte(&[("passwort", "geheim-1234")]),
            )
            .await
            .expect("Werte gesetzt");
    }

    async fn put(&self, pfad: &str, wert: &impl serde::Serialize) {
        self.admin("PUT", pfad, Some(json!(wert))).await;
    }

    /// Den Eintrag einbinden: Admin-Daten setzen, Code holen, Gerät anmelden.
    async fn einbinden(&self, eintrag: Eintrag) {
        self.put(&format!("/admin/eintraege/{}", eintrag.id), &eintrag)
            .await;
        self.put(
            "/admin/saetze/basis",
            &Satz {
                id: SatzId::neu("basis"),
                titel: "Basis".into(),
                prioritaet: 0,
                eintraege: vec![SatzEintrag {
                    eintrag: eintrag.id.clone(),
                    werte: quiver_domain::werte_aus_strings([(
                        "ABLAGE".to_string(),
                        self.ablage.to_string_lossy().to_string(),
                    )]),
                    fest: Default::default(),
                }],
            },
        )
        .await;
        self.put(
            "/admin/gruppen/team",
            &Gruppe {
                id: GruppeId::neu("team"),
                titel: "Team".into(),
                saetze: vec![SatzId::neu("basis")],
                entra: Vec::new(),
                rolle: None,
            },
        )
        .await;
        let code = self
            .admin(
                "POST",
                "/admin/codes",
                Some(json!({ "gruppen": ["team"], "minuten": 60 })),
            )
            .await;
        let code = code["code"].as_str().expect("Code").to_string();
        self.kern
            .einbinden(&self.basis, &code, "Testrechner")
            .await
            .expect("Einbinden klappt");
    }

    /// Warten, bis der Eintrag im Modell steht (der Abgleich ist durch).
    async fn warte_auf_eintrag(&self, id: &EintragId) -> EintragSicht {
        let frist = Instant::now() + FRIST;
        loop {
            let stand = self.kern.modell().borrow().clone();
            if let Some(sicht) = stand.eintraege.iter().find(|eintrag| &eintrag.id == id) {
                return sicht.clone();
            }
            assert!(
                Instant::now() < frist,
                "der Eintrag kommt nicht: {:?}",
                stand.eintraege
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// Warten, bis der Test des Eintrags (oder eines Zugangs) einen Zustand hat,
    /// der nicht mehr „läuft“ ist.
    async fn warte_auf_ergebnis(&self, id: &EintragId, zugang: Option<&str>) -> TestZustand {
        let frist = Instant::now() + FRIST;
        loop {
            let stand = self.kern.modell().borrow().clone();
            let test = stand
                .eintraege
                .iter()
                .find(|eintrag| &eintrag.id == id)
                .and_then(|eintrag| eintrag.verbindungstest.clone())
                .and_then(|test| match zugang {
                    Some(name) => test.zugang(name).cloned(),
                    None => test.eintrag.clone(),
                });
            if let Some(zustand) = test.filter(|zustand| !zustand.ist_laeuft()) {
                return zustand;
            }
            assert!(
                !frist.saturating_duration_since(Instant::now()).is_zero(),
                "kein Ergebnis"
            );
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }
}

impl Drop for Pruefung {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.ordner);
    }
}

// --------------------------------------------------------------- Testdaten

fn demo_bin() -> String {
    env!("CARGO_BIN_EXE_quiver-demo-mcp").to_string()
}

fn attrappe_bin() -> String {
    env!("CARGO_BIN_EXE_quiver-anmelde-attrappe").to_string()
}

fn feld(name: &str, quelle: Quelle) -> Feld {
    Feld {
        name: name.into(),
        beschreibung: format!("Beschreibung {name}"),
        quelle,
        pflicht: true,
        standard: None,
        link: None,
        ..Default::default()
    }
}

fn wert(text: &str) -> Wert {
    Wert::Text(text.to_string())
}

fn werte(paare: &[(&str, &str)]) -> Werte {
    paare
        .iter()
        .map(|(name, inhalt)| ((*name).to_string(), wert(inhalt)))
        .collect()
}

/// Ein Eintrag mit `connectionTest`: **ein** Programm startet den MCP-Server
/// (`mcp`) und prüft die Verbindung (`testen …`). Alle Befehle bekommen
/// dieselbe Umgebung, die Werte kommen aus `${feld}`.
fn eintrag(p: &Pruefung, id: &str, testen: Vec<String>, felder: Vec<Feld>) -> Eintrag {
    let eintrag = Eintrag {
        id: EintragId::neu(id),
        version: "1.0.0".into(),
        titel: "ABAP".into(),
        beschreibung: "Systeme prüfen.".into(),
        herkunft: Herkunft::Eigen,
        laufzeit: Laufzeit::Stdio {
            befehl: attrappe_bin(),
            argumente: vec!["mcp".to_string()],
            umgebung: quiver_domain::werte_aus_strings([
                ("QUIVER_MOCK_MCP".to_string(), demo_bin()),
                (
                    "QUIVER_DEMO_TOOLS".to_string(),
                    "lesen=Liest eine Seite".to_string(),
                ),
                (
                    "QUIVER_DEMO_LOG".to_string(),
                    p.protokoll.to_string_lossy().to_string(),
                ),
                ("QUIVER_MOCK_FILE".to_string(), "${ABLAGE}".to_string()),
                ("QUIVER_MOCK_HOST".to_string(), "${host}".to_string()),
                (
                    "QUIVER_MOCK_PASSWORT".to_string(),
                    "${passwort}".to_string(),
                ),
            ]),
        },
        felder,
        aktiv: true,
        anmeldung: None,
        einrichtung: None,
        mehrfach: None,
        verbindungstest: testen,
    };
    gemeinsam::eintrag_bestaetigen(&p.ordner.join("profil"), &eintrag);
    eintrag
}

fn ohne_test(p: &Pruefung, id: &str) -> Eintrag {
    let mut eintrag = eintrag(
        p,
        id,
        Vec::new(),
        vec![
            feld("host", Quelle::Client),
            feld("passwort", Quelle::Geheim),
        ],
    );
    eintrag.verbindungstest = Vec::new();
    eintrag
}

// ------------------------------------------------------------------ Die Tests

/// Ohne `connectionTest` gibt es keinen Aufruf – nur einen Fehler.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ohne_befehl_wird_nichts_getestet() {
    let p = Pruefung::neu().await;
    let id = EintragId::neu("abap");
    p.einbinden(ohne_test(&p, "abap")).await;
    let sicht = p.warte_auf_eintrag(&id).await;
    assert!(
        sicht.verbindungstest.is_none(),
        "ohne connectionTest gibt es keinen Knopf: {sicht:?}"
    );

    let fehler = p
        .kern
        .verbindung_testen(&id, Testformular::gespeichert())
        .await
        .expect_err("ohne Befehl kein Test");
    assert!(
        fehler.to_string().contains("keinen Verbindungstest"),
        "{fehler}"
    );
    assert!(
        p.kern
            .modell()
            .borrow()
            .eintraege
            .iter()
            .find(|eintrag| eintrag.id == id)
            .expect("der Eintrag steht im Modell")
            .verbindungstest
            .is_none(),
        "und kein Zustand im Modell"
    );
    p.kern.beenden().await;
}

/// Exit 0 → grün mit den ersten drei Zeilen von stdout; Formularwerte statt
/// gespeicherter, Geheimwerte geschwärzt.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn der_test_nimmt_die_werte_aus_dem_formular_und_schwaerzt_geheimnisse() {
    let p = Pruefung::neu().await;
    let id = EintragId::neu("abap");
    p.einbinden(eintrag(
        &p,
        "abap",
        vec!["testen".into(), "felder".into()],
        vec![
            feld("host", Quelle::Client),
            feld("passwort", Quelle::Geheim),
        ],
    ))
    .await;
    let sicht = p.warte_auf_eintrag(&id).await;
    assert!(
        sicht.verbindungstest.is_some(),
        "mit connectionTest gibt es den Knopf"
    );

    // Gespeichert: der alte Host und ein Geheimnis.
    p.kern
        .werte_setzen(
            &id,
            werte(&[("host", "alt.example.test")]),
            werte(&[("passwort", "geheim-1234")]),
        )
        .await
        .expect("Werte gesetzt");

    // Getestet wird der Host aus dem Formular; das Geheimnis bleibt leer und
    // gilt aus dem Tresor.
    p.kern
        .verbindung_testen(
            &id,
            Testformular::eintrag(werte(&[("host", "neu.example.test")]), Werte::new()),
        )
        .await
        .expect("Test läuft durch");
    let ergebnis = p.warte_auf_ergebnis(&id, None).await;
    assert_eq!(
        ergebnis,
        TestZustand::Ok {
            text: format!("Verbindung in Ordnung\nhost=neu.example.test\npasswort={GESCHWAERZT}")
        },
        "der Formularwert gilt, das gespeicherte Geheimnis auch – geschwärzt"
    );

    // Ein eingegebenes Geheimnis gilt ebenfalls (und wird geschwärzt).
    p.kern
        .verbindung_testen(
            &id,
            Testformular::eintrag(
                werte(&[("host", "neu.example.test")]),
                werte(&[("passwort", "neu-5678")]),
            ),
        )
        .await
        .expect("Test läuft durch");
    let ergebnis = p.warte_auf_ergebnis(&id, None).await;
    assert_eq!(
        ergebnis,
        TestZustand::Ok {
            text: format!("Verbindung in Ordnung\nhost=neu.example.test\npasswort={GESCHWAERZT}")
        }
    );
    // Und der eingegebene Wert steht nirgends im Text.
    assert!(!ergebnis.text().contains("neu-5678"), "{}", ergebnis.text());

    // Eine geänderte Angabe macht das Ergebnis ungültig.
    p.kern
        .werte_setzen(
            &id,
            werte(&[("host", "dritter.example.test")]),
            Werte::new(),
        )
        .await
        .expect("Werte gesetzt");
    tokio::time::sleep(Duration::from_millis(50)).await;
    let sicht = p.warte_auf_eintrag(&id).await;
    assert!(
        sicht
            .verbindungstest
            .expect("der Knopf bleibt")
            .eintrag
            .is_none(),
        "nach einer Änderung ist das Ergebnis weg"
    );

    p.kern.beenden().await;
}

/// Exit ungleich 0 → rot mit den ersten drei Zeilen von stderr – und ohne
/// stderr mit stdout.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_fehler_zeigt_drei_zeilen_stderr_und_sonst_stdout() {
    let p = Pruefung::neu().await;
    let id = EintragId::neu("abap");
    p.einbinden(eintrag(
        &p,
        "abap",
        vec!["testen".into(), "fehler".into()],
        vec![
            feld("host", Quelle::Client),
            feld("passwort", Quelle::Geheim),
        ],
    ))
    .await;
    p.warte_auf_eintrag(&id).await;
    p.kern
        .werte_setzen(
            &id,
            werte(&[("host", "alt.example.test")]),
            werte(&[("passwort", "geheim-1234")]),
        )
        .await
        .expect("Werte gesetzt");

    p.kern
        .verbindung_testen(&id, Testformular::gespeichert())
        .await
        .expect("Test läuft durch");
    let ergebnis = p.warte_auf_ergebnis(&id, None).await;
    assert_eq!(
        ergebnis,
        TestZustand::Fehler {
            text: "Anmeldung abgelehnt: Zertifikat nicht vertrauenswürdig\nHost: host.example.test\nZeile 3".to_string()
        },
        "drei Zeilen stderr, nicht vier"
    );
    p.kern.beenden().await;
}

/// Ein Fehler ohne stderr: die Meldung kommt aus stdout.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ohne_stderr_gilt_stdout() {
    let p = Pruefung::neu().await;
    let id = EintragId::neu("abap");
    p.einbinden(eintrag(
        &p,
        "abap",
        vec!["testen".into(), "still".into()],
        vec![
            feld("host", Quelle::Client),
            feld("passwort", Quelle::Geheim),
        ],
    ))
    .await;
    p.warte_auf_eintrag(&id).await;
    p.werte_hinterlegen(&id).await;
    p.kern
        .verbindung_testen(&id, Testformular::gespeichert())
        .await
        .expect("Test läuft durch");
    assert_eq!(
        p.warte_auf_ergebnis(&id, None).await,
        TestZustand::Fehler {
            text: "Der Benutzer ist unbekannt".to_string()
        }
    );
    p.kern.beenden().await;
}

/// Ein Test, der hängt, blockiert das Fenster nicht – und das Beenden des
/// Clients räumt ihn ab, statt einen Kindprozess stehen zu lassen.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_haengender_test_wird_beim_beenden_abgebrochen() {
    let p = Pruefung::neu().await;
    let id = EintragId::neu("abap");
    p.einbinden(eintrag(
        &p,
        "abap",
        vec!["testen".into(), "wartet".into(), "60000".into()],
        vec![
            feld("host", Quelle::Client),
            feld("passwort", Quelle::Geheim),
        ],
    ))
    .await;
    p.warte_auf_eintrag(&id).await;
    p.werte_hinterlegen(&id).await;

    let kern = p.kern.clone();
    let lauf = tokio::spawn({
        let id = id.clone();
        async move {
            kern.verbindung_testen(&id, Testformular::gespeichert())
                .await
        }
    });
    // Der Test läuft: das Modell sagt „läuft“ (Drehsymbol im Fenster).
    let frist = Instant::now() + FRIST;
    loop {
        let stand = p.kern.modell().borrow().clone();
        let zustand = stand
            .eintraege
            .iter()
            .find(|eintrag| eintrag.id == id)
            .and_then(|eintrag| eintrag.verbindungstest.clone())
            .and_then(|test| test.eintrag);
        if zustand.is_some_and(|zustand| zustand.ist_laeuft()) {
            break;
        }
        assert!(Instant::now() < frist, "der Test startet nicht");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    p.kern.beenden().await;
    lauf.await.expect("Aufgabe läuft").expect("kein Fehler");
    let ergebnis = p.warte_auf_ergebnis(&id, None).await;
    assert!(
        matches!(&ergebnis, TestZustand::Fehler { text } if text.contains("abgebrochen")),
        "der Abbruch ist ein Fehler mit Text: {ergebnis:?}"
    );
}

/// Ein Eintrag mit mehreren Zugängen: die Umgebung enthält **nur** den
/// geprüften Zugang, und dessen Formularwerte gelten.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bei_mehreren_zugaengen_wird_nur_der_gepruefte_getestet() {
    let p = Pruefung::neu().await;
    let id = EintragId::neu("abap");
    let mut eintrag = eintrag(
        &p,
        "abap",
        vec!["testen".into(), "werte".into()],
        Vec::new(),
    );
    eintrag.mehrfach = Some(Mehrfach {
        titel: "Systeme".into(),
        einzahl: "System".into(),
        felder: vec![
            feld("host", Quelle::Client),
            feld("passwort", Quelle::Geheim),
        ],
    });
    gemeinsam::eintrag_bestaetigen(&p.ordner.join("profil"), &eintrag);
    p.einbinden(eintrag).await;
    p.warte_auf_eintrag(&id).await;

    // Zwei gespeicherte Zugänge: nur der geprüfte darf im Test auftauchen.
    for (name, host, passwort) in [
        ("soll", "soll.example.test", "geheim-soll"),
        ("darf-nicht", "anderer.example.test", "geheim-anderer"),
    ] {
        p.kern
            .zugang_speichern(
                &id,
                name,
                werte(&[("host", host)]),
                werte(&[("passwort", passwort)]),
            )
            .await
            .expect("Zugang gespeichert");
    }

    // Getestet wird „soll“ mit dem Host aus dem Formular und dem gespeicherten
    // Geheimnis (leeres Feld heißt „unverändert“).
    p.kern
        .verbindung_testen(
            &id,
            Testformular::zugang(
                "soll",
                werte(&[("host", "formular.example.test")]),
                Werte::new(),
            ),
        )
        .await
        .expect("Test läuft durch");
    let ergebnis = p.warte_auf_ergebnis(&id, Some("soll")).await;
    assert_eq!(
        ergebnis,
        TestZustand::Ok {
            text: format!(
                "Verbindung in Ordnung\nAngemeldet als soll (host=formular.example.test)\nPasswort={GESCHWAERZT}"
            )
        },
        "nur der geprüfte Zugang, mit den Formularwerten"
    );
    assert!(
        !ergebnis.text().contains("darf-nicht"),
        "{}",
        ergebnis.text()
    );
    assert!(
        !ergebnis.text().contains("geheim-soll"),
        "{}",
        ergebnis.text()
    );

    p.kern.beenden().await;
}

/// Ein Test für den Eintrag selbst (kein Zugang): die Umgebung enthält **alle**
/// gespeicherten Zugänge – wie beim Start.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ohne_zugang_gehen_alle_gespeicherten_zugaenge_mit() {
    let p = Pruefung::neu().await;
    let id = EintragId::neu("abap");
    let mut eintrag = eintrag(&p, "abap", vec!["testen".into()], Vec::new());
    eintrag.mehrfach = Some(Mehrfach {
        titel: "Systeme".into(),
        einzahl: "System".into(),
        felder: vec![
            feld("host", Quelle::Client),
            feld("passwort", Quelle::Geheim),
        ],
    });
    gemeinsam::eintrag_bestaetigen(&p.ordner.join("profil"), &eintrag);
    p.einbinden(eintrag).await;
    p.warte_auf_eintrag(&id).await;
    for (name, host) in [
        ("erste", "erste.example.test"),
        ("zweite", "zweite.example.test"),
    ] {
        p.kern
            .zugang_speichern(
                &id,
                name,
                werte(&[("host", host)]),
                werte(&[("passwort", "geheim-1234")]),
            )
            .await
            .expect("Zugang gespeichert");
    }

    p.kern
        .verbindung_testen(&id, Testformular::gespeichert())
        .await
        .expect("Test läuft durch");
    let ergebnis = p.warte_auf_ergebnis(&id, None).await;
    assert_eq!(
        ergebnis,
        TestZustand::Ok {
            text: "Verbindung in Ordnung\nZugänge: 2\nerste, zweite".to_string()
        }
    );
    p.kern.beenden().await;
}

/// Höchstens ein Test je Eintrag und Zugang: ein zweiter Klick tut nichts.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_zweiter_klick_waehrend_des_tests_tut_nichts() {
    let p = Pruefung::neu().await;
    let id = EintragId::neu("abap");
    p.einbinden(eintrag(
        &p,
        "abap",
        vec!["testen".into(), "wartet".into(), "300".into()],
        vec![
            feld("host", Quelle::Client),
            feld("passwort", Quelle::Geheim),
        ],
    ))
    .await;
    p.warte_auf_eintrag(&id).await;
    p.werte_hinterlegen(&id).await;

    let kern = p.kern.clone();
    let lauf = tokio::spawn({
        let id = id.clone();
        async move {
            kern.verbindung_testen(&id, Testformular::gespeichert())
                .await
        }
    });
    // Der zweite Klick kommt sofort zurück, ohne einen zweiten Lauf zu starten.
    p.kern
        .verbindung_testen(&id, Testformular::gespeichert())
        .await
        .expect("der zweite Klick ist kein Fehler");
    lauf.await.expect("Aufgabe läuft").expect("Test fertig");
    assert_eq!(
        p.warte_auf_ergebnis(&id, None).await,
        TestZustand::Ok {
            text: "gewartet".to_string()
        }
    );
    p.kern.beenden().await;
}

/// Das Modell nennt den Test nur, wo er angeboten wird – und nie für einen
/// abgeschalteten Eintrag.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_abgeschalteter_eintrag_bietet_keinen_test_an() {
    let p = Pruefung::neu().await;
    let id = EintragId::neu("abap");
    p.einbinden(eintrag(
        &p,
        "abap",
        vec!["testen".into()],
        vec![
            feld("host", Quelle::Client),
            feld("passwort", Quelle::Geheim),
        ],
    ))
    .await;
    p.warte_auf_eintrag(&id).await;
    p.kern
        .eintrag_schalten(&id, false)
        .await
        .expect("abgeschaltet");
    let sicht = p.warte_auf_eintrag(&id).await;
    assert_eq!(sicht.zustand, EintragZustand::AmGeraetAus);
    assert!(
        sicht.verbindungstest.is_none(),
        "abgeschaltet heißt: kein Knopf ({sicht:?})"
    );
    p.kern.beenden().await;
}
