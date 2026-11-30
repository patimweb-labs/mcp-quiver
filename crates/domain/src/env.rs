// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Umgebungsvariablen lesen, die früher einen deutschen Namen hatten.
//!
//! Seit 0.8 heißen die Variablen englisch (`QUIVER_PUBLIC_URL` statt
//! `QUIVER_OEFFENTLICH`). Eine bestehende Installation – etwa eine
//! `compose.yaml` mit alten Namen – muss ohne Änderung weiterlaufen. Deshalb
//! liest der Server (und der Client) beide Namen.
//!
//! **Vorrang hat der alte Name.** Das klingt verkehrt, ist aber die einzige
//! Regel, die beide Fälle richtig trifft: das Dockerfile setzt die neuen Namen
//! als Vorgabe; wer in seiner Compose-Datei den alten Namen ausdrücklich
//! gesetzt hat, meint ihn auch. Wäre der neue Name stärker, würde die Vorgabe
//! des Abbilds die Absicht des Betreibers überstimmen.

use std::ffi::OsString;

/// Einen Wert über einen neuen und einen alten Namen lesen. Der alte Name
/// gewinnt, wenn er gesetzt ist; das wird als veraltet gemeldet.
pub fn with_legacy(new: &str, old: &str) -> Option<String> {
    with_legacy_aus(|name| std::env::var(name).ok(), new, old)
}

/// Wie [`with_legacy`], aber für Pfade (kein UTF-8 nötig).
pub fn with_legacy_os(new: &str, old: &str) -> Option<OsString> {
    let alt = std::env::var_os(old).filter(|wert| !wert.is_empty());
    let neu = std::env::var_os(new).filter(|wert| !wert.is_empty());
    match (alt, neu) {
        (Some(alt), Some(_)) => {
            eprintln!(
                "WARNUNG: {old} ist veraltet und überstimmt {new}; bitte nur noch {new} setzen"
            );
            Some(alt)
        }
        (Some(alt), None) => {
            eprintln!("WARNUNG: {old} ist veraltet; bitte in {new} umbenennen");
            Some(alt)
        }
        (None, neu) => neu,
    }
}

/// Wie [`with_legacy`], mit einer eigenen Quelle (Tests, Aufrufer mit eigener
/// Umgebung).
pub fn with_legacy_aus<F>(lesen: F, new: &str, old: &str) -> Option<String>
where
    F: Fn(&str) -> Option<String>,
{
    let alt = lesen(old).filter(|wert| !wert.trim().is_empty());
    let neu = lesen(new).filter(|wert| !wert.trim().is_empty());
    match (alt, neu) {
        (Some(alt), Some(_)) => {
            eprintln!(
                "WARNUNG: {old} ist veraltet und überstimmt {new}; bitte nur noch {new} setzen"
            );
            Some(alt)
        }
        (Some(alt), None) => {
            eprintln!("WARNUNG: {old} ist veraltet; bitte in {new} umbenennen");
            Some(alt)
        }
        (None, neu) => neu,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn quelle(werte: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let karte: BTreeMap<String, String> = werte
            .iter()
            .map(|(name, wert)| ((*name).to_string(), (*wert).to_string()))
            .collect();
        move |name| karte.get(name).cloned()
    }

    #[test]
    fn der_neue_name_gilt_allein() {
        let lesen = quelle(&[("QUIVER_DATA", "/data")]);
        assert_eq!(
            with_legacy_aus(lesen, "QUIVER_DATA", "QUIVER_DATEN").as_deref(),
            Some("/data")
        );
    }

    #[test]
    fn der_alte_name_gewinnt_gegen_die_vorgabe_des_abbilds() {
        // Dockerfile setzt QUIVER_DATA=/data, die Compose-Datei QUIVER_DATEN=/daten.
        let lesen = quelle(&[("QUIVER_DATA", "/data"), ("QUIVER_DATEN", "/daten")]);
        assert_eq!(
            with_legacy_aus(lesen, "QUIVER_DATA", "QUIVER_DATEN").as_deref(),
            Some("/daten"),
            "der ausdrücklich gesetzte alte Name gilt"
        );
    }

    #[test]
    fn ein_leerer_alter_name_zaehlt_nicht() {
        let lesen = quelle(&[("QUIVER_DATA", "/data"), ("QUIVER_DATEN", "  ")]);
        assert_eq!(
            with_legacy_aus(lesen, "QUIVER_DATA", "QUIVER_DATEN").as_deref(),
            Some("/data")
        );
    }

    #[test]
    fn ohne_beide_ist_nichts_gesetzt() {
        let lesen = quelle(&[]);
        assert_eq!(with_legacy_aus(lesen, "QUIVER_DATA", "QUIVER_DATEN"), None);
    }
}
