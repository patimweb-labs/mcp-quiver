// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Chart (Quiver-Katalog): Säulen, Balken, Linie, Fläche, Ring – gezeichnet
//! mit dem Painter, Farben aus den Tokens, Werte beim Darüberfahren.

use std::f32::consts::TAU;

use quiver_oberflaeche::egui::{self, Align2, Color32, Pos2, Sense, Shape, Stroke};
use quiver_oberflaeche::thema::{self, Farben};
use serde_json::Value;

use super::{Lage, Zeichner};
use crate::a2ui::{self, Baustein};
use crate::stil;

struct Reihe {
    name: String,
    feld: String,
    farbe: Color32,
}

/// Runde Teilung der Achse: 1, 2, 2,5 oder 5 mal eine Zehnerpotenz.
pub(crate) fn teilung(hoechst: f64, schritte: usize) -> f64 {
    if hoechst <= 0.0 {
        return 1.0;
    }
    let roh = hoechst / schritte as f64;
    let potenz = 10f64.powf(roh.log10().floor());
    let n = roh / potenz;
    let rund = if n <= 1.0 {
        1.0
    } else if n <= 2.0 {
        2.0
    } else if n <= 2.5 {
        2.5
    } else if n <= 5.0 {
        5.0
    } else {
        10.0
    };
    rund * potenz
}

