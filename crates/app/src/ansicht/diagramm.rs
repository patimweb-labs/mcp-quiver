// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Chart (Quiver-Katalog): Säulen (gruppiert oder gestapelt), Balken, Linie
//! und Fläche (geglättet, ohne Überschwinger), Punktwolke, Ring, Sparkline –
//! und Gauge (Ringanzeige). Gezeichnet mit dem Painter, Farben aus den Tokens,
//! ein eigenes Hinweisfeld mit Fadenkreuz, beim ersten Zeigen eingeblendet.

use std::f32::consts::TAU;

use quiver_oberflaeche::egui::{
    self, emath::easing, epaint::Mesh, Align2, Color32, Pos2, Rect, Sense, Shape, Stroke,
};
use quiver_oberflaeche::thema::{self, Farben};
use serde_json::Value;

use super::{Lage, Zeichner};
use crate::a2ui::{self, Baustein};
use crate::stil;

/// Eine Datenreihe.
pub(crate) struct Reihe {
    pub name: String,
    pub feld: String,
    pub farbe: Color32,
}

/// Alles, was ein Diagramm mit Achsen braucht.
struct Achsen<'a> {
    namen: &'a [String],
    werte: &'a [Vec<f64>],
    reihen: &'a [Reihe],
    format: &'a str,
    linie: bool,
    flaeche: bool,
    gestapelt: bool,
    werte_zeigen: bool,
    hoehe: f32,
    anteil: f32,
}

