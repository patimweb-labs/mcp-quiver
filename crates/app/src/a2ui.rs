// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Das A2UI-Modell (Fassung 1.0): Oberfläche, Bausteine, Datenmodell,
//! Bindungen. Rein, ohne egui – getestet.
//!
//! Gelesen werden die Nachrichten `createSurface`, `updateComponents`,
//! `updateDataModel` und `deleteSurface`. Bindungen: `{"@path": "/a/b"}`
//! (JSON Pointer, relativ im Bereich einer Listenvorlage) und
//! `{"@call": name, "args": {…}}` für die Funktionen in [`funktion`].

use std::collections::BTreeMap;

use serde_json::{Map, Value};

/// Die A2UI-Fassung, die dieser Renderer spricht.
pub const FASSUNG: &str = "1.0";
/// Der Katalog dieses Renderers: ein Teil des Basis-Katalogs plus die
/// Quiver-Erweiterungen (`visible`, `selected`, `action` an Eingaben).
pub const KATALOG: &str = "https://weppelmann.de/quiver/a2ui/v1/catalog.json";
/// Die Bausteine, die der Renderer zeichnet.
pub const ARTEN: [&str; 10] = [
    "Column",
    "Row",
    "List",
    "Card",
    "Text",
    "TextField",
    "CheckBox",
    "Button",
    "Divider",
    "Icon",
];

/// Ein Baustein: Kennung, Art und seine Eigenschaften (roh, mit Bindungen).
#[derive(Debug, Clone, PartialEq)]
pub struct Baustein {
    pub id: String,
    pub art: String,
    pub eigenschaften: Map<String, Value>,
}

impl Baustein {
    pub fn eigenschaft(&self, name: &str) -> Option<&Value> {
        self.eigenschaften.get(name)
    }

    /// Kinder als feste Liste von Kennungen (nicht als Vorlage).
    pub fn kinder(&self) -> Vec<String> {
        match self.eigenschaft("children") {
            Some(Value::Array(liste)) => liste
                .iter()
                .filter_map(|k| k.as_str().map(str::to_string))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Kinder als Vorlage: `{"path": "/liste", "componentId": "zeile"}`.
    pub fn vorlage(&self) -> Option<(String, String)> {
        let vorlage = self.eigenschaft("children")?.as_object()?;
        Some((
            vorlage.get("path")?.as_str()?.to_string(),
            vorlage.get("componentId")?.as_str()?.to_string(),
        ))
    }

    /// Das eine Kind (`child`) von Card und Button.
    pub fn kind(&self) -> Option<&str> {
        self.eigenschaft("child")?.as_str()
    }
}

/// Eine Oberfläche: Bausteine nach Kennung und ihr Datenmodell.
#[derive(Debug, Clone, PartialEq)]
pub struct Oberflaeche {
    pub id: String,
    pub katalog: String,
    pub bausteine: BTreeMap<String, Baustein>,
    pub daten: Value,
}

impl Oberflaeche {
    /// Die Wurzel heißt laut Vertrag `root`.
    pub fn wurzel(&self) -> Option<&Baustein> {
        self.bausteine.get("root")
    }
}

/// Was beim Lesen schiefgehen kann.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fehler {
    Fassung(String),
    Unbekannt,
    Feld(&'static str),
    Katalog(String),
    Art { id: String, art: String },
    OhneWurzel,
    FehlendesKind { von: String, kind: String },
}

impl std::fmt::Display for Fehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fehler::Fassung(v) => {
                write!(f, "A2UI-Fassung {v} wird nicht unterstützt (nur {FASSUNG})")
            }
            Fehler::Unbekannt => write!(f, "unbekannte A2UI-Nachricht"),
            Fehler::Feld(name) => write!(f, "Feld „{name}“ fehlt oder hat den falschen Typ"),
            Fehler::Katalog(k) => write!(f, "Katalog „{k}“ wird nicht unterstützt"),
            Fehler::Art { id, art } => write!(f, "Baustein „{id}“: Art „{art}“ gibt es hier nicht"),
            Fehler::OhneWurzel => write!(f, "kein Baustein mit der Kennung „root“"),
            Fehler::FehlendesKind { von, kind } => {
                write!(
                    f,
                    "Baustein „{von}“ verweist auf „{kind}“, den es nicht gibt"
                )
            }
        }
    }
}

