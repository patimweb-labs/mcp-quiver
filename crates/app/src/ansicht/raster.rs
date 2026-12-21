// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Aufteilung anhand der Breite des Containers, auch in verschachtelten Karten.
use quiver_oberflaeche::thema;

#[derive(Debug, PartialEq)]
pub(super) enum Aufteilung {
    Nebeneinander,
    Raster(usize),
    Reiter,
}

pub(super) fn mindestbreite(groesse: &str) -> f32 {
    match groesse {
        "sm" => thema::SIZE_APP_COLUMN_SM,
        "lg" => thema::SIZE_APP_COLUMN_LG,
        _ => thema::SIZE_APP_COLUMN_MD,
    }
}

pub(super) fn spalten(platz: f32, luecke: f32, minimum: f32, maximum: usize) -> usize {
    (((platz + luecke) / (minimum + luecke)).floor() as usize)
        .min(maximum)
        .max(1)
}

pub(super) fn aufteilen(
    platz: f32,
    luecke: f32,
    gewichte: &[f32],
    minimum: f32,
    geruest: bool,
) -> Aufteilung {
    let n = gewichte.len();
    let netto = platz - luecke * n.saturating_sub(1) as f32;
    let summe: f32 = gewichte.iter().sum();
    let kleinste = gewichte.iter().copied().fold(f32::INFINITY, f32::min);
    if n < 2 || netto * kleinste >= minimum * summe {
        Aufteilung::Nebeneinander
    } else if geruest {
        Aufteilung::Reiter
    } else {
        Aufteilung::Raster(spalten(platz, luecke, minimum, n))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raster_zaehlt_luecken_und_bleibt_auch_ohne_platz_gueltig() {
        assert_eq!(spalten(0., 8., 100., 4), 1);
        assert_eq!(spalten(315., 8., 100., 4), 2);
        assert_eq!(spalten(316., 8., 100., 4), 3);
        assert_eq!(spalten(900., 8., 100., 4), 4);
    }

    #[test]
    fn kleinste_spalte_entscheidet_ueber_umbruch() {
        use Aufteilung::*;
        let g = &[1., 2., 4.];
        assert_eq!(aufteilen(716., 8., g, 100., true), Nebeneinander);
        assert_eq!(aufteilen(715., 8., g, 100., true), Reiter);
        assert_eq!(aufteilen(715., 8., g, 100., false), Raster(3));
        assert_eq!(aufteilen(205., 8., g, 100., false), Raster(1));
    }
}