/// Runde Teilung der Achse: 1, 2, 2,5 oder 5 mal eine Zehnerpotenz.
pub(crate) fn teilung(spanne: f64, schritte: usize) -> f64 {
    if spanne <= 0.0 {
        return 1.0;
    }
    let roh = spanne / schritte as f64;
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

/// Steigungen für eine monotone kubische Kurve (Fritsch–Carlson): glatt,
/// aber nie über die Punkte hinaus – eine Umsatzkurve fällt nicht unter null,
/// nur weil sie geglättet ist.
pub(crate) fn steigungen(ys: &[f32], h: f32) -> Vec<f32> {
    let n = ys.len();
    if n < 2 {
        return vec![0.0; n];
    }
    let d: Vec<f32> = ys.windows(2).map(|p| (p[1] - p[0]) / h).collect();
    let mut m = vec![0.0; n];
    m[0] = d[0];
    m[n - 1] = d[n - 2];
    for k in 1..n - 1 {
        m[k] = if d[k - 1] * d[k] <= 0.0 {
            0.0
        } else {
            (d[k - 1] + d[k]) / 2.0
        };
    }
    for k in 0..n - 1 {
        if d[k] == 0.0 {
            m[k] = 0.0;
            m[k + 1] = 0.0;
            continue;
        }
        let a = m[k] / d[k];
        let b = m[k + 1] / d[k];
        let s = a * a + b * b;
        if s > 9.0 {
            let t = 3.0 / s.sqrt();
            m[k] = t * a * d[k];
            m[k + 1] = t * b * d[k];
        }
    }
    m
}

/// Punkte einer glatten Kurve durch `punkte` (gleich weit auseinander).
pub(crate) fn glaetten(punkte: &[Pos2]) -> Vec<Pos2> {
    if punkte.len() < 3 {
        return punkte.to_vec();
    }
    let h = punkte[1].x - punkte[0].x;
    let ys: Vec<f32> = punkte.iter().map(|p| p.y).collect();
    let m = steigungen(&ys, h);
    let mut aus = Vec::with_capacity(punkte.len() * 12);
    for k in 0..punkte.len() - 1 {
        let schritte = 12;
        for s in 0..schritte {
            let t = s as f32 / schritte as f32;
            let (t2, t3) = (t * t, t * t * t);
            let y = (2.0 * t3 - 3.0 * t2 + 1.0) * ys[k]
                + (t3 - 2.0 * t2 + t) * h * m[k]
                + (-2.0 * t3 + 3.0 * t2) * ys[k + 1]
                + (t3 - t2) * h * m[k + 1];
            aus.push(egui::pos2(punkte[k].x + h * t, y));
        }
    }
    aus.push(*punkte.last().expect("mindestens drei Punkte"));
    aus
}

/// Fläche unter einer Kurve mit Verlauf nach unten.
fn verlauf(maler: &egui::Painter, kurve: &[Pos2], grund: f32, farbe: Color32) {
    let oben = farbe.gamma_multiply(0.28);
    let unten = farbe.gamma_multiply(0.0);
    let mut netz = Mesh::default();
    for (i, p) in kurve.iter().enumerate() {
        netz.colored_vertex(*p, oben);
        netz.colored_vertex(egui::pos2(p.x, grund), unten);
        if i > 0 {
            let a = (i as u32 - 1) * 2;
            netz.add_triangle(a, a + 1, a + 2);
            netz.add_triangle(a + 1, a + 3, a + 2);
        }
    }
    maler.add(Shape::mesh(netz));
}

/// Einblenden beim ersten Zeigen: 0 → 1 in 0,6 s.
pub(crate) fn einblenden(ui: &egui::Ui, id: egui::Id) -> f32 {
    let gesehen = id.with("gesehen");
    if ui.data(|d| d.get_temp::<bool>(gesehen)).is_none() {
        ui.data_mut(|d| d.insert_temp(gesehen, true));
        ui.ctx().animate_bool_with_time(id, false, 0.0);
        ui.ctx().request_repaint();
        return 0.0;
    }
    ui.ctx()
        .animate_bool_with_time_and_easing(id, true, 0.6, easing::cubic_out)
}

/// Achsenbeschriftung: kurz, mit Währungszeichen, wenn es eine ist.
fn achsenzahl(wert: f64, format: &str) -> String {
    let kurz = a2ui::zahl_formatieren(&Value::from(wert), None, "compact", "EUR");
    match format {
        "currency" => format!("{kurz} €"),
        "percent" => a2ui::zahl_formatieren(&Value::from(wert), Some(0), "percent", "EUR"),
        _ => kurz,
    }
}

fn wertzahl(wert: f64, format: &str) -> String {
    a2ui::zahl_formatieren(&Value::from(wert), None, format, "EUR")
}

/// Das Hinweisfeld: Titel, dann je Reihe Farbe, Name und Wert.
fn hinweis(
    ui: &egui::Ui,
    f: &Farben,
    zeiger: Pos2,
    titel: &str,
    zeilen: &[(Color32, String, String)],
) {
    let maler = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        ui.scope_id().with("hinweis"),
    ));
    let schrift = stil::schrift(thema::FONT_SIZE_SM, false);
    let fett = stil::schrift(thema::FONT_SIZE_SM, true);
    let kopf = maler.layout_no_wrap(titel.to_string(), fett.clone(), f.text_default);
    let gesetzt: Vec<_> = zeilen
        .iter()
        .map(|(farbe, name, wert)| {
            (
                *farbe,
                maler.layout_no_wrap(name.clone(), schrift.clone(), f.text_muted),
                maler.layout_no_wrap(wert.clone(), fett.clone(), f.text_default),
            )
        })
        .collect();
    let marke = thema::SPACE_2;
    let zeile = thema::FONT_SIZE_SM * thema::FONT_LINE_NORMAL;
    let breite_namen = gesetzt
        .iter()
        .map(|(_, n, _)| n.size().x)
        .fold(0.0, f32::max);
    let breite_werte = gesetzt
        .iter()
        .map(|(_, _, w)| w.size().x)
        .fold(0.0, f32::max);
    let innen = kopf
        .size()
        .x
        .max(marke + thema::SPACE_2 + breite_namen + thema::SPACE_4 + breite_werte);
    let groesse = egui::vec2(
        innen + thema::SPACE_3 * 2.0,
        kopf.size().y + zeile * gesetzt.len() as f32 + thema::SPACE_2 * 2.0 + thema::SPACE_1,
    );
    let bildschirm = ui.ctx().content_rect();
    let mut start = zeiger + egui::vec2(thema::SPACE_4, -groesse.y / 2.0);
    if start.x + groesse.x > bildschirm.right() - thema::SPACE_2 {
        start.x = zeiger.x - thema::SPACE_4 - groesse.x;
    }
    start.y = start.y.clamp(
        bildschirm.top() + thema::SPACE_2,
        (bildschirm.bottom() - groesse.y - thema::SPACE_2).max(bildschirm.top()),
    );
    let feld = Rect::from_min_size(start, groesse);
    maler.rect_filled(feld, 0.0, f.bg_raised);
    maler.rect_stroke(
        feld,
        0.0,
        Stroke::new(thema::SIZE_BORDER, f.border_strong),
        egui::StrokeKind::Inside,
    );
    let mut y = feld.top() + thema::SPACE_2;
    maler.galley(
        egui::pos2(feld.left() + thema::SPACE_3, y),
        kopf.clone(),
        f.text_default,
    );
    y += kopf.size().y + thema::SPACE_1;
    for (farbe, name, wert) in gesetzt {
        let mitte = y + zeile / 2.0;
        let x = feld.left() + thema::SPACE_3;
        maler.rect_filled(
            Rect::from_center_size(egui::pos2(x + marke / 2.0, mitte), egui::Vec2::splat(marke)),
            0.0,
            farbe,
        );
        maler.galley(
            egui::pos2(x + marke + thema::SPACE_2, mitte - name.size().y / 2.0),
            name,
            f.text_muted,
        );
        maler.galley(
            egui::pos2(
                feld.right() - thema::SPACE_3 - wert.size().x,
                mitte - wert.size().y / 2.0,
            ),
            wert,
            f.text_default,
        );
        y += zeile;
    }
}

fn legende(ui: &mut egui::Ui, f: &Farben, eintraege: &[(String, Color32)]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = thema::SPACE_4;
        for (name, farbe) in eintraege {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = thema::SPACE_2;
                let (rect, _) =
                    ui.allocate_exact_size(egui::Vec2::splat(thema::SPACE_2), Sense::hover());
                ui.painter().rect_filled(rect, 0.0, *farbe);
                ui.label(
                    egui::RichText::new(name)
                        .size(thema::FONT_SIZE_SM)
                        .color(f.text_muted),
                );
            });
        }
    });
}

