// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Führt die Abläufe einer App aus. Die Laufzeit ist die „Agent-Seite“ von
//! A2UI – nur ohne Sprachmodell: eine Aktion aus der Oberfläche startet einen
//! Ablauf aus der App-Datei, der Tools über Quiver ruft und das Datenmodell
//! schreibt. Tools mit `mode: act` laufen nur nach einer Rückfrage.

use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;

use serde_json::{Map, Value};

use crate::a2ui;
use crate::paket::{self, App, Modus, Schritt};

/// Hier schreibt die Laufzeit die Statuszeile hin.
pub const STATUS: &str = "/app/status";
/// Hier steht, ob gerade ein Aufruf läuft.
pub const BESCHAEFTIGT: &str = "/app/busy";
/// So tief dürfen Abläufe einander starten.
const TIEFE_MAX: usize = 8;

pub type Zukunft<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Antwort eines Tools.
#[derive(Debug, Clone, Default)]
pub struct Antwort {
    pub text: String,
    pub strukturiert: Option<Value>,
    pub fehler: bool,
}

/// Der Weg zu den Tools (im Programm: der Quiver-Endpunkt).
pub trait Werkzeuge: Send + Sync {
    /// `wiederholbar`: das Tool liest nur, ein zweiter Versuch schadet nicht.
    fn aufrufen(
        &self,
        name: String,
        argumente: Map<String, Value>,
        wiederholbar: bool,
    ) -> Zukunft<'_, Result<Antwort, String>>;
}

/// Fragt den Nutzer, bevor ein Tool etwas ändert.
pub trait Rueckfrage: Send + Sync {
    fn bestaetigen(&self, frage: String) -> Zukunft<'_, bool>;
}

/// Die Schritte eines Ablaufs, `run` aufgeklappt. Ein Kreis wird erkannt.
pub fn aufklappen<'a>(app: &'a App, name: &str) -> Result<Vec<&'a Schritt>, String> {
    fn rein<'a>(
        app: &'a App,
        name: &str,
        tiefe: usize,
        aus: &mut Vec<&'a Schritt>,
    ) -> Result<(), String> {
        if tiefe > TIEFE_MAX {
            return Err(format!(
                "Ablauf „{name}“: Abläufe starten einander zu tief (Kreis?)"
            ));
        }
        let schritte = app
            .datei
            .actions
            .get(name)
            .ok_or_else(|| format!("Ablauf „{name}“ gibt es nicht"))?;
        for schritt in schritte {
            match schritt {
                Schritt::Ablauf { run } => rein(app, run, tiefe + 1, aus)?,
                anderer => aus.push(anderer),
            }
        }
        Ok(())
    }
    let mut aus = Vec::new();
    rein(app, name, 0, &mut aus)?;
    Ok(aus)
}

fn schreiben(daten: &Mutex<Value>, pfad: &str, wert: Value) {
    let mut d = daten.lock().unwrap_or_else(|v| v.into_inner());
    a2ui::setzen(&mut d, pfad, wert);
}

/// Führt einen Ablauf aus. Ein Fehler steht danach auch in der Statuszeile.
pub async fn ausfuehren(
    app: &App,
    name: &str,
    kontext: &Map<String, Value>,
    daten: &Mutex<Value>,
    werkzeuge: &dyn Werkzeuge,
    rueckfrage: &dyn Rueckfrage,
) -> Result<(), String> {
    let ergebnis = schritte(app, name, kontext, daten, werkzeuge, rueckfrage).await;
    schreiben(daten, BESCHAEFTIGT, Value::Bool(false));
    if let Err(fehler) = &ergebnis {
        schreiben(daten, STATUS, Value::String(format!("Fehler: {fehler}")));
    }
    ergebnis
}

