// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Was sich das Fenster über einen Neustart hinweg merkt: Theme, Sprache und
//! die weggeklickte Update-Version.
//!
//! Der Kern legt seinen Stand in `<profil>/state.json` ab; das Fenster
//! schreibt daneben `<profil>/ui.json`. Damit bleibt es beim Kern
//! eine Wahrheit, und ein kaputter Stand des einen hindert den anderen nicht
//! am Starten.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::texte::Sprache;
use crate::thema::Thema;

/// Der Name der Oberflächen-Einstellungen.
const DATEI: &str = quiver_client::migration::UI;

/// Theme, Sprache und die weggeklickte Update-Version, wie sie in der Datei
/// stehen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Einstellungen {
    #[serde(
        default,
        rename = "favorites",
        skip_serializing_if = "std::collections::BTreeSet::is_empty"
    )]
    pub favoriten: std::collections::BTreeSet<String>,
    #[serde(default, rename = "compact")]
    pub kompakt: bool,
    /// `dark`, `light` oder `mono`.
    #[serde(rename = "theme", alias = "thema", default)]
    pub thema: String,
    /// `de` oder `en`.
    #[serde(rename = "language", alias = "sprache", default)]
    pub sprache: String,
    /// Die Version, deren Update-Hinweis der Benutzer weggeklickt hat
    /// (Aufgabe 39). Sie kommt erst wieder, wenn eine **neuere** erscheint.
    /// `None` heißt: nie geschlossen – und ein Profil ohne den Schlüssel
    /// bleibt gültig.
    #[serde(
        rename = "dismissedUpdateVersion",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub dismissed_update_version: Option<String>,
    /// Hat der User den Dialog „quiver läuft im Tray weiter“ schon gesehen
    /// (#96)? Danach legt das Schließen das Fenster ohne Rückfrage weg.
    #[serde(rename = "closeHintShown", default)]
    pub close_hint_shown: bool,
}

impl Einstellungen {
    /// Aus den beiden Werten des Fensters.
    pub fn neu(thema: Thema, sprache: Sprache) -> Self {
        Self {
            thema: thema.name().to_string(),
            sprache: sprache.code().to_string(),
            dismissed_update_version: None,
            close_hint_shown: false,
            favoriten: Default::default(),
            kompakt: false,
        }
    }

    pub fn thema(&self) -> Thema {
        Thema::aus_name(&self.thema)
    }

    pub fn sprache(&self) -> Sprache {
        Sprache::aus_code(&self.sprache)
    }

    /// Datei lesen. Fehlt sie oder ist sie unlesbar, gilt der Standard
    /// (`dark`, Deutsch) — die Oberfläche darf daran nicht scheitern.
    pub fn laden(ordner: &Path) -> Self {
        let pfad = pfad(ordner);
        match std::fs::read_to_string(&pfad) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|fehler| {
                tracing::warn!("{pfad:?} ist unlesbar, nehme den Standard: {fehler}");
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    /// Datei schreiben: atomar, 0600 im Ordner 0700 (wie `state.json`).
    pub fn speichern(&self, ordner: &Path) -> anyhow::Result<()> {
        let ziel = pfad(ordner);
        let text = serde_json::to_vec_pretty(self)?;
        quiver_client::rechte::schreiben_atomar(&ziel, &text)
    }
}

fn pfad(ordner: &Path) -> PathBuf {
    // `ui.json` oder der alte Name `oberflaeche.json` – je nachdem, was da ist.
    quiver_client::migration::pfad(ordner, DATEI)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ordner() -> PathBuf {
        let stempel = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("Systemzeit nach 1970")
            .as_nanos();
        static ZAEHLER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let nummer = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let pfad = std::env::temp_dir().join(format!(
            "quiver-fenster-profil-{}-{stempel}-{nummer}",
            std::process::id()
        ));
        std::fs::create_dir_all(&pfad).expect("Ordner");
        pfad
    }

    #[test]
    fn rundlauf() {
        let ordner = ordner();
        assert_eq!(Einstellungen::laden(&ordner), Einstellungen::default());
        let mut e = Einstellungen::neu(Thema::Mono, Sprache::En);
        e.kompakt = true;
        e.favoriten.insert("mail".to_string());
        e.speichern(&ordner).expect("schreibbar");
        let zurueck = Einstellungen::laden(&ordner);
        assert_eq!(zurueck, e);
        assert_eq!(zurueck.thema(), Thema::Mono);
        assert_eq!(zurueck.sprache(), Sprache::En);
        std::fs::remove_dir_all(&ordner).ok();
    }

    #[test]
    fn kaputte_datei_stoppt_den_start_nicht() {
        let ordner = ordner();
        std::fs::write(pfad(&ordner), "kein json").expect("schreibbar");
        assert_eq!(Einstellungen::laden(&ordner).thema(), Thema::Dunkel);
        std::fs::remove_dir_all(&ordner).ok();
    }

    #[test]
    fn leerer_eintrag_bedeutet_standard() {
        let e = Einstellungen::default();
        assert_eq!(e.thema(), Thema::Dunkel);
        assert_eq!(e.sprache(), Sprache::De);
        assert!(e.dismissed_update_version.is_none());
    }

    /// Die geschlossene Version steht unter dem englischen Schlüssel im Profil
    /// und kommt beim Laden wieder heraus (Aufgabe 39).
    #[test]
    fn geschlossene_version_ueberlebt_den_neustart() {
        let ordner = ordner();
        let mut e = Einstellungen::neu(Thema::Hell, Sprache::De);
        e.dismissed_update_version = Some("0.11.0".into());
        e.speichern(&ordner).expect("schreibbar");
        let roh = std::fs::read_to_string(pfad(&ordner)).expect("gelesen");
        assert!(
            roh.contains("\"dismissedUpdateVersion\""),
            "englischer Schlüssel: {roh}"
        );
        assert_eq!(
            Einstellungen::laden(&ordner).dismissed_update_version,
            Some("0.11.0".into())
        );
        std::fs::remove_dir_all(&ordner).ok();
    }

    /// Ein Profil von vorher kennt den Schlüssel nicht – es lädt trotzdem.
    #[test]
    fn altes_profil_ohne_schluessel_laedt_weiter() {
        let ordner = ordner();
        std::fs::write(pfad(&ordner), r#"{"theme":"light","language":"en"}"#).expect("schreibbar");
        let e = Einstellungen::laden(&ordner);
        assert_eq!(e.thema(), Thema::Hell);
        assert_eq!(e.sprache(), Sprache::En);
        assert!(e.dismissed_update_version.is_none());
        assert!(
            !e.close_hint_shown,
            "der Schließen-Dialog kommt noch einmal"
        );
        std::fs::remove_dir_all(&ordner).ok();
    }

    /// #96: Wer den Schließen-Dialog gesehen hat, sieht ihn nach einem
    /// Neustart nicht wieder.
    #[test]
    fn der_schliessen_hinweis_ueberlebt_den_neustart() {
        let ordner = ordner();
        let mut e = Einstellungen::neu(Thema::Hell, Sprache::De);
        e.close_hint_shown = true;
        e.speichern(&ordner).expect("schreibbar");
        let roh = std::fs::read_to_string(pfad(&ordner)).expect("gelesen");
        assert!(
            roh.contains("\"closeHintShown\""),
            "englischer Schlüssel: {roh}"
        );
        assert!(Einstellungen::laden(&ordner).close_hint_shown);
        std::fs::remove_dir_all(&ordner).ok();
    }
}
