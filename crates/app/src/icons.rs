// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Die Icons der Apps (Lucide, ISC) – nur Namen und SVG, ohne Oberfläche,
//! damit auch die Prüfung im Client sie kennt.

#[path = "icons_liste.rs"]
mod liste;

pub use liste::ICONS;

/// Das SVG eines Icons (Lucide, Strich `#ffffff` als Platzhalter).
pub fn icon_svg(name: &str) -> Option<&'static [u8]> {
    ICONS.iter().find(|(n, _)| *n == name).map(|(_, svg)| *svg)
}
