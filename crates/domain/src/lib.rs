// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Datenmodell und Regeln von mcp-quiver (SPEC.md §4–§6). Keine I/O.
//!
//! - [`Eintrag`]: ein MCP-Tool in der Bibliothek (wie es gestartet wird, welche
//!   Felder es braucht und wer sie füllt).
//! - [`Satz`]: eine benannte Sammlung von Einträgen mit vorbelegten Werten.
//! - [`Gruppe`]: bekommt Sätze; ein [`Geraet`] gehört zu Gruppen.
//! - [`soll_berechnen`]: was auf einem Gerät laufen soll.
//! - [`konfig_zusammensetzen`]: Server-Werte + Gerätewerte → startbare [`Laufzeit`].
//! - [`abgleichen`]: Soll gegen Ist → [`Aktion`]en für den Client.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub mod env;
pub mod rechte;
pub mod updates;

pub use rechte::{Recht, Rolle};

use std::collections::{BTreeMap, BTreeSet};

/// Ein Wert eines Felds: Text oder Wahrheitswert.
///
/// Seit 0.8 ist ein Ja/Nein in der API und in allen Konfigurationsdateien ein
/// echtes JSON-`true`/`false`. Ein Text bleibt Text; die beiden Fälle sind
/// sauber getrennt, statt `"an"`/`"aus"` als Text zu führen. Alte Daten
/// (`"an"`, `"aus"`, `"ja"`, `"nein"`, `"true"`, `"false"`) werden bei
/// Schalterfeldern als Wahrheitswert gelesen ([`Wert::ist_wahr`]).
///
/// In der JSON-Form ist ein [`Wert::Bool`] ein Boolean und ein [`Wert::Text`]
/// eine Zeichenkette.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Wert {
    Bool(bool),
    Text(String),
}

impl Wert {
    /// Ein Text.
    pub fn text(wert: impl Into<String>) -> Self {
        Wert::Text(wert.into())
    }

    /// Ein Wahrheitswert.
    pub fn schalter(wahr: bool) -> Self {
        Wert::Bool(wahr)
    }

    /// Der Wert als Text: ein Wahrheitswert wird `true`/`false`.
    ///
    /// Das ist die Form, die ein Tool in einer Umgebungsvariable sieht.
    pub fn as_str(&self) -> &str {
        match self {
            Wert::Bool(true) => "true",
            Wert::Bool(false) => "false",
            Wert::Text(text) => text,
        }
    }

    /// Der Wert ohne Leerzeichen am Rand (wie auf `str`).
    pub fn trim(&self) -> &str {
        self.as_str().trim()
    }

    /// Ist der Wert leer? (Ein Wahrheitswert ist nie leer.)
    pub fn is_empty(&self) -> bool {
        match self {
            Wert::Bool(_) => false,
            Wert::Text(text) => text.is_empty(),
        }
    }

    /// Wie ein Schalter gemeint ist: `true` nur bei ausdrücklichem Einschalten
    /// (`an`, `ja`, `1`, `true`, `ein`, `on`); alles andere ist aus.
    ///
    /// Damit werden alte Werte aus 0.7 (`"an"`/`"aus"`) richtig gelesen.
    pub fn ist_wahr(&self) -> bool {
        match self {
            Wert::Bool(wahr) => *wahr,
            Wert::Text(text) => matches!(
                text.trim().to_ascii_lowercase().as_str(),
                "an" | "ja" | "1" | "true" | "ein" | "on" | "yes"
            ),
        }
    }

    /// Für ein Schalterfeld: Text, der ein alter Wahrheitswert ist, wird zum
    /// Wahrheitswert; alles andere bleibt Text.
    pub fn als_schalter(self) -> Self {
        match self {
            Wert::Text(text) if ist_alte_schalterform(&text) => Wert::Bool(!matches!(
                text.trim().to_ascii_lowercase().as_str(),
                "aus" | "nein" | "0" | "false" | "off" | ""
            )),
            anderes => anderes,
        }
    }
}

/// Ist der Text eine der alten Schreibweisen eines Wahrheitswerts?
pub fn ist_alte_schalterform(text: &str) -> bool {
    matches!(
        text.trim().to_ascii_lowercase().as_str(),
        "an" | "aus" | "ja" | "nein" | "1" | "0" | "true" | "false" | "ein" | "on" | "off" | "yes"
    )
}

impl std::fmt::Display for Wert {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl AsRef<str> for Wert {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl From<String> for Wert {
    fn from(wert: String) -> Self {
        Wert::Text(wert)
    }
}

impl From<&str> for Wert {
    fn from(wert: &str) -> Self {
        Wert::Text(wert.to_string())
    }
}

impl PartialEq<str> for Wert {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for Wert {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<Wert> for &str {
    fn eq(&self, other: &Wert) -> bool {
        *self == other.as_str()
    }
}

impl PartialEq<String> for Wert {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other.as_str()
    }
}

impl From<bool> for Wert {
    fn from(wert: bool) -> Self {
        Wert::Bool(wert)
    }
}

/// Name eines Felds → Wert.
pub type Werte = BTreeMap<String, Wert>;

/// Eine Wertkarte aus berechneten Textpaaren.
pub fn werte_aus_strings(paare: impl IntoIterator<Item = (String, String)>) -> Werte {
    paare
        .into_iter()
        .map(|(name, wert)| (name, Wert::Text(wert)))
        .collect()
}

/// Eine Wertkarte aus Textpaaren – die kurze Form für Vorgaben und Tests.
pub fn werte(paare: &[(&str, &str)]) -> Werte {
    paare
        .iter()
        .map(|(name, wert)| ((*name).to_string(), Wert::Text((*wert).to_string())))
        .collect()
}

macro_rules! kennung {
    ($name:ident, $doku:literal) => {
        #[doc = $doku]
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub String);

        impl $name {
            pub fn neu(s: impl Into<String>) -> Self {
                Self(s.into())
            }
            pub fn als_str(&self) -> &str {
                &self.0
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

kennung!(
    EintragId,
    "Kennung eines Eintrags, ein Kürzel wie `microsoft-mail`. Wird Präfix der Tool-Namen."
);
kennung!(SatzId, "Kennung eines Satzes.");
kennung!(GruppeId, "Kennung einer Gruppe.");
kennung!(GeraetId, "Kennung eines Geräts (vom Server vergeben).");

/// Woher ein Eintrag kommt (SPEC.md §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Herkunft {
    /// Von uns gebaut.
    #[serde(rename = "own", alias = "eigen")]
    Eigen,
    /// Übernommen (Registry, npm, PyPI, Remote). Muss freigegeben sein.
    #[serde(rename = "external", alias = "fremd")]
    Fremd,
}

/// Wie ein Eintrag läuft. Werte dürfen Platzhalter `${feld}` enthalten.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Laufzeit {
    /// Ein Prozess, MCP über stdin/stdout (eigene Binaries, `npx`, `uvx`, …).
    Stdio {
        #[serde(rename = "command", alias = "befehl")]
        befehl: String,
        #[serde(rename = "arguments", alias = "argumente", default)]
        argumente: Vec<String>,
        #[serde(rename = "environment", alias = "umgebung", default)]
        umgebung: Werte,
    },
    /// Ein entfernter MCP-Server über Streamable HTTP.
    Remote {
        url: String,
        #[serde(rename = "headers", alias = "kopfzeilen", default)]
        kopfzeilen: Werte,
    },
}

/// Serde kann den Namen eines Tag-Schlüssels nicht mit `alias` lesen. Alte
/// Daten und alte Clients schreiben aber `art`; deshalb wird der Schlüssel vor
/// dem Lesen umgeschrieben. Die Schattenform hält die Varianten und Felder
/// fest; der Test `laufzeit_und_zustand_lesen_beide_schreibweisen` prüft beide
/// Wege für jede Variante.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum LaufzeitDe {
    Stdio {
        #[serde(rename = "command", alias = "befehl")]
        befehl: String,
        #[serde(rename = "arguments", alias = "argumente", default)]
        argumente: Vec<String>,
        #[serde(rename = "environment", alias = "umgebung", default)]
        umgebung: Werte,
    },
    Remote {
        url: String,
        #[serde(rename = "headers", alias = "kopfzeilen", default)]
        kopfzeilen: Werte,
    },
}

impl From<LaufzeitDe> for Laufzeit {
    fn from(wert: LaufzeitDe) -> Self {
        match wert {
            LaufzeitDe::Stdio {
                befehl,
                argumente,
                umgebung,
            } => Laufzeit::Stdio {
                befehl,
                argumente,
                umgebung,
            },
            LaufzeitDe::Remote { url, kopfzeilen } => Laufzeit::Remote { url, kopfzeilen },
        }
    }
}

impl<'de> Deserialize<'de> for Laufzeit {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wert = tag_schluessel_umbenennen(deserializer, "kind", &["art"])?;
        use serde::de::Error as _;
        LaufzeitDe::deserialize(wert)
            .map(Into::into)
            .map_err(D::Error::custom)
    }
}

/// Liest einen JSON-Wert und benennt den Tag-Schlüssel um, bevor der
/// Summentyp gelesen wird. Das ist die Verträglichkeit für Daten und Clients,
/// die noch den deutschen Namen schreiben.
fn tag_schluessel_umbenennen<'de, D>(
    deserializer: D,
    neu: &str,
    alt: &[&str],
) -> Result<serde_json::Value, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let mut wert = serde_json::Value::deserialize(deserializer)?;
    if let Some(karte) = wert.as_object_mut() {
        if !karte.contains_key(neu) {
            for name in alt {
                if let Some(inhalt) = karte.remove(*name) {
                    karte.insert(neu.to_string(), inhalt);
                    break;
                }
            }
        }
    }
    Ok(wert)
}