/// Eine Nachricht vom Agenten (oder aus der App-Datei) an den Renderer.
#[derive(Debug, Clone, PartialEq)]
pub enum Nachricht {
    Erstellen(Oberflaeche),
    Bausteine {
        oberflaeche: String,
        bausteine: Vec<Baustein>,
    },
    Daten {
        oberflaeche: String,
        pfad: String,
        wert: Value,
    },
    Loeschen {
        oberflaeche: String,
    },
}

/// Liest eine Nachricht im Umschlag `{"version": "1.0", "<art>": {…}}`.
pub fn lesen(umschlag: &Value) -> Result<Nachricht, Fehler> {
    let fassung = umschlag
        .get("version")
        .and_then(Value::as_str)
        .unwrap_or("");
    if fassung != FASSUNG {
        return Err(Fehler::Fassung(fassung.to_string()));
    }
    if let Some(inhalt) = umschlag.get("createSurface") {
        return erstellen(inhalt).map(Nachricht::Erstellen);
    }
    if let Some(inhalt) = umschlag.get("updateComponents") {
        return Ok(Nachricht::Bausteine {
            oberflaeche: text_feld(inhalt, "surfaceId")?,
            bausteine: bausteine_lesen(inhalt)?,
        });
    }
    if let Some(inhalt) = umschlag.get("updateDataModel") {
        return Ok(Nachricht::Daten {
            oberflaeche: text_feld(inhalt, "surfaceId")?,
            pfad: inhalt
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("/")
                .to_string(),
            wert: inhalt.get("value").cloned().unwrap_or(Value::Null),
        });
    }
    if let Some(inhalt) = umschlag.get("deleteSurface") {
        return Ok(Nachricht::Loeschen {
            oberflaeche: text_feld(inhalt, "surfaceId")?,
        });
    }
    Err(Fehler::Unbekannt)
}

/// Der Inhalt von `createSurface` – auch direkt aus einer App-Datei.
pub fn erstellen(inhalt: &Value) -> Result<Oberflaeche, Fehler> {
    let katalog = text_feld(inhalt, "catalogId")?;
    if katalog != KATALOG {
        return Err(Fehler::Katalog(katalog));
    }
    let mut oberflaeche = Oberflaeche {
        id: text_feld(inhalt, "surfaceId")?,
        katalog,
        bausteine: BTreeMap::new(),
        daten: inhalt
            .get("dataModel")
            .cloned()
            .unwrap_or_else(|| Value::Object(Map::new())),
    };
    for baustein in bausteine_lesen(inhalt)? {
        oberflaeche.bausteine.insert(baustein.id.clone(), baustein);
    }
    pruefen(&oberflaeche)?;
    Ok(oberflaeche)
}

/// Eine Nachricht auf die Oberfläche anwenden.
pub fn anwenden(oberflaeche: &mut Oberflaeche, nachricht: Nachricht) -> Result<(), Fehler> {
    match nachricht {
        Nachricht::Erstellen(neu) => *oberflaeche = neu,
        Nachricht::Bausteine { bausteine, .. } => {
            for baustein in bausteine {
                oberflaeche.bausteine.insert(baustein.id.clone(), baustein);
            }
            pruefen(oberflaeche)?;
        }
        Nachricht::Daten { pfad, wert, .. } => setzen(&mut oberflaeche.daten, &pfad, wert),
        Nachricht::Loeschen { .. } => oberflaeche.bausteine.clear(),
    }
    Ok(())
}

