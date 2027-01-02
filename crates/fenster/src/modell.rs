// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Das Modell des Fensters: der Stand des Kerns ([`quiver_client::Modell`])
//! plus das, was nur die Oberfläche betrifft — offene Seite, offener Dialog,
//! Eingaben, Theme und Sprache. Ein anderer Zustand ist nicht erlaubt
//! (AGENTS.md §2.1); die Ansichten lesen ihn und legen Aktionen ab.

use std::collections::BTreeSet;
use std::path::PathBuf;

use quiver_client::protokoll::Zeitraum;
use quiver_client::{Aufruf, EintragSicht, Modell, Vorschau, Zeile, Zusammenfassung};
use quiver_domain::{EintragId, FeldArt, FeldLink, Werte};

use crate::app::Aktion;
use crate::bausteine::Icon;
use crate::logik::{self, AgentArt};
use crate::profil::Einstellungen;
use crate::texte::Sprache;
use crate::thema::Thema;

/// Welche Seite offen ist.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Seite {
    Uebersicht,
    Verbindung,
    #[default]
    Tools,
    Apps,
    Agenten,
    Protokoll,
}

impl Seite {
    pub const ALLE: [Seite; 6] = [
        Seite::Uebersicht,
        Seite::Verbindung,
        Seite::Tools,
        Seite::Apps,
        Seite::Agenten,
        Seite::Protokoll,
    ];

    /// Name für die Bildschirmfotos und die Einstellungsdatei.
    pub fn name(self) -> &'static str {
        match self {
            Seite::Uebersicht => "uebersicht",
            Seite::Verbindung => "verbindung",
            Seite::Tools => "tools",
            Seite::Apps => "apps",
            Seite::Agenten => "agenten",
            Seite::Protokoll => "protokoll",
        }
    }

    /// Schlüssel des Anzeigenamens in `texte.json`.
    pub fn text_schluessel(self) -> &'static str {
        match self {
            Seite::Uebersicht => "nav.uebersicht",
            Seite::Verbindung => "nav.verbindung",
            Seite::Tools => "nav.tools",
            Seite::Apps => "nav.apps",
            Seite::Agenten => "nav.agenten",
            Seite::Protokoll => "nav.protokoll",
        }
    }

    /// Zeichen der Seite in der Navigation.
    pub fn icon(self) -> Icon {
        match self {
            Seite::Uebersicht => Icon::Geraet,
            Seite::Verbindung => Icon::Stecker,
            Seite::Tools => Icon::Paket,
            Seite::Apps => Icon::Apps,
            Seite::Agenten => Icon::Agent,
            Seite::Protokoll => Icon::Protokoll,
        }
    }
}

/// Welcher Reiter auf der Protokollseite offen ist (Aufgabe 17).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ProtokollReiter {
    #[default]
    Aufrufe,
    ToolLogs,
}

/// Was die Filterleiste der Protokollseite einstellt. Leere Namen heißen
/// „alle“.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtokollEingaben {
    pub eintrag: String,
    pub tool: String,
    pub agent: String,
    pub nur_fehler: bool,
    pub zeitraum: Zeitraum,
    /// Freitext im Reiter „Tool-Logs“.
    pub suche: String,
}

impl Default for ProtokollEingaben {
    fn default() -> Self {
        Self {
            eintrag: String::new(),
            tool: String::new(),
            agent: String::new(),
            nur_fehler: false,
            zeitraum: Zeitraum::Stunde,
            suche: String::new(),
        }
    }
}

/// Der Wert einer Eingabe: ein Text oder ein Schalter.
///
/// Seit 0.8 ist ein Ja/Nein ein echter Wahrheitswert – im Dialog, in
/// `state.json` und im Export. Alte Textwerte (`"an"`, `"aus"`) werden beim
/// Lesen zu [`Eingabewert::Schalter`]; geschrieben wird nur noch
/// `true`/`false`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Eingabewert {
    /// Ein Text, wie er im Feld steht.
    Text(String),
    /// Ein Schalter: an oder aus.
    Schalter(bool),
}

impl Default for Eingabewert {
    fn default() -> Self {
        Self::Text(String::new())
    }
}

impl Eingabewert {
    /// Ein Text.
    pub fn text(wert: impl Into<String>) -> Self {
        Self::Text(wert.into())
    }

    /// Ein Schalter.
    pub fn schalter(an: bool) -> Self {
        Self::Schalter(an)
    }

    /// Der Wert als Text. Ein Schalter wird `true`/`false` (wie in der
    /// Umgebungsvariable eines Tools).
    pub fn as_str(&self) -> &str {
        match self {
            Self::Text(text) => text,
            Self::Schalter(true) => "true",
            Self::Schalter(false) => "false",
        }
    }

    /// Der Wert ohne Leerzeichen am Rand.
    pub fn trim(&self) -> &str {
        self.as_str().trim()
    }

    /// Ist der Wert leer? (Ein Schalter ist nie leer.)
    pub fn ist_leer(&self) -> bool {
        matches!(self, Self::Text(text) if text.is_empty())
    }

    /// Steht der Schalter an? Ein Text gilt nie als Schalter.
    pub fn an(&self) -> bool {
        matches!(self, Self::Schalter(true))
    }

    /// Den Schalter setzen (ein Text wird dabei zum Schalter).
    pub fn setze_schalter(&mut self, an: bool) {
        *self = Self::Schalter(an);
    }

    /// Der Text zum Bearbeiten. Ein Schalter wird dabei zu seinem Text
    /// (`true`/`false`) – das kommt nur vor, wenn ein Feld seine Art wechselt.
    pub fn text_mut(&mut self) -> &mut String {
        if matches!(self, Self::Schalter(_)) {
            *self = Self::Text(self.as_str().to_string());
        }
        match self {
            Self::Text(text) => text,
            Self::Schalter(_) => unreachable!("oben zu Text gemacht"),
        }
    }

    /// Als Wert der Domäne – ein Schalter bleibt ein Wahrheitswert.
    pub fn als_wert(&self) -> quiver_domain::Wert {
        match self {
            Self::Text(text) => quiver_domain::Wert::Text(text.clone()),
            Self::Schalter(an) => quiver_domain::Wert::Bool(*an),
        }
    }
}