/// Wer ein Feld füllt (SPEC.md §6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Quelle {
    /// Admin, wird mitgepusht.
    Server,
    /// User am Gerät, steht in der Client-Konfiguration.
    Client,
    /// User am Gerät, liegt in der Tresor-Datei und verlässt das Gerät nie.
    #[serde(rename = "secret", alias = "geheim")]
    Geheim,
}

/// Wie ein Feld im Dialog dargestellt wird (Aufgabe 16).
///
/// Die JSON-Form ist extern getaggt: `"text"`, `"number"` … und für die
/// Auswahl `{"choice":{"options":[{"value":"a","label":"A"}]}}`.
/// Alte Daten ohne `kind` gelten als [`FeldArt::Text`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum FeldArt {
    /// Freie Texteingabe (Standard).
    #[default]
    #[serde(rename = "text")]
    Text,
    /// Wie Text, aber als Passwortfeld eingegeben.
    #[serde(rename = "password", alias = "passwort")]
    Passwort,
    /// Nur Ziffern; die Prüfung geschieht beim Speichern.
    #[serde(rename = "number", alias = "zahl")]
    Zahl,
    /// Ein Häkchen: Wert `true` oder `false`.
    #[serde(rename = "switch", alias = "schalter")]
    Schalter,
    /// Eine Adresse, geprüft auf `http(s)://`.
    /// `Url` liest Daten, die 0.8.0 fälschlich so geschrieben hat.
    #[serde(rename = "url", alias = "Url")]
    Url,
    /// Ein Ordner auf dem Gerät, gewählt über den Datei-Dialog.
    #[serde(rename = "folder", alias = "ordner")]
    Ordner,
    /// Eine Auswahlliste aus festen Optionen.
    #[serde(rename = "choice", alias = "auswahl")]
    Auswahl {
        #[serde(rename = "options", alias = "optionen")]
        optionen: Vec<FeldOption>,
    },
}

/// Eine Option einer [`FeldArt::Auswahl`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeldOption {
    /// Der gespeicherte Wert.
    #[serde(rename = "value", alias = "wert")]
    pub wert: String,
    /// Was der User in der Liste sieht.
    #[serde(rename = "label", alias = "anzeige")]
    pub anzeige: String,
}

/// Ein Konfigurationsfeld eines Eintrags.
///
/// Gelesen wird über [`FeldRoh`]: nur so kann der Standard eines **Schalters**
/// nach dem Lesen zum Wahrheitswert werden – ob ein Feld ein Schalter ist,
/// weiß man erst, wenn `kind` gelesen ist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "FeldRoh")]
pub struct Feld {
    pub name: String,
    #[serde(rename = "description", alias = "beschreibung", default)]
    pub beschreibung: String,
    #[serde(rename = "source", alias = "quelle")]
    pub quelle: Quelle,
    #[serde(rename = "required", alias = "pflicht", default = "wahr")]
    pub pflicht: bool,
    #[serde(rename = "default", alias = "standard", default)]
    pub standard: Option<Wert>,
    /// Optionaler Hilfe-Link neben dem Feld, z. B. „Token in Outline erstellen“.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<FeldLink>,
    /// Wie das Feld dargestellt wird; fehlt der Wert in alten Daten, gilt Text.
    #[serde(rename = "kind", alias = "art", default)]
    pub art: FeldArt,
    /// Anzeige statt des Feldnamens, z. B. „SAP-Benutzer“.
    #[serde(
        rename = "title",
        alias = "titel",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub titel: Option<String>,
}

impl Default for Feld {
    fn default() -> Self {
        Self {
            name: String::new(),
            beschreibung: String::new(),
            quelle: Quelle::Server,
            pflicht: true,
            standard: None,
            link: None,
            art: FeldArt::Text,
            titel: None,
        }
    }
}

/// Ein Link, den das Fenster neben einem Feld als Knopf zeigt und im Browser öffnet.
/// `url` darf Platzhalter `${feld}` anderer Felder enthalten; der Knopf erscheint
/// erst, wenn alle verwendeten Felder einen Wert haben ([`link_aufloesen`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeldLink {
    pub text: String,
    pub url: String,
}

/// Setzt die Werte in die Link-Adresse ein. `None`, solange ein verwendetes Feld
/// fehlt oder das Ergebnis nicht mit `http://` oder `https://` beginnt.
/// Ein Schrägstrich am Ende eines Werts wird vor dem Einsetzen entfernt,
/// damit `${url}/settings` auch bei `https://wiki.example/` passt.
pub fn link_aufloesen(link: &FeldLink, werte: &Werte) -> Option<String> {
    let bereinigt: Werte = werte
        .iter()
        .map(|(k, v)| {
            (
                k.clone(),
                Wert::Text(v.as_str().trim().trim_end_matches('/').to_string()),
            )
        })
        .filter(|(_, v)| !v.is_empty())
        .collect();
    let url = ersetzen(&link.url, &bereinigt);
    let fertig = !url.contains("${");
    let sicher = url.starts_with("https://") || url.starts_with("http://");
    (fertig && sicher).then_some(url)
}

