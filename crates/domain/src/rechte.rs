// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Rollen und Rechte (Aufgabe 24) – rein und getestet.
//!
//! Zwei Summentypen statt einer Kette aus Häkchen:
//! - [`Recht`] ist **was** jemand darf (eine Handlung an einem Gegenstand),
//! - [`Rolle`] ist **wer** jemand ist, und zwar als **Menge von Rechten**
//!   ([`Rolle::rechte`]).
//!
//! Die Prüfung steht an **einer** Stelle je Route am Server (`Recht`); die
//! Verwaltung zählt keine Rollen auf, sie liest [`Rolle::rechte`] über die
//! Rollentabelle. Kommt ein Recht dazu, muss es hier und in den
//! [`Rolle::rechte`]-Listen stehen – ein neues Recht ohne Rolle ist damit
//! sofort sichtbar (Test `jedes_recht_gehoert_mindestens_einer_rolle`).
//!
//! `Rolle` liegt hier und nicht im Vertrag, weil [`crate::Gruppe`] sie trägt
//! (Rolle je Entra-Gruppe); `quiver-protocol` gibt sie weiter
//! (`pub use quiver_domain::Rolle`), der JSON-Name bleibt derselbe.

use serde::{Deserialize, Serialize};

/// Was jemand darf.
///
/// Die Werte folgen der Tabelle aus Aufgabe 24; die Reihenfolge ist die der
/// Tabelle, damit Menüs und Tests in derselben Ordnung laufen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Recht {
    /// Eigenes Profil, eigene Gruppen und die eigenen zugewiesenen Tools
    /// (Titel, Beschreibung) sehen.
    EigenesSehen,
    /// Eigene Geräte sehen, umbenennen und abmelden.
    EigeneGeraete,
    /// Bibliothek, Sätze, Gruppen und **alle** Geräte sehen und ändern.
    Verwalten,
    /// Benutzer sehen, sperren, jetzt prüfen und löschen.
    BenutzerVerwalten,
    /// Rollen vergeben und entziehen – je Benutzer und je Gruppe.
    RollenVergeben,
    /// Die Prüfspur sehen.
    PruefspurSehen,
}

impl Recht {
    /// Alle Rechte in der Reihenfolge der Tabelle.
    pub const ALLE: [Recht; 6] = [
        Recht::EigenesSehen,
        Recht::EigeneGeraete,
        Recht::Verwalten,
        Recht::BenutzerVerwalten,
        Recht::RollenVergeben,
        Recht::PruefspurSehen,
    ];

    pub fn als_str(self) -> &'static str {
        match self {
            Recht::EigenesSehen => "eigenes-sehen",
            Recht::EigeneGeraete => "eigene-geraete",
            Recht::Verwalten => "verwalten",
            Recht::BenutzerVerwalten => "benutzer-verwalten",
            Recht::RollenVergeben => "rollen-vergeben",
            Recht::PruefspurSehen => "pruefspur-sehen",
        }
    }

    /// Was das Recht bedeutet – für die Verwaltung, nicht für die Prüfung.
    pub fn beschreibung(self) -> &'static str {
        match self {
            Recht::EigenesSehen => "eigenes Profil, eigene Gruppen und eigene Tools sehen",
            Recht::EigeneGeraete => "eigene Geräte sehen, umbenennen, abmelden",
            Recht::Verwalten => "Bibliothek, Sätze, Gruppen und alle Geräte verwalten",
            Recht::BenutzerVerwalten => "Benutzer sehen, sperren, prüfen, löschen",
            Recht::RollenVergeben => "Rollen vergeben und entziehen",
            Recht::PruefspurSehen => "die Prüfspur sehen",
        }
    }
}

/// Rolle eines Benutzers. `Root` ist der Notzugang ohne Entra, genau einer.
///
/// Die JSON-Namen (`root`, `admin`, `user`) sind Vertrag; der alte deutsche
/// Name `benutzer` wird weiter gelesen. In der Datenbank und in der Prüfspur
/// steht weiter `benutzer` ([`Rolle::als_str`]) – die Speicherform bleibt, nur
/// die API spricht englisch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rolle {
    Root,
    Admin,
    #[serde(rename = "user", alias = "benutzer")]
    Benutzer,
}

/// Die Rechte des Mitarbeiters: das eigene Zeug, sonst nichts.
const MITARBEITER: [Recht; 2] = [Recht::EigenesSehen, Recht::EigeneGeraete];

impl Rolle {
    /// Alle Rollen, von der stärksten zur schwächsten.
    pub const ALLE: [Rolle; 3] = [Rolle::Root, Rolle::Admin, Rolle::Benutzer];