impl Zeichner<'_> {
    pub(super) fn diagramm(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let daten = self.wert(b, "data", lage.bereich);
        let eintraege = daten.as_array().cloned().unwrap_or_default();
        let beschriftung = self.wort(b, "label", lage.bereich, "label");
        let format = self.wort(b, "format", lage.bereich, "decimal");
        let variante = self.wort(b, "variant", lage.bereich, "bar");
        let palette = stil::palette(f);
        let reihen: Vec<Reihe> = match b.eigenschaft("series") {
            Some(Value::Array(liste)) => liste
                .iter()
                .enumerate()
                .map(|(i, s)| Reihe {
                    feld: s
                        .get("field")
                        .and_then(Value::as_str)
                        .unwrap_or("value")
                        .to_string(),
                    name: s
                        .get("label")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    farbe: s
                        .get("tone")
                        .and_then(Value::as_str)
                        .map_or(palette[i % palette.len()], |t| stil::ton(f, t)),
                })
                .collect(),
            _ => vec![Reihe {
                feld: self.wort(b, "value", lage.bereich, "value"),
                name: String::new(),
                farbe: f.accent_default,
            }],
        };
        let hoehe = match self.wort(b, "height", lage.bereich, "md").as_str() {
            "sm" => thema::SPACE_8 * 2.5,
            "lg" => thema::SPACE_8 * 5.0,
            _ => thema::SPACE_8 * 3.75,
        };
        let namen: Vec<String> = eintraege
            .iter()
            .map(|e| a2ui::als_text(e.get(&beschriftung).unwrap_or(&Value::Null)))
            .collect();
        let werte: Vec<Vec<f64>> = eintraege
            .iter()
            .map(|e| {
                reihen
                    .iter()
                    .map(|r| a2ui::zahl(e.get(&r.feld).unwrap_or(&Value::Null)).unwrap_or(0.0))
                    .collect()
            })
            .collect();
        if eintraege.is_empty() {
            super::layout::leer(
                ui,
                f,
                "chart-column",
                &self.text_von(b, "emptyText", lage.bereich),
            );
            return;
        }
        let zahl = |w: f64, stil: &str| a2ui::zahl_formatieren(&Value::from(w), None, stil, "EUR");
        if reihen.len() > 1 && variante != "donut" {
            legende(
                ui,
                f,
                reihen.iter().map(|r| (r.name.clone(), r.farbe)).collect(),
            );
        }
        match variante.as_str() {
            "donut" | "pie" => ring(
                ui,
                f,
                &namen,
                &werte.iter().map(|w| w[0]).collect::<Vec<_>>(),
                &palette,
                hoehe,
                &format,
            ),
            "hbar" => balken_quer(ui, f, &namen, &werte, &reihen, &format),
            _ => {
                let (rect, antwort) =
                    ui.allocate_exact_size(egui::vec2(ui.available_width(), hoehe), Sense::hover());
                let hoechst = werte.iter().flatten().copied().fold(0.0, f64::max);
                let schritt = teilung(hoechst, 4);
                let oben = (hoechst / schritt).ceil().max(1.0) * schritt;
                let schrift = stil::schrift(thema::FONT_SIZE_XS, false);
                let achse_breite = (0..=4)
                    .map(|i| {
                        ui.painter()
                            .layout_no_wrap(
                                zahl(schritt * i as f64, "compact"),
                                schrift.clone(),
                                f.text_muted,
                            )
                            .size()
                            .x
                    })
                    .fold(0.0, f32::max)
                    + thema::SPACE_2;
                let unten_platz = thema::FONT_SIZE_XS + thema::SPACE_2;
                let flaeche = egui::Rect::from_min_max(
                    egui::pos2(rect.left() + achse_breite, rect.top() + thema::SPACE_1),
                    egui::pos2(rect.right(), rect.bottom() - unten_platz),
                );
                let p = ui.painter();
                let y_von = |w: f64| flaeche.bottom() - (w / oben) as f32 * flaeche.height();
                let mut i = 0.0;
                while i <= oben + schritt / 2.0 {
                    let y = y_von(i);
                    p.hline(
                        flaeche.x_range(),
                        y,
                        Stroke::new(thema::SIZE_BORDER, f.border_subtle),
                    );
                    p.text(
                        egui::pos2(flaeche.left() - thema::SPACE_2, y),
                        Align2::RIGHT_CENTER,
                        zahl(i, "compact"),
                        schrift.clone(),
                        f.text_muted,
                    );
                    i += schritt;
                }
                let n = eintraege.len();
                let fach = flaeche.width() / n as f32;
                let schwebend = antwort
                    .hover_pos()
                    .filter(|p| flaeche.contains(*p))
                    .map(|p| (((p.x - flaeche.left()) / fach) as usize).min(n - 1));
                if let Some(s) = schwebend {
                    p.rect_filled(
                        egui::Rect::from_min_size(
                            egui::pos2(flaeche.left() + fach * s as f32, flaeche.top()),
                            egui::vec2(fach, flaeche.height()),
                        ),
                        0.0,
                        f.bg_hover,
                    );
                }
                // Beschriftung der Kategorien, ausgedünnt, wenn es eng wird.
                let jede = ((thema::SPACE_8 / fach).ceil() as usize).max(1);
                for (k, name) in namen.iter().enumerate() {
                    if k % jede == 0 {
                        let galerie = p.layout(
                            name.clone(),
                            schrift.clone(),
                            f.text_muted,
                            fach * jede as f32,
                        );
                        p.galley(
                            egui::pos2(
                                flaeche.left() + fach * (k as f32 + 0.5) - galerie.size().x / 2.0,
                                flaeche.bottom() + thema::SPACE_1,
                            ),
                            galerie,
                            f.text_muted,
                        );
                    }
                }
                if variante == "line" || variante == "area" {
                    for (r, reihe) in reihen.iter().enumerate() {
                        let punkte: Vec<Pos2> = (0..n)
                            .map(|k| {
                                egui::pos2(
                                    flaeche.left() + fach * (k as f32 + 0.5),
                                    y_von(werte[k][r]),
                                )
                            })
                            .collect();
                        if variante == "area" && punkte.len() > 1 {
                            let ton = reihe.farbe.gamma_multiply(0.18);
                            for paar in punkte.windows(2) {
                                let viereck = vec![
                                    paar[0],
                                    paar[1],
                                    egui::pos2(paar[1].x, flaeche.bottom()),
                                    egui::pos2(paar[0].x, flaeche.bottom()),
                                ];
                                p.add(Shape::convex_polygon(viereck, ton, Stroke::NONE));
                            }
                        }
                        p.add(Shape::line(
                            punkte.clone(),
                            Stroke::new(thema::SIZE_FOCUS, reihe.farbe),
                        ));
                        for (k, punkt) in punkte.iter().enumerate() {
                            let r = if schwebend == Some(k) {
                                thema::SPACE_1
                            } else {
                                thema::SPACE_1 * 0.6
                            };
                            p.circle_filled(*punkt, r, reihe.farbe);
                        }
                    }
                } else {
                    let gruppe = fach * 0.7;
                    let saeule = gruppe / reihen.len() as f32;
                    for (k, zeile) in werte.iter().enumerate() {
                        for (r, reihe) in reihen.iter().enumerate() {
                            let x = flaeche.left()
                                + fach * k as f32
                                + (fach - gruppe) / 2.0
                                + saeule * r as f32;
                            let y = y_von(zeile[r]);
                            let farbe = if schwebend.is_some_and(|s| s != k) {
                                reihe.farbe.gamma_multiply(0.55)
                            } else {
                                reihe.farbe
                            };
                            p.rect_filled(
                                egui::Rect::from_min_max(
                                    egui::pos2(x + thema::SIZE_BORDER, y),
                                    egui::pos2(x + saeule - thema::SIZE_BORDER, flaeche.bottom()),
                                ),
                                0.0,
                                farbe,
                            );
                        }
                    }
                }
                p.hline(
                    flaeche.x_range(),
                    flaeche.bottom(),
                    Stroke::new(thema::SIZE_BORDER, f.border_strong),
                );
                if let Some(s) = schwebend {
                    let zeilen: Vec<String> = reihen
                        .iter()
                        .enumerate()
                        .map(|(r, reihe)| {
                            let wert = zahl(werte[s][r], &format);
                            if reihe.name.is_empty() {
                                wert
                            } else {
                                format!("{}: {wert}", reihe.name)
                            }
                        })
                        .collect();
                    let text = format!("{}\n{}", namen[s], zeilen.join("\n"));
                    antwort.on_hover_text_at_pointer(text);
                }
            }
        }
    }
}