fn wahr() -> bool {
    true
}

/// Die Leseform eines Felds. Sie ist absichtlich dieselbe Struktur: gelesen
/// wird erst, dann wird der Standard eines Schalters zum Wahrheitswert.
#[derive(Debug, Clone, Deserialize)]
struct FeldRoh {
    name: String,
    #[serde(rename = "description", alias = "beschreibung", default)]
    beschreibung: String,
    #[serde(rename = "source", alias = "quelle")]
    quelle: Quelle,
    #[serde(rename = "required", alias = "pflicht", default = "wahr")]
    pflicht: bool,
    #[serde(rename = "default", alias = "standard", default)]
    standard: Option<Wert>,
    #[serde(default)]
    link: Option<FeldLink>,
    #[serde(rename = "kind", alias = "art", default)]
    art: FeldArt,
    #[serde(rename = "title", alias = "titel", default)]
    titel: Option<String>,
}

impl From<FeldRoh> for Feld {
    fn from(roh: FeldRoh) -> Self {
        let standard = if roh.art == FeldArt::Schalter {
            roh.standard.map(Wert::als_schalter)
        } else {
            roh.standard
        };
        Feld {
            name: roh.name,
            beschreibung: roh.beschreibung,
            quelle: roh.quelle,
            pflicht: roh.pflicht,
            standard,
            link: roh.link,
            art: roh.art,
            titel: roh.titel,
        }
    }
}

impl Eintrag {
    /// Die Werte der Schalterfelder dieses Eintrags als Wahrheitswert führen.
    ///
    /// Alte Daten schreiben `"an"`/`"aus"`; die API (v2) und alle
    /// Konfigurationsdateien schreiben `true`/`false`. Unbekannte Feldnamen
    /// bleiben, wie sie sind – was nicht zu einem Feld gehört, ist keine
    /// Struktur, die dieser Eintrag kennt.
    pub fn schalter_normalisieren(&self, werte: &mut Werte) {
        for feld in &self.felder {
            if feld.art != FeldArt::Schalter {
                continue;
            }
            if let Some(wert) = werte.remove(&feld.name) {
                werte.insert(feld.name.clone(), wert.als_schalter());
            }
        }
    }

    /// Ist das Feld ein Schalter?
    pub fn ist_schalter(&self, name: &str) -> bool {
        self.felder
            .iter()
            .any(|feld| feld.name == name && feld.art == FeldArt::Schalter)
    }
}

/// Ein MCP-Tool in der Bibliothek.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Eintrag {
    pub id: EintragId,
    pub version: String,
    #[serde(rename = "title", alias = "titel")]
    pub titel: String,
    #[serde(rename = "description", alias = "beschreibung", default)]
    pub beschreibung: String,
    #[serde(rename = "origin", alias = "herkunft")]
    pub herkunft: Herkunft,
    #[serde(rename = "runtime", alias = "laufzeit")]
    pub laufzeit: Laufzeit,
    #[serde(rename = "fields", alias = "felder", default)]
    pub felder: Vec<Feld>,
    /// Abgeschaltet: bleibt in Bibliothek und Sätzen, wird aber auf keinem Gerät
    /// ausgeführt. Fehlt das Feld (ältere Daten), gilt der Eintrag als aktiv.
    #[serde(rename = "active", alias = "aktiv", default = "wahr")]
    pub aktiv: bool,
    /// Braucht das Tool eine Anmeldung des Users (z. B. Microsoft im Browser)?
    /// Dann bietet das Client-Fenster „Anmelden“ an; ein Agent löst sie nie aus.
    #[serde(
        rename = "signIn",
        alias = "anmeldung",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub anmeldung: Option<Anmeldung>,
    /// Hat das Tool eine eigene Einrichtungsseite (Profile, Zugänge)? Dann bietet
    /// das Client-Fenster „Einrichten“ an. Zugangsdaten gehen so nie durch einen Agenten.
    #[serde(
        rename = "setup",
        alias = "einrichtung",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub einrichtung: Option<Einrichtung>,
    /// Mehrere gleichartige Zugänge (z. B. SSH-Verbindungen), die der User im
    /// Client-Fenster nach und nach anlegt. Siehe [`Mehrfach`].
    #[serde(
        rename = "multiple",
        alias = "mehrfach",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub mehrfach: Option<Mehrfach>,
    /// Der Befehl **„Verbindung testen“** (Aufgabe 42): eine Argumentliste für
    /// **dasselbe** Programm mit **derselben** Umgebung und denselben
    /// `${feld}`-Ersetzungen wie die Laufzeit – wie [`Einrichtung`] und
    /// [`Anmeldung`]. Exit 0 heißt „die Verbindung steht“ (Text auf stdout),
    /// alles andere ist ein Fehler (Text auf stderr). Geheimwerte erscheinen
    /// nie in der Ausgabe. Fehlt die Liste oder ist sie leer, bietet das
    /// Fenster keinen Knopf an.
    #[serde(
        rename = "connectionTest",
        alias = "verbindungstest",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub verbindungstest: Vec<String>,
}

/// Beschreibung einer Liste von Zugängen, die der User selbst pflegt.
///
/// Der Client speichert je Zugang einen Namen und Werte zu `felder`
/// (`Quelle::Geheim` in der Tresor-Datei, sonst in der Client-Konfiguration) und
/// übergibt beim Start **alle** Zugänge als JSON in der Umgebungsvariable
/// [`MEHRFACH_UMGEBUNG`]:
/// `[{"name": "web-01", "werte": {"host": "…", "passwort": "…"}}, …]`.
/// `Quelle::Server` ist hier nicht erlaubt (die Liste gehört dem User).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mehrfach {
    /// Überschrift der Liste, z. B. „Verbindungen“.
    #[serde(rename = "title", alias = "titel")]
    pub titel: String,
    /// Bezeichnung eines Elements, z. B. „Verbindung“.
    #[serde(rename = "singular", alias = "einzahl")]
    pub einzahl: String,
    #[serde(rename = "fields", alias = "felder")]
    pub felder: Vec<Feld>,
}

/// Name der Umgebungsvariable, in der der Client die Zugänge übergibt.
pub const MEHRFACH_UMGEBUNG: &str = "QUIVER_ZUGAENGE";

/// Ein Zugang aus einer [`Mehrfach`]-Liste, wie er dem Tool übergeben wird.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zugang {
    pub name: String,
    /// **Tool-Vertrag, unverändert:** der Schlüssel heißt `werte`, die Werte
    /// sind Zeichenketten. Ein Schalter wird hier `true`/`false` geschrieben.
    #[serde(rename = "werte", alias = "values", serialize_with = "als_text_karte")]
    pub werte: Werte,
}

