// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Quiver-Apps (Spike): eine App ist eine JSON-Datei mit einer
//! A2UI-Oberfläche, einer Freigabeliste von Tools und Abläufen. Quiver
//! zeichnet sie nativ mit den eigenen Bausteinen und ruft die Tools über den
//! lokalen Endpunkt – ohne Code in der App, ohne Zugangsdaten.

pub mod a2ui;
pub mod ansicht;
pub mod laufzeit;
pub mod paket;
pub mod quiver;
pub mod verknuepfung;
