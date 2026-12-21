// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Table (Quiver-Katalog): Spalten mit Bindungen je Zeile, sortierbar,
//! Zeilen klickbar, Zellen als Text, Chip, Avatar oder Balken.

use std::cmp::Ordering;

use quiver_oberflaeche::egui::{self, Align2, Sense, Stroke};
use quiver_oberflaeche::thema;
use serde_json::{Map, Value};

use super::{Lage, Zeichner};
use crate::a2ui::{self, Baustein};
use crate::stil;

/// So viele Zeilen zeigt eine Tabelle höchstens.
const ZEILEN_MAX: usize = 1000;

struct Spalte {
    kopf: String,
    wert: Value,
    rechts: bool,
    gewicht: f32,
    format: String,
    darstellung: String,
    ton: Option<Value>,
}

/// Vergleicht zwei Zellen: Zahlen als Zahlen, sonst als Text.
pub(crate) fn vergleichen(a: &Value, b: &Value) -> Ordering {
    match (a2ui::zahl(a), a2ui::zahl(b)) {
        (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
        _ => a2ui::als_text(a)
            .to_lowercase()
            .cmp(&a2ui::als_text(b).to_lowercase()),
    }
}

fn formatiert(wert: &Value, format: &str) -> String {
    match format {
        "" => a2ui::als_text(wert),
        "date" | "datetime" | "time" | "short" => {
            a2ui::datum_formatieren(&a2ui::als_text(wert), format)
        }
        stil => a2ui::zahl_formatieren(wert, None, stil, "EUR"),
    }
}

impl Zeichner<'_> {
    pub(super) fn tabelle(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let Some(pfad) = self.bindung(b, "rows", lage.bereich) else {
            return;
        };
        let spalten: Vec<Spalte> = match b.eigenschaft("columns") {
            Some(Value::Array(liste)) => liste
                .iter()
                .map(|s| {
                    let format = s
                        .get("format")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string();
                    let zahl = matches!(
                        format.as_str(),
                        "number" | "currency" | "percent" | "compact" | "decimal"
                    );
                    Spalte {
                        kopf: a2ui::als_text(&a2ui::aufloesen(
                            s.get("header").unwrap_or(&Value::Null),
                            self.daten,
                            lage.bereich,
                        )),
                        wert: s.get("value").cloned().unwrap_or(Value::Null),
                        rechts: s
                            .get("align")
                            .and_then(Value::as_str)
                            .map_or(zahl, |a| a == "end"),
                        gewicht: s
                            .get("weight")
                            .and_then(Value::as_f64)
                            .unwrap_or(1.0)
                            .max(0.1) as f32,
                        format,
                        darstellung: s
                            .get("display")
                            .and_then(Value::as_str)
                            .unwrap_or("text")
                            .to_string(),
                        ton: s.get("tone").cloned(),
                    }
                })
                .collect(),
            _ => return,
        };
        if spalten.is_empty() {
            return;
        }
        let minimum = thema::SIZE_APP_TABLE_COLUMN * spalten.len() as f32;
        if minimum > ui.available_width() {
            egui::ScrollArea::horizontal()
                .id_salt(("tabelle", &b.id, lage.bereich))
                .show(ui, |ui| {
                    ui.set_width(minimum);
                    self.tabelleninhalt(ui, b, lage, &pfad, &spalten);
                });
        } else {
            self.tabelleninhalt(ui, b, lage, &pfad, &spalten);
        }
    }

    fn tabelleninhalt(
        &mut self,
        ui: &mut egui::Ui,
        b: &Baustein,
        lage: Lage<'_>,
        pfad: &str,
        spalten: &[Spalte],
    ) {
        let f = self.f;
        let anzahl = a2ui::holen(self.daten, pfad)
            .as_array()
            .map_or(0, Vec::len)
            .min(ZEILEN_MAX);
        let bereiche: Vec<String> = (0..anzahl).map(|i| format!("{pfad}/{i}")).collect();
        let zellen: Vec<Vec<Value>> = bereiche
            .iter()
            .map(|r| {
                spalten
                    .iter()
                    .map(|s| a2ui::aufloesen(&s.wert, self.daten, r))
                    .collect()
            })
            .collect();

        // Sortierung im Modell: /_ui/<id>/sort = {"column": i, "descending": b}.
        let sort_pfad = Self::ui_pfad(b, "sort");
        let sortierbar = self.wert(b, "sortable", lage.bereich) != Value::Bool(false);
        let sortierung = a2ui::holen(self.daten, &sort_pfad).clone();
        let sort_spalte = sortierung
            .get("column")
            .and_then(Value::as_u64)
            .map(|s| s as usize);
        let absteigend = sortierung
            .get("descending")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut reihenfolge: Vec<usize> = (0..anzahl).collect();
        if let Some(s) = sort_spalte.filter(|s| *s < spalten.len()) {
            reihenfolge.sort_by(|a, b| {
                let o = vergleichen(&zellen[*a][s], &zellen[*b][s]);
                if absteigend {
                    o.reverse()
                } else {
                    o
                }
            });
        }

        let breite = ui.available_width();
        let summe: f32 = spalten.iter().map(|s| s.gewicht).sum();
        let breiten: Vec<f32> = spalten.iter().map(|s| breite * s.gewicht / summe).collect();
        let polster = thema::SPACE_3;
        let klickbar = b.eigenschaft("action").is_some();
        let gewaehlt_wert = b.eigenschaft("selected").cloned();

        // Kopf
        let (kopf, _) =
            ui.allocate_exact_size(egui::vec2(breite, thema::SIZE_CONTROL_MD), Sense::hover());
        ui.painter().rect_filled(kopf, 0.0, f.bg_raised);
        let mut x = kopf.left();
        let mut neue_sortierung = None;
        for (i, s) in spalten.iter().enumerate() {
            let zelle = egui::Rect::from_min_size(
                egui::pos2(x, kopf.top()),
                egui::vec2(breiten[i], kopf.height()),
            );
            let antwort = ui.interact(
                zelle,
                ui.scope_id().with(("kopf", i)),
                if sortierbar {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            let aktiv = sort_spalte == Some(i);
            let farbe = if aktiv || antwort.hovered() {
                f.text_default
            } else {
                f.text_muted
            };
            let text = ui.painter().layout(
                s.kopf.to_uppercase(),
                stil::schrift(thema::FONT_SIZE_XS, true),
                farbe,
                zelle.width() - polster * 2.0 - thema::FONT_SIZE_SM,
            );
            let tx = if s.rechts {
                zelle.right() - polster - text.size().x
            } else {
                zelle.left() + polster
            };
            ui.painter().with_clip_rect(zelle).galley(
                egui::pos2(tx, zelle.center().y - text.size().y / 2.0),
                text.clone(),
                farbe,
            );
            if aktiv {
                let icon = if absteigend { "arrow-down" } else { "arrow-up" };
                let ix = if s.rechts {
                    tx - thema::FONT_SIZE_SM - thema::SPACE_1
                } else {
                    tx + text.size().x + thema::SPACE_1
                };
                if let Some(bild) = stil::icon(icon, thema::FONT_SIZE_SM, f.accent_default) {
                    bild.paint_at(
                        ui,
                        egui::Rect::from_min_size(
                            egui::pos2(ix, zelle.center().y - thema::FONT_SIZE_SM / 2.0),
                            egui::Vec2::splat(thema::FONT_SIZE_SM),
                        ),
                    );
                }
            }
            if sortierbar {
                let antwort = antwort.on_hover_cursor(egui::CursorIcon::PointingHand);
                if antwort.clicked() {
                    neue_sortierung = Some(i);
                }
            }
            x += breiten[i];
        }
        if let Some(i) = neue_sortierung {
            let absteigend = sort_spalte == Some(i) && !absteigend;
            let mut s = Map::new();
            s.insert("column".into(), Value::from(i));
            s.insert("descending".into(), Value::Bool(absteigend));
            a2ui::setzen(self.daten, &sort_pfad, Value::Object(s));
        }

        if anzahl == 0 {
            let text = self.text_von(b, "emptyText", lage.bereich);
            super::layout::leer(
                ui,
                f,
                "table",
                if text.is_empty() {
                    "Keine Einträge."
                } else {
                    &text
                },
            );
            return;
        }

        // Zeilen
        let hoehe = thema::SIZE_CONTROL_LG;
        let mut geklickt = None;
        for &zeile in &reihenfolge {
            let (rect, antwort) = ui.allocate_exact_size(
                egui::vec2(breite, hoehe),
                if klickbar {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            let gewaehlt = gewaehlt_wert
                .as_ref()
                .is_some_and(|g| a2ui::wahr(&a2ui::aufloesen(g, self.daten, &bereiche[zeile])));
            let p = ui.painter();
            if gewaehlt {
                p.rect_filled(rect, 0.0, f.bg_selected);
                p.rect_filled(
                    egui::Rect::from_min_size(
                        rect.min,
                        egui::vec2(thema::SIZE_AKZENTBALKEN, rect.height()),
                    ),
                    0.0,
                    f.accent_default,
                );
            } else if antwort.hovered() {
                p.rect_filled(rect, 0.0, f.bg_hover);
            }
            p.hline(
                rect.x_range(),
                rect.bottom() - thema::SIZE_BORDER / 2.0,
                Stroke::new(thema::SIZE_BORDER, f.border_subtle),
            );
            let mut x = rect.left();
            for (i, s) in spalten.iter().enumerate() {
                let zelle = egui::Rect::from_min_size(
                    egui::pos2(x, rect.top()),
                    egui::vec2(breiten[i], hoehe),
                )
                .shrink2(egui::vec2(polster, 0.0));
                let wert = &zellen[zeile][i];
                let text = formatiert(wert, &s.format);
                let ton = s
                    .ton
                    .as_ref()
                    .map(|t| a2ui::als_text(&a2ui::aufloesen(t, self.daten, &bereiche[zeile])))
                    .unwrap_or_default();
                match s.darstellung.as_str() {
                    "chip" if !text.is_empty() => {
                        let farbe = stil::ton(f, if ton.is_empty() { "default" } else { &ton });
                        let mut kind = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(zelle)
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        );
                        super::anzeige::chip_zeichnen(
                            &mut kind, f, &text, "", farbe, "soft", false, false,
                        );
                    }
                    "avatar" => {
                        let mut kind = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(zelle)
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        );
                        kind.spacing_mut().item_spacing.x = thema::SPACE_2;
                        super::anzeige::avatar_zeichnen(
                            &mut kind,
                            f,
                            &text,
                            thema::SIZE_CONTROL_SM,
                        );
                        kind.add(
                            egui::Label::new(egui::RichText::new(&text).color(f.text_default))
                                .truncate(),
                        );
                    }
                    "bar" => {
                        let anteil = a2ui::zahl(wert).unwrap_or(0.0).clamp(0.0, 1.0) as f32;
                        let balken = egui::Rect::from_min_size(
                            egui::pos2(zelle.left(), zelle.center().y - thema::SPACE_1 / 2.0),
                            egui::vec2(zelle.width(), thema::SPACE_1),
                        );
                        let p = ui.painter();
                        p.rect_filled(balken, 0.0, f.bg_selected);
                        p.rect_filled(
                            egui::Rect::from_min_size(
                                balken.min,
                                egui::vec2(balken.width() * anteil, balken.height()),
                            ),
                            0.0,
                            stil::ton(f, if ton.is_empty() { "accent" } else { &ton }),
                        );
                    }
                    _ => {
                        let farbe = if ton.is_empty() {
                            f.text_default
                        } else {
                            stil::ton(f, &ton)
                        };
                        let galerie = ui.painter().layout(
                            text,
                            stil::schrift(thema::FONT_SIZE_MD, false),
                            farbe,
                            f32::INFINITY,
                        );
                        let tx = if s.rechts {
                            zelle.right() - galerie.size().x
                        } else {
                            zelle.left()
                        };
                        ui.painter().with_clip_rect(zelle).galley(
                            egui::pos2(
                                tx.max(zelle.left()),
                                zelle.center().y - galerie.size().y / 2.0,
                            ),
                            galerie,
                            farbe,
                        );
                    }
                }
                x += breiten[i];
            }
            if klickbar {
                let antwort = antwort.on_hover_cursor(egui::CursorIcon::PointingHand);
                if antwort.clicked() {
                    geklickt = Some(zeile);
                }
            }
        }
        if let Some(zeile) = geklickt {
            let bereich = bereiche[zeile].clone();
            self.ausloesen(b, &bereich);
        }
        let _ = Align2::LEFT_TOP;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn zahlen_vor_text_und_richtig_sortiert() {
        let mut werte = [json!("10"), json!(9), json!("1.200,5"), json!("abc")];
        werte.sort_by(vergleichen);
        assert_eq!(werte[0], json!(9));
        assert_eq!(werte[1], json!("10"));
        assert_eq!(werte[2], json!("1.200,5"));
    }

    #[test]
    fn formate_in_zellen() {
        assert_eq!(formatiert(&json!(1234.5), "currency"), "1.234,50 €");
        assert_eq!(formatiert(&json!("2026-12-13"), "date"), "13.12.2026");
        assert_eq!(formatiert(&json!("frei"), ""), "frei");
    }
}