/// Eine Wertkarte als Karte von Zeichenketten schreiben (Tool-Vertrag).
fn als_text_karte<S>(karte: &Werte, serializer: S) -> Result<S::Ok, S::Error>
where
    S: serde::Serializer,
{
    use serde::ser::SerializeMap;
    let mut karte_aus = serializer.serialize_map(Some(karte.len()))?;
    for (name, wert) in karte {
        karte_aus.serialize_entry(name, wert.as_str())?;
    }
    karte_aus.end()
}

/// Namen von Zugängen: `a-z0-9-_`, 1–40 Zeichen, eindeutig.
pub fn zugangsname_gueltig(name: &str) -> bool {
    (1..=40).contains(&name.len())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Zwei Zugangsnamen meinen denselben Zugang, wenn sie sich nur in Groß- und
/// Kleinschreibung unterscheiden (`BL4_900` = `bl4_900`) – sonst gäbe es zwei
/// Zugänge, die für einen Agenten gleich aussehen.
pub fn zugangsname_gleich(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// Wie der Client die Einrichtung eines `Stdio`-Tools startet (SPEC.md §7).
///
/// `einrichten` ist eine Argumentliste für **dasselbe** Programm mit **derselben**
/// Umgebung wie die Laufzeit. Der Befehl öffnet selbst eine Seite im Browser und
/// endet, wenn der User sie abschließt (Exit 0) oder abbricht (Exit 1).
/// Beispiel quiver-outline: `["einrichten"]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Einrichtung {
    #[serde(rename = "run", alias = "einrichten")]
    pub einrichten: Vec<String>,
}

/// Wie der Client die Anmeldung eines `Stdio`-Tools steuert (SPEC.md §7).
///
/// Jeder Befehl ist eine Argumentliste für **dasselbe** Programm mit **derselben**
/// Umgebung wie die Laufzeit des Eintrags (Platzhalter `${feld}` gelten auch hier).
/// Beispiel quiver-m365: `["anmelden"]`, `["status"]`, `["abmelden"]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anmeldung {
    /// Öffnet den Browser, wartet auf die Anmeldung, Exit 0 = angemeldet.
    #[serde(rename = "login", alias = "anmelden")]
    pub anmelden: Vec<String>,
    /// Exit 0 = angemeldet, Exit 1 = nicht angemeldet, sonst Fehler.
    /// Die erste Zeile von stdout ist der Anzeigename des Kontos (optional).
    pub status: Vec<String>,
    /// Exit 0 = abgemeldet.
    #[serde(rename = "logout", alias = "abmelden")]
    pub abmelden: Vec<String>,
}

/// Wie ein vom Server vorbelegter Wert am Gerät gilt (Aufgabe 36).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Vorgabe {
    /// Vorbelegt, der User darf sie am Gerät ändern.
    #[serde(rename = "suggestion", alias = "vorschlag")]
    Vorschlag,
    /// Sichtbar, aber nicht änderbar: „von deiner Firma vorgegeben“.
    #[serde(rename = "fixed", alias = "fest")]
    Fest,
}

/// Ein Eintrag in einem Satz, mit den Werten, die der Admin vorbelegt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SatzEintrag {
    #[serde(rename = "entry", alias = "eintrag")]
    pub eintrag: EintragId,
    /// Vorbelegte Werte. Geheime Felder gehören nicht hierher (der Server
    /// lehnt sie ab, [`vorgaben_pruefen`]).
    #[serde(rename = "values", alias = "werte", default)]
    pub werte: Werte,
    /// Felder aus `werte`, die **fest** gelten (Aufgabe 36). Alle übrigen
    /// Werte sind Vorschläge. Fehlt die Liste (ältere Daten), ist alles ein
    /// Vorschlag.
    #[serde(
        rename = "fixed",
        alias = "fest",
        default,
        skip_serializing_if = "BTreeSet::is_empty"
    )]
    pub fest: BTreeSet<String>,
}

impl SatzEintrag {
    /// Ein Eintrag im Satz ohne jede Vorbelegung.
    pub fn neu(eintrag: impl Into<EintragId>) -> Self {
        Self {
            eintrag: eintrag.into(),
            werte: Werte::new(),
            fest: BTreeSet::new(),
        }
    }
}

/// Eine benannte Sammlung von Einträgen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Satz {
    pub id: SatzId,
    #[serde(rename = "title", alias = "titel")]
    pub titel: String,
    /// Bei widersprüchlichen Werten gewinnt die höhere Priorität (SPEC.md §5).
    #[serde(rename = "priority", alias = "prioritaet", default)]
    pub prioritaet: i32,
    #[serde(rename = "entries", alias = "eintraege", default)]
    pub eintraege: Vec<SatzEintrag>,
}

/// Eine Gruppe bekommt Sätze. Im MVP lokal auf dem Server, später aus Entra ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gruppe {
    pub id: GruppeId,
    #[serde(rename = "title", alias = "titel")]
    pub titel: String,
    #[serde(rename = "sets", alias = "saetze", default)]
    pub saetze: Vec<SatzId>,
    /// Entra-Objekt-Ids, die auf diese Gruppe abgebildet werden (Aufgabe 20).
    /// Namen sind änderbar und deshalb keine Grundlage für Rechte.
    #[serde(default)]
    pub entra: Vec<String>,
    /// Rolle, die Mitglieder dieser Gruppe bekommen (Aufgabe 24). Höchste
    /// gilt. `None` heißt: diese Gruppe vergibt keine Rolle. Der Server legt
    /// eine Gruppe aus Entra **nie** mit einer Rolle an.
    #[serde(
        rename = "role",
        alias = "rolle",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub rolle: Option<Rolle>,
}

/// Ein eingebundenes Gerät.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Geraet {
    pub id: GeraetId,
    pub name: String,
    #[serde(rename = "groups", alias = "gruppen", default)]
    pub gruppen: Vec<GruppeId>,
    #[serde(rename = "locked", alias = "gesperrt", default)]
    pub gesperrt: bool,
}

/// Betriebssystem und Architektur eines Geräts (Aufgabe 37).
///
/// Der Client meldet beides; der Server sucht danach das Programm aus. Die
/// Namen sind die der Release-Archive aus quiver-tools (Aufgabe 38):
/// `windows`, `macos`, `linux` und `x64`, `arm64`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct System {
    pub system: String,
    pub arch: String,
}

