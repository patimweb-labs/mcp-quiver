// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Gestaltung der Apps aus den Quiver-Tokens: Icons, Töne, Schriften, Größen.
//! Die Ansicht wählt Bedeutungen („danger“, „caption“, „md“), nie Farben oder
//! Pixel.

use quiver_oberflaeche::egui::{self, Color32, FontId};
use quiver_oberflaeche::thema::{self, fett, Farben};

#[path = "icons_liste.rs"]
mod liste;

pub use liste::ICONS;

/// Das SVG eines Icons (Lucide, Strich `#ffffff` als Platzhalter).
pub fn icon_svg(name: &str) -> Option<&'static [u8]> {
    ICONS.iter().find(|(n, _)| *n == name).map(|(_, svg)| *svg)
}

/// Ein Icon als Bild, gefärbt. Unbekannte Namen zeigen nichts.
pub fn icon(name: &str, groesse: f32, farbe: Color32) -> Option<egui::Image<'static>> {
    let svg = icon_svg(name)?;
    Some(
        egui::Image::new(egui::ImageSource::Bytes {
            uri: format!("bytes://quiver-app/icon/{name}.svg").into(),
            bytes: egui::load::Bytes::Static(svg),
        })
        .tint(farbe)
        .fit_to_exact_size(egui::vec2(groesse, groesse)),
    )
}

/// Ein Ton nach Name: `default`, `muted`, `faint`, `accent`, `signal`,
/// `success`, `warning`, `danger`.
pub fn ton(f: &Farben, name: &str) -> Color32 {
    match name {
        "muted" => f.text_muted,
        "faint" => f.text_faint,
        "accent" | "primary" => f.accent_default,
        "signal" | "info" => f.signal_default,
        "success" => f.status_ok,
        "warning" => f.status_warn,
        "danger" | "error" => f.status_error,
        _ => f.text_default,
    }
}

/// Die Reihenfolge der Farben in Diagrammen und Avataren.
pub fn palette(f: &Farben) -> [Color32; 6] {
    [
        f.accent_default,
        f.signal_default,
        f.status_ok,
        f.text_muted,
        f.status_error,
        f.status_warn,
    ]
}

/// Eine ruhige Fläche in einem Ton (Chips, Avatare, Kennzahl-Trend).
pub fn getoent(farbe: Color32, f: &Farben) -> Color32 {
    let (a, b) = (f.bg_panel, farbe);
    let mischen = |x: u8, y: u8| ((x as f32) * 0.82 + (y as f32) * 0.18) as u8;
    Color32::from_rgb(
        mischen(a.r(), b.r()),
        mischen(a.g(), b.g()),
        mischen(a.b(), b.b()),
    )
}

/// Größen nach Name: `xs`, `sm`, `md`, `lg`, `xl`, `2xl`.
pub fn schriftgroesse(name: &str) -> f32 {
    match name {
        "xs" => thema::FONT_SIZE_XS,
        "sm" => thema::FONT_SIZE_SM,
        "lg" => thema::FONT_SIZE_LG,
        "xl" => thema::FONT_SIZE_XL,
        "2xl" => thema::FONT_SIZE_2XL,
        _ => thema::FONT_SIZE_MD,
    }
}

/// Abstand nach Name: `none`, `xs`, `sm`, `md`, `lg`, `xl`.
pub fn abstand(name: &str, vorgabe: f32) -> f32 {
    match name {
        "none" => thema::SPACE_0,
        "xs" => thema::SPACE_1,
        "sm" => thema::SPACE_2,
        "md" => thema::SPACE_3,
        "lg" => thema::SPACE_4,
        "xl" => thema::SPACE_5,
        _ => vorgabe,
    }
}

pub fn schrift(groesse: f32, ist_fett: bool) -> FontId {
    if ist_fett {
        FontId::new(groesse, fett())
    } else {
        FontId::proportional(groesse)
    }
}

/// Initialen aus einem Namen („Anna Berg <a@b.de>“ → „AB“).
pub fn initialen(name: &str) -> String {
    let ohne_adresse = name.split('<').next().unwrap_or(name).trim();
    let quelle = if ohne_adresse.is_empty() {
        name.trim_matches(['<', '>', ' '])
    } else {
        ohne_adresse
    };
    let woerter: Vec<&str> = quelle
        .split(|c: char| c.is_whitespace() || c == '.' || c == '@' || c == '-' || c == '_')
        .filter(|w| w.chars().next().is_some_and(char::is_alphanumeric))
        .collect();
    let mut aus: String = woerter
        .iter()
        .take(2)
        .filter_map(|w| w.chars().next())
        .collect();
    if aus.chars().count() < 2 {
        aus = quelle
            .chars()
            .filter(|c| c.is_alphanumeric())
            .take(2)
            .collect();
    }
    aus.to_uppercase()
}

/// Eine feste Farbe je Name (gleicher Name, gleiche Farbe).
pub fn farbe_fuer(name: &str, f: &Farben) -> Color32 {
    let summe = name
        .bytes()
        .fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let p = palette(f);
    p[(summe as usize) % (p.len() - 1)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialen_aus_namen_und_adressen() {
        assert_eq!(initialen("Anna Berg <a@b.de>"), "AB");
        assert_eq!(initialen("Infomaniak <no-reply@infomaniak.com>"), "IN");
        assert_eq!(initialen("<hallo@octopusenergy.de>"), "HO");
        assert_eq!(initialen("x"), "X");
    }

    #[test]
    fn alle_icons_sind_da_und_gueltig() {
        assert!(ICONS.len() > 80);
        for (name, svg) in ICONS {
            let text = std::str::from_utf8(svg).expect("UTF-8");
            assert!(
                text.contains("<path") || text.contains("<circle") || text.contains("<rect"),
                "{name}"
            );
        }
        assert!(icon_svg("mail").is_some());
        assert!(icon_svg("gibtsnicht").is_none());
    }
}