fn legende(ui: &mut egui::Ui, f: &Farben, eintraege: Vec<(String, Color32)>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = thema::SPACE_3;
        for (name, farbe) in eintraege {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = thema::SPACE_1;
                let (rect, _) = ui.allocate_exact_size(
                    egui::Vec2::splat(thema::SPACE_2 + thema::SPACE_1),
                    Sense::hover(),
                );
                ui.painter().rect_filled(rect, 0.0, farbe);
                ui.label(
                    egui::RichText::new(name)
                        .size(thema::FONT_SIZE_SM)
                        .color(f.text_muted),
                );
            });
        }
    });
}

fn balken_quer(
    ui: &mut egui::Ui,
    f: &Farben,
    namen: &[String],
    werte: &[Vec<f64>],
    reihen: &[Reihe],
    format: &str,
) {
    let hoechst = werte
        .iter()
        .flatten()
        .copied()
        .fold(0.0, f64::max)
        .max(f64::EPSILON);
    let breite = ui.available_width();
    let namen_breite = (breite * 0.38).min(thema::SPACE_8 * 3.5);
    let wert_breite = thema::SPACE_8 * 1.25;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = thema::SPACE_1;
        for (k, name) in namen.iter().enumerate() {
            let (rect, antwort) =
                ui.allocate_exact_size(egui::vec2(breite, thema::SIZE_CONTROL_SM), Sense::hover());
            let p = ui.painter();
            if antwort.hovered() {
                p.rect_filled(rect, 0.0, f.bg_hover);
            }
            let namen_rect = egui::Rect::from_min_size(
                rect.min,
                egui::vec2(namen_breite - thema::SPACE_2, rect.height()),
            );
            let galerie = p.layout_no_wrap(
                name.clone(),
                stil::schrift(thema::FONT_SIZE_SM, false),
                f.text_default,
            );
            p.with_clip_rect(namen_rect).galley(
                egui::pos2(
                    namen_rect.left() + thema::SPACE_1,
                    rect.center().y - galerie.size().y / 2.0,
                ),
                galerie,
                f.text_default,
            );
            let spur = egui::Rect::from_min_max(
                egui::pos2(rect.left() + namen_breite, rect.top() + thema::SPACE_1),
                egui::pos2(rect.right() - wert_breite, rect.bottom() - thema::SPACE_1),
            );
            let dicke = spur.height() / reihen.len() as f32;
            for (r, reihe) in reihen.iter().enumerate() {
                let anteil = (werte[k][r] / hoechst) as f32;
                let y = spur.top() + dicke * r as f32;
                p.rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(spur.left(), y),
                        egui::vec2(spur.width() * anteil, dicke - thema::SIZE_BORDER),
                    ),
                    0.0,
                    reihe.farbe,
                );
            }
            p.text(
                egui::pos2(rect.right() - thema::SPACE_1, rect.center().y),
                Align2::RIGHT_CENTER,
                a2ui::zahl_formatieren(&Value::from(werte[k][0]), None, format, "EUR"),
                stil::schrift(thema::FONT_SIZE_SM, true),
                f.text_default,
            );
        }
    });
}