/// Alle Arten bekannt, eine Wurzel da, jeder Verweis zeigt auf etwas.
fn pruefen(oberflaeche: &Oberflaeche) -> Result<(), Fehler> {
    if oberflaeche.wurzel().is_none() {
        return Err(Fehler::OhneWurzel);
    }
    for baustein in oberflaeche.bausteine.values() {
        if !ARTEN.contains(&baustein.art.as_str()) {
            return Err(Fehler::Art {
                id: baustein.id.clone(),
                art: baustein.art.clone(),
            });
        }
        let mut verweise = baustein.kinder();
        verweise.extend(baustein.vorlage().map(|(_, id)| id));
        verweise.extend(baustein.kind().map(str::to_string));
        for kind in verweise {
            if !oberflaeche.bausteine.contains_key(&kind) {
                return Err(Fehler::FehlendesKind {
                    von: baustein.id.clone(),
                    kind,
                });
            }
        }
    }
    Ok(())
}

fn text_feld(inhalt: &Value, name: &'static str) -> Result<String, Fehler> {
    inhalt
        .get(name)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or(Fehler::Feld(name))
}

fn bausteine_lesen(inhalt: &Value) -> Result<Vec<Baustein>, Fehler> {
    let liste = inhalt
        .get("components")
        .and_then(Value::as_array)
        .ok_or(Fehler::Feld("components"))?;
    liste
        .iter()
        .map(|roh| {
            let mut eigenschaften = roh.as_object().cloned().ok_or(Fehler::Feld("components"))?;
            let id = eigenschaften
                .remove("id")
                .and_then(|v| v.as_str().map(str::to_string))
                .ok_or(Fehler::Feld("id"))?;
            let art = eigenschaften
                .remove("component")
                .and_then(|v| v.as_str().map(str::to_string))
                .ok_or(Fehler::Feld("component"))?;
            Ok(Baustein {
                id,
                art,
                eigenschaften,
            })
        })
        .collect()
}

// ------------------------------------------------------------ JSON Pointer

/// Ein Pfad im Bereich: absolut bleibt absolut, relativ hängt am Bereich.
pub fn pfad_im_bereich(pfad: &str, bereich: &str) -> String {
    if pfad.starts_with('/') || pfad.is_empty() {
        pfad.to_string()
    } else if bereich.is_empty() {
        format!("/{pfad}")
    } else {
        format!("{bereich}/{pfad}")
    }
}

/// Wert an einem Pfad; fehlt er, `null` (beim Streamen ist das erlaubt).
pub fn holen<'a>(daten: &'a Value, pfad: &str) -> &'a Value {
    if pfad == "/" || pfad.is_empty() {
        return daten;
    }
    daten.pointer(pfad).unwrap_or(&Value::Null)
}

/// Setzt einen Wert und legt fehlende Objekte an; `null` löscht den Schlüssel.
pub fn setzen(daten: &mut Value, pfad: &str, wert: Value) {
    if pfad == "/" || pfad.is_empty() {
        *daten = wert;
        return;
    }
    let teile: Vec<String> = pfad
        .trim_start_matches('/')
        .split('/')
        .map(|t| t.replace("~1", "/").replace("~0", "~"))
        .collect();
    let mut knoten = daten;
    for (i, teil) in teile.iter().enumerate() {
        let letzter = i + 1 == teile.len();
        if let Value::Array(liste) = knoten {
            let Ok(index) = teil.parse::<usize>() else {
                return;
            };
            if index >= liste.len() {
                return;
            }
            if letzter {
                liste[index] = wert;
                return;
            }
            knoten = &mut liste[index];
            continue;
        }
        if !knoten.is_object() {
            *knoten = Value::Object(Map::new());
        }
        let Value::Object(objekt) = knoten else {
            return;
        };
        if letzter {
            if wert.is_null() {
                objekt.remove(teil);
            } else {
                objekt.insert(teil.clone(), wert);
            }
            return;
        }
        knoten = objekt
            .entry(teil.clone())
            .or_insert_with(|| Value::Object(Map::new()));
    }
}

// --------------------------------------------------------------- Bindungen