impl Zeichner<'_> {
    pub(super) fn diagramm(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let eintraege = self
            .wert(b, "data", lage.bereich)
            .as_array()
            .cloned()
            .unwrap_or_default();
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
                farbe: stil::ton(f, &self.wort(b, "tone", lage.bereich, "accent")),
            }],
        };
        let hoehe = match self.wort(b, "height", lage.bereich, "md").as_str() {
            "xs" => thema::SPACE_7,
            "sm" => thema::SPACE_8 * 2.5,
            "lg" => thema::SPACE_8 * 5.0,
            _ => thema::SPACE_8 * 3.75,
        };
        if eintraege.is_empty() {
            let text = self.text_von(b, "emptyText", lage.bereich);
            super::layout::leer(
                ui,
                f,
                "chart-column",
                if text.is_empty() {
                    "Keine Daten."
                } else {
                    &text
                },
            );
            return;
        }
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
        let anteil = einblenden(ui, ui.scope_id().with(("diagramm", &b.id)));
        match variante.as_str() {
            "donut" | "pie" => {
                let einzeln: Vec<f64> = werte.iter().map(|w| w[0]).collect();
                ring(
                    ui,
                    f,
                    &Ring {
                        namen: &namen,
                        werte: &einzeln,
                        palette: &palette,
                        hoehe,
                        format: &format,
                        anteil,
                        voll: variante == "pie",
                    },
                );
            }
            "hbar" => balken_quer(ui, f, &namen, &werte, &reihen, &format, anteil),
            "sparkline" => {
                let einzeln: Vec<f64> = werte.iter().map(|w| w[0]).collect();
                sparkline(
                    ui,
                    f,
                    &einzeln,
                    reihen[0].farbe,
                    hoehe.min(thema::SPACE_7),
                    anteil,
                );
            }
            "scatter" => {
                let x_feld = self.wort(b, "x", lage.bereich, "x");
                let punkte: Vec<(f64, f64, String)> = eintraege
                    .iter()
                    .zip(&werte)
                    .zip(&namen)
                    .map(|((e, w), n)| {
                        (
                            a2ui::zahl(e.get(&x_feld).unwrap_or(&Value::Null)).unwrap_or(0.0),
                            w[0],
                            n.clone(),
                        )
                    })
                    .collect();
                wolke(ui, f, &punkte, reihen[0].farbe, hoehe, &format, anteil);
            }
            _ => {
                if reihen.len() > 1 {
                    let eintraege: Vec<(String, Color32)> =
                        reihen.iter().map(|r| (r.name.clone(), r.farbe)).collect();
                    legende(ui, f, &eintraege);
                    ui.add_space(thema::SPACE_2);
                }
                achsen(
                    ui,
                    f,
                    &Achsen {
                        namen: &namen,
                        werte: &werte,
                        reihen: &reihen,
                        format: &format,
                        linie: variante == "line" || variante == "area",
                        flaeche: variante == "area",
                        gestapelt: a2ui::wahr(&self.wert(b, "stacked", lage.bereich)),
                        werte_zeigen: a2ui::wahr(&self.wert(b, "showValues", lage.bereich)),
                        hoehe,
                        anteil,
                    },
                );
            }
        }
    }

    /// Gauge: ein Wert auf einem Dreiviertelring, mit Zielmarke.
    pub(super) fn gauge(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let wert = a2ui::zahl(&self.wert(b, "value", lage.bereich)).unwrap_or(0.0);
        let min = a2ui::zahl(&self.wert(b, "min", lage.bereich)).unwrap_or(0.0);
        let max = a2ui::zahl(&self.wert(b, "max", lage.bereich))
            .unwrap_or(1.0)
            .max(min + f64::EPSILON);
        let ziel = a2ui::zahl(&self.wert(b, "target", lage.bereich));
        let format = self.wort(b, "format", lage.bereich, "percent");
        let titel = self.text_von(b, "label", lage.bereich);
        let farbe = stil::ton(f, &self.wort(b, "tone", lage.bereich, "accent"));
        let groesse = match self.wort(b, "size", lage.bereich, "md").as_str() {
            "sm" => thema::SPACE_8 * 1.75,
            "lg" => thema::SPACE_8 * 3.5,
            _ => thema::SPACE_8 * 2.5,
        };
        let anteil = einblenden(ui, ui.scope_id().with(("gauge", &b.id)));
        let (rect, antwort) =
            ui.allocate_exact_size(egui::vec2(groesse, groesse * 0.86), Sense::hover());
        let mitte = egui::pos2(rect.center().x, rect.top() + groesse / 2.0);
        let dicke = (groesse * 0.07).max(thema::SPACE_2);
        let radius = groesse / 2.0 - dicke / 2.0 - thema::SPACE_1;
        let start = TAU * 0.375;
        let bogen = TAU * 0.75;
        let bahn = |von: f32, bis: f32| -> Vec<Pos2> {
            let schritte = ((bis - von).abs() / TAU * 128.0).ceil().max(2.0) as usize;
            (0..=schritte)
                .map(|s| {
                    let w = start + bogen * (von + (bis - von) * s as f32 / schritte as f32);
                    mitte + egui::vec2(w.cos(), w.sin()) * radius
                })
                .collect()
        };
        let maler = ui.painter();
        maler.add(Shape::line(bahn(0.0, 1.0), Stroke::new(dicke, f.bg_raised)));
        let teil = (((wert - min) / (max - min)) as f32).clamp(0.0, 1.0) * anteil;
        if teil > 0.0 {
            maler.add(Shape::line(bahn(0.0, teil), Stroke::new(dicke, farbe)));
        }
        if let Some(z) = ziel {
            let t = (((z - min) / (max - min)) as f32).clamp(0.0, 1.0);
            let w = start + bogen * t;
            let richtung = egui::vec2(w.cos(), w.sin());
            maler.line_segment(
                [
                    mitte + richtung * (radius - dicke / 2.0 - thema::SPACE_1),
                    mitte + richtung * (radius + dicke / 2.0 + thema::SPACE_1),
                ],
                Stroke::new(thema::SIZE_FOCUS, f.text_default),
            );
        }
        maler.text(
            mitte,
            Align2::CENTER_CENTER,
            wertzahl(wert, &format),
            stil::schrift(
                if groesse < thema::SPACE_8 * 2.0 {
                    thema::FONT_SIZE_LG
                } else {
                    thema::FONT_SIZE_2XL
                },
                true,
            ),
            f.text_default,
        );
        if !titel.is_empty() {
            maler.text(
                egui::pos2(mitte.x, rect.bottom() - thema::SPACE_1),
                Align2::CENTER_BOTTOM,
                titel.clone(),
                stil::schrift(thema::FONT_SIZE_SM, false),
                f.text_muted,
            );
        }
        if let (Some(z), Some(zeiger)) = (ziel, antwort.hover_pos()) {
            hinweis(
                ui,
                f,
                zeiger,
                &titel,
                &[
                    (farbe, "Wert".into(), wertzahl(wert, &format)),
                    (f.text_default, "Ziel".into(), wertzahl(z, &format)),
                ],
            );
        }
    }
}

