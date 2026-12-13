// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Quiver-Apps (Spike): eine App ist eine JSON-Datei mit einer
//! A2UI-Oberfläche, einer Freigabeliste von Tools und Abläufen. Quiver
//! zeichnet sie nativ mit den eigenen Bausteinen und ruft die Tools über den
//! lokalen Endpunkt – ohne Code in der App, ohne Zugangsdaten.

//!
//! Ohne das Merkmal `fenster` bleibt nur der Kern: Format, Prüfung, Katalog
//! und Anleitung – so prüft der Quiver-Client Apps für Agenten, ohne egui.

pub mod a2ui;
pub mod icons;
pub mod paket;

#[cfg(feature = "fenster")]
pub mod ansicht;
#[cfg(feature = "fenster")]
pub mod laufzeit;
#[cfg(feature = "fenster")]
pub mod quiver;
#[cfg(feature = "fenster")]
pub mod sitzung;
#[cfg(feature = "fenster")]
pub mod stil;
#[cfg(feature = "fenster")]
pub mod verknuepfung;

/// Die Anleitung für Agenten (`quiver-app anleitung`).
pub const ANLEITUNG: &str = include_str!("../ANLEITUNG.md");

/// Der Katalog: Bausteine, Eigenschaften, Funktionen (`quiver-app katalog`).
pub const KATALOG_JSON: &str = include_str!("../katalog.json");

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn katalog() -> serde_json::Value {
        serde_json::from_str(KATALOG_JSON).expect("Katalog ist JSON")
    }

    /// Der Katalog für Agenten nennt genau die Bausteine des Renderers.
    #[test]
    fn katalog_und_renderer_kennen_dieselben_bausteine() {
        let k = katalog();
        let im_katalog: BTreeSet<&str> = k["components"]
            .as_object()
            .expect("components")
            .keys()
            .map(String::as_str)
            .collect();
        let im_renderer: BTreeSet<&str> = a2ui::ARTEN.into_iter().collect();
        assert_eq!(im_katalog, im_renderer);
        assert_eq!(k["catalogId"], a2ui::KATALOG);
    }

    /// … und genau die Funktionen der Auswertung.
    #[test]
    fn katalog_und_auswertung_kennen_dieselben_funktionen() {
        let k = katalog();
        let im_katalog: BTreeSet<&str> = k["functions"]
            .as_object()
            .expect("functions")
            .keys()
            .map(String::as_str)
            .collect();
        let bekannt: BTreeSet<&str> = a2ui::FUNKTIONEN.into_iter().collect();
        assert_eq!(im_katalog, bekannt);
    }

    /// Das vollständige Beispiel der Anleitung ist eine gültige App.
    #[test]
    fn das_beispiel_der_anleitung_ist_gueltig() {
        let teil = ANLEITUNG
            .split("## Vollständiges kleines Beispiel")
            .nth(1)
            .expect("Abschnitt fehlt");
        let json = teil
            .split("```json")
            .nth(1)
            .and_then(|r| r.split("```").next())
            .expect("JSON-Block fehlt");
        let app = paket::lesen(json).expect("Beispiel gültig");
        assert_eq!(app.datei.id, "ordner-zaehler");
    }

    /// Jedes Icon, das die Anleitung nennt, gibt es.
    #[test]
    fn die_icons_der_beispiele_gibt_es() {
        for roh in [
            include_str!("../beispiele/mini-mail.json"),
            include_str!("../beispiele/galerie.json"),
        ] {
            let app = paket::lesen(roh).expect("gültig");
            assert!(
                icons::icon_svg(&app.datei.icon).is_some(),
                "App-Icon {}",
                app.datei.icon
            );
            for b in app.oberflaeche.bausteine.values() {
                for feld in ["icon", "name", "emptyIcon"] {
                    if b.art == "Avatar" || (feld == "name" && b.art != "Icon") {
                        continue;
                    }
                    if let Some(serde_json::Value::String(n)) = b.eigenschaft(feld) {
                        assert!(icons::icon_svg(n).is_some(), "Icon „{n}“ in {}", b.id);
                    }
                }
            }
        }
    }
}