/// Löst eine Bindung im Bereich auf; ein Literal bleibt, wie es ist.
pub fn aufloesen(wert: &Value, daten: &Value, bereich: &str) -> Value {
    let Some(objekt) = wert.as_object() else {
        return wert.clone();
    };
    if let Some(pfad) = objekt.get("@path").and_then(Value::as_str) {
        return holen(daten, &pfad_im_bereich(pfad, bereich)).clone();
    }
    if let Some(name) = objekt.get("@call").and_then(Value::as_str) {
        let leer = Map::new();
        let args = objekt
            .get("args")
            .and_then(Value::as_object)
            .unwrap_or(&leer);
        let args: Map<String, Value> = args
            .iter()
            .map(|(k, v)| {
                let wert = match v {
                    Value::Array(liste) => {
                        Value::Array(liste.iter().map(|e| aufloesen(e, daten, bereich)).collect())
                    }
                    anderes => aufloesen(anderes, daten, bereich),
                };
                (k.clone(), wert)
            })
            .collect();
        return funktion(name, &args, daten, bereich);
    }
    wert.clone()
}

/// Der Pfad hinter einer Zwei-Wege-Bindung (TextField, CheckBox).
pub fn bindungspfad(wert: &Value, bereich: &str) -> Option<String> {
    let pfad = wert.as_object()?.get("@path")?.as_str()?;
    Some(pfad_im_bereich(pfad, bereich))
}

/// Die Funktionen des Katalogs. Unbekannte liefern `null`.
pub fn funktion(name: &str, args: &Map<String, Value>, daten: &Value, bereich: &str) -> Value {
    let arg = |n: &str| args.get(n).cloned().unwrap_or(Value::Null);
    match name {
        "equals" => Value::Bool(arg("a") == arg("b")),
        "not" => Value::Bool(!wahr(&arg("value"))),
        "isEmpty" => Value::Bool(!wahr(&arg("value"))),
        "and" => Value::Bool(arg("values").as_array().is_some_and(|l| l.iter().all(wahr))),
        "or" => Value::Bool(arg("values").as_array().is_some_and(|l| l.iter().any(wahr))),
        "formatString" => Value::String(formatieren(
            arg("value").as_str().unwrap_or(""),
            daten,
            bereich,
        )),
        _ => Value::Null,
    }
}

/// `${/pfad}` und `${relativ}` im Text ersetzen.
pub fn formatieren(vorlage: &str, daten: &Value, bereich: &str) -> String {
    let mut aus = String::new();
    let mut rest = vorlage;
    while let Some(anfang) = rest.find("${") {
        aus.push_str(&rest[..anfang]);
        let Some(ende) = rest[anfang..].find('}') else {
            aus.push_str(&rest[anfang..]);
            return aus;
        };
        let pfad = &rest[anfang + 2..anfang + ende];
        aus.push_str(&als_text(holen(daten, &pfad_im_bereich(pfad, bereich))));
        rest = &rest[anfang + ende + 1..];
    }
    aus.push_str(rest);
    aus
}