impl System {
    /// Die Namen, die der Server kennt. Alles andere wird abgelehnt – kein
    /// Pfad, kein Name aus dem Netz wird je zu einem Ordner.
    pub const SYSTEME: [&'static str; 3] = ["windows", "macos", "linux"];
    /// Die Architekturen, die der Server kennt.
    pub const ARCHITEKTUREN: [&'static str; 2] = ["x64", "arm64"];

    /// Das System dieses Prozesses.
    pub fn dieses() -> Self {
        Self {
            system: match std::env::consts::OS {
                "linux" => "linux",
                "macos" => "macos",
                "windows" => "windows",
                anderes => anderes,
            }
            .to_string(),
            arch: match std::env::consts::ARCH {
                "x86_64" | "x86" => "x64",
                "aarch64" | "arm64" => "arm64",
                anderes => anderes,
            }
            .to_string(),
        }
    }

    /// Aus zwei Angaben (etwa aus einer Abfrage) ein geprüftes System bauen.
    ///
    /// `None` heißt: eine der beiden Angaben ist unbekannt. Der Server nimmt
    /// dann keine Programme an – lieber nichts als das falsche.
    pub fn aus_teilen(system: &str, arch: &str) -> Option<Self> {
        let system = system.trim().to_ascii_lowercase();
        let arch = arch.trim().to_ascii_lowercase();
        if Self::SYSTEME.contains(&system.as_str()) && Self::ARCHITEKTUREN.contains(&arch.as_str())
        {
            return Some(Self { system, arch });
        }
        None
    }
}

/// Ein Programm, das der Server für die Geräte bereithält (Aufgabe 37).
///
/// Der Client lädt genau diese Datei und prüft sie gegen `sha256` und
/// `groesse`. Was hier steht, ist die einzige Wahrheit über das Programm –
/// kein Pfad vom Server wird je als Pfad benutzt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Programm {
    /// Der Programmname, z. B. `quiver-devops`.
    pub name: String,
    /// Die Fassung aus dem Release; `unbekannt` bei einem Programm, das der
    /// Betreiber selbst abgelegt hat.
    pub version: String,
    /// Größe in Bytes.
    #[serde(rename = "size", alias = "groesse")]
    pub groesse: u64,
    /// SHA-256 über die Datei, klein und hexadezimal.
    pub sha256: String,
    /// Betriebssystem (`linux`, `macos`, `windows`).
    pub system: String,
    /// Architektur (`x64`, `arm64`).
    pub arch: String,
}

impl Programm {
    /// Passt dieses Programm zu diesem System?
    pub fn passt(&self, system: &System) -> bool {
        self.system == system.system && self.arch == system.arch
    }
}

/// Ist dieser Programmname einer, den der Server verteilt (Aufgabe 37)?
///
/// Verteilt werden nur die eigenen Programme (`quiver-*`), und nur als
/// reiner Name: `npx`, `uvx`, `docker` und Pfade zu eigenen Programmen
/// laufen unverändert auf dem Gerät. Leerzeichen am Rand sind **kein**
/// Programmname: der Name wird Teil eines Ordners, deshalb gilt er nur, wie er
/// dasteht.
pub fn ist_verteilt(name: &str) -> bool {
    name.len() > "quiver-".len()
        && !name.contains('/')
        && !name.contains('\\')
        && name.starts_with("quiver-")
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

/// Der Name eines verteilten Programms aus einem Befehl (Aufgabe 37).
///
/// `Some(name)` heißt: der Eintrag erwartet ein Programm, das der Server
/// verteilt. Das ist ein bloßer Name (`quiver-devops`) oder der Dateiname
/// eines Pfades (`/pfad/auf/anderem/rechner/quiver-devops`,
/// `C:\…\quiver-devops.exe`) – ein Altbestand mit festem Pfad heilt sich damit.
/// `None` heißt: ein fremdes Programm (`npx`, `uvx`, `docker`, ein Pfad zu
/// einem eigenen Programm), das auf dem Gerät läuft, wie es dasteht.
///
/// Server und Client benutzen **diese** Funktion: was hier `Some` ist, wird
/// verteilt und nach dem Namen nachgeschlagen – nie nach dem Pfad.
pub fn verteiltes_programm(befehl: &str) -> Option<String> {
    let befehl = befehl.trim();
    if befehl.is_empty() {
        return None;
    }
    let dateiname = befehl.rsplit(['/', '\\']).next().unwrap_or(befehl).trim();
    // `.exe` fällt weg (Windows) – der Vergleich ist unabhängig von der
    // Schreibweise, die Länge bleibt dabei gleich.
    let ohne_exe = if dateiname.to_ascii_lowercase().ends_with(".exe") {
        &dateiname[..dateiname.len() - 4]
    } else {
        dateiname
    };
    ist_verteilt(ohne_exe).then(|| ohne_exe.to_string())
}

/// Was auf einem Gerät laufen soll: Eintrag + vom Server gefüllte Werte.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SollEintrag {
    #[serde(rename = "entry", alias = "eintrag")]
    pub eintrag: Eintrag,
    /// Felder mit `Quelle::Server` und die Vorschläge bzw. festen Vorgaben
    /// für Felder mit Quelle „Gerät“ (Aufgabe 36). Geheimes steht hier nie.
    #[serde(rename = "values", alias = "werte")]
    pub werte: Werte,
    /// Felder aus `werte`, die fest gelten. Fehlt die Liste (ältere Server),
    /// ist alles ein Vorschlag.
    #[serde(
        rename = "fixed",
        alias = "fest",
        default,
        skip_serializing_if = "BTreeSet::is_empty"
    )]
    pub fest: BTreeSet<String>,
}

impl SollEintrag {
    /// Ein Soll-Eintrag ohne Werte.
    pub fn neu(eintrag: Eintrag) -> Self {
        Self {
            eintrag,
            werte: Werte::new(),
            fest: BTreeSet::new(),
        }
    }

    /// Fingerabdruck über Eintrag und Werte: ändert er sich, startet der Client neu.
    /// Die festen Vorgaben gehören dazu – eine Änderung wirkt beim nächsten
    /// Abgleich, ohne dass sich jemand neu anmeldet (Aufgabe 36).
    pub fn fingerabdruck(&self) -> String {
        let json = serde_json::to_vec(self).expect("SollEintrag ist serialisierbar");
        hex::encode(Sha256::digest(json))
    }

    /// Wie das Feld vom Server vorgegeben ist: Vorschlag oder fest, mit Wert.
    /// `None` heißt: keine Vorbelegung.
    pub fn vorgabe(&self, name: &str) -> Option<(Vorgabe, &str)> {
        let wert = self
            .werte
            .get(name)
            .map(|wert| wert.as_str())
            .filter(|wert| !wert.is_empty())?;
        let art = if self.fest.contains(name) {
            Vorgabe::Fest
        } else {
            Vorgabe::Vorschlag
        };
        Some((art, wert))
    }

    /// Die Vorgaben des Eintrags, aufgeteilt nach Art — so zeigt sie das
    /// Fenster (fest ausgegraut, Vorschlag ausgefüllt und änderbar).
    pub fn vorgaben(&self) -> Vorgaben {
        let mut vorgaben = Vorgaben::default();
        for (name, wert) in &self.werte {
            if wert.is_empty() {
                continue;
            }
            if self.fest.contains(name) {
                vorgaben.fest.insert(name.clone(), wert.clone());
            } else {
                vorgaben.vorschlag.insert(name.clone(), wert.clone());
            }
        }
        vorgaben
    }
}

/// Vom Server vorgegebene Werte eines Eintrags, aufgeteilt für die Anzeige
/// am Gerät (Aufgabe 36).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vorgaben {
    /// Fest: sichtbar, nicht änderbar („von deiner Firma vorgegeben“).
    #[serde(
        rename = "fixed",
        alias = "fest",
        default,
        skip_serializing_if = "Werte::is_empty"
    )]
    pub fest: Werte,
    /// Vorschlag: vorbelegt, der User darf ihn ändern.
    #[serde(
        rename = "suggestion",
        alias = "vorschlag",
        default,
        skip_serializing_if = "Werte::is_empty"
    )]
    pub vorschlag: Werte,
}

impl Vorgaben {
    /// Gibt es für dieses Feld eine Vorgabe?
    pub fn hat(&self, name: &str) -> bool {
        self.fest.contains_key(name) || self.vorschlag.contains_key(name)
    }

