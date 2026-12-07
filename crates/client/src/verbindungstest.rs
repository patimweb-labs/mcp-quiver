// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! „Verbindung testen“ (Aufgabe 42).
//!
//! Wer im Fenster einen Zugang einträgt (ein ABAP-System, eine
//! DevOps-Organisation, eine Confluence-Site …), soll **sofort** sehen, ob
//! Adresse, Zertifikat, Benutzer und Passwort stimmen – ohne einen Agenten zu
//! fragen. Der Befehl steht in [`quiver_domain::Eintrag::verbindungstest`]: eine
//! Argumentliste für **dasselbe** Programm mit **derselben** Umgebung und
//! denselben `${feld}`-Ersetzungen wie die Laufzeit (wie Anmeldung und
//! Einrichtung, siehe [`crate::anmeldung::befehl_aus_liste`]).
//!
//! Drei Dinge sind hier eigen:
//!
//! - Getestet werden die **Werte im Formular**, auch wenn sie noch nicht
//!   gespeichert sind (bei Geheimnissen: der eingegebene Wert, sonst der
//!   gespeicherte).
//! - Bei Einträgen mit **mehreren Zugängen** enthält die Umgebung nur den
//!   geprüften Zugang – sonst meldete das Tool jeden anderen Zugang mit.
//! - Exit 0 heißt „die Verbindung steht“ (erste drei Zeilen von stdout), alles
//!   andere ist ein Fehler (erste drei Zeilen von stderr, ersatzweise stdout).
//!   Vorher wird **jeder Wert eines geheimen Felds** im Text durch `••••`
//!   ersetzt – ein Netz, denn die Tools geben nichts davon aus.
//!
//! Nichts davon geht an den Server, und der Test steht im lokalen Protokoll wie
//! ein Einrichtungsbefehl (ohne Werte).

use serde::{Deserialize, Serialize};

use quiver_domain::{EintragId, Mehrfach, Quelle, SollEintrag, Wert, Werte, MEHRFACH_UMGEBUNG};

use crate::anmeldung::{befehl_aus_liste, befehl_laufen, Ausgang, Befehl};
use crate::hilfen::Abbruch;
use crate::Innen;

/// So lange darf ein Verbindungstest höchstens dauern. Dreißig Sekunden: eine
/// Anmeldung gegen einen erreichbaren Dienst, kein Browser-Ablauf.
pub const TEST_FRIST: std::time::Duration = std::time::Duration::from_secs(30);

/// So viele Zeilen der Ausgabe zeigt das Fenster.
pub const ZEILEN: usize = 3;

/// Was im Text statt eines Geheimwerts steht.
pub const GESCHWAERZT: &str = "••••";

/// Wie es um den Verbindungstest eines Eintrags steht. Nur für das Fenster;
/// der Server bekommt ihn nie zu sehen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "kebab-case")]
pub enum TestZustand {
    /// Der Befehl läuft gerade. Das Fenster zeigt ein Drehsymbol statt des
    /// Knopfs.
    Laeuft,
    /// Exit 0: die Verbindung steht. `text` sind die ersten drei Zeilen von
    /// stdout, geschwärzt.
    Ok { text: String },
    /// Alles andere: die ersten drei Zeilen von stderr (ersatzweise stdout),
    /// geschwärzt.
    Fehler { text: String },
}

impl TestZustand {
    /// Läuft der Test gerade? Dann tut ein zweiter Klick nichts.
    pub fn ist_laeuft(&self) -> bool {
        matches!(self, TestZustand::Laeuft)
    }

    /// Der Text, der unter der Zeile steht (leer, solange er läuft).
    pub fn text(&self) -> &str {
        match self {
            TestZustand::Laeuft => "",
            TestZustand::Ok { text } | TestZustand::Fehler { text } => text,
        }
    }
}

/// Der Verbindungstest eines Eintrags, wie ihn das Fenster sieht: was zuletzt
/// herauskam, für den Eintrag selbst und je Zugang.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verbindungstest {
    /// Der Test des Eintrags selbst (Einträge ohne Zugangsliste, Einträge mit
    /// eigenen Feldern).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eintrag: Option<TestZustand>,
    /// Der Test je Zugang, nach dem Namen des Zugangs.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub zugaenge: std::collections::BTreeMap<String, TestZustand>,
}

impl Verbindungstest {
    /// Der Test eines Zugangs, falls es einen gibt.
    pub fn zugang(&self, name: &str) -> Option<&TestZustand> {
        self.zugaenge.get(name)
    }
}

