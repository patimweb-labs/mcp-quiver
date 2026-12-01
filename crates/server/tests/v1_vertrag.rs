// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Goldene Abzüge der API **v1**: was heute ausgeliefert wird, steht in
//! `tests/daten/v1/*.json` und muss unverändert bleiben.
//!
//! Der Test ist ein Vertrag mit den bereits ausgerollten Clients (0.6.x,
//! 0.7.x) und der alten Verwaltung. Er wurde **vor** dem Umbau auf englische
//! Namen geschrieben und danach nicht mehr geändert: die Abzüge sind die
//! Wahrheit, nicht der Code. Normalisiert werden nur echte Zufallswerte
//! (Kennungen, Tokens, Codes, Zeitstempel) und Revisionen – Fingerabdrücke
//! über die serialisierte Form, die sich mit den Feldnamen ändern müssen und
//! für den Client undurchsichtig sind.
//!
//! Die Szenarien selbst stehen in `gemeinsam/mod.rs` und laufen für v1 und v2.

#[path = "gemeinsam/mod.rs"]
mod gemeinsam;

use gemeinsam::{szenario, Fassung};

#[tokio::test]
async fn goldene_abzuege_v1() {
    szenario(Fassung::V1).await;
}
