// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Die Wege der API in beiden Fassungen: **v1** (deutsch, unverändert für
//! bereits ausgerollte Clients) und **v2** (englisch, ab 0.8).
//!
//! Die Tabelle ist die einzige Wahrheit über die Paare. Sie wird an drei
//! Stellen gebraucht:
//!
//! - die Rechtewache (`zugriff`) schlägt für v2 denselben Eintrag nach wie für
//!   v1 – eine Route kann so nicht in einer Fassung ohne Recht dastehen,
//! - die Prüfspur nennt die Aktion zu einer Route, auch wenn sie über v2 kam,
//! - [`crate::uebersetzung`] und die Dokumentation lesen sie.
//!
//! Beide Fassungen rufen **dieselben** Handler auf; sie unterscheiden sich nur
//! im Weg (und in der Schreibweise der Antwort, siehe `uebersetzung`).

use quiver_protocol::v2;

/// Ein Weg in beiden Fassungen: `(v1, v2)`.
pub const PFADE: &[(&str, &str)] = &[
    // Offen: Anmelden.
    ("/api/v1/anmelden", v2::SIGN_IN),
    ("/api/v1/anmeldearten", v2::SIGN_IN_METHODS),
    ("/api/v1/auth/root", v2::AUTH_ROOT),
    ("/api/v1/auth/geraet/tausch", v2::AUTH_DEVICE_EXCHANGE),
    // Gerät.
    ("/api/v1/geraet/apps", v2::DEVICE_APPS),
    ("/api/v1/geraet/soll", v2::DEVICE_DESIRED),
    ("/api/v1/geraet/tools/{name}", v2::DEVICE_TOOLS),
    ("/api/v1/geraet/ereignisse", v2::DEVICE_EVENTS),
    ("/api/v1/geraet/meldung", v2::DEVICE_REPORT),
    ("/api/v1/geraet/abmelden", v2::DEVICE_SIGN_OUT),
    ("/api/v1/geraet/updates", v2::DEVICE_UPDATES),
    (
        "/api/v1/geraet/updates/paket/{name}",
        v2::DEVICE_UPDATE_PACKAGE,
    ),
    // Aufgabe 41: die anonymen Tageszähler des Geräts.
    ("/api/v1/geraet/nutzung", v2::DEVICE_USAGE),
    // Eigene Sitzung.
    ("/api/v1/auth/ich", v2::AUTH_ME),
    ("/api/v1/auth/abmelden", v2::AUTH_SIGN_OUT),
    // Mitarbeiter-Sicht.
    ("/api/v1/mir/profil", v2::ME_PROFILE),
    ("/api/v1/mir/tools", v2::ME_TOOLS),
    ("/api/v1/mir/geraete", v2::ME_DEVICES),
    ("/api/v1/mir/geraete/{id}", v2::ME_DEVICE),
    // Bibliothek.
    ("/api/v1/admin/eintraege", v2::ADMIN_ENTRIES),
    ("/api/v1/admin/eintraege/import", v2::ADMIN_ENTRIES_IMPORT),
    ("/api/v1/admin/eintraege/{id}", v2::ADMIN_ENTRY),
    ("/api/v1/admin/saetze/{id}/vorschau", v2::ADMIN_SET_PREVIEW),
    ("/api/v1/admin/saetze", v2::ADMIN_SETS),
    ("/api/v1/admin/saetze/{id}", v2::ADMIN_SET),
    ("/api/v1/admin/gruppen", v2::ADMIN_GROUPS),
    ("/api/v1/admin/gruppen/{id}", v2::ADMIN_GROUP),
    ("/api/v1/admin/gruppen/{id}/rolle", v2::ADMIN_GROUP_ROLE),
    (
        "/api/v1/admin/gruppen/{id}/mitglieder",
        v2::ADMIN_GROUP_MEMBERS,
    ),
    (
        "/api/v1/admin/gruppen/{id}/mitglieder/{oid}",
        v2::ADMIN_GROUP_MEMBER,
    ),
    ("/api/v1/admin/geraete", v2::ADMIN_DEVICES),
    ("/api/v1/admin/geraete/{id}", v2::ADMIN_DEVICE),
    ("/api/v1/admin/codes", v2::ADMIN_CODES),
    ("/api/v1/admin/ueberblick", v2::ADMIN_OVERVIEW),
    ("/api/v1/admin/updates", v2::ADMIN_UPDATES),
    ("/api/v1/admin/programme", v2::ADMIN_PROGRAMS),
    (
        "/api/v1/admin/entra-schluessel",
        v2::ADMIN_ENTRA_CERTIFICATE,
    ),
    ("/api/v1/admin/entra-gruppen", v2::ADMIN_ENTRA_GROUPS),
    ("/api/v1/admin/entra-gruppen/{id}", v2::ADMIN_ENTRA_GROUP),
    ("/api/v1/admin/benutzer", v2::ADMIN_USERS),
    ("/api/v1/admin/benutzer/{oid}", v2::ADMIN_USER),
    ("/api/v1/admin/benutzer/{oid}/pruefen", v2::ADMIN_USER_CHECK),
    (
        "/api/v1/admin/benutzer/{oid}/gruppen",
        v2::ADMIN_USER_GROUPS,
    ),
    (
        "/api/v1/admin/benutzer/{oid}/gruppen/{gruppe}",
        v2::ADMIN_USER_GROUP,
    ),
    ("/api/v1/admin/pruefspur", v2::ADMIN_AUDIT),
    ("/api/v1/admin/pruefspur/stand", v2::ADMIN_AUDIT_STATUS),
    // Aufgabe 41: die Summen der Nutzungsstatistik.
    ("/api/v1/admin/nutzung", v2::ADMIN_USAGE),
];