/// Die Werte, mit denen ein Verbindungstest läuft: das Formular, nicht der
/// gespeicherte Stand.
///
/// `zugang: None` heißt: der Eintrag selbst wird geprüft (Einträge ohne
/// Zugangsliste). `Some(name)` heißt: genau dieser Zugang – ein noch nicht
/// gespeicherter Zugang hat einen leeren Namen, dann steht er im Fenster unter
/// der Zeile „neu“.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Testformular {
    /// Name des geprüften Zugangs; `None` heißt: der Eintrag ohne Zugangsliste.
    pub zugang: Option<String>,
    /// Die nicht-geheimen Werte aus dem Formular (Client-Felder).
    pub lokal: Werte,
    /// Die im Formular **eingegebenen** Geheimwerte. Ein leerer Wert heißt
    /// „unverändert“ – dann gilt der gespeicherte.
    pub geheim: Werte,
}

impl Testformular {
    /// Nur die gespeicherten Werte prüfen (kein Formular offen).
    pub fn gespeichert() -> Self {
        Self::default()
    }

    /// Den Eintrag selbst mit diesen Formularwerten prüfen.
    pub fn eintrag(lokal: Werte, geheim: Werte) -> Self {
        Self {
            zugang: None,
            lokal,
            geheim,
        }
    }

    /// Einen Zugang mit diesen Formularwerten prüfen.
    pub fn zugang(name: &str, lokal: Werte, geheim: Werte) -> Self {
        Self {
            zugang: Some(name.trim().to_string()),
            lokal,
            geheim,
        }
    }
}

/// Was ein Test ergeben hat: Exit 0 → grün mit stdout, sonst rot mit stderr
/// (ersatzweise stdout). Beides in den ersten [`ZEILEN`] Zeilen, mit
/// geschwärzten Geheimwerten.
pub fn ergebnis_aus(ausgang: &Ausgang, geheim: &Werte) -> TestZustand {
    let (gut, text) = if ausgang.code == Some(0) {
        (true, &ausgang.ausgabe)
    } else if !ausgang.fehler.trim().is_empty() {
        // stderr zuerst: dort steht bei den quiver-Tools der Grund.
        (false, &ausgang.fehler)
    } else {
        (false, &ausgang.ausgabe)
    };
    let text = schwaerzen(&zeilen(text), geheim);
    if gut {
        TestZustand::Ok { text }
    } else {
        TestZustand::Fehler { text }
    }
}