    /// Gibt es überhaupt keine Vorgabe?
    pub fn ist_leer(&self) -> bool {
        self.fest.is_empty() && self.vorschlag.is_empty()
    }
}

/// Der Soll-Zustand eines Geräts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Soll {
    /// Fingerabdruck über alle Einträge und Programme; gleich = nichts zu tun.
    pub revision: String,
    #[serde(rename = "entries", alias = "eintraege")]
    pub eintraege: Vec<SollEintrag>,
    /// Die Programme, die der Server für dieses Gerät und **sein** System
    /// bereithält (Aufgabe 37). Welches Programm zu welchem Eintrag gehört,
    /// sagt der Programmname im Befehl des Eintrags. Ein Eintrag, dessen
    /// Programm hier fehlt, gibt es für dieses System nicht.
    #[serde(rename = "programs", alias = "programme", default)]
    pub programme: Vec<Programm>,
}

impl Soll {
    pub fn neu(eintraege: Vec<SollEintrag>) -> Self {
        Self::neu_mit(eintraege, Vec::new())
    }

    /// Ein Soll mit den Programmen, die der Server für dieses System hat.
    ///
    /// Die Programme gehören in die Revision: ändert sich ein Programm (neue
    /// Fassung, andere Prüfsumme), ist das eine neue Revision – und damit ein
    /// Anlass für jeden Client, nachzusehen (Aufgabe 37).
    pub fn neu_mit(mut eintraege: Vec<SollEintrag>, mut programme: Vec<Programm>) -> Self {
        eintraege.sort_by(|a, b| a.eintrag.id.cmp(&b.eintrag.id));
        programme.sort_by(|a, b| a.name.cmp(&b.name));
        let revision = revision_aus(&eintraege, &programme);
        Self {
            revision,
            eintraege,
            programme,
        }
    }

    /// Dieselben Einträge mit einer anderen Programmliste (der Server rechnet
    /// das Soll ohne System, weil ein Gerät keins nennt).
    pub fn mit_programmen(mut self, mut programme: Vec<Programm>) -> Self {
        programme.sort_by(|a, b| a.name.cmp(&b.name));
        self.revision = revision_aus(&self.eintraege, &programme);
        self.programme = programme;
        self
    }

    /// Fingerabdruck eines Eintrags **samt seinem Programm** (Aufgabe 37): der
    /// Eintrag startet auch dann neu, wenn sich nur das Programm ändert, neu
    /// hinzukommt oder wegfällt. Ohne verteiltes Programm ist es der
    /// Fingerabdruck des Eintrags.
    pub fn fingerabdruck(&self, eintrag: &SollEintrag) -> String {
        let eigener = eintrag.fingerabdruck();
        let programm = match &eintrag.eintrag.laufzeit {
            Laufzeit::Stdio { befehl, .. } => {
                verteiltes_programm(befehl).and_then(|name| self.programm(&name))
            }
            _ => None,
        };
        match programm {
            Some(programm) => format!("{eigener}:{}", programm.sha256),
            None => eigener,
        }
    }

    /// Programme aus dem bisherigen Soll übernehmen, die ein Eintrag hier noch
    /// startet, der Server aber nicht mehr mitliefert.
    ///
    /// Ein zugewiesener Eintrag ohne Programm ist kein Auftrag, das Programm zu
    /// löschen, sondern ein Fehler auf dem Server (Tools-Ordner leer, falsche
    /// Fassung im Mount, Deploy halb durch). Dann bleibt die bisherige Fassung
    /// liegen und läuft weiter – geprüft wie jede andere vor jedem Start
    /// (Prüfsumme und offizielles Release). Weg ist ein Programm erst, wenn
    /// **kein** Eintrag es mehr startet.
    ///
    /// Die Revision bleibt die des Servers: der Client meldet, was er bekommen
    /// hat, und fragt nach, sobald der Server ein anderes Soll hat.
    ///
    /// Gibt die Namen der übernommenen Programme zurück.
    pub fn fehlende_programme_behalten(&mut self, bisher: &Soll) -> Vec<String> {
        let mut behalten: Vec<String> = Vec::new();
        for eintrag in &self.eintraege {
            let Laufzeit::Stdio { befehl, .. } = &eintrag.eintrag.laufzeit else {
                continue;
            };
            let Some(name) = verteiltes_programm(befehl) else {
                continue;
            };
            if self.programm(&name).is_some() || behalten.contains(&name) {
                continue;
            }
            if let Some(alt) = bisher.programm(&name) {
                self.programme.push(alt.clone());
                behalten.push(name);
            }
        }
        self.programme.sort_by(|a, b| a.name.cmp(&b.name));
        behalten
    }

    /// Das Programm zu einem Programmnamen, falls der Server es hat.
    pub fn programm(&self, name: &str) -> Option<&Programm> {
        self.programme.iter().find(|programm| programm.name == name)
    }
}