fn achsen(ui: &mut egui::Ui, f: &Farben, a: &Achsen<'_>) {
    let n = a.namen.len();
    let (rect, antwort) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), a.hoehe), Sense::hover());
    let summen: Vec<f64> = a
        .werte
        .iter()
        .map(|w| w.iter().filter(|v| **v > 0.0).sum())
        .collect();
    let alle = a.werte.iter().flatten().copied();
    let hoechst = if a.gestapelt && !a.linie {
        summen.iter().copied().fold(0.0, f64::max)
    } else {
        alle.clone().fold(0.0, f64::max)
    };
    let tiefst = alle.fold(0.0, f64::min);
    let schritt = teilung(hoechst - tiefst, 4);
    let oben = (hoechst / schritt).ceil().max(1.0) * schritt;
    let unten = (tiefst / schritt).floor() * schritt;
    let schrift = stil::schrift(thema::FONT_SIZE_XS, false);
    let maler = ui.painter().clone();
    let mut stufen = Vec::new();
    let mut w = unten;
    while w <= oben + schritt / 2.0 {
        stufen.push(w);
        w += schritt;
    }
    let achse_breite = stufen
        .iter()
        .map(|w| {
            maler
                .layout_no_wrap(achsenzahl(*w, a.format), schrift.clone(), f.text_muted)
                .size()
                .x
        })
        .fold(0.0, f32::max)
        + thema::SPACE_3;
    let unten_platz = thema::FONT_SIZE_XS * thema::FONT_LINE_NORMAL + thema::SPACE_2;
    let feld = Rect::from_min_max(
        egui::pos2(rect.left() + achse_breite, rect.top() + thema::SPACE_2),
        egui::pos2(rect.right(), rect.bottom() - unten_platz),
    );
    let y_von = |w: f64| feld.bottom() - ((w - unten) / (oben - unten)) as f32 * feld.height();
    for w in &stufen {
        let y = y_von(*w);
        if w.abs() > f64::EPSILON {
            maler.extend(Shape::dashed_line(
                &[egui::pos2(feld.left(), y), egui::pos2(feld.right(), y)],
                Stroke::new(thema::SIZE_BORDER, f.border_subtle),
                thema::SPACE_1,
                thema::SPACE_1,
            ));
        }
        maler.text(
            egui::pos2(feld.left() - thema::SPACE_3, y),
            Align2::RIGHT_CENTER,
            achsenzahl(*w, a.format),
            schrift.clone(),
            f.text_muted,
        );
    }
    let null = y_von(0.0);
    let fach = feld.width() / n as f32;
    let schwebend = antwort
        .hover_pos()
        .filter(|p| feld.expand(thema::SPACE_2).contains(*p))
        .map(|p| (((p.x - feld.left()) / fach).max(0.0) as usize).min(n - 1));
    let mitte = |k: usize| feld.left() + fach * (k as f32 + 0.5);
    // Kategorien, ausgedünnt, wenn es eng wird.
    let jede = ((thema::SPACE_8 / fach).ceil() as usize).max(1);
    for (k, name) in a.namen.iter().enumerate() {
        if k % jede == 0 || schwebend == Some(k) {
            let farbe = if schwebend == Some(k) {
                f.text_default
            } else {
                f.text_muted
            };
            let gesetzt = maler.layout(name.clone(), schrift.clone(), farbe, fach * jede as f32);
            maler.galley(
                egui::pos2(
                    mitte(k) - gesetzt.size().x / 2.0,
                    feld.bottom() + thema::SPACE_2,
                ),
                gesetzt,
                farbe,
            );
        }
    }
    if a.linie {
        if let Some(s) = schwebend {
            maler.extend(Shape::dashed_line(
                &[
                    egui::pos2(mitte(s), feld.top()),
                    egui::pos2(mitte(s), feld.bottom()),
                ],
                Stroke::new(thema::SIZE_BORDER, f.border_strong),
                thema::SPACE_1,
                thema::SPACE_1,
            ));
        }
        // Von links aufdecken.
        let sicht = Rect::from_min_max(
            feld.min - egui::vec2(thema::SPACE_2, thema::SPACE_2),
            egui::pos2(
                feld.left() + (feld.width() + thema::SPACE_2) * a.anteil,
                feld.bottom() + thema::SPACE_2,
            ),
        );
        let geschnitten = maler.with_clip_rect(sicht.intersect(maler.clip_rect()));
        for (r, reihe) in a.reihen.iter().enumerate() {
            let punkte: Vec<Pos2> = (0..n)
                .map(|k| egui::pos2(mitte(k), y_von(a.werte[k][r])))
                .collect();
            let kurve = glaetten(&punkte);
            if a.flaeche {
                verlauf(&geschnitten, &kurve, null.min(feld.bottom()), reihe.farbe);
            }
            geschnitten.add(Shape::line(
                kurve,
                Stroke::new(thema::SIZE_FOCUS, reihe.farbe),
            ));
            for (k, p) in punkte.iter().enumerate() {
                if schwebend == Some(k) {
                    geschnitten.circle(
                        *p,
                        thema::SPACE_1 + thema::SIZE_BORDER,
                        reihe.farbe,
                        Stroke::new(thema::SIZE_FOCUS, f.bg_panel),
                    );
                } else if n <= 12 {
                    geschnitten.circle_filled(*p, thema::SIZE_FOCUS, reihe.farbe);
                }
            }
        }
    } else {
        if let Some(s) = schwebend {
            maler.rect_filled(
                Rect::from_min_size(
                    egui::pos2(feld.left() + fach * s as f32, feld.top()),
                    egui::vec2(fach, feld.height()),
                ),
                0.0,
                f.bg_hover,
            );
        }
        let gruppen = if a.gestapelt { 1 } else { a.reihen.len() };
        let gruppe = (fach * 0.64).min(thema::SPACE_7 * gruppen as f32);
        let saeule = gruppe / gruppen as f32;
        let luecke = if gruppen > 1 { thema::SIZE_FOCUS } else { 0.0 };
        for (k, zeile) in a.werte.iter().enumerate() {
            let links = mitte(k) - gruppe / 2.0;
            let mut sockel = 0.0;
            for (r, reihe) in a.reihen.iter().enumerate() {
                let wert = zeile[r] * a.anteil as f64;
                let (x, von, bis) = if a.gestapelt {
                    let von = sockel;
                    sockel += wert.max(0.0);
                    (links, von, sockel)
                } else {
                    (links + saeule * r as f32, 0.0, wert)
                };
                let farbe = if schwebend.is_some_and(|s| s != k) {
                    reihe.farbe.gamma_multiply(0.5)
                } else {
                    reihe.farbe
                };
                let (y1, y2) = (y_von(von), y_von(bis));
                let saeulen_rect = Rect::from_min_max(
                    egui::pos2(x + luecke / 2.0, y1.min(y2)),
                    egui::pos2(x + saeule - luecke / 2.0, y1.max(y2)),
                );
                maler.rect_filled(saeulen_rect, 0.0, farbe);
                if a.gestapelt && r > 0 && saeulen_rect.height() > thema::SIZE_BORDER {
                    maler.hline(
                        saeulen_rect.x_range(),
                        saeulen_rect.bottom(),
                        Stroke::new(thema::SIZE_BORDER, f.bg_panel),
                    );
                }
                if a.werte_zeigen && !a.gestapelt && a.anteil > 0.99 {
                    maler.text(
                        egui::pos2(saeulen_rect.center().x, saeulen_rect.top() - thema::SPACE_1),
                        Align2::CENTER_BOTTOM,
                        achsenzahl(zeile[r], a.format),
                        schrift.clone(),
                        f.text_muted,
                    );
                }
            }
        }
    }
    maler.hline(
        feld.x_range(),
        null,
        Stroke::new(thema::SIZE_BORDER, f.border_strong),
    );
    if let (Some(s), Some(zeiger)) = (schwebend, antwort.hover_pos()) {
        let mut zeilen: Vec<(Color32, String, String)> = a
            .reihen
            .iter()
            .enumerate()
            .map(|(r, reihe)| {
                let name = if reihe.name.is_empty() {
                    "Wert".to_string()
                } else {
                    reihe.name.clone()
                };
                (reihe.farbe, name, wertzahl(a.werte[s][r], a.format))
            })
            .collect();
        if a.gestapelt && a.reihen.len() > 1 {
            zeilen.push((
                Color32::TRANSPARENT,
                "Summe".into(),
                wertzahl(summen[s], a.format),
            ));
        }
        hinweis(ui, f, zeiger, &a.namen[s], &zeilen);
    }
}