impl From<&str> for Eingabewert {
    fn from(wert: &str) -> Self {
        Self::Text(wert.to_string())
    }
}

impl From<String> for Eingabewert {
    fn from(wert: String) -> Self {
        Self::Text(wert)
    }
}

impl From<bool> for Eingabewert {
    fn from(an: bool) -> Self {
        Self::Schalter(an)
    }
}

impl PartialEq<str> for Eingabewert {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for Eingabewert {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<String> for Eingabewert {
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other.as_str()
    }
}

/// Ein Feld des Dialogs „Angaben": Beschriftung, Inhalt, und ob es ein
/// Geheimnis ist (dann wird es als Passwort eingegeben und nie angezeigt).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feldeingabe {
    pub name: String,
    /// Beschriftung im Dialog: `titel`, sonst der Name.
    pub anzeige: String,
    pub beschreibung: String,
    pub geheim: bool,
    pub pflicht: bool,
    /// Schon ein Geheimnis hinterlegt? Dann steht „••••" als Hinweis im Feld.
    pub gesetzt: bool,
    /// Was im Feld steht. Leer heißt bei Geheimnissen „unverändert".
    pub wert: Eingabewert,
    /// Hilfe-Link neben dem Feld (Aufgabe 13), z. B. „Token in Outline
    /// erstellen". Er darf die Eingaben des Dialogs als Platzhalter nutzen.
    pub link: Option<FeldLink>,
    /// Wie das Feld dargestellt wird (Aufgabe 16). Bei Geheimnissen steht
    /// hier immer [`FeldArt::Passwort`].
    pub art: FeldArt,
    /// Vom Server vorgegeben (Aufgabe 36): `None` heißt „keine Vorgabe“.
    pub vorgabe: Option<Feldvorgabe>,
}

/// Ein vom Server vorgegebener Wert eines Felds (Aufgabe 36).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feldvorgabe {
    /// Fest: sichtbar, aber nicht änderbar – „von deiner Firma vorgegeben“.
    pub fest: bool,
    /// Der vorgegebene Wert, wie er im Feld steht.
    pub wert: Eingabewert,
}

/// Der offene Dialog — höchstens einer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Dialog {
    #[default]
    Keiner,
    /// Angaben eines Eintrags (Client- und Geheim-Felder).
    Werte {
        eintrag: EintragId,
        titel: String,
        eingaben: Vec<Feldeingabe>,
        /// Die Werte, mit denen zuletzt getestet wurde (Aufgabe 42). Ändert
        /// der User das Formular, gilt das Ergebnis nicht mehr.
        getestet: Option<(Werte, Werte)>,
    },
    /// Art wählen und koppeln; `name` gilt nur für „Andere".
    Koppeln { art: AgentArt, name: String },
    /// Der Agent ist gekoppelt: Endpunkt, Token und die Schnipsel.
    Token { name: String, token: String },
    /// Neues Token für einen Agenten (Rückfrage).
    TokenErneuern { id: String, name: String },
    /// Einem Agenten den Zugang nehmen.
    AgentEntfernen { id: String, name: String },
    /// Beim ersten Schließen: quiver läuft im Tray weiter; in den Tray legen
    /// oder beenden (#96).
    Schliessen,
    /// Die Anmeldung eines Eintrags beenden (Rückfrage).
    AnmeldungBeenden { eintrag: EintragId, titel: String },
    /// Das Gerät vom Server abmelden (Rückfrage, Aufgabe 22): Agenten
    /// verlieren alle Tools, Angaben und Adresse bleiben.
    Abmelden {
        server: String,
        benutzer: Option<String>,
    },
    /// Einen Zugang anlegen (`neu`) oder ändern (Aufgabe 14). Beim Ändern ist
    /// der Name fest; die Felder stehen als Eingaben im Dialog.
    Zugang {
        eintrag: EintragId,
        titel: String,
        einzahl: String,
        name: String,
        neu: bool,
        eingaben: Vec<Feldeingabe>,
        /// Die Werte, mit denen zuletzt getestet wurde (Aufgabe 42).
        getestet: Option<(Werte, Werte)>,
    },
    /// Einen Zugang samt seiner Geheimnisse entfernen (Rückfrage).
    ZugangEntfernen {
        eintrag: EintragId,
        name: String,
        einzahl: String,
    },
    /// Die Einstellungen sichern (Aufgabe 15). `geheimnisse` ist der Schalter
    /// „Geheimnisse mitnehmen“; nur dann gibt es ein Passwort.
    Export {
        pfad: PathBuf,
        geheimnisse: bool,
        passwort: String,
        wiederholung: String,
    },
    /// Eine Sicherung einspielen (Aufgabe 15): Vorschau, Passwort (nur wenn die
    /// Datei Geheimnisse führt) und „Übernehmen“.
    Import {
        pfad: PathBuf,
        vorschau: Vorschau,
        passwort: String,
    },
    /// Ein Aufruf im Detail (Aufgabe 17): Argumente, Fehlertext, Vorschau.
    Aufruf { aufruf: Aufruf },
    /// Das Protokoll leeren — mit Rückfrage (Aufgabe 17).
    ProtokollLeeren,
    /// Der Tresor ist nicht lesbar: mit einem leeren beginnen (Paket 3).
    /// Die alten Dateien bleiben als `.broken-<time>` liegen.
    TresorNeuBeginnen,
}

/// Was in den Eingabefeldern der Verbindungsseite steht.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Eingaben {
    pub server: String,
    pub code: String,
}

/// Rückmeldung des Kerns, die nicht im Modell steht (Fehler, frisches Token).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Meldung {
    AppKatalog(u64, AppKatalog),
    /// Ein Agent wurde gekoppelt; das Token ist **einmal** sichtbar.
    Token {
        name: String,
        token: String,
    },
    /// Eine Sicherung ist geprüft: der Import-Dialog zeigt die Vorschau.
    EinstellungenVorschau {
        pfad: PathBuf,
        vorschau: Vorschau,
    },
    /// Export oder Import sind durch: der Hinweis oben sagt, was geschah.
    EinstellungenFertig {
        importiert: bool,
        zusammenfassung: Zusammenfassung,
    },
    /// Das Protokoll ist geleert (Aufgabe 17): Speicher und Dateien.
    ProtokollGeleert,
    /// Etwas ist schiefgegangen — der Text steht über der Seite.
    Fehler(String),
}