/// Die Browser-Seiten der Anmeldung. Sie liegen nicht unter `/api`; der
/// Browser folgt den Weiterleitungen von Entra dorthin.
///
/// `/auth/callback` fehlt hier mit Absicht: die Adresse ist in Entra
/// registriert und wird **nie** geändert.
pub const BROWSER: &[(&str, &str)] = &[
    ("/auth/stand", v2::AUTH_STATUS),
    ("/auth/einrichten", v2::AUTH_SETUP),
    ("/auth/stil.css", v2::AUTH_STYLE),
    ("/auth/marke-dunkel.png", v2::AUTH_LOGO_DARK),
    ("/auth/marke-hell.png", v2::AUTH_LOGO_LIGHT),
    ("/auth/geraet/start", v2::AUTH_DEVICE_START),
    ("/auth/geraet/bestaetigen", v2::AUTH_DEVICE_CONFIRM),
    ("/auth/geraet/abbrechen", v2::AUTH_DEVICE_CANCEL),
];

/// Der v1-Weg zu einem Weg – v2 wird auf v1 zurückgeführt, alles andere bleibt.
///
/// Damit schlagen Rechtewache und Prüfspur für v2 denselben Eintrag nach wie
/// für v1. Ein unbekannter Weg bleibt, wie er ist (und ist damit gesperrt).
pub fn als_v1(pfad: &str) -> &str {
    PFADE
        .iter()
        .chain(BROWSER.iter())
        .find(|(_, neu)| *neu == pfad)
        .map(|(alt, _)| *alt)
        .unwrap_or(pfad)
}

/// Der v2-Weg zu einem v1-Weg, falls es einen gibt.
pub fn als_v2(pfad: &str) -> Option<&'static str> {
    PFADE
        .iter()
        .chain(BROWSER.iter())
        .find(|(alt, _)| *alt == pfad)
        .map(|(_, neu)| *neu)
}

/// Ist das ein v2-Weg? (Für Antworten und Ereignisnamen.)
pub fn ist_v2(pfad: &str) -> bool {
    pfad.starts_with(quiver_protocol::PRAEFIX_V2) || BROWSER.iter().any(|(_, neu)| *neu == pfad)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kein v1-Weg zeigt auf zwei v2-Wege und umgekehrt; sonst wäre die
    /// Rückführung mehrdeutig.
    #[test]
    fn die_paare_sind_eindeutig() {
        let alle: Vec<(&str, &str)> = PFADE.iter().chain(BROWSER.iter()).copied().collect();
        for (i, (alt, neu)) in alle.iter().enumerate() {
            for (anderer_alt, anderer_neu) in alle.iter().skip(i + 1) {
                assert_ne!(alt, anderer_alt, "v1-Weg {alt} doppelt");
                assert_ne!(neu, anderer_neu, "v2-Weg {neu} doppelt");
            }
        }
    }

    /// Jeder v2-Weg führt auf seinen v1-Weg zurück – und umgekehrt.
    #[test]
    fn hin_und_zurueck() {
        for (alt, neu) in PFADE.iter().chain(BROWSER.iter()) {
            assert_eq!(als_v1(neu), *alt);
            assert_eq!(als_v2(alt), Some(*neu));
            assert!(ist_v2(neu), "{neu}");
            assert!(!ist_v2(alt), "{alt}");
        }
    }

    /// Die Einrichten- und Anmelde-Seite sind nicht unter `/auth/callback`
    /// geraten: die Adresse steht in Entra.
    #[test]
    fn callback_bleibt_unveraendert() {
        assert_eq!(als_v1("/auth/callback"), "/auth/callback");
        assert_eq!(als_v2("/auth/callback"), None);
    }

    #[test]
    fn unbekannte_wege_bleiben() {
        assert_eq!(als_v1("/api/v1/erfunden"), "/api/v1/erfunden");
        assert_eq!(als_v2("/api/v1/erfunden"), None);
    }
}