/// Eine Linie ohne Achsen, etwa unter einer Kennzahl.
pub(crate) fn sparkline(
    ui: &mut egui::Ui,
    f: &Farben,
    werte: &[f64],
    farbe: Color32,
    hoehe: f32,
    anteil: f32,
) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), hoehe), Sense::hover());
    if werte.len() < 2 {
        return;
    }
    let hoechst = werte.iter().copied().fold(f64::MIN, f64::max);
    let tiefst = werte.iter().copied().fold(f64::MAX, f64::min);
    let spanne = (hoechst - tiefst).max(f64::EPSILON);
    let innen = rect.shrink2(egui::vec2(thema::SIZE_FOCUS * 2.0, thema::SPACE_1));
    let schritt = innen.width() / (werte.len() - 1) as f32;
    let punkte: Vec<Pos2> = werte
        .iter()
        .enumerate()
        .map(|(i, w)| {
            egui::pos2(
                innen.left() + schritt * i as f32,
                innen.bottom() - ((w - tiefst) / spanne) as f32 * innen.height(),
            )
        })
        .collect();
    let kurve = glaetten(&punkte);
    let sicht = Rect::from_min_max(
        rect.min,
        egui::pos2(rect.left() + rect.width() * anteil, rect.bottom()),
    );
    let maler = ui.painter().with_clip_rect(sicht.intersect(ui.clip_rect()));
    verlauf(&maler, &kurve, rect.bottom(), farbe);
    maler.add(Shape::line(kurve, Stroke::new(thema::SIZE_FOCUS, farbe)));
    if let Some(letzter) = punkte.last() {
        maler.circle(
            *letzter,
            thema::SIZE_FOCUS * 1.5,
            farbe,
            Stroke::new(thema::SIZE_BORDER, f.bg_panel),
        );
    }
}