/// Der Fingerabdruck eines Solls: Einträge und Programme.
fn revision_aus(eintraege: &[SollEintrag], programme: &[Programm]) -> String {
    let mut h = Sha256::new();
    for e in eintraege {
        h.update(e.fingerabdruck());
    }
    for p in programme {
        h.update(p.name.as_bytes());
        h.update(p.version.as_bytes());
        h.update(p.groesse.to_le_bytes());
        h.update(p.sha256.as_bytes());
        h.update(p.system.as_bytes());
        h.update(p.arch.as_bytes());
    }
    hex::encode(h.finalize())
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SollFehler {
    #[error("Satz {satz} verweist auf unbekannten Eintrag {eintrag}")]
    UnbekannterEintrag { satz: SatzId, eintrag: EintragId },
    #[error("Feld {feld} von {eintrag}: Sätze {a} und {b} haben gleiche Priorität und verschiedene Werte")]
    Widerspruch {
        eintrag: EintragId,
        feld: String,
        a: SatzId,
        b: SatzId,
    },
}

/// Berechnet den Soll-Zustand eines Geräts (SPEC.md §5).
///
/// Vereinigung aller Sätze aller Gruppen des Geräts. Gesperrte Geräte
/// bekommen nichts. Nur `Quelle::Server`-Felder werden übernommen; bei
/// widersprüchlichen Werten gewinnt die höhere Priorität, Gleichstand ist ein
/// Fehler.
pub fn soll_berechnen(
    geraet: &Geraet,
    gruppen: &[Gruppe],
    saetze: &[Satz],
    eintraege: &[Eintrag],
) -> Result<Soll, SollFehler> {
    if geraet.gesperrt {
        return Ok(Soll::neu(Vec::new()));
    }
    let satz_ids: BTreeSet<&SatzId> = gruppen
        .iter()
        .filter(|g| geraet.gruppen.contains(&g.id))
        .flat_map(|g| g.saetze.iter())
        .collect();

    // Eintrag → Feld → was gilt (Priorität, Satz, Wert, fest)
    let mut gewaehlt: BTreeMap<&EintragId, BTreeMap<String, Gewaehlt>> = BTreeMap::new();
    for satz in saetze.iter().filter(|s| satz_ids.contains(&s.id)) {
        for se in &satz.eintraege {
            let eintrag = eintraege
                .iter()
                .find(|e| e.id == se.eintrag)
                .ok_or_else(|| SollFehler::UnbekannterEintrag {
                    satz: satz.id.clone(),
                    eintrag: se.eintrag.clone(),
                })?;
            if !eintrag.aktiv {
                continue;
            }
            let felder = gewaehlt.entry(&eintrag.id).or_default();
            for (name, wert) in &se.werte {
                // Geheimes kommt nie vom Server; unbekannte Felder (ältere
                // Daten) wirken nicht (Aufgabe 36).
                let Some(feld) = eintrag.felder.iter().find(|f| &f.name == name) else {
                    continue;
                };
                if feld.quelle == Quelle::Geheim || wert.is_empty() {
                    continue;
                }
                let wert = if feld.art == FeldArt::Schalter {
                    wert.clone().als_schalter()
                } else {
                    wert.clone()
                };
                let fest = se.fest.contains(name);
                match felder
                    .get(name)
                    .map(|g| (g.prioritaet, g.wert.clone(), g.fest))
                {
                    Some((p, _, _)) if p > satz.prioritaet => {}
                    Some((p, alt, _)) if p == satz.prioritaet && alt != wert => {
                        return Err(SollFehler::Widerspruch {
                            eintrag: eintrag.id.clone(),
                            feld: name.clone(),
                            a: felder[name].satz.clone(),
                            b: satz.id.clone(),
                        });
                    }
                    // Gleicher Wert, gleiche Priorität: „fest“ ist die
                    // strengere Ansage und gewinnt.
                    Some((p, _, alt_fest)) if p == satz.prioritaet => {
                        if fest && !alt_fest {
                            if let Some(gewaehlt) = felder.get_mut(name) {
                                gewaehlt.fest = true;
                            }
                        }
                    }
                    _ => {
                        felder.insert(
                            name.clone(),
                            Gewaehlt {
                                prioritaet: satz.prioritaet,
                                satz: satz.id.clone(),
                                wert,
                                fest,
                            },
                        );
                    }
                }
            }
        }
    }

    let liste = gewaehlt
        .into_iter()
        .map(|(id, felder)| {
            let eintrag = eintraege
                .iter()
                .find(|e| &e.id == id)
                .expect("oben gefunden");
            let mut soll = SollEintrag::neu(eintrag.clone());
            for (name, gewaehlt) in felder {
                if gewaehlt.fest {
                    soll.fest.insert(name.clone());
                }
                soll.werte.insert(name, gewaehlt.wert);
            }
            soll
        })
        .collect();
    Ok(Soll::neu(liste))
}

/// Was ein Satz für ein Feld festlegt, solange die Prioritäten streiten.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Gewaehlt {
    prioritaet: i32,
    satz: SatzId,
    wert: Wert,
    fest: bool,
}

/// Prüft die Vorbelegung eines Satz-Eintrags (Aufgabe 36).
///
/// - Geheime Felder lassen sich **nicht** vorbelegen – weder als Vorschlag
///   noch fest. Der Wert gehört ans Gerät.
/// - Ein Schalter am Gerät lässt sich nur auf seinen **Standard** vorbelegen –
///   als Vorschlag wie fest. Der Standard ist die sichere Stellung („Schreiben“
///   aus, „Zertifikat prüfen“ an): der Admin kann sie festschreiben, aber nichts
///   heimlich freigeben oder abschwächen. Wer das Gerät benutzt, entscheidet.
/// - „Fest“ ohne Wert ist keine Vorgabe.
///
/// Unbekannte Feldnamen bleiben stehen (ältere Daten); sie wirken nicht.
/// `Ok(())` heißt: die Vorbelegung taugt.
/// `an` oder `aus` – wie ein Schalterwert gemeint ist.
fn schalter_stellung(wert: &str) -> &'static str {
    match wert.trim().to_ascii_lowercase().as_str() {
        "an" | "ja" | "1" | "true" | "ein" | "on" | "yes" => "an",
        _ => "aus",
    }
}

pub fn vorgaben_pruefen(eintrag: &Eintrag, satz_eintrag: &SatzEintrag) -> Result<(), String> {
    for feld in &eintrag.felder {
        let wert = satz_eintrag.werte.get(&feld.name);
        let fest = satz_eintrag.fest.contains(&feld.name);
        if feld.quelle == Quelle::Geheim && (wert.is_some() || fest) {
            return Err(format!(
                "Das Feld „{}“ von {} ist geheim und lässt sich nicht vorbelegen",
                feld.name, eintrag.id
            ));
        }
        if feld.art == FeldArt::Schalter && feld.quelle != Quelle::Server {
            if let Some(wert) = wert.filter(|wert| !wert.is_empty()) {
                let sicher = schalter_stellung(
                    feld.standard
                        .as_ref()
                        .map(|wert| wert.as_str())
                        .unwrap_or("aus"),
                );
                if schalter_stellung(wert.as_str()) != sicher {
                    return Err(format!(
                        "Der Schalter „{}“ von {} lässt sich nur auf „{sicher}“ vorbelegen",
                        feld.name, eintrag.id
                    ));
                }
            }
        }
        if !fest {
            continue;
        }
        if wert.filter(|wert| !wert.is_empty()).is_none() {
            return Err(format!(
                "Das Feld „{}“ von {} ist fest vorgegeben, hat aber keinen Wert",
                feld.name, eintrag.id
            ));
        };
    }
    Ok(())
}

/// Ein Feld, das am Gerät noch fehlt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FehlendesFeld {
    pub name: String,
    #[serde(rename = "description", alias = "beschreibung")]
    pub beschreibung: String,
    #[serde(rename = "source", alias = "quelle")]
    pub quelle: Quelle,
}

/// Setzt die Konfiguration in Schichten zusammen (SPEC.md §6) und ersetzt
/// `${feld}` in der Laufzeit.
///
/// Reihenfolge je Feld (Aufgabe 36): fest vom Server → Gerät → Vorschlag vom
/// Server → Standard des Felds. Geheime Felder kommen immer vom Gerät
/// (`geheim`), der Server gibt sie nie vor.
///
/// Fehlen Pflichtfelder, kommt die Liste zurück, damit das Fenster genau diese
/// abfragt.
pub fn konfig_zusammensetzen(
    soll: &SollEintrag,
    lokal: &Werte,
    geheim: &Werte,
) -> Result<Laufzeit, Vec<FehlendesFeld>> {
    let mut werte = Werte::new();
    let mut fehlend = Vec::new();
    for feld in &soll.eintrag.felder {
        let am_geraet = match feld.quelle {
            Quelle::Client => lokal.get(&feld.name),
            Quelle::Geheim => geheim.get(&feld.name),
            Quelle::Server => None,
        }
        .cloned()
        .filter(|wert| !wert.is_empty());
        // Geheimes gibt der Server nie vor – auch nicht, wenn alte Daten es
        // enthielten.
        let vom_server = if feld.quelle == Quelle::Geheim {
            None
        } else {
            soll.vorgabe(&feld.name)
        };
        let wert = match (vom_server, am_geraet) {
            (Some((Vorgabe::Fest, wert)), _) => Some(Wert::Text(wert.to_string())),
            (_, Some(wert)) => Some(wert),
            (Some((Vorgabe::Vorschlag, wert)), None) => Some(Wert::Text(wert.to_string())),
            (None, None) => None,
        }
        .or_else(|| feld.standard.clone());
        match wert {
            Some(w) => {
                werte.insert(feld.name.clone(), w);
            }
            None if feld.pflicht => fehlend.push(FehlendesFeld {
                name: feld.name.clone(),
                beschreibung: feld.beschreibung.clone(),
                quelle: feld.quelle,
            }),
            None => {
                werte.insert(feld.name.clone(), Wert::Text(String::new()));
            }
        }
    }
    if !fehlend.is_empty() {
        return Err(fehlend);
    }
    let r = |s: &str| ersetzen(s, &werte);
    let rm = |m: &Werte| {
        m.iter()
            .map(|(k, v)| (k.clone(), Wert::Text(r(v.as_str()))))
            .collect()
    };
    Ok(match &soll.eintrag.laufzeit {
        Laufzeit::Stdio {
            befehl,
            argumente,
            umgebung,
        } => Laufzeit::Stdio {
            befehl: r(befehl),
            argumente: argumente.iter().map(|a| r(a)).collect(),
            umgebung: rm(umgebung),
        },
        Laufzeit::Remote { url, kopfzeilen } => Laufzeit::Remote {
            url: r(url),
            kopfzeilen: rm(kopfzeilen),
        },
    })
}

