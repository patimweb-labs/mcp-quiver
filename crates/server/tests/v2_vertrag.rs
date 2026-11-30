// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Goldene Abzüge der API **v2**: dieselben Szenarien wie v1, englisch.
//!
//! Die Abzüge stehen in `tests/daten/v2/*.json`. Der Lauf prüft zusätzlich,
//! dass in v2 **kein** Strukturschlüssel und **kein** Tag-Wert ein deutsches
//! Wort aus der Übersetzungstabelle ist – Benutzerdaten und Fehlertexte
//! ausgenommen (die sind keine Struktur).
//!
//! Die Szenarien selbst stehen in `gemeinsam/mod.rs`; v1 und v2 schicken
//! denselben Inhalt, v2 mit englischen Namen.

#[path = "gemeinsam/mod.rs"]
mod gemeinsam;

use gemeinsam::{szenario, Fassung};

#[tokio::test]
async fn goldene_abzuege_v2() {
    szenario(Fassung::V2).await;
}