/// Punktwolke: x und y sind Zahlen.
#[allow(clippy::too_many_arguments)]
fn wolke(
    ui: &mut egui::Ui,
    f: &Farben,
    punkte: &[(f64, f64, String)],
    farbe: Color32,
    hoehe: f32,
    format: &str,
    anteil: f32,
) {
    let (rect, antwort) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), hoehe), Sense::hover());
    let schrift = stil::schrift(thema::FONT_SIZE_XS, false);
    let maler = ui.painter();
    let grenzen = |werte: &mut dyn Iterator<Item = f64>| {
        let (lo, hi) = werte.fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let s = teilung((hi - lo).max(f64::EPSILON), 4);
        ((lo / s).floor() * s, (hi / s).ceil() * s, s)
    };
    let (x0, x1, xs) = grenzen(&mut punkte.iter().map(|p| p.0));
    let (y0, y1, ys) = grenzen(&mut punkte.iter().map(|p| p.1));
    let links = thema::SPACE_8;
    let feld = Rect::from_min_max(
        egui::pos2(rect.left() + links, rect.top() + thema::SPACE_2),
        egui::pos2(
            rect.right() - thema::SPACE_2,
            rect.bottom() - thema::SPACE_5,
        ),
    );
    let ort = |x: f64, y: f64| {
        egui::pos2(
            feld.left() + ((x - x0) / (x1 - x0).max(f64::EPSILON)) as f32 * feld.width(),
            feld.bottom() - ((y - y0) / (y1 - y0).max(f64::EPSILON)) as f32 * feld.height(),
        )
    };
    let mut y = y0;
    while y <= y1 + ys / 2.0 {
        let p = ort(x0, y);
        maler.extend(Shape::dashed_line(
            &[p, egui::pos2(feld.right(), p.y)],
            Stroke::new(thema::SIZE_BORDER, f.border_subtle),
            thema::SPACE_1,
            thema::SPACE_1,
        ));
        maler.text(
            egui::pos2(feld.left() - thema::SPACE_2, p.y),
            Align2::RIGHT_CENTER,
            achsenzahl(y, format),
            schrift.clone(),
            f.text_muted,
        );
        y += ys;
    }
    let mut x = x0;
    while x <= x1 + xs / 2.0 {
        let p = ort(x, y0);
        maler.text(
            egui::pos2(p.x, feld.bottom() + thema::SPACE_2),
            Align2::CENTER_TOP,
            achsenzahl(x, "decimal"),
            schrift.clone(),
            f.text_muted,
        );
        x += xs;
    }
    maler.hline(
        feld.x_range(),
        feld.bottom(),
        Stroke::new(thema::SIZE_BORDER, f.border_strong),
    );
    let naechster = antwort.hover_pos().and_then(|z| {
        punkte
            .iter()
            .enumerate()
            .map(|(i, p)| (i, ort(p.0, p.1).distance(z)))
            .filter(|(_, d)| *d < thema::SPACE_4)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    });
    for (i, p) in punkte.iter().enumerate() {
        let r = if naechster == Some(i) {
            thema::SPACE_1 + thema::SIZE_FOCUS
        } else {
            thema::SPACE_1
        } * anteil;
        maler.circle(
            ort(p.0, p.1),
            r,
            farbe.gamma_multiply(0.8),
            Stroke::new(thema::SIZE_BORDER, f.bg_panel),
        );
    }
    if let (Some(i), Some(z)) = (naechster, antwort.hover_pos()) {
        let p = &punkte[i];
        hinweis(
            ui,
            f,
            z,
            &p.2,
            &[
                (farbe, "x".into(), wertzahl(p.0, "decimal")),
                (farbe, "y".into(), wertzahl(p.1, format)),
            ],
        );
    }
}