/// Ersetzt `${name}` durch den Wert; unbekannte Platzhalter bleiben stehen.
pub fn ersetzen(text: &str, werte: &Werte) -> String {
    let mut aus = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        aus.push_str(&rest[..start]);
        let nach = &rest[start + 2..];
        match nach.find('}') {
            Some(ende) => {
                let name = &nach[..ende];
                match werte.get(name) {
                    Some(w) => aus.push_str(w.as_str()),
                    None => aus.push_str(&rest[start..start + 2 + ende + 1]),
                }
                rest = &nach[ende + 1..];
            }
            None => {
                aus.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    aus.push_str(rest);
    aus
}

/// Was der Client tun muss.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "entry", rename_all = "kebab-case")]
pub enum Aktion {
    #[serde(rename = "start", alias = "starten")]
    Starten(EintragId),
    #[serde(rename = "restart", alias = "neustarten")]
    Neustarten(EintragId),
    #[serde(rename = "stop", alias = "stoppen")]
    Stoppen(EintragId),
}

/// Soll gegen Ist (Eintrag → Fingerabdruck dessen, was gerade läuft).
/// Ergebnis ist sortiert: erst Stoppen, dann Neustarten, dann Starten.
pub fn abgleichen(soll: &Soll, ist: &BTreeMap<EintragId, String>) -> Vec<Aktion> {
    let mut stoppen = Vec::new();
    let mut neu = Vec::new();
    let mut starten = Vec::new();
    for id in ist.keys() {
        if !soll.eintraege.iter().any(|e| &e.eintrag.id == id) {
            stoppen.push(Aktion::Stoppen(id.clone()));
        }
    }
    for e in &soll.eintraege {
        match ist.get(&e.eintrag.id) {
            None => starten.push(Aktion::Starten(e.eintrag.id.clone())),
            Some(fa) if *fa != soll.fingerabdruck(e) => {
                neu.push(Aktion::Neustarten(e.eintrag.id.clone()))
            }
            Some(_) => {}
        }
    }
    stoppen.into_iter().chain(neu).chain(starten).collect()
}

/// Tool-Name, wie der Agent ihn sieht: `<eintrag>__<tool>`.
pub fn tool_name(eintrag: &EintragId, tool: &str) -> String {
    format!("{}__{}", eintrag.0, tool)
}

/// Wie lang eine Kennung höchstens sein darf.
pub const KENNUNG_MAX: usize = 40;

/// Das Präfix der eigenen Werkzeuge des Clients – kein Eintrag darf so heißen.
pub const RESERVIERTE_KENNUNG: &str = "quiver";

/// Warum eine Kennung nicht taugt – `None` heißt: sie taugt.
///
/// Eine Kennung wird Teil jedes Werkzeugnamens (`<kennung>__<werkzeug>`).
/// Deshalb nur Kleinbuchstaben, Ziffern und `-`, höchstens [`KENNUNG_MAX`]
/// Zeichen, kein `__` (das trennt Kennung und Werkzeug) und nicht
/// [`RESERVIERTE_KENNUNG`] (so heißen die Werkzeuge des Clients selbst).
pub fn kennung_fehler(id: &str) -> Option<&'static str> {
    if id.is_empty() {
        return Some("Die Kennung ist leer");
    }
    if id.chars().count() > KENNUNG_MAX {
        return Some("Die Kennung ist länger als 40 Zeichen");
    }
    if id.contains("__") {
        return Some("Die Kennung darf kein __ enthalten");
    }
    if !id
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Some("Die Kennung darf nur a–z, 0–9 und - enthalten");
    }
    if id == RESERVIERTE_KENNUNG {
        return Some("Die Kennung quiver ist für die Werkzeuge des Clients selbst reserviert");
    }
    None
}

/// Ist `version` mindestens `mindestens` (beides `major.minor.patch`)?
///
/// Verglichen wird Zahl für Zahl; fehlende Stellen gelten als 0. Eine
/// Vorabfassung (`0.4.0-beta.1`) ist **kleiner** als ihre Fassung – der
/// Vertrag „Schlüssel vom Client“ gilt erst für die echte 0.4.0. Was keine
/// Zahl ist, gilt als zu alt: lieber kein Schlüssel als ein falscher.
pub fn fassung_mindestens(version: &str, mindestens: &str) -> bool {
    let (ist, ist_vorab) = fassung_zerlegen(version);
    let (soll, _) = fassung_zerlegen(mindestens);
    let (Some(ist), Some(soll)) = (ist, soll) else {
        return false;
    };
    match ist.cmp(&soll) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => !ist_vorab,
    }
}

/// `"1.2.3-beta.1"` → `([1,2,3], true)`; `None`, wenn kein Zahlenteil taugt.
fn fassung_zerlegen(version: &str) -> (Option<[u64; 3]>, bool) {
    let version = version.trim();
    let (basis, zusatz) = match version.find(['-', '+']) {
        Some(stelle) => (&version[..stelle], &version[stelle..]),
        None => (version, ""),
    };
    let mut teile = [0u64; 3];
    let mut anzahl = 0;
    for (stelle, teil) in basis.split('.').enumerate() {
        if stelle >= 3 || teil.is_empty() {
            return (None, false);
        }
        // Nur Ziffern: `1.2.x` ist keine Fassung.
        if !teil.bytes().all(|byte| byte.is_ascii_digit()) {
            return (None, false);
        }
        match teil.parse::<u64>() {
            Ok(zahl) => teile[stelle] = zahl,
            Err(_) => return (None, false),
        }
        anzahl = stelle + 1;
    }
    if anzahl == 0 {
        return (None, false);
    }
    (Some(teile), zusatz.starts_with('-'))
}

/// Ist die Kennung eines Eintrags brauchbar ([`kennung_fehler`])?
pub fn kennung_gueltig(id: &str) -> bool {
    kennung_fehler(id).is_none()
}

#[cfg(test)]
mod tests;