/// Wahr ist alles außer `null`, `false`, `""`, `0`, `[]` und `{}`.
pub fn wahr(wert: &Value) -> bool {
    match wert {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::String(s) => !s.is_empty(),
        Value::Number(n) => n.as_f64().is_some_and(|z| z != 0.0),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Ein Wert als Anzeige-Text.
pub fn als_text(wert: &Value) -> String {
    match wert {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        anderes => anderes.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn beispiel() -> Value {
        json!({
            "surfaceId": "s",
            "catalogId": KATALOG,
            "components": [
                {"id": "root", "component": "Column", "children": ["titel", "liste"]},
                {"id": "titel", "component": "Text", "text": {"@path": "/titel"}},
                {"id": "liste", "component": "List", "children": {"path": "/eintraege", "componentId": "zeile"}},
                {"id": "zeile", "component": "Text", "text": {"@path": "name"}}
            ],
            "dataModel": {"titel": "Hallo", "eintraege": [{"name": "a"}, {"name": "b"}]}
        })
    }

    #[test]
    fn erstellen_liest_bausteine_und_daten() {
        let o = erstellen(&beispiel()).expect("gültig");
        assert_eq!(o.bausteine.len(), 4);
        assert_eq!(
            o.wurzel().map(|b| b.kinder()),
            Some(vec!["titel".into(), "liste".into()])
        );
        assert_eq!(
            o.bausteine["liste"].vorlage(),
            Some(("/eintraege".into(), "zeile".into()))
        );
    }

    #[test]
    fn fremder_katalog_unbekannte_art_und_loser_verweis_werden_abgelehnt() {
        let mut v = beispiel();
        v["catalogId"] = json!("https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json");
        assert!(matches!(erstellen(&v), Err(Fehler::Katalog(_))));

        let mut v = beispiel();
        v["components"][1]["component"] = json!("Video");
        assert!(matches!(erstellen(&v), Err(Fehler::Art { .. })));

        let mut v = beispiel();
        v["components"][0]["children"] = json!(["titel", "gibtsnicht"]);
        assert!(matches!(erstellen(&v), Err(Fehler::FehlendesKind { .. })));

        let mut v = beispiel();
        v["components"][0]["id"] = json!("nicht-root");
        assert_eq!(erstellen(&v), Err(Fehler::OhneWurzel));
    }

    #[test]
    fn umschlag_braucht_fassung_1_0() {
        let n = json!({"version": "0.9", "deleteSurface": {"surfaceId": "s"}});
        assert!(matches!(lesen(&n), Err(Fehler::Fassung(_))));
        let n = json!({"version": "1.0", "updateDataModel": {"surfaceId": "s", "path": "/titel", "value": "Neu"}});
        let mut o = erstellen(&beispiel()).expect("gültig");
        anwenden(&mut o, lesen(&n).expect("lesbar")).expect("angewendet");
        assert_eq!(o.daten["titel"], "Neu");
    }

    #[test]
    fn bindungen_absolut_relativ_und_funktionen() {
        let d = json!({"a": {"b": 1}, "liste": [{"x": "eins"}], "sel": 1});
        assert_eq!(aufloesen(&json!({"@path": "/a/b"}), &d, ""), json!(1));
        assert_eq!(
            aufloesen(&json!({"@path": "x"}), &d, "/liste/0"),
            json!("eins")
        );
        assert_eq!(aufloesen(&json!({"@path": "/fehlt"}), &d, ""), Value::Null);
        assert_eq!(aufloesen(&json!("fest"), &d, ""), json!("fest"));
        let gleich =
            json!({"@call": "equals", "args": {"a": {"@path": "/a/b"}, "b": {"@path": "/sel"}}});
        assert_eq!(aufloesen(&gleich, &d, ""), json!(true));
        let nicht = json!({"@call": "not", "args": {"value": {"@path": "/fehlt"}}});
        assert_eq!(aufloesen(&nicht, &d, ""), json!(true));
        let und =
            json!({"@call": "and", "args": {"values": [{"@path": "/sel"}, {"@path": "/fehlt"}]}});
        assert_eq!(aufloesen(&und, &d, ""), json!(false));
        let oder =
            json!({"@call": "or", "args": {"values": [{"@path": "/sel"}, {"@path": "/fehlt"}]}});
        assert_eq!(aufloesen(&oder, &d, ""), json!(true));
        let text = json!({"@call": "formatString", "args": {"value": "${x} von ${/a/b}"}});
        assert_eq!(aufloesen(&text, &d, "/liste/0"), json!("eins von 1"));
    }

    #[test]
    fn setzen_legt_an_ueberschreibt_und_loescht() {
        let mut d = json!({});
        setzen(&mut d, "/neu/tief", json!(3));
        assert_eq!(d, json!({"neu": {"tief": 3}}));
        setzen(&mut d, "/neu/tief", Value::Null);
        assert_eq!(d, json!({"neu": {}}));
        let mut d = json!({"l": [1, 2]});
        setzen(&mut d, "/l/1", json!(5));
        setzen(&mut d, "/l/9", json!(5));
        assert_eq!(d, json!({"l": [1, 5]}));
        setzen(&mut d, "/", json!("alles"));
        assert_eq!(d, json!("alles"));
    }

    #[test]
    fn wahrheit_und_text() {
        for falsch in [
            json!(null),
            json!(false),
            json!(""),
            json!(0),
            json!([]),
            json!({}),
        ] {
            assert!(!wahr(&falsch), "{falsch}");
        }
        assert!(wahr(&json!("x")));
        assert_eq!(als_text(&json!(12)), "12");
        assert_eq!(als_text(&Value::Null), "");
    }
}