fn balken_quer(
    ui: &mut egui::Ui,
    f: &Farben,
    namen: &[String],
    werte: &[Vec<f64>],
    reihen: &[Reihe],
    format: &str,
    anteil: f32,
) {
    let hoechst = werte
        .iter()
        .flatten()
        .copied()
        .fold(0.0, f64::max)
        .max(f64::EPSILON);
    let breite = ui.available_width();
    let schrift = stil::schrift(thema::FONT_SIZE_SM, false);
    let fett = stil::schrift(thema::FONT_SIZE_SM, true);
    let namen_breite = namen
        .iter()
        .map(|n| {
            ui.painter()
                .layout_no_wrap(n.clone(), schrift.clone(), f.text_default)
                .size()
                .x
        })
        .fold(0.0, f32::max)
        .min(breite * 0.4)
        + thema::SPACE_3;
    let wert_breite = werte
        .iter()
        .map(|w| {
            ui.painter()
                .layout_no_wrap(wertzahl(w[0], format), fett.clone(), f.text_default)
                .size()
                .x
        })
        .fold(0.0, f32::max)
        + thema::SPACE_3;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (k, name) in namen.iter().enumerate() {
            let (rect, antwort) =
                ui.allocate_exact_size(egui::vec2(breite, thema::SIZE_CONTROL_SM), Sense::hover());
            let maler = ui.painter();
            if antwort.hovered() {
                maler.rect_filled(rect, 0.0, f.bg_hover);
            }
            let namen_rect = Rect::from_min_size(
                rect.min,
                egui::vec2(namen_breite - thema::SPACE_3, rect.height()),
            );
            let gesetzt = maler.layout_no_wrap(name.clone(), schrift.clone(), f.text_default);
            maler.with_clip_rect(namen_rect).galley(
                egui::pos2(
                    namen_rect.left() + thema::SPACE_1,
                    rect.center().y - gesetzt.size().y / 2.0,
                ),
                gesetzt,
                f.text_default,
            );
            let halb = thema::SPACE_2 / 2.0 + thema::SPACE_1 / 2.0;
            let spur = Rect::from_min_max(
                egui::pos2(rect.left() + namen_breite, rect.center().y - halb),
                egui::pos2(rect.right() - wert_breite, rect.center().y + halb),
            );
            maler.rect_filled(spur, 0.0, f.bg_raised);
            let dicke = spur.height() / reihen.len() as f32;
            for (r, reihe) in reihen.iter().enumerate() {
                let teil = (werte[k][r] / hoechst) as f32 * anteil;
                let y = spur.top() + dicke * r as f32;
                maler.rect_filled(
                    Rect::from_min_size(
                        egui::pos2(spur.left(), y),
                        egui::vec2(spur.width() * teil.max(0.0), dicke),
                    ),
                    0.0,
                    reihe.farbe,
                );
            }
            maler.text(
                egui::pos2(rect.right() - thema::SPACE_1, rect.center().y),
                Align2::RIGHT_CENTER,
                wertzahl(werte[k][0], format),
                fett.clone(),
                f.text_default,
            );
        }
    });
}

struct Ring<'a> {
    namen: &'a [String],
    werte: &'a [f64],
    palette: &'a [Color32],
    hoehe: f32,
    format: &'a str,
    anteil: f32,
    voll: bool,
}