async fn schritte(
    app: &App,
    name: &str,
    kontext: &Map<String, Value>,
    daten: &Mutex<Value>,
    werkzeuge: &dyn Werkzeuge,
    rueckfrage: &dyn Rueckfrage,
) -> Result<(), String> {
    for schritt in aufklappen(app, name)? {
        match schritt {
            Schritt::Setzen { set, value } => {
                let wert = {
                    let d = daten.lock().unwrap_or_else(|v| v.into_inner());
                    paket::wert(value, &d, kontext)
                };
                schreiben(daten, set, wert);
            }
            Schritt::Aufruf {
                call,
                args,
                into,
                extract,
                done,
            } => {
                let argumente = {
                    let d = daten.lock().unwrap_or_else(|v| v.into_inner());
                    paket::argumente(args, &d, kontext)
                };
                let lesend = app.modus(call) == Some(Modus::Read);
                if !lesend {
                    let frage = format!(
                        "„{}“ möchte „{call}“ ausführen. Das ändert oder sendet etwas.\n\n{}",
                        app.datei.name,
                        serde_json::to_string_pretty(&Value::Object(argumente.clone()))
                            .unwrap_or_default()
                    );
                    if !rueckfrage.bestaetigen(frage).await {
                        schreiben(daten, STATUS, Value::String("Abgebrochen.".into()));
                        return Ok(());
                    }
                }
                schreiben(daten, BESCHAEFTIGT, Value::Bool(true));
                schreiben(daten, STATUS, Value::String("lädt …".into()));
                let antwort = werkzeuge.aufrufen(call.clone(), argumente, lesend).await?;
                if antwort.fehler {
                    return Err(antwort.text);
                }
                let wert = match (extract, antwort.strukturiert) {
                    (Some(auszug), _) => paket::ausziehen(auszug, &antwort.text)?,
                    (None, Some(struktur)) => struktur,
                    (None, None) => Value::String(antwort.text),
                };
                if let Some(pfad) = into {
                    schreiben(daten, pfad, wert);
                }
                let meldung = done.clone().unwrap_or_default();
                schreiben(daten, STATUS, Value::String(meldung));
            }
            Schritt::Ablauf { .. } => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const MINI_MAIL: &str = include_str!("../beispiele/mini-mail.json");

    struct Attrappe {
        aufrufe: Mutex<Vec<(String, Map<String, Value>)>>,
    }

    impl Werkzeuge for Attrappe {
        fn aufrufen(
            &self,
            name: String,
            argumente: Map<String, Value>,
            _wiederholbar: bool,
        ) -> Zukunft<'_, Result<Antwort, String>> {
            self.aufrufe
                .lock()
                .expect("Sperre")
                .push((name.clone(), argumente));
            Box::pin(async move {
                let text = match name.as_str() {
                    "email__email_fetch" => "Kopf\n[ungelesen] [UID:7] Anna – „Hallo“ (2026-12-13 08:58)\n[UID:3] Ben – „Re“ (2026-12-12 10:00)".to_string(),
                    "email__email_read" => "nicht passend".to_string(),
                    _ => "ok".to_string(),
                };
                Ok(Antwort {
                    text,
                    strukturiert: None,
                    fehler: name == "email__email_read",
                })
            })
        }
    }

    struct Antworte(bool, AtomicUsize);
    impl Rueckfrage for Antworte {
        fn bestaetigen(&self, _frage: String) -> Zukunft<'_, bool> {
            self.1.fetch_add(1, Ordering::SeqCst);
            let ja = self.0;
            Box::pin(async move { ja })
        }
    }

    fn app_und_daten() -> (App, Mutex<Value>) {
        let app = paket::lesen(MINI_MAIL).expect("gültig");
        let daten = Mutex::new(app.oberflaeche.daten.clone());
        (app, daten)
    }

    #[tokio::test]
    async fn ordner_waehlen_setzt_kontext_und_laedt_die_liste() {
        let (app, daten) = app_und_daten();
        let w = Attrappe {
            aufrufe: Mutex::new(Vec::new()),
        };
        let r = Antworte(true, AtomicUsize::new(0));
        let kontext: Map<String, Value> =
            [("name".to_string(), json!("Bank"))].into_iter().collect();
        ausfuehren(&app, "ordnerWaehlen", &kontext, &daten, &w, &r)
            .await
            .expect("läuft");

        let d = daten.lock().expect("Sperre");
        assert_eq!(d["mailbox"], json!("Bank"));
        assert_eq!(d["messages"].as_array().map(Vec::len), Some(2));
        assert_eq!(d["messages"][0]["uid"], json!(7));
        assert_eq!(d["app"]["busy"], json!(false));
        let aufrufe = w.aufrufe.lock().expect("Sperre");
        assert_eq!(aufrufe[0].1.get("mailbox"), Some(&json!("Bank")));
        assert_eq!(aufrufe[0].1.get("unseen"), Some(&json!(false)));
        assert_eq!(r.1.load(Ordering::SeqCst), 0, "Lesen fragt nicht nach");
    }

    #[tokio::test]
    async fn senden_fragt_vorher_und_ein_nein_ruft_nichts() {
        let (app, daten) = app_und_daten();
        let w = Attrappe {
            aufrufe: Mutex::new(Vec::new()),
        };
        let nein = Antworte(false, AtomicUsize::new(0));
        ausfuehren(&app, "senden", &Map::new(), &daten, &w, &nein)
            .await
            .expect("läuft");
        assert_eq!(nein.1.load(Ordering::SeqCst), 1);
        assert!(w.aufrufe.lock().expect("Sperre").is_empty());
        assert_eq!(
            daten.lock().expect("Sperre")["app"]["status"],
            json!("Abgebrochen.")
        );

        let ja = Antworte(true, AtomicUsize::new(0));
        ausfuehren(&app, "senden", &Map::new(), &daten, &w, &ja)
            .await
            .expect("läuft");
        assert_eq!(w.aufrufe.lock().expect("Sperre")[0].0, "email__email_send");
        assert_eq!(
            daten.lock().expect("Sperre")["app"]["status"],
            json!("Gesendet.")
        );
    }

    #[tokio::test]
    async fn ein_toolfehler_steht_in_der_statuszeile() {
        let (app, daten) = app_und_daten();
        let w = Attrappe {
            aufrufe: Mutex::new(Vec::new()),
        };
        let r = Antworte(true, AtomicUsize::new(0));
        let kontext: Map<String, Value> = [("uid".to_string(), json!(7))].into_iter().collect();
        let fehler = ausfuehren(&app, "oeffnen", &kontext, &daten, &w, &r).await;
        assert!(fehler.is_err());
        let d = daten.lock().expect("Sperre");
        assert_eq!(d["app"]["status"], json!("Fehler: nicht passend"));
        assert_eq!(d["app"]["busy"], json!(false));
        assert_eq!(d["selected"], json!(7));
        assert_eq!(d["pane"], json!(1));
    }

    #[test]
    fn ein_kreis_wird_erkannt() {
        let mut v: Value = serde_json::from_str(MINI_MAIL).expect("JSON");
        v["actions"]["a"] = json!([{"run": "b"}]);
        v["actions"]["b"] = json!([{"run": "a"}]);
        let app = paket::lesen(&v.to_string()).expect("gültig");
        assert!(aufklappen(&app, "a").is_err());
        assert_eq!(aufklappen(&app, "ordnerWaehlen").map(|s| s.len()), Ok(5));
    }
}