    pub fn als_str(self) -> &'static str {
        match self {
            Rolle::Root => "root",
            Rolle::Admin => "admin",
            Rolle::Benutzer => "benutzer",
        }
    }

    /// Aus der Datenbank oder dem Vertrag. Ein unbekannter Wert ist
    /// **Mitarbeiter** – die schwächste Rolle, nie eine stärkere.
    pub fn aus_str(wert: &str) -> Self {
        match wert {
            "root" => Rolle::Root,
            "admin" => Rolle::Admin,
            _ => Rolle::Benutzer,
        }
    }

    /// Die Rechte dieser Rolle – die eine Wahrheit über „wer darf was“.
    ///
    /// Root und Admin dürfen dasselbe; Root ist zusätzlich der Notzugang, den
    /// niemand ändern kann (das ist keine Frage der Rechte, sondern eine
    /// Schutzregel in `benutzer_setzen`).
    pub fn rechte(self) -> &'static [Recht] {
        match self {
            Rolle::Root | Rolle::Admin => &Recht::ALLE,
            Rolle::Benutzer => &MITARBEITER,
        }
    }

    /// Darf diese Rolle dieses Recht? Die Prüfung ist ein Nachschlagen, kein
    /// Vergleich von Rängen.
    pub fn darf(self, recht: Recht) -> bool {
        self.rechte().contains(&recht)
    }

    /// Darf diese Rolle die Verwaltung benutzen?
    pub fn darf_verwalten(self) -> bool {
        self.darf(Recht::Verwalten)
    }

    /// Die höhere von zwei Rollen (bei mehreren Wegen gilt die höchste).
    pub fn hoeher(self, andere: Rolle) -> Rolle {
        if andere.rang() > self.rang() {
            andere
        } else {
            self
        }
    }

    /// Rang für Sortierung und Anzeige; höher ist stärker.
    pub fn rang(self) -> u8 {
        match self {
            Rolle::Root => 2,
            Rolle::Admin => 1,
            Rolle::Benutzer => 0,
        }
    }

    /// Rollen, die eine Gruppe tragen darf. **Root nie**: der Notzugang wird
    /// nicht über eine Mitgliedschaft vergeben, sonst gäbe es mehr als einen.
    pub fn als_gruppenrolle(self) -> Option<Rolle> {
        match self {
            Rolle::Root => None,
            andere => Some(andere),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die Tabelle aus Aufgabe 24, Zeile für Zeile.
    #[test]
    fn die_tabelle_gilt() {
        for recht in Recht::ALLE {
            assert!(Rolle::Root.darf(recht), "Root: {recht:?}");
            assert!(Rolle::Admin.darf(recht), "Admin: {recht:?}");
        }
        assert!(Rolle::Benutzer.darf(Recht::EigenesSehen));
        assert!(Rolle::Benutzer.darf(Recht::EigeneGeraete));
        for recht in [
            Recht::Verwalten,
            Recht::BenutzerVerwalten,
            Recht::RollenVergeben,
            Recht::PruefspurSehen,
        ] {
            assert!(!Rolle::Benutzer.darf(recht), "Mitarbeiter: {recht:?}");
        }
    }

    /// Ein neues Recht ohne Rolle wäre ein Loch: es wäre für niemanden
    /// erreichbar und würde still nichts tun.
    #[test]
    fn jedes_recht_gehoert_mindestens_einer_rolle() {
        for recht in Recht::ALLE {
            assert!(
                Rolle::ALLE.iter().any(|rolle| rolle.darf(recht)),
                "{recht:?} gehört keiner Rolle"
            );
        }
    }

    /// `Recht` ist ein Summentyp: die Menge wächst mit dem Typ, nicht mit
    /// einer Liste daneben.
    #[test]
    fn die_rechte_sind_vollstaendig_aufgezaehlt() {
        let mut namen: Vec<&str> = Recht::ALLE.iter().map(|recht| recht.als_str()).collect();
        namen.sort_unstable();
        namen.dedup();
        assert_eq!(namen.len(), Recht::ALLE.len(), "doppelte Rechte");
        assert!(Recht::ALLE.len() >= 6);
    }

    #[test]
    fn rolle_und_text() {
        for rolle in Rolle::ALLE {
            assert_eq!(Rolle::aus_str(rolle.als_str()), rolle);
            // Unbekannt ist Mitarbeiter, nie mehr.
            assert_eq!(Rolle::aus_str("erfunden"), Rolle::Benutzer);
        }
        assert_eq!(Rolle::Root.als_str(), "root");
        assert_eq!(Rolle::Admin.als_str(), "admin");
        assert_eq!(Rolle::Benutzer.als_str(), "benutzer");
    }

    #[test]
    fn die_hoechste_rolle_gilt() {
        assert_eq!(Rolle::Benutzer.hoeher(Rolle::Admin), Rolle::Admin);
        assert_eq!(Rolle::Admin.hoeher(Rolle::Benutzer), Rolle::Admin);
        assert_eq!(Rolle::Admin.hoeher(Rolle::Root), Rolle::Root);
        assert_eq!(Rolle::Root.hoeher(Rolle::Admin), Rolle::Root);
        assert_eq!(Rolle::Benutzer.hoeher(Rolle::Benutzer), Rolle::Benutzer);
    }

    #[test]
    fn eine_gruppe_traegt_nie_root() {
        assert_eq!(Rolle::Root.als_gruppenrolle(), None);
        assert_eq!(Rolle::Admin.als_gruppenrolle(), Some(Rolle::Admin));
        assert_eq!(Rolle::Benutzer.als_gruppenrolle(), Some(Rolle::Benutzer));
    }

    /// Der JSON-Name ist Vertrag: englisch in der API, der alte deutsche Name
    /// bleibt lesbar. In der Datenbank steht weiter `benutzer`
    /// ([`Rolle::als_str`]).
    #[test]
    fn json_namen_sind_englisch_und_lesen_das_alte() {
        assert_eq!(serde_json::to_string(&Rolle::Benutzer).unwrap(), "\"user\"");
        assert_eq!(serde_json::to_string(&Rolle::Admin).unwrap(), "\"admin\"");
        assert_eq!(serde_json::to_string(&Rolle::Root).unwrap(), "\"root\"");
        assert_eq!(
            serde_json::to_string(&Recht::EigeneGeraete).unwrap(),
            "\"eigene-geraete\""
        );
        assert_eq!(Rolle::Benutzer.als_str(), "benutzer");
        let gelesen: Rolle = serde_json::from_str("\"admin\"").unwrap();
        assert_eq!(gelesen, Rolle::Admin);
        for alt in ["\"user\"", "\"benutzer\""] {
            assert_eq!(
                serde_json::from_str::<Rolle>(alt).unwrap(),
                Rolle::Benutzer,
                "{alt}"
            );
        }
    }
}