/// Alles, was das Fenster zeigt und was es sich merkt.
#[derive(Debug, Clone)]
pub struct Sicht {
    /// Stand des Kerns — die einzige Wahrheit über Verbindung, Einträge, Agenten.
    pub modell: Modell,
    pub seite: Seite,
    pub dialog: Dialog,
    pub thema: Thema,
    pub sprache: Sprache,
    /// Aufgeklappte Werkzeuglisten (je Eintrag).
    pub offen: BTreeSet<EintragId>,
    /// Aufgeklappte Zugangslisten (je Eintrag, Aufgabe 14).
    pub zugaenge_offen: BTreeSet<EintragId>,
    /// Für welchen Eintrag die Rückfrage „wirklich vertrauen?“ offen ist.
    /// Bestätigt wird nie auf einen Klick: erst die Rückfrage, dann die Tat.
    pub vertrauen_offen: Option<EintragId>,
    /// Zeigt die Seite Tools nur die aktiven Einträge (Aufgabe 19)?
    pub nur_aktive: bool,
    pub suche: String,
    pub tool_filter: crate::logik::ToolFilter,
    pub favoriten: BTreeSet<String>,
    pub kompakt: bool,
    pub ausgeklappt: BTreeSet<EintragId>,
    pub rechte: Option<(String, Option<BTreeSet<EintragId>>)>,
    pub letzte: Vec<Aufruf>,
    pub letzte_version: Option<u64>,
    pub eingaben: Eingaben,
    /// Was der Kern zuletzt gemeldet hat (Fehler), oben auf jeder Seite.
    pub hinweis: Option<String>,
    /// Was die letzte Aktion ergeben hat („6 Einträge exportiert“), oben auf
    /// jeder Seite (Aufgabe 15).
    pub ergebnis: Option<String>,
    /// Ein Pfad für den nächsten Datei-Dialog. Im Betrieb leer; im Test steht
    /// hier die Datei, damit kein nativer Dialog aufgeht (Aufgabe 15).
    pub datei: Option<PathBuf>,
    /// Startet quiver beim Anmelden? Der Wert kommt aus dem System
    /// ([`crate::autostart::aktiv`]) und wird dorthin zurückgeschrieben.
    pub autostart: bool,
    /// Die Aufrufe, die der Filter gerade zulässt (Aufgabe 17) — gefüllt aus
    /// [`crate::app::KernZugang::protokoll`], nie aus einer eigenen Quelle.
    pub aufrufe: Vec<Aufruf>,
    /// Die Prozesszeilen des gewählten Eintrags.
    pub log_zeilen: Vec<Zeile>,
    pub protokoll_eingaben: ProtokollEingaben,
    pub protokoll_reiter: ProtokollReiter,
    /// Welcher Eintrag im Reiter „Tool-Logs“ gewählt ist.
    pub log_eintrag: Option<EintragId>,
    /// Stand des Protokollzählers, zu dem `aufrufe` gehört.
    pub protokoll_stand: u64,
    /// Filter, zu dem `aufrufe` gehört.
    pub protokoll_gefiltert: Option<quiver_client::protokoll::Filter>,
    /// Eintrag und Filter, zu denen `log_zeilen` gehören.
    pub log_gefiltert: Option<(Option<EintragId>, quiver_client::protokoll::LogFilter)>,
    /// Stand des Protokollzählers, zu dem `log_zeilen` gehören.
    pub log_stand: u64,
    /// Hat der User in der Liste gescrollt? Dann bleiben die Zeilen stehen,
    /// statt unter ihm wegzurutschen.
    pub protokoll_gescrollt: bool,
    /// Seit wann welcher Fortschritt gilt: „Alles aktuell“ verschwindet nach
    /// kurzer Zeit, und was unter 300 ms dauert, flackert nicht (Nachtrag zu
    /// Aufgabe 37).
    pub fortschritt_seit: Option<(quiver_client::Fortschritt, std::time::Instant)>,
    /// Die Update-Version, deren Hinweis der Benutzer weggeklickt hat
    /// (Aufgabe 39). Sie steht im Profil (`dismissedUpdateVersion`) und bleibt
    /// über den Neustart weg – bis eine neuere Version kommt.
    pub geschlossene_update_version: Option<String>,
    /// Der weggeklickte Fehlerbericht des Updates. Er steht nur im Speicher:
    /// ein Fehler überlebt den Neustart ohnehin nicht.
    pub geschlossener_update_fehler: Option<String>,
    /// Ist der Dialog „quiver läuft im Tray weiter“ schon gezeigt worden
    /// (#96)? Steht im Profil (`closeHintShown`).
    pub schliessen_erklaert: bool,
    /// Die installierten Quiver-Apps – gelesen vom Fenster (Ablage der Apps),
    /// nie von der Ansicht.
    pub apps: Vec<AppKarte>,
    pub katalog: AppKatalog,
    pub katalog_anfrage: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppKatalog {
    Leer,
    Laedt,
    Fertig(Vec<Angebot>),
    Fehler,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Angebot {
    pub id: String,
    pub name: String,
    pub beschreibung: String,
    pub rechte: Vec<(String, quiver_app::paket::Modus)>,
    pub paket: String,
    pub(crate) lokal: Option<String>,
    pub stand: PaketStand,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaketStand {
    Neu,
    Gleich,
    Anders,
}

impl Angebot {
    pub fn lesen(
        roh: String,
        lokal_lesen: impl FnOnce(&str) -> Result<Option<String>, String>,
    ) -> Result<Self, String> {
        let d = quiver_app::paket::lesen(&roh)?.datei;
        let lokal = lokal_lesen(&d.id)?;
        let stand = match lokal.as_deref() {
            None => PaketStand::Neu,
            Some(alt)
                if serde_json::from_str::<serde_json::Value>(alt).ok()
                    == serde_json::from_str(&roh).ok() =>
            {
                PaketStand::Gleich
            }
            _ => PaketStand::Anders,
        };
        Ok(Self {
            id: d.id,
            name: d.name,
            beschreibung: d.description,
            rechte: d.tools.into_iter().map(|w| (w.name, w.mode)).collect(),
            paket: roh,
            lokal,
            stand,
        })
    }
}

/// Eine installierte Quiver-App, wie die Seite „Apps“ sie zeigt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppKarte {
    pub id: String,
    pub name: String,
    pub beschreibung: String,
    /// Lucide-Name des App-Icons.
    pub icon: String,
    pub tools: Vec<String>,
    pub ordner: PathBuf,
    pub im_startmenue: bool,
    /// Gerade als eigenes Fenster offen?
    pub offen: bool,
}

impl Sicht {
    /// Der Fortschritt und wie lange er schon gilt.
    ///
    /// Die Uhr läuft hier, nicht im Kern: das Fenster entscheidet, wann etwas
    /// zu zeigen ist. Wechselt der Fortschritt, beginnt die Zeit von vorn.
    pub fn fortschritt_jetzt(&mut self) -> (quiver_client::Fortschritt, std::time::Duration) {
        let jetzt = std::time::Instant::now();
        let aktuell = self.modell.fortschritt.clone();
        let seit = match &self.fortschritt_seit {
            Some((phase, seit)) if *phase == aktuell => *seit,
            _ => {
                self.fortschritt_seit = Some((aktuell.clone(), jetzt));
                jetzt
            }
        };
        (aktuell, jetzt.saturating_duration_since(seit))
    }

    pub fn neu(modell: Modell, einstellungen: &Einstellungen) -> Self {
        // Eine vorgegebene Server-Adresse (Aufgabe 34) gilt immer.
        let server = modell
            .vorgaben
            .server_url
            .clone()
            .or_else(|| modell.server_url.clone())
            .or_else(|| modell.verbindung.server().map(str::to_string))
            .unwrap_or_default();
        // Was schon beim Start schiefsteht (Tresor, gespeicherter Stand),
        // steht als Hinweis oben (Paket 3) – noch bevor sich das Modell ändert.
        let hinweis = modell
            .tresor_fehler
            .as_ref()
            .map(|fehler| {
                format!(
                    "{} {}",
                    crate::texte::t(einstellungen.sprache(), "tresor.nicht_lesbar"),
                    fehler
                )
            })
            .or_else(|| modell.profil_hinweis.clone());
        Self {
            seite: logik::startseite(&modell),
            modell,
            dialog: Dialog::Keiner,
            thema: einstellungen.thema(),
            sprache: einstellungen.sprache(),
            offen: BTreeSet::new(),
            zugaenge_offen: BTreeSet::new(),
            vertrauen_offen: None,
            nur_aktive: false,
            suche: String::new(),
            tool_filter: Default::default(),
            favoriten: einstellungen.favoriten.clone(),
            kompakt: einstellungen.kompakt,
            ausgeklappt: Default::default(),
            rechte: None,
            letzte: Vec::new(),
            letzte_version: None,
            eingaben: Eingaben {
                server,
                code: String::new(),
            },
            hinweis,
            ergebnis: None,
            datei: None,
            autostart: false,
            aufrufe: Vec::new(),
            log_zeilen: Vec::new(),
            protokoll_eingaben: ProtokollEingaben::default(),
            protokoll_reiter: ProtokollReiter::Aufrufe,
            log_eintrag: None,
            protokoll_stand: u64::MAX,
            protokoll_gefiltert: None,
            log_gefiltert: None,
            log_stand: u64::MAX,
            protokoll_gescrollt: false,
            fortschritt_seit: None,
            geschlossene_update_version: einstellungen.dismissed_update_version.clone(),
            geschlossener_update_fehler: None,
            schliessen_erklaert: einstellungen.close_hint_shown,
            apps: Vec::new(),
            katalog: AppKatalog::Leer,
            katalog_anfrage: 0,
        }
    }

    /// Das Fenster soll schließen (Rahmen, X). Gibt zurück, ob es jetzt in
    /// den Tray darf.
    ///
    /// Beim ersten Mal erklärt ein Dialog, dass quiver im Tray weiterläuft und
    /// wie man es beendet (#96); das Fenster bleibt dafür stehen. Danach legt
    /// das Schließen ohne Rückfrage weg. Ein schon offener Dialog wird nicht
    /// ersetzt – er könnte Eingaben tragen.
    pub fn schliessen_anfragen(&mut self) -> bool {
        if self.schliessen_erklaert {
            return true;
        }
        if self.dialog == Dialog::Keiner {
            self.dialog = Dialog::Schliessen;
            self.schliessen_erklaert = true;
            return false;
        }
        true
    }

    /// Der Toast des Updates (Aufgabe 39) — [`None`], wenn er nicht zu sehen
    /// ist.
    pub fn update_toast(&self) -> Option<logik::UpdateToast> {
        // Die Version steht im Profil, der Fehler nur im Speicher.
        let geschlossen = match self.modell.update {
            quiver_client::UpdateLage::Verfuegbar { .. }
            | quiver_client::UpdateLage::Umzug { .. } => {
                self.geschlossene_update_version.as_deref()
            }
            quiver_client::UpdateLage::Fehler { .. } => self.geschlossener_update_fehler.as_deref(),
            _ => None,
        };
        logik::update_toast(self.sprache, &self.modell.update, geschlossen)
    }

    fn update_ohne_paket(&self) -> bool {
        matches!(
            self.modell.update,
            quiver_client::UpdateLage::Verfuegbar {
                angebot: quiver_client::update::Angebot::Keins {
                    grund: quiver_client::update::AngebotGrund::KeinPaket
                },
                ..
            }
        )
    }

    /// Ein geschlossenes Angebot bleibt über die Kopfzeile erreichbar.
    pub fn update_eingeklappt(&self) -> bool {
        matches!(
            self.modell.update,
            quiver_client::UpdateLage::Verfuegbar { .. } | quiver_client::UpdateLage::Umzug { .. }
        ) && self.geschlossene_update_version.as_deref()
            == logik::update_toast_kennung(&self.modell.update)
    }

    /// Das Kreuz am Toast: was gerade dasteht, nicht mehr zeigen.
    ///
    /// Bei einer verfügbaren Version gilt das dauerhaft (das Profil merkt sie
    /// sich), ein Fehlerbericht verschwindet nur aus dem Speicher.
    pub fn update_toast_schliessen(&mut self) {
        match &self.modell.update {
            lage @ (quiver_client::UpdateLage::Verfuegbar { .. }
            | quiver_client::UpdateLage::Umzug { .. }) => {
                self.geschlossene_update_version =
                    logik::update_toast_kennung(lage).map(String::from);
            }
            quiver_client::UpdateLage::Fehler { text } => {
                self.geschlossener_update_fehler = Some(text.clone());
            }
            _ => {}
        }
    }

    /// Was in der Einstellungsdatei landet.
    pub fn einstellungen(&self) -> Einstellungen {
        Einstellungen {
            // Eine Meldung ohne Paket darf kein späteres Angebot verdecken.
            dismissed_update_version: if self.update_ohne_paket() {
                None
            } else {
                self.geschlossene_update_version.clone()
            },
            close_hint_shown: self.schliessen_erklaert,
            favoriten: self.favoriten.clone(),
            kompakt: self.kompakt,
            ..Einstellungen::neu(self.thema, self.sprache)
        }
    }

    /// Eine Meldung des Kerns verarbeiten — reine Funktion über dem Modell.
    pub fn melden(&mut self, meldung: Meldung) {
        match meldung {
            Meldung::AppKatalog(nr, katalog) => {
                if nr == self.katalog_anfrage && matches!(self.katalog, AppKatalog::Laedt) {
                    self.katalog = katalog;
                }
            }
            Meldung::Token { name, token } => self.dialog = Dialog::Token { name, token },
            Meldung::EinstellungenVorschau { pfad, vorschau } => {
                self.dialog = Dialog::Import {
                    pfad,
                    vorschau,
                    passwort: String::new(),
                };
            }
            Meldung::EinstellungenFertig {
                importiert,
                zusammenfassung,
            } => {
                self.ergebnis = Some(logik::ergebnis_text(
                    self.sprache,
                    importiert,
                    &zusammenfassung,
                ));
            }
            Meldung::ProtokollGeleert => {
                self.ergebnis = Some(crate::texte::t(self.sprache, "protokoll.geleert"));
                // Ein leerer Speicher heißt: nichts mehr zu zeigen.
                self.aufrufe.clear();
                self.log_zeilen.clear();
                self.protokoll_gefiltert = None;
                self.log_gefiltert = None;
                self.log_stand = u64::MAX;
                self.protokoll_gescrollt = false;
            }
            Meldung::Fehler(text) => self.hinweis = Some(text),
        }
    }

    /// Den Pfad für eine Sicherung wählen: im Test steht er in der Sicht
    /// ([`Sicht::datei`]), im Betrieb kommt er aus dem Datei-Dialog.
    /// `speichern` öffnet den Speichern- statt des Öffnen-Dialogs.
    pub fn datei_waehlen(&mut self, speichern: bool) -> Option<PathBuf> {
        if let Some(pfad) = self.datei.take() {
            return Some(pfad);
        }
        let titel = crate::texte::t(
            self.sprache,
            if speichern {
                "einstellungen.export_titel"
            } else {
                "einstellungen.import_titel"
            },
        );
        crate::datei::waehlen(
            speichern,
            &titel,
            &quiver_client::einstellungen::dateiname(),
        )
    }

    /// Den Ordner für das Feld `index` des offenen Dialogs wählen. Abbrechen
    /// lässt den bisherigen Wert stehen. Im Test steht der Pfad in der Sicht.
    pub fn ordner_waehlen(&mut self, index: usize) {
        let vorgabe = self.datei.take();
        let titel = crate::texte::t(self.sprache, "tools.ordner_titel");
        let (Dialog::Werte { eingaben, .. } | Dialog::Zugang { eingaben, .. }) = &mut self.dialog
        else {
            return;
        };
        let Some(eingabe) = eingaben.get_mut(index) else {
            return;
        };
        let pfad = vorgabe.or_else(|| crate::datei::ordner_waehlen(&titel, eingabe.wert.trim()));
        if let Some(pfad) = pfad {
            eingabe.wert = Eingabewert::Text(pfad.display().to_string());
        }
    }

    /// Ein neues Modell des Kerns übernehmen. Wechselt die Verbindung, folgt
    /// die Seite daraus (Startseite, siehe [`logik::seite_nach_wechsel`]).
    pub fn modell_setzen(&mut self, neu: Modell) {
        if self.modell == neu {
            return;
        }
        if self.modell.verbindung != neu.verbindung {
            self.katalog = AppKatalog::Leer;
            self.katalog_anfrage += 1;
        }
        self.seite =
            logik::seite_nach_wechsel(&self.modell.verbindung, &neu.verbindung, self.seite);
        // Die zuletzt benutzte Adresse vorbelegen — auch nach dem Abmelden.
        if self.eingaben.server.trim().is_empty() {
            if let Some(server) = &neu.server_url {
                self.eingaben.server = server.clone();
            }
        }
        // Der Server hat das Gerät abgelehnt: das sagt der Hinweis oben.
        if neu.abgelehnt && !self.modell.abgelehnt {
            self.hinweis = Some(crate::texte::t(self.sprache, "verbindung.abgelehnt"));
        }
        // Der Server ist älter als dieser Client (keine API v2): klar sagen,
        // dass zuerst der Server aktualisiert werden muss.
        if neu.server_zu_alt && !self.modell.server_zu_alt {
            self.hinweis = Some(crate::texte::t(self.sprache, "verbindung.server_zu_alt"));
        }
        // Der Tresor ist nicht lesbar (Paket 3): das Fenster sagt es, und der
        // Knopf „Neu beginnen“ steht daneben. Nichts wird überschrieben.
        if neu.tresor_fehler.is_some() && self.modell.tresor_fehler != neu.tresor_fehler {
            self.hinweis = Some(format!(
                "{} {}",
                crate::texte::t(self.sprache, "tresor.nicht_lesbar"),
                neu.tresor_fehler.clone().unwrap_or_default()
            ));
        }
        // Der gespeicherte Stand war nicht lesbar (Paket 3) – einmal sagen.
        if let Some(text) = &neu.profil_hinweis {
            if self.modell.profil_hinweis.as_ref() != Some(text) {
                self.hinweis = Some(text.clone());
            }
        }
        // Was der Server nicht mehr kennt, hat keinen Dialog mehr verdient.
        let verschwunden = match &self.dialog {
            Dialog::Werte { eintrag, .. } => !neu.eintraege.iter().any(|e| &e.id == eintrag),
            Dialog::AnmeldungBeenden { eintrag, .. } => {
                !neu.eintraege.iter().any(|e| &e.id == eintrag)
            }
            Dialog::Zugang { eintrag, .. } | Dialog::ZugangEntfernen { eintrag, .. } => {
                !neu.eintraege.iter().any(|e| &e.id == eintrag)
            }
            _ => false,
        };
        if verschwunden {
            self.dialog = Dialog::Keiner;
        }
        if self.update_ohne_paket()
            && self.update_eingeklappt()
            && !matches!(
                neu.update,
                quiver_client::UpdateLage::Verfuegbar {
                    angebot: quiver_client::update::Angebot::Keins { .. },
                    ..
                }
            )
        {
            self.geschlossene_update_version = None;
        }
        self.modell = neu;
    }

    /// Den Angaben-Dialog für diesen Eintrag öffnen.
    pub fn werte_dialog(&mut self, eintrag: &EintragSicht) {
        let eingaben = logik::eingaben(eintrag);
        // Was jetzt im Formular steht, ist der Stand, für den ein schon
        // vorhandenes Testergebnis gilt (Aufgabe 42).
        let getestet = Some(logik::werte_splitten(&eingaben));
        self.dialog = Dialog::Werte {
            eintrag: eintrag.id.clone(),
            titel: eintrag.titel.clone(),
            eingaben,
            getestet,
        };
    }

    /// Werkzeugliste eines Eintrags ein- oder ausklappen.
    pub fn umschalten(&mut self, id: &EintragId) {
        if !self.offen.remove(id) {
            self.offen.insert(id.clone());
        }
    }

    /// Zugangsliste eines Eintrags ein- oder ausklappen (Aufgabe 14).
    pub fn zugaenge_umschalten(&mut self, id: &EintragId) {
        if !self.zugaenge_offen.remove(id) {
            self.zugaenge_offen.insert(id.clone());
        }
    }

    /// Die Zugangsliste eines Eintrags aufklappen, ohne sie zuzuklappen –
    /// „… hinzufügen“ führt zur Liste (Aufgabe 35, §5).
    pub fn zugaenge_oeffnen(&mut self, id: &EintragId) {
        self.zugaenge_offen.insert(id.clone());
    }

    /// Den Zugangs-Dialog öffnen: `name: None` legt einen neuen an, `Some`
    /// bearbeitet einen vorhandenen (der Name bleibt dann fest).
    pub fn zugang_dialog(&mut self, eintrag: &EintragSicht, name: Option<&str>) {
        let Some(zugaenge) = &eintrag.zugaenge else {
            return;
        };
        let eingaben = logik::zugang_eingaben(zugaenge, name);
        let getestet = Some(logik::werte_splitten(&eingaben));
        self.dialog = Dialog::Zugang {
            eintrag: eintrag.id.clone(),
            titel: eintrag.titel.clone(),
            einzahl: zugaenge.einzahl.clone(),
            name: name.unwrap_or_default().to_string(),
            neu: name.is_none(),
            eingaben,
            getestet,
        };
    }

    /// Der bestätigte Dialog als Aktion; schließt den Dialog.
    pub fn dialog_bestaetigen(&mut self) -> Option<Aktion> {
        let dialog = std::mem::take(&mut self.dialog);
        match dialog {
            Dialog::Keiner => {}
            Dialog::Werte {
                eintrag, eingaben, ..
            } => {
                // Der Knopf ist schon gesperrt; hier steht die Prüfung noch
                // einmal, damit nichts Halbes hinausgeht (Aufgabe 16).
                if logik::sperrgrund(self.sprache, &eingaben).is_some() {
                    return None;
                }
                let (lokal, geheim) = logik::werte_splitten(&eingaben);
                return Some(Aktion::WerteSetzen {
                    eintrag,
                    lokal,
                    geheim,
                });
            }
            Dialog::Koppeln { art, name } => {
                let name = art.einzutragen(&name);
                if name.is_empty() {
                    return None;
                }
                return Some(Aktion::AgentKoppeln { name });
            }
            Dialog::Token { .. } => {}
            Dialog::TokenErneuern { id, .. } => return Some(Aktion::AgentTokenErneuern { id }),
            Dialog::AgentEntfernen { id, .. } => return Some(Aktion::AgentEntfernen { id }),
            Dialog::AnmeldungBeenden { eintrag, .. } => {
                return Some(Aktion::EintragAbmelden { eintrag });
            }
            Dialog::Abmelden { .. } => return Some(Aktion::Abmelden),
            Dialog::Schliessen => return Some(Aktion::InDenTray),
            Dialog::Zugang {
                eintrag,
                name,
                eingaben,
                ..
            } => {
                let name = name.trim().to_string();
                if name.is_empty() || logik::sperrgrund(self.sprache, &eingaben).is_some() {
                    return None;
                }
                let (lokal, geheim) = logik::werte_splitten(&eingaben);
                return Some(Aktion::ZugangSpeichern {
                    eintrag,
                    name,
                    lokal,
                    geheim,
                });
            }
            Dialog::ZugangEntfernen { eintrag, name, .. } => {
                return Some(Aktion::ZugangLoeschen { eintrag, name })
            }
            Dialog::Export {
                pfad,
                geheimnisse,
                passwort,
                wiederholung,
            } => {
                // Der Knopf ist gesperrt, solange etwas fehlt; hier steht die
                // Prüfung noch einmal, damit nichts Halbes hinausgeht.
                if geheimnisse && logik::export_passwort_fehler(&passwort, &wiederholung).is_some()
                {
                    return None;
                }
                return Some(Aktion::EinstellungenExportieren {
                    pfad,
                    passwort: geheimnisse.then(|| passwort.trim().to_string()),
                });
            }
            Dialog::Import {
                pfad,
                vorschau,
                passwort,
            } => {
                if vorschau.hat_geheimnisse && logik::import_passwort_fehler(&passwort).is_some() {
                    return None;
                }
                return Some(Aktion::EinstellungenImportieren {
                    pfad,
                    passwort: vorschau
                        .hat_geheimnisse
                        .then(|| passwort.trim().to_string()),
                });
            }
            Dialog::Aufruf { .. } => {}
            Dialog::ProtokollLeeren => return Some(Aktion::ProtokollLeeren),
            Dialog::TresorNeuBeginnen => return Some(Aktion::TresorNeuBeginnen),
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quiver_client::{Verbindung, Vorschau};

    fn leeres_modell() -> Modell {
        Modell {
            verbindung: Verbindung::NichtEingebunden,
            eintraege: Vec::new(),
            agenten: Vec::new(),
            endpunkt: "http://127.0.0.1:8741/mcp".into(),
            abgelehnt: false,
            server_zu_alt: false,
            anmelde_grund: None,
            benutzer: None,
            server_url: None,
            anmeldewege: None,
            protokoll_fuer_agenten: false,
            nutzungsstatistik: true,
            tresor_fehler: None,
            schluessel: None,
            profil_hinweis: None,
            update: quiver_client::UpdateLage::Unbekannt,
            vorgaben: quiver_client::Vorgaben::default(),
            fortschritt: quiver_client::Fortschritt::Ruhe,
        }
    }

    #[test]
    fn seiten_namen_und_schluessel_sind_eindeutig() {
        let mut namen: Vec<&str> = Seite::ALLE.iter().map(|s| s.name()).collect();
        namen.dedup();
        assert_eq!(namen.len(), Seite::ALLE.len());
        for seite in Seite::ALLE {
            let text = crate::texte::t(Sprache::De, seite.text_schluessel());
            assert_ne!(text, seite.text_schluessel(), "{} ohne Text", seite.name());
        }
    }

    #[test]
    fn ein_abgelehntes_geraet_bekommt_einen_hinweis() {
        let mut sicht = Sicht::neu(leeres_modell(), &Einstellungen::default());
        let mut neu = leeres_modell();
        neu.abgelehnt = true;
        sicht.modell_setzen(neu.clone());
        let hinweis = sicht.hinweis.clone().expect("Hinweis");
        assert!(hinweis.contains("anmelden"), "{hinweis}");
        // Bleibt es abgelehnt, kommt der Hinweis nicht ständig neu.
        sicht.hinweis = None;
        neu.endpunkt = "http://127.0.0.1:9/mcp".into();
        sicht.modell_setzen(neu);
        assert_eq!(sicht.hinweis, None);
    }

    /// Ein Server ohne API v2 wird klar benannt – auf Deutsch und Englisch.
    #[test]
    fn ein_zu_alter_server_bekommt_einen_klaren_hinweis() {
        let mut sicht = Sicht::neu(leeres_modell(), &Einstellungen::default());
        let mut neu = leeres_modell();
        neu.server_zu_alt = true;
        sicht.modell_setzen(neu.clone());
        let hinweis = sicht.hinweis.clone().expect("Hinweis");
        assert!(hinweis.contains("älter als dieser Client"), "{hinweis}");
        assert!(hinweis.contains("0.8"), "{hinweis}");

        let englisch = Einstellungen {
            sprache: "en".into(),
            ..Einstellungen::default()
        };
        let mut sicht = Sicht::neu(leeres_modell(), &englisch);
        sicht.modell_setzen(neu);
        let hinweis = sicht.hinweis.clone().expect("Hinweis");
        assert!(hinweis.contains("older than this client"), "{hinweis}");
    }

    /// Die Uhr der Fortschrittsanzeige (Nachtrag zu Aufgabe 37): sie beginnt
    /// beim ersten Hinsehen und beginnt von vorn, sobald ein anderer
    /// Fortschritt gilt – sonst bliebe „Alles aktuell“ ewig stehen.
    #[test]
    fn die_uhr_des_fortschritts_beginnt_bei_jedem_wechsel_von_vorn() {
        use quiver_client::Fortschritt;
        use std::time::Duration;

        let mut sicht = Sicht::neu(leeres_modell(), &Einstellungen::default());
        let (fortschritt, alter) = sicht.fortschritt_jetzt();
        assert_eq!(fortschritt, Fortschritt::Ruhe);
        assert!(alter < Duration::from_secs(1));

        // Derselbe Stand: die Uhr läuft weiter, statt neu zu beginnen.
        let seit = sicht.fortschritt_seit.as_ref().expect("Uhr").1;
        sicht.fortschritt_jetzt();
        assert_eq!(sicht.fortschritt_seit.as_ref().expect("Uhr").1, seit);

        // Ein anderer Stand: die Uhr beginnt von vorn.
        let mut neu = leeres_modell();
        neu.fortschritt = Fortschritt::Verbindet;
        sicht.modell_setzen(neu);
        let (fortschritt, alter) = sicht.fortschritt_jetzt();
        assert_eq!(fortschritt, Fortschritt::Verbindet);
        assert!(alter < Duration::from_secs(1));
    }

    #[test]
    fn export_und_import_bestaetigen_nur_vollstaendig() {
        let pfad = PathBuf::from("/tmp/quiver-einstellungen.json");
        let mut sicht = Sicht::neu(leeres_modell(), &Einstellungen::default());

        // Ohne Geheimnisse braucht der Export kein Passwort.
        sicht.dialog = Dialog::Export {
            pfad: pfad.clone(),
            geheimnisse: false,
            passwort: String::new(),
            wiederholung: String::new(),
        };
        assert_eq!(
            sicht.dialog_bestaetigen(),
            Some(Aktion::EinstellungenExportieren {
                pfad: pfad.clone(),
                passwort: None,
            })
        );
        assert_eq!(sicht.dialog, Dialog::Keiner);

        // Mit Geheimnissen, aber ohne Passwort: nichts geht hinaus.
        sicht.dialog = Dialog::Export {
            pfad: pfad.clone(),
            geheimnisse: true,
            passwort: String::new(),
            wiederholung: String::new(),
        };
        assert_eq!(sicht.dialog_bestaetigen(), None);

        // Eine offene Sicherung wird ohne Passwort übernommen.
        sicht.dialog = Dialog::Import {
            pfad: pfad.clone(),
            vorschau: Vorschau::default(),
            passwort: "egal".into(),
        };
        assert_eq!(
            sicht.dialog_bestaetigen(),
            Some(Aktion::EinstellungenImportieren {
                pfad: pfad.clone(),
                passwort: None,
            })
        );

        // Führt die Datei Geheimnisse, muss das Passwort lang genug sein.
        sicht.dialog = Dialog::Import {
            pfad: pfad.clone(),
            vorschau: Vorschau {
                eintraege: Vec::new(),
                hat_geheimnisse: true,
            },
            passwort: "kurz".into(),
        };
        assert_eq!(sicht.dialog_bestaetigen(), None);
        sicht.dialog = Dialog::Import {
            pfad,
            vorschau: Vorschau {
                eintraege: Vec::new(),
                hat_geheimnisse: true,
            },
            passwort: "ein-langes-passwort".into(),
        };
        assert_eq!(
            sicht.dialog_bestaetigen(),
            Some(Aktion::EinstellungenImportieren {
                pfad: PathBuf::from("/tmp/quiver-einstellungen.json"),
                passwort: Some("ein-langes-passwort".into()),
            })
        );
    }

    #[test]
    fn unbekannter_dialog_bestaetigt_nichts() {
        let mut sicht = Sicht::neu(leeres_modell(), &Einstellungen::default());
        assert_eq!(sicht.dialog_bestaetigen(), None);
        sicht.dialog = Dialog::Koppeln {
            art: AgentArt::Andere(String::new()),
            name: String::new(),
        };
        assert_eq!(
            sicht.dialog_bestaetigen(),
            None,
            "leerer Name, kein Koppeln"
        );
        assert_eq!(sicht.dialog, Dialog::Keiner);
        // Eine feste Art trägt ihren Namen selbst.
        sicht.dialog = Dialog::Koppeln {
            art: AgentArt::Hermes,
            name: String::new(),
        };
        assert_eq!(
            sicht.dialog_bestaetigen(),
            Some(Aktion::AgentKoppeln {
                name: "hermes".into()
            })
        );
    }

    /// Ein kaputter gespeicherter Stand und ein unlesbarer Tresor stehen als
    /// Hinweis oben – einmal, nicht bei jedem Bild neu (Paket 3).
    #[test]
    fn tresor_und_profilfehler_stehen_als_hinweis() {
        let mut neu = leeres_modell();
        neu.tresor_fehler = Some("vault.json ist beschädigt".into());
        let mut sicht = Sicht::neu(neu.clone(), &Einstellungen::default());
        assert_eq!(
            sicht.hinweis.as_deref(),
            Some("Tresor nicht lesbar: vault.json ist beschädigt"),
            "der Hinweis steht schon beim Start"
        );

        // Ein neuer Stand mit demselben Fehler erzeugt keinen neuen Hinweis.
        sicht.hinweis = Some("etwas anderes".into());
        sicht.modell_setzen(neu);
        assert_eq!(sicht.hinweis.as_deref(), Some("etwas anderes"));

        // Ein kaputter gespeicherter Stand wird gemeldet.
        let mut neu = leeres_modell();
        neu.profil_hinweis = Some(
            "Der gespeicherte Stand war nicht lesbar und liegt als state.json.broken-… daneben"
                .into(),
        );
        sicht.modell_setzen(neu);
        assert!(sicht
            .hinweis
            .as_deref()
            .unwrap_or_default()
            .contains("nicht lesbar"));
    }

    /// #96: Das erste Schließen erklärt den Tray und lässt das Fenster
    /// stehen; jedes weitere legt ohne Rückfrage weg.
    #[test]
    fn das_erste_schliessen_erklaert_den_tray() {
        let mut sicht = Sicht::neu(leeres_modell(), &Einstellungen::default());
        assert!(
            !sicht.schliessen_anfragen(),
            "beim ersten Mal bleibt das Fenster"
        );
        assert_eq!(sicht.dialog, Dialog::Schliessen);
        assert!(
            sicht.einstellungen().close_hint_shown,
            "das Profil merkt es sich"
        );
        // „In den Tray legen“ ist die Bestätigung.
        assert_eq!(sicht.dialog_bestaetigen(), Some(Aktion::InDenTray));
        assert_eq!(sicht.dialog, Dialog::Keiner);
        assert!(sicht.schliessen_anfragen(), "danach ohne Rückfrage");
        assert_eq!(sicht.dialog, Dialog::Keiner);
    }

    /// Wer den Hinweis schon gesehen hat (Profil), bekommt ihn nicht wieder;
    /// ein offener Dialog wird nicht durch den Hinweis ersetzt.
    #[test]
    fn der_schliessen_hinweis_kommt_nur_einmal() {
        let gesehen = Einstellungen {
            close_hint_shown: true,
            ..Einstellungen::default()
        };
        let mut sicht = Sicht::neu(leeres_modell(), &gesehen);
        assert!(sicht.schliessen_anfragen());
        assert_eq!(sicht.dialog, Dialog::Keiner);

        let mut sicht = Sicht::neu(leeres_modell(), &Einstellungen::default());
        sicht.dialog = Dialog::Abmelden {
            server: "https://quiver.example".into(),
            benutzer: None,
        };
        assert!(sicht.schliessen_anfragen(), "kein Dialog über einem Dialog");
        assert!(matches!(sicht.dialog, Dialog::Abmelden { .. }));
        assert!(
            !sicht.schliessen_erklaert,
            "der Hinweis kommt beim nächsten Mal"
        );
    }
}