/// Die ersten [`ZEILEN`] Zeilen eines Textes, ohne Leerzeilen am Rand.
pub fn zeilen(text: &str) -> String {
    text.lines()
        .map(str::trim_end)
        .filter(|zeile| !zeile.trim().is_empty())
        .take(ZEILEN)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Jeden Wert eines Geheimfelds im Text durch [`GESCHWAERZT`] ersetzen.
///
/// Die Tools geben keine Geheimnisse aus – das hier ist das Netz dahinter. Ein
/// leerer Wert wird nicht ersetzt (er käme in jedem Text vor), ein Wert mit
/// Leerzeichen am Rand wird auch ohne diese Leerzeichen gesucht.
pub fn schwaerzen(text: &str, geheim: &Werte) -> String {
    let mut aus = text.to_string();
    for wert in geheim.values() {
        let wert = wert.trim();
        if wert.is_empty() {
            continue;
        }
        aus = aus.replace(wert, GESCHWAERZT);
    }
    aus
}

/// Die Umgebung eines Tests: wie beim Start, bei einer Zugangsliste aber mit
/// **genau einem** Zugang.
fn umgebung_mit_zugang(befehl: &mut Befehl, mehrfach: &Mehrfach, zugang: &Zugangswerte) {
    befehl.umgebung.insert(
        MEHRFACH_UMGEBUNG.to_string(),
        Wert::Text(zugang_json(mehrfach, zugang)),
    );
}

/// Ein Zugang, wie er in die Umgebung geht: Name und alle Werte.
struct Zugangswerte {
    name: String,
    lokal: Werte,
    geheim: Werte,
}

/// **Ein** Zugang als JSON für [`MEHRFACH_UMGEBUNG`] – dieselbe Form wie beim
/// Start, nur mit einem Element: `[{"name": "web-01", "werte": {…}}]`.
fn zugang_json(mehrfach: &Mehrfach, zugang: &Zugangswerte) -> String {
    let mut alle = Werte::new();
    for feld in &mehrfach.felder {
        let wert = match feld.quelle {
            Quelle::Geheim => zugang.geheim.get(&feld.name),
            _ => zugang.lokal.get(&feld.name),
        };
        if let Some(wert) = wert.filter(|wert| !wert.trim().is_empty()) {
            alle.insert(feld.name.clone(), wert.clone());
        }
    }
    let liste = vec![quiver_domain::Zugang {
        name: zugang.name.clone(),
        werte: alle,
    }];
    serde_json::to_string(&liste).expect("Zugänge sind serialisierbar")
}

impl Innen {
    /// Die gespeicherten Werte eines Zugangs (leer, wenn es ihn nicht gibt).
    fn zugangswerte(&self, id: &EintragId, name: &str) -> (Werte, Werte) {
        let stand = self.stand();
        (
            stand
                .zugaenge
                .get(id)
                .and_then(|liste| liste.get(name))
                .cloned()
                .unwrap_or_default(),
            stand
                .zugang_geheim
                .get(id)
                .and_then(|liste| liste.get(name))
                .cloned()
                .unwrap_or_default(),
        )
    }
}

/// Den Test ausführen: Befehl bauen, Programm auflösen, laufen lassen, den
/// Zustand setzen. Der Aufrufer hat „läuft“ schon gesetzt und gibt es hinterher
/// wieder frei.
pub(crate) async fn ausfuehren(
    innen: &std::sync::Arc<Innen>,
    soll: &SollEintrag,
    formular: &Testformular,
    abbruch: Abbruch,
) -> TestZustand {
    let id = soll.eintrag.id.clone();
    // Dieselben Werte wie beim Start – und die des Formulars darüber.
    let (gespeichert_lokal, gespeichert_geheim) = innen.werte(&id);
    let (mut lokal, mut geheim) = (gespeichert_lokal, gespeichert_geheim.clone());
    // Was alles geschwärzt werden muss: jedes Geheimnis, das im Spiel ist.
    let mut geheimnisse = gespeichert_geheim;
    let mut zugang_werte: Option<Zugangswerte> = None;
    match &formular.zugang {
        // Der Eintrag selbst: Formularwerte über die gespeicherten.
        None => {
            lokal.extend(formular.lokal.clone());
            geheim.extend(formular.geheim.clone());
            geheimnisse.extend(formular.geheim.clone());
        }
        // Ein Zugang: seine gespeicherten Werte, die Formularwerte darüber. Die
        // Werte des Eintrags bleiben, wie sie sind – die Felder der
        // Zugangsliste sind andere.
        Some(name) => {
            let (zugang_lokal, zugang_geheim) = innen.zugangswerte(&id, name);
            let mut alle_lokal = zugang_lokal;
            alle_lokal.extend(formular.lokal.clone());
            let mut alle_geheim = zugang_geheim;
            alle_geheim.extend(formular.geheim.clone());
            geheimnisse.extend(alle_geheim.clone());
            zugang_werte = Some(Zugangswerte {
                name: name.clone(),
                lokal: alle_lokal,
                geheim: alle_geheim,
            });
        }
    }
    let mut befehl = match befehl_aus_liste(soll, &soll.eintrag.verbindungstest, &lokal, &geheim) {
        Ok(befehl) => befehl,
        Err(fehler) => {
            return TestZustand::Fehler {
                text: schwaerzen(&format!("{fehler:#}"), &geheimnisse),
            }
        }
    };
    if let Some(mehrfach) = &soll.eintrag.mehrfach {
        match &zugang_werte {
            // Nur der geprüfte Zugang – sonst meldete das Tool jeden anderen mit.
            Some(zugang) => umgebung_mit_zugang(&mut befehl, mehrfach, zugang),
            // Der Eintrag selbst (Einträge mit eigenen Feldern): wie beim Start
            // alle gespeicherten Zugänge.
            None => {
                if let Some(liste) = innen.zugaenge_umgebung(&id) {
                    befehl
                        .umgebung
                        .insert(MEHRFACH_UMGEBUNG.to_string(), Wert::Text(liste));
                }
            }
        }
    } else if zugang_werte.is_some() {
        return TestZustand::Fehler {
            text: "Der Eintrag führt keine Zugangsliste".to_string(),
        };
    }
    laufen(innen, soll, befehl, abbruch, &geheimnisse).await
}

/// Den fertigen Befehl laufen lassen und den Ausgang in einen Zustand bringen.
async fn laufen(
    innen: &std::sync::Arc<Innen>,
    soll: &SollEintrag,
    befehl: Befehl,
    abbruch: Abbruch,
    geheimnisse: &Werte,
) -> TestZustand {
    let id = &soll.eintrag.id;
    // Dieselben Prüfungen wie beim Start: das verteilte Programm kommt aus der
    // Ablage, ein fremder Befehl nur nach einer Bestätigung im Fenster.
    let befehl = match innen.befehl_mit_programm(id, befehl).await {
        Ok(befehl) => befehl,
        Err(fehler) => {
            return TestZustand::Fehler {
                text: schwaerzen(&format!("{fehler:#}"), geheimnisse),
            }
        }
    };
    let zugabe = innen.zugabe(id, &befehl.programm);
    // Wie ein Einrichtungsbefehl: mit Frist, abbrechbar, und die Ausgabe geht
    // ins lokale Protokoll (ohne Werte, siehe [`crate::anmeldung::maskieren`]).
    let ausgang = befehl_laufen(
        id,
        &befehl,
        Some(TEST_FRIST),
        Some(abbruch),
        &innen.protokoll,
        zugabe.as_ref(),
    )
    .await;
    match ausgang {
        Ok(ausgang) => ergebnis_aus(&ausgang, geheimnisse),
        Err(fehler) => TestZustand::Fehler {
            text: schwaerzen(&format!("{fehler:#}"), geheimnisse),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quiver_domain::{Eintrag, Feld, Herkunft, Laufzeit, SollEintrag};

    fn ausgang(code: Option<i32>, ausgabe: &str, fehler: &str) -> Ausgang {
        Ausgang {
            code,
            ausgabe: ausgabe.to_string(),
            fehler: fehler.to_string(),
        }
    }

    fn geheim(werte: &[(&str, &str)]) -> Werte {
        werte
            .iter()
            .map(|(name, wert)| ((*name).to_string(), Wert::Text((*wert).to_string())))
            .collect()
    }

    #[test]
    fn exit_null_ist_gruen_und_zeigt_drei_zeilen_stdout() {
        let zustand = ergebnis_aus(
            &ausgang(Some(0), "Zeile 1\nZeile 2\nZeile 3\nZeile 4\n", ""),
            &Werte::new(),
        );
        assert_eq!(
            zustand,
            TestZustand::Ok {
                text: "Zeile 1\nZeile 2\nZeile 3".to_string()
            }
        );
    }

    #[test]
    fn sonst_rot_mit_stderr_und_ersatzweise_stdout() {
        let zustand = ergebnis_aus(
            &ausgang(
                Some(1),
                "egal\n",
                "Kaputt: Zertifikat\nZeile 2\nZeile 3\nZeile 4\n",
            ),
            &Werte::new(),
        );
        assert_eq!(
            zustand,
            TestZustand::Fehler {
                text: "Kaputt: Zertifikat\nZeile 2\nZeile 3".to_string()
            },
            "stderr sagt den Grund, nicht stdout"
        );
        // Ohne stderr gilt stdout – ein Werkzeug, das nur dort schreibt.
        let zustand = ergebnis_aus(
            &ausgang(Some(2), "Anmeldung abgelehnt\n", "  \n"),
            &Werte::new(),
        );
        assert_eq!(
            zustand,
            TestZustand::Fehler {
                text: "Anmeldung abgelehnt".to_string()
            }
        );
        // Abgebrochen (kein Code): ein Fehler ohne Ausgabe.
        let zustand = ergebnis_aus(&ausgang(None, "", ""), &Werte::new());
        assert_eq!(
            zustand,
            TestZustand::Fehler {
                text: String::new()
            }
        );
        assert!(!zustand.ist_laeuft());
    }

    #[test]
    fn jeder_geheimwert_wird_geschwaerzt() {
        let geheimnisse = geheim(&[("passwort", "geheim-1234"), ("token", "abc")]);
        let text = schwaerzen("User: otto\nPasswort: geheim-1234\nToken abc", &geheimnisse);
        assert_eq!(text, "User: otto\nPasswort: ••••\nToken ••••");
        // Leere Werte ersetzen nichts (sie kämen in jedem Text vor).
        assert_eq!(
            schwaerzen("Alles gut", &geheim(&[("passwort", "")])),
            "Alles gut"
        );
        // Auch im Fehlerfall – das Netz gilt für beide Ausgaben.
        let zustand = ergebnis_aus(
            &ausgang(Some(1), "", "Passwort geheim-1234 falsch"),
            &geheimnisse,
        );
        assert_eq!(
            zustand,
            TestZustand::Fehler {
                text: "Passwort •••• falsch".to_string()
            }
        );
    }

    #[test]
    fn leere_zeilen_zaehlen_nicht_mit() {
        assert_eq!(zeilen("\n\nA\n\nB\nC\nD\n"), "A\nB\nC");
        assert_eq!(zeilen(""), "");
        assert_eq!(zeilen("A   \nB"), "A\nB");
    }

    fn feld(name: &str, quelle: Quelle) -> Feld {
        Feld {
            name: name.into(),
            quelle,
            ..Default::default()
        }
    }

    fn mehrfach() -> Mehrfach {
        Mehrfach {
            titel: "Verbindungen".into(),
            einzahl: "Verbindung".into(),
            felder: vec![
                feld("host", Quelle::Client),
                feld("passwort", Quelle::Geheim),
            ],
        }
    }

    /// Der geprüfte Zugang steht **allein** in der Umgebung – sonst meldete
    /// das Tool jeden anderen Zugang mit (Aufgabe 42).
    #[test]
    fn die_umgebung_enthaelt_nur_den_getesteten_zugang() {
        let mehrfach = mehrfach();
        let mut befehl = Befehl {
            programm: "quiver-ssh".into(),
            argumente: vec!["testen".into()],
            umgebung: Werte::new(),
            vorlage: Laufzeit::Stdio {
                befehl: "quiver-ssh".into(),
                argumente: vec!["testen".into()],
                umgebung: Werte::new(),
            },
        };
        let zugang = Zugangswerte {
            name: "web-01".into(),
            lokal: [("host".to_string(), Wert::Text("web-01.example.test".into()))]
                .into_iter()
                .collect(),
            geheim: [("passwort".to_string(), Wert::Text("geheim".into()))]
                .into_iter()
                .collect(),
        };
        umgebung_mit_zugang(&mut befehl, &mehrfach, &zugang);
        let json = befehl
            .umgebung
            .get(MEHRFACH_UMGEBUNG)
            .map(|wert| wert.as_str())
            .expect("die Zugangsliste steht in der Umgebung");
        let liste: serde_json::Value = serde_json::from_str(json).expect("JSON");
        assert_eq!(liste.as_array().map(Vec::len), Some(1), "{json}");
        assert_eq!(liste[0]["name"], "web-01");
        assert_eq!(liste[0]["werte"]["host"], "web-01.example.test");
        assert_eq!(
            liste[0]["werte"]["passwort"], "geheim",
            "das Geheimnis geht an das Tool, nicht ins Fenster"
        );
    }

    /// Ohne `connectionTest` gibt es keinen Befehl – und damit keinen Aufruf.
    #[test]
    fn ohne_befehl_gibt_es_keine_zeile() {
        let soll = SollEintrag {
            eintrag: Eintrag {
                id: EintragId::neu("outline"),
                version: "1.0.0".into(),
                titel: "Outline".into(),
                beschreibung: String::new(),
                herkunft: Herkunft::Eigen,
                laufzeit: Laufzeit::Stdio {
                    befehl: "quiver-outline".into(),
                    argumente: Vec::new(),
                    umgebung: Werte::new(),
                },
                felder: Vec::new(),
                aktiv: true,
                anmeldung: None,
                einrichtung: None,
                mehrfach: None,
                verbindungstest: Vec::new(),
            },
            werte: Werte::new(),
            fest: Default::default(),
        };
        // Eine leere Liste ergibt eine Zeile ohne Argumente – deshalb fragt
        // `Kern::verbindung_testen` vorher und ruft gar nicht erst auf
        // (geprüft in `tests/verbindungstest.rs`).
        assert!(soll.eintrag.verbindungstest.is_empty());
        let ohne = befehl_aus_liste(
            &soll,
            &soll.eintrag.verbindungstest,
            &Werte::new(),
            &Werte::new(),
        )
        .expect("eine Zeile ohne Argumente");
        assert!(ohne.argumente.is_empty());

        // Mit Befehl: dieselbe Zeile wie Anmeldung und Einrichtung.
        let soll = SollEintrag {
            eintrag: Eintrag {
                verbindungstest: vec!["testen".into()],
                ..soll.eintrag
            },
            ..soll
        };
        let befehl = befehl_aus_liste(
            &soll,
            &soll.eintrag.verbindungstest,
            &Werte::new(),
            &Werte::new(),
        )
        .expect("Befehl");
        assert_eq!(befehl.zeile(), "quiver-outline testen");
    }

    #[test]
    fn die_frist_ist_dreissig_sekunden_und_drei_zeilen_stehen() {
        assert_eq!(TEST_FRIST, std::time::Duration::from_secs(30));
        assert_eq!(ZEILEN, 3);
        assert_eq!(GESCHWAERZT, "••••");
    }
}