fn ring(
    ui: &mut egui::Ui,
    f: &Farben,
    namen: &[String],
    werte: &[f64],
    palette: &[Color32],
    hoehe: f32,
    format: &str,
) {
    let summe: f64 = werte.iter().filter(|w| **w > 0.0).sum();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = thema::SPACE_5;
        let (rect, antwort) = ui.allocate_exact_size(egui::Vec2::splat(hoehe), Sense::hover());
        let mitte = rect.center();
        let aussen = hoehe / 2.0 - thema::SPACE_1;
        let dicke = aussen * 0.34;
        let radius = aussen - dicke / 2.0;
        let schwebend = antwort.hover_pos().and_then(|p| {
            let d = p - mitte;
            let abstand = d.length();
            if abstand < aussen - dicke || abstand > aussen {
                return None;
            }
            let winkel = (d.y.atan2(d.x) + TAU / 4.0).rem_euclid(TAU);
            let mut start = 0.0;
            werte.iter().position(|w| {
                let anteil = (w.max(0.0) / summe.max(f64::EPSILON)) as f32 * TAU;
                let drin = winkel >= start && winkel < start + anteil;
                start += anteil;
                drin
            })
        });
        let p = ui.painter();
        let mut start = -TAU / 4.0;
        for (k, w) in werte.iter().enumerate() {
            let anteil = (w.max(0.0) / summe.max(f64::EPSILON)) as f32 * TAU;
            if anteil <= 0.0 {
                continue;
            }
            let schritte = ((anteil / TAU) * 96.0).ceil().max(2.0) as usize;
            let punkte: Vec<Pos2> = (0..=schritte)
                .map(|s| {
                    let a = start + anteil * s as f32 / schritte as f32;
                    mitte + egui::vec2(a.cos(), a.sin()) * radius
                })
                .collect();
            let farbe = palette[k % palette.len()];
            let farbe = if schwebend.is_some_and(|s| s != k) {
                farbe.gamma_multiply(0.45)
            } else {
                farbe
            };
            p.add(Shape::line(punkte, Stroke::new(dicke, farbe)));
            start += anteil;
        }
        let (oben, unten) = match schwebend {
            Some(k) => (
                a2ui::zahl_formatieren(&Value::from(werte[k]), None, format, "EUR"),
                namen[k].clone(),
            ),
            None => (
                a2ui::zahl_formatieren(&Value::from(summe), None, format, "EUR"),
                "Gesamt".to_string(),
            ),
        };
        p.text(
            mitte - egui::vec2(0.0, thema::SPACE_2),
            Align2::CENTER_CENTER,
            oben,
            stil::schrift(thema::FONT_SIZE_LG, true),
            f.text_default,
        );
        p.text(
            mitte + egui::vec2(0.0, thema::SPACE_3),
            Align2::CENTER_CENTER,
            unten,
            stil::schrift(thema::FONT_SIZE_XS, false),
            f.text_muted,
        );
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = thema::SPACE_1;
            for (k, name) in namen.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = thema::SPACE_2;
                    let (q, _) = ui.allocate_exact_size(
                        egui::Vec2::splat(thema::SPACE_2 + thema::SPACE_1),
                        Sense::hover(),
                    );
                    ui.painter().rect_filled(q, 0.0, palette[k % palette.len()]);
                    ui.label(
                        egui::RichText::new(name)
                            .size(thema::FONT_SIZE_SM)
                            .color(f.text_default),
                    );
                    let anteil = werte[k].max(0.0) / summe.max(f64::EPSILON);
                    ui.label(
                        egui::RichText::new(a2ui::zahl_formatieren(
                            &Value::from(anteil),
                            Some(0),
                            "percent",
                            "EUR",
                        ))
                        .size(thema::FONT_SIZE_SM)
                        .color(f.text_muted),
                    );
                });
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runde_teilungen() {
        assert_eq!(teilung(100.0, 4), 25.0);
        assert_eq!(teilung(83.0, 4), 25.0);
        assert_eq!(teilung(12_000.0, 4), 5_000.0);
        assert_eq!(teilung(0.0, 4), 1.0);
        assert_eq!(teilung(7.0, 4), 2.0);
    }
}