fn ring(ui: &mut egui::Ui, f: &Farben, r: &Ring<'_>) {
    let summe: f64 = r.werte.iter().filter(|w| **w > 0.0).sum();
    let summe = summe.max(f64::EPSILON);
    let farbe_von = |k: usize| r.palette[k % r.palette.len()];
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = thema::SPACE_6;
        let (rect, antwort) = ui.allocate_exact_size(egui::Vec2::splat(r.hoehe), Sense::hover());
        let mitte = rect.center();
        let aussen = r.hoehe / 2.0 - thema::SPACE_2;
        let dicke = if r.voll {
            aussen
        } else {
            (aussen * 0.22).max(thema::SPACE_3)
        };
        let radius = aussen - dicke / 2.0;
        let schwebend = antwort.hover_pos().and_then(|p| {
            let d = p - mitte;
            let (abstand, winkel) = (d.length(), (d.y.atan2(d.x) + TAU / 4.0).rem_euclid(TAU));
            if abstand < aussen - dicke - thema::SPACE_1 || abstand > aussen + thema::SPACE_2 {
                return None;
            }
            let mut start = 0.0;
            r.werte.iter().position(|w| {
                let teil = (w.max(0.0) / summe) as f32 * TAU;
                let drin = winkel >= start && winkel < start + teil;
                start += teil;
                drin
            })
        });
        let maler = ui.painter();
        if r.voll {
            maler.circle_filled(mitte, aussen, f.bg_raised);
        } else if r.anteil < 1.0 {
            // Grundring nur beim Einblenden, damit die Form schon steht.
            maler.circle_stroke(mitte, radius, Stroke::new(dicke, f.bg_raised));
        }
        let luecke = (thema::SIZE_FOCUS * 1.5) / radius.max(1.0);
        let mut start = -TAU / 4.0;
        for (k, w) in r.werte.iter().enumerate() {
            let teil = (w.max(0.0) / summe) as f32 * TAU * r.anteil;
            if teil <= 0.0 {
                continue;
            }
            let (a, e) = (start + luecke / 2.0, start + teil - luecke / 2.0);
            if e > a {
                let hervor = schwebend == Some(k);
                let farbe = if schwebend.is_some_and(|s| s != k) {
                    farbe_von(k).gamma_multiply(0.4)
                } else {
                    farbe_von(k)
                };
                if r.voll {
                    // Kuchenstück aus konvexen Teilen (je höchstens ein
                    // Viertel), damit die Kanten geglättet werden.
                    let rad = if hervor {
                        aussen + thema::SPACE_1
                    } else {
                        aussen
                    };
                    let teile = ((e - a) / (TAU / 4.0)).ceil().max(1.0) as usize;
                    for t in 0..teile {
                        let (ta, te) = (
                            a + (e - a) * t as f32 / teile as f32,
                            a + (e - a) * (t + 1) as f32 / teile as f32,
                        );
                        let schritte = ((te - ta) / TAU * 128.0).ceil().max(2.0) as usize;
                        let mut punkte = vec![mitte];
                        punkte.extend((0..=schritte).map(|s| {
                            let w = ta + (te - ta) * s as f32 / schritte as f32;
                            mitte + egui::vec2(w.cos(), w.sin()) * rad
                        }));
                        maler.add(Shape::convex_polygon(punkte, farbe, Stroke::NONE));
                    }
                } else {
                    let schritte = ((e - a) / TAU * 128.0).ceil().max(2.0) as usize;
                    let rad = if hervor {
                        radius + thema::SIZE_FOCUS
                    } else {
                        radius
                    };
                    let punkte: Vec<Pos2> = (0..=schritte)
                        .map(|s| {
                            let w = a + (e - a) * s as f32 / schritte as f32;
                            mitte + egui::vec2(w.cos(), w.sin()) * rad
                        })
                        .collect();
                    let dick = if hervor {
                        dicke + thema::SPACE_1
                    } else {
                        dicke
                    };
                    maler.add(Shape::line(punkte, Stroke::new(dick, farbe)));
                }
            }
            start += teil;
        }
        if r.voll {
            if let (Some(k), Some(zeiger)) = (schwebend, antwort.hover_pos()) {
                let teil = r.werte[k].max(0.0) / summe;
                hinweis(
                    ui,
                    f,
                    zeiger,
                    &r.namen[k],
                    &[
                        (farbe_von(k), "Wert".into(), wertzahl(r.werte[k], r.format)),
                        (
                            farbe_von(k),
                            "Anteil".into(),
                            a2ui::zahl_formatieren(&Value::from(teil), Some(1), "percent", "EUR"),
                        ),
                    ],
                );
            }
        } else {
            let (oben, unten) = match schwebend {
                Some(k) => (wertzahl(r.werte[k], r.format), r.namen[k].clone()),
                None => (achsenzahl(summe, r.format), "Gesamt".to_string()),
            };
            maler.text(
                mitte - egui::vec2(0.0, thema::SPACE_2),
                Align2::CENTER_CENTER,
                oben,
                stil::schrift(thema::FONT_SIZE_XL, true),
                f.text_default,
            );
            maler.text(
                mitte + egui::vec2(0.0, thema::SPACE_4),
                Align2::CENTER_CENTER,
                unten,
                stil::schrift(thema::FONT_SIZE_XS, false),
                f.text_muted,
            );
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = thema::SPACE_2;
            let zeile = thema::FONT_SIZE_SM * thema::FONT_LINE_NORMAL + thema::SPACE_2;
            ui.add_space((r.hoehe - r.namen.len() as f32 * zeile).max(0.0) / 2.0);
            for (k, name) in r.namen.iter().enumerate() {
                let hervor = schwebend == Some(k);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = thema::SPACE_2;
                    let (q, _) =
                        ui.allocate_exact_size(egui::Vec2::splat(thema::SPACE_2), Sense::hover());
                    ui.painter().rect_filled(q, 0.0, farbe_von(k));
                    let farbe = if hervor { f.text_default } else { f.text_muted };
                    ui.label(
                        egui::RichText::new(name)
                            .size(thema::FONT_SIZE_SM)
                            .color(farbe),
                    );
                    let teil = r.werte[k].max(0.0) / summe;
                    ui.label(
                        egui::RichText::new(a2ui::zahl_formatieren(
                            &Value::from(teil),
                            Some(0),
                            "percent",
                            "EUR",
                        ))
                        .font(stil::schrift(thema::FONT_SIZE_SM, true))
                        .color(f.text_default),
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

    /// Die Glättung schießt nie über die Punkte hinaus.
    #[test]
    fn glatte_kurve_bleibt_zwischen_den_punkten() {
        let punkte: Vec<Pos2> = [10.0, 80.0, 80.0, 20.0, 90.0]
            .iter()
            .enumerate()
            .map(|(i, y)| egui::pos2(i as f32 * 50.0, *y))
            .collect();
        let kurve = glaetten(&punkte);
        assert!(kurve.len() > punkte.len());
        for p in kurve {
            assert!((10.0 - 0.01..=90.0 + 0.01).contains(&p.y), "{p:?}");
        }
    }

    #[test]
    fn achsen_sind_kurz() {
        assert_eq!(achsenzahl(300_000.0, "currency"), "300 Tsd. €");
        assert_eq!(achsenzahl(1_260_000.0, "decimal"), "1,3 Mio.");
        assert_eq!(achsenzahl(0.25, "percent"), "25 %");
    }
}
