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

/// Ein Weg in beiden Fassungen: `(v1, v2)`.
pub const PFADE: &[(&str, &str)] = &[
    // Offen: Anmelden.
    ("/api/v1/anmelden", "/api/v2/sign-in"),
    ("/api/v1/anmeldearten", "/api/v2/sign-in-methods"),
    ("/api/v1/auth/root", "/api/v2/auth/root"),
    ("/api/v1/auth/geraet/tausch", "/api/v2/auth/device/exchange"),
    // Gerät.
    ("/api/v1/geraet/soll", "/api/v2/device/desired"),
    ("/api/v1/geraet/tools/{name}", "/api/v2/device/tools/{name}"),
    ("/api/v1/geraet/ereignisse", "/api/v2/device/events"),
    ("/api/v1/geraet/meldung", "/api/v2/device/report"),
    ("/api/v1/geraet/abmelden", "/api/v2/device/sign-out"),
    ("/api/v1/geraet/updates", "/api/v2/device/updates"),
    (
        "/api/v1/geraet/updates/paket/{name}",
        "/api/v2/device/updates/package/{name}",
    ),
    // Eigene Sitzung.
    ("/api/v1/auth/ich", "/api/v2/auth/me"),
    ("/api/v1/auth/abmelden", "/api/v2/auth/sign-out"),
    // Mitarbeiter-Sicht.
    ("/api/v1/mir/profil", "/api/v2/me/profile"),
    ("/api/v1/mir/tools", "/api/v2/me/tools"),
    ("/api/v1/mir/geraete", "/api/v2/me/devices"),
    ("/api/v1/mir/geraete/{id}", "/api/v2/me/devices/{id}"),
    // Bibliothek.
    ("/api/v1/admin/eintraege", "/api/v2/admin/entries"),
    (
        "/api/v1/admin/eintraege/import",
        "/api/v2/admin/entries/import",
    ),
    ("/api/v1/admin/eintraege/{id}", "/api/v2/admin/entries/{id}"),
    ("/api/v1/admin/saetze", "/api/v2/admin/sets"),
    ("/api/v1/admin/saetze/{id}", "/api/v2/admin/sets/{id}"),
    ("/api/v1/admin/gruppen", "/api/v2/admin/groups"),
    ("/api/v1/admin/gruppen/{id}", "/api/v2/admin/groups/{id}"),
    (
        "/api/v1/admin/gruppen/{id}/rolle",
        "/api/v2/admin/groups/{id}/role",
    ),
    (
        "/api/v1/admin/gruppen/{id}/mitglieder",
        "/api/v2/admin/groups/{id}/members",
    ),
    (
        "/api/v1/admin/gruppen/{id}/mitglieder/{oid}",
        "/api/v2/admin/groups/{id}/members/{oid}",
    ),
    ("/api/v1/admin/geraete", "/api/v2/admin/devices"),
    ("/api/v1/admin/geraete/{id}", "/api/v2/admin/devices/{id}"),
    ("/api/v1/admin/codes", "/api/v2/admin/codes"),
    ("/api/v1/admin/ueberblick", "/api/v2/admin/overview"),
    ("/api/v1/admin/updates", "/api/v2/admin/updates"),
    ("/api/v1/admin/programme", "/api/v2/admin/programs"),
    (
        "/api/v1/admin/entra-schluessel",
        "/api/v2/admin/entra-certificate",
    ),
    ("/api/v1/admin/entra-gruppen", "/api/v2/admin/entra-groups"),
    (
        "/api/v1/admin/entra-gruppen/{id}",
        "/api/v2/admin/entra-groups/{id}",
    ),
    ("/api/v1/admin/benutzer", "/api/v2/admin/users"),
    ("/api/v1/admin/benutzer/{oid}", "/api/v2/admin/users/{oid}"),
    (
        "/api/v1/admin/benutzer/{oid}/pruefen",
        "/api/v2/admin/users/{oid}/check",
    ),
    (
        "/api/v1/admin/benutzer/{oid}/gruppen",
        "/api/v2/admin/users/{oid}/groups",
    ),
    (
        "/api/v1/admin/benutzer/{oid}/gruppen/{gruppe}",
        "/api/v2/admin/users/{oid}/groups/{group}",
    ),
    ("/api/v1/admin/pruefspur", "/api/v2/admin/audit"),
    (
        "/api/v1/admin/pruefspur/stand",
        "/api/v2/admin/audit/status",
    ),
];

/// Die Browser-Seiten der Anmeldung. Sie liegen nicht unter `/api`; der
/// Browser folgt den Weiterleitungen von Entra dorthin.
///
/// `/auth/callback` fehlt hier mit Absicht: die Adresse ist in Entra
/// registriert und wird **nie** geändert.
pub const BROWSER: &[(&str, &str)] = &[
    ("/auth/stand", "/auth/status"),
    ("/auth/einrichten", "/auth/setup"),
    ("/auth/stil.css", "/auth/style.css"),
    ("/auth/marke-dunkel.png", "/auth/logo-dark.png"),
    ("/auth/marke-hell.png", "/auth/logo-light.png"),
    ("/auth/geraet/start", "/auth/device/start"),
    ("/auth/geraet/bestaetigen", "/auth/device/confirm"),
    ("/auth/geraet/abbrechen", "/auth/device/cancel"),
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
