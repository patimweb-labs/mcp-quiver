// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Weitere Quiver-Bausteine: NavItem, Badge, Alert, Accordion, KeyValue,
//! Timeline, Steps, Link, Spacer. Alles aus Tokens, Hand-Cursor auf allem
//! Klickbaren, Namen für Screenreader.

use quiver_oberflaeche::egui::{self, Align2, Rect, RichText, Sense, Stroke};
use quiver_oberflaeche::thema::{self, Farben};
use serde_json::Value;

use super::{Lage, Zeichner};
use crate::a2ui::{self, Baustein};
use crate::stil;

/// Eine kleine Zahl oder ein kurzes Wort auf getönter Fläche.
pub(crate) fn badge_zeichnen(
    ui: &mut egui::Ui,
    f: &Farben,
    text: &str,
    farbe: egui::Color32,
    kraeftig: bool,
) -> Rect {
    let schrift = stil::schrift(thema::FONT_SIZE_XS, true);
    let (fuellung, schriftfarbe) = if kraeftig {
        (farbe, f.text_on_accent)
    } else {
        (stil::getoent(farbe, f), farbe)
    };
    let gesetzt = ui
        .painter()
        .layout_no_wrap(text.to_string(), schrift, schriftfarbe);
    let hoehe = thema::FONT_SIZE_XS * thema::FONT_LINE_NORMAL + thema::SIZE_BORDER * 2.0;
    let breite = (gesetzt.size().x + thema::SPACE_2 * 2.0).max(hoehe + thema::SPACE_1);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(breite, hoehe), Sense::hover());
    ui.painter().rect_filled(rect, 0.0, fuellung);
    ui.painter()
        .galley(rect.center() - gesetzt.size() / 2.0, gesetzt, schriftfarbe);
    rect
}

impl Zeichner<'_> {
    /// Eine Zeile einer Navigation – wie die Seitenleiste von Quiver: flach,
    /// gewählt mit ruhiger Fläche und Akzentbalken, optional mit Zahl.
    pub(super) fn nav_item(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let titel = self.text_von(b, "label", lage.bereich);
        let icon = self.text_von(b, "icon", lage.bereich);
        let gewaehlt = a2ui::wahr(&self.wert(b, "selected", lage.bereich));
        let zahl = self.wert(b, "badge", lage.bereich);
        let zahl_text = match &zahl {
            Value::Null => String::new(),
            Value::Number(n) if n.as_f64() == Some(0.0) => String::new(),
            anderes => a2ui::als_text(anderes),
        };
        let breite = ui.available_width();
        let (rect, antwort) =
            ui.allocate_exact_size(egui::vec2(breite, thema::SIZE_NAVZEILE), Sense::click());
        let maler = ui.painter();
        let flaeche = if gewaehlt {
            f.bg_raised
        } else if antwort.hovered() {
            f.bg_hover
        } else {
            egui::Color32::TRANSPARENT
        };
        maler.rect_filled(rect, 0.0, flaeche);
        if gewaehlt {
            maler.rect_filled(
                Rect::from_min_size(
                    rect.min,
                    egui::vec2(thema::SIZE_AKZENTBALKEN, rect.height()),
                ),
                0.0,
                f.accent_default,
            );
        }
        let (zeichenfarbe, schriftfarbe) = if gewaehlt {
            (f.accent_default, f.text_default)
        } else {
            (f.text_muted, f.text_muted)
        };
        let mut x = rect.left() + thema::SPACE_2;
        if let Some(bild) = stil::icon(&icon, thema::FONT_SIZE_MD, zeichenfarbe) {
            bild.paint_at(
                ui,
                Rect::from_min_size(
                    egui::pos2(x, rect.center().y - thema::FONT_SIZE_MD / 2.0),
                    egui::Vec2::splat(thema::FONT_SIZE_MD),
                ),
            );
            x += thema::FONT_SIZE_MD + thema::SPACE_2;
        }
        let mut rechts = rect.right() - thema::SPACE_2;
        if !zahl_text.is_empty() {
            let schrift = stil::schrift(thema::FONT_SIZE_XS, true);
            let gesetzt = ui
                .painter()
                .layout_no_wrap(zahl_text.clone(), schrift, f.text_muted);
            let feld = Rect::from_min_max(
                egui::pos2(
                    rechts - gesetzt.size().x - thema::SPACE_2 * 2.0,
                    rect.center().y - gesetzt.size().y / 2.0 - thema::SIZE_BORDER,
                ),
                egui::pos2(
                    rechts,
                    rect.center().y + gesetzt.size().y / 2.0 + thema::SIZE_BORDER,
                ),
            );
            let (fl, sf) = if gewaehlt {
                (f.accent_default, f.text_on_accent)
            } else {
                (f.bg_raised, f.text_muted)
            };
            ui.painter().rect_filled(feld, 0.0, fl);
            ui.painter().text(
                feld.center(),
                Align2::CENTER_CENTER,
                &zahl_text,
                stil::schrift(thema::FONT_SIZE_XS, true),
                sf,
            );
            rechts = feld.left() - thema::SPACE_2;
        }
        let text_rect =
            Rect::from_min_max(egui::pos2(x, rect.top()), egui::pos2(rechts, rect.bottom()));
        let gesetzt = ui.painter().layout_no_wrap(
            titel.clone(),
            stil::schrift(thema::FONT_SIZE_MD, false),
            schriftfarbe,
        );
        ui.painter().with_clip_rect(text_rect).galley(
            egui::pos2(x, rect.center().y - gesetzt.size().y / 2.0),
            gesetzt,
            schriftfarbe,
        );
        if antwort.has_focus() {
            ui.painter().rect_stroke(
                rect,
                0.0,
                Stroke::new(thema::SIZE_FOCUS, f.focus_ring),
                egui::StrokeKind::Inside,
            );
        }
        let name = if zahl_text.is_empty() {
            titel.clone()
        } else {
            format!("{titel}, {zahl_text}")
        };
        antwort
            .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, gewaehlt, &name));
        if antwort
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.ausloesen(b, lage.bereich);
        }
    }

    pub(super) fn badge(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let text = self.text_von(b, "text", lage.bereich);
        if text.is_empty() {
            return;
        }
        let farbe = stil::ton(self.f, &self.wort(b, "tone", lage.bereich, "accent"));
        let kraeftig = self.wort(b, "variant", lage.bereich, "solid") == "solid";
        badge_zeichnen(ui, self.f, &text, farbe, kraeftig);
    }

    /// Hinweis-Banner: Ton, Icon, Titel, Text, optional eine Aktion.
    pub(super) fn alert(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let ton = self.wort(b, "tone", lage.bereich, "info");
        let farbe = stil::ton(f, &ton);
        let vorgabe = match ton.as_str() {
            "success" => "circle-check",
            "warning" => "triangle-alert",
            "danger" | "error" => "circle-alert",
            _ => "info",
        };
        let icon = self.wort(b, "icon", lage.bereich, vorgabe);
        let titel = self.text_von(b, "title", lage.bereich);
        let text = self.text_von(b, "text", lage.bereich);
        let knopf = self.text_von(b, "actionLabel", lage.bereich);
        let mut geklickt = false;
        let antwort = egui::Frame::new()
            .fill(stil::getoent(farbe, f))
            .inner_margin(egui::Margin {
                left: (thema::SPACE_3 + thema::SIZE_AKZENTBALKEN) as i8,
                right: thema::SPACE_3 as i8,
                top: thema::SPACE_3 as i8,
                bottom: thema::SPACE_3 as i8,
            })
            .show(ui, |ui| {
                ui.set_width(ui.available_width().max(0.0));
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = thema::SPACE_3;
                    if let Some(bild) = stil::icon(&icon, thema::FONT_SIZE_LG, farbe) {
                        ui.add(bild);
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = thema::SPACE_1;
                        if !titel.is_empty() {
                            ui.label(
                                RichText::new(&titel)
                                    .font(stil::schrift(thema::FONT_SIZE_MD, true))
                                    .color(f.text_default),
                            );
                        }
                        if !text.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&text)
                                        .size(thema::FONT_SIZE_MD)
                                        .color(f.text_default),
                                )
                                .wrap(),
                            );
                        }
                        if !knopf.is_empty()
                            && super::eingabe::knopf_zeichnen(
                                ui, f, &knopf, None, "default", true, false,
                            )
                            .clicked()
                        {
                            geklickt = true;
                        }
                    });
                });
            })
            .response;
        ui.painter().rect_filled(
            Rect::from_min_size(
                antwort.rect.min,
                egui::vec2(thema::SIZE_AKZENTBALKEN, antwort.rect.height()),
            ),
            0.0,
            farbe,
        );
        if geklickt {
            self.ausloesen(b, lage.bereich);
        }
    }

    /// Aufklappbarer Bereich; offen/zu steht in `/_ui/<id>/open` oder `open`.
    pub(super) fn accordion(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let pfad = self.bindung(b, "open", lage.bereich).unwrap_or_else(|| {
            let p = Self::ui_pfad(b, "open");
            if a2ui::holen(self.daten, &p).is_null() {
                let anfang = a2ui::wahr(&self.wert(b, "initiallyOpen", lage.bereich));
                a2ui::setzen(self.daten, &p, Value::Bool(anfang));
            }
            p
        });
        let offen = a2ui::wahr(a2ui::holen(self.daten, &pfad));
        let titel = self.text_von(b, "title", lage.bereich);
        let unter = self.text_von(b, "subtitle", lage.bereich);
        let icon = self.text_von(b, "icon", lage.bereich);
        let breite = ui.available_width();
        let (rect, antwort) =
            ui.allocate_exact_size(egui::vec2(breite, thema::SIZE_CONTROL_LG), Sense::click());
        if antwort.hovered() {
            ui.painter().rect_filled(rect, 0.0, f.bg_hover);
        }
        let mut x = rect.left() + thema::SPACE_2;
        let pfeil = if offen {
            "chevron-down"
        } else {
            "chevron-right"
        };
        if let Some(bild) = stil::icon(pfeil, thema::FONT_SIZE_MD, f.text_muted) {
            bild.paint_at(
                ui,
                Rect::from_min_size(
                    egui::pos2(x, rect.center().y - thema::FONT_SIZE_MD / 2.0),
                    egui::Vec2::splat(thema::FONT_SIZE_MD),
                ),
            );
            x += thema::FONT_SIZE_MD + thema::SPACE_2;
        }
        if let Some(bild) = stil::icon(&icon, thema::FONT_SIZE_MD, f.accent_default) {
            bild.paint_at(
                ui,
                Rect::from_min_size(
                    egui::pos2(x, rect.center().y - thema::FONT_SIZE_MD / 2.0),
                    egui::Vec2::splat(thema::FONT_SIZE_MD),
                ),
            );
            x += thema::FONT_SIZE_MD + thema::SPACE_2;
        }
        let gesetzt = ui.painter().layout_no_wrap(
            titel.clone(),
            stil::schrift(thema::FONT_SIZE_MD, true),
            f.text_default,
        );
        let tx = x;
        ui.painter().galley(
            egui::pos2(tx, rect.center().y - gesetzt.size().y / 2.0),
            gesetzt.clone(),
            f.text_default,
        );
        if !unter.is_empty() {
            ui.painter().text(
                egui::pos2(tx + gesetzt.size().x + thema::SPACE_3, rect.center().y),
                Align2::LEFT_CENTER,
                &unter,
                stil::schrift(thema::FONT_SIZE_SM, false),
                f.text_muted,
            );
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - thema::SIZE_BORDER / 2.0,
            Stroke::new(thema::SIZE_BORDER, f.border_subtle),
        );
        if antwort.has_focus() {
            ui.painter().rect_stroke(
                rect,
                0.0,
                Stroke::new(thema::SIZE_FOCUS, f.focus_ring),
                egui::StrokeKind::Inside,
            );
        }
        antwort.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, offen, &titel));
        if antwort
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            a2ui::setzen(self.daten, &pfad, Value::Bool(!offen));
        }
        if offen {
            if let Some(kind) = b.kind() {
                let kind = kind.to_string();
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: (thema::SPACE_2 + thema::FONT_SIZE_MD + thema::SPACE_2) as i8,
                        right: 0,
                        top: thema::SPACE_3 as i8,
                        bottom: thema::SPACE_3 as i8,
                    })
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width().max(0.0));
                        self.baustein(ui, &kind, lage.tiefer());
                    });
            }
        }
    }

    /// Beschriftung–Wert-Paare in zwei Spalten.
    pub(super) fn key_value(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let eintraege: Vec<(String, String, String)> = match self.wert(b, "items", lage.bereich) {
            Value::Array(liste) => liste
                .iter()
                .map(|e| {
                    let feld = |n: &str| {
                        a2ui::aufloesen(e.get(n).unwrap_or(&Value::Null), self.daten, lage.bereich)
                    };
                    let format = a2ui::als_text(&feld("format"));
                    let wert = feld("value");
                    let wert = match format.as_str() {
                        "" => a2ui::als_text(&wert),
                        "date" | "datetime" | "time" | "short" => {
                            a2ui::datum_formatieren(&a2ui::als_text(&wert), &format)
                        }
                        stil => a2ui::zahl_formatieren(&wert, None, stil, "EUR"),
                    };
                    (
                        a2ui::als_text(&feld("label")),
                        wert,
                        a2ui::als_text(&feld("tone")),
                    )
                })
                .collect(),
            _ => Vec::new(),
        };
        let spalten = self
            .wert(b, "columns", lage.bereich)
            .as_u64()
            .unwrap_or(1)
            .clamp(1, 4) as usize;
        let breite = ui.available_width();
        let spalten = super::raster::spalten(
            breite,
            thema::SPACE_5,
            super::raster::mindestbreite("md"),
            spalten,
        );
        let spalte = (breite - thema::SPACE_5 * (spalten - 1) as f32) / spalten as f32;
        let schrift = stil::schrift(thema::FONT_SIZE_SM, false);
        let beschriftung_breite = eintraege
            .iter()
            .map(|(l, _, _)| {
                ui.painter()
                    .layout_no_wrap(l.clone(), schrift.clone(), f.text_muted)
                    .size()
                    .x
            })
            .fold(0.0, f32::max)
            .min(spalte * 0.45)
            + thema::SPACE_4;
        egui::Grid::new(ui.scope_id().with("kv"))
            .num_columns(spalten * 2)
            .spacing(egui::vec2(0.0, thema::SPACE_2))
            .show(ui, |ui| {
                for (i, (label, wert, ton)) in eintraege.iter().enumerate() {
                    ui.allocate_ui_with_layout(
                        egui::vec2(
                            beschriftung_breite,
                            thema::FONT_SIZE_MD * thema::FONT_LINE_NORMAL,
                        ),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_width(beschriftung_breite);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(label)
                                        .font(schrift.clone())
                                        .color(f.text_muted),
                                )
                                .truncate(),
                            );
                        },
                    );
                    let farbe = if ton.is_empty() {
                        f.text_default
                    } else {
                        stil::ton(f, ton)
                    };
                    ui.allocate_ui(egui::vec2(spalte - beschriftung_breite, 0.0), |ui| {
                        ui.set_width((spalte - beschriftung_breite).max(0.0));
                        ui.add(
                            egui::Label::new(
                                RichText::new(wert).size(thema::FONT_SIZE_MD).color(farbe),
                            )
                            .wrap(),
                        );
                    });
                    if (i + 1) % spalten == 0 {
                        ui.end_row();
                    } else {
                        ui.add_space(thema::SPACE_5);
                    }
                }
            });
    }

    /// Ein Verlauf: Punkt und Linie links, Titel, Zeit, Text.
    pub(super) fn timeline(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let eintraege = self
            .wert(b, "items", lage.bereich)
            .as_array()
            .cloned()
            .unwrap_or_default();
        if eintraege.is_empty() {
            let text = self.text_von(b, "emptyText", lage.bereich);
            if !text.is_empty() {
                super::layout::leer(ui, f, "clock", &text);
            }
            return;
        }
        let anzahl = eintraege.len();
        for (i, e) in eintraege.iter().enumerate() {
            let feld = |n: &str| {
                a2ui::als_text(&a2ui::aufloesen(
                    e.get(n).unwrap_or(&Value::Null),
                    self.daten,
                    lage.bereich,
                ))
            };
            let (titel, zeit, text, ton, icon) = (
                feld("title"),
                feld("time"),
                feld("text"),
                feld("tone"),
                feld("icon"),
            );
            let zeit = if zeit.contains('-') && zeit.len() >= 10 {
                a2ui::datum_formatieren(&zeit, "short")
            } else {
                zeit
            };
            let farbe = stil::ton(f, if ton.is_empty() { "accent" } else { &ton });
            let spur = thema::SPACE_6;
            let antwort = ui
                .horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = thema::SPACE_2;
                    let (platz, _) =
                        ui.allocate_exact_size(egui::vec2(spur, thema::SPACE_5), Sense::hover());
                    let punkt = egui::pos2(platz.center().x, platz.top() + thema::SPACE_3);
                    if let Some(bild) = stil::icon(&icon, thema::FONT_SIZE_MD, farbe) {
                        ui.painter().rect_filled(
                            Rect::from_center_size(punkt, egui::Vec2::splat(thema::SPACE_5)),
                            0.0,
                            stil::getoent(farbe, f),
                        );
                        bild.paint_at(
                            ui,
                            Rect::from_center_size(punkt, egui::Vec2::splat(thema::FONT_SIZE_MD)),
                        );
                    } else {
                        ui.painter().circle(
                            punkt,
                            thema::SPACE_1 + thema::SIZE_BORDER,
                            farbe,
                            Stroke::new(thema::SIZE_FOCUS, f.bg_panel),
                        );
                    }
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = thema::SPACE_1;
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&titel)
                                    .font(stil::schrift(thema::FONT_SIZE_MD, true))
                                    .color(f.text_default),
                            );
                            if !zeit.is_empty() {
                                ui.label(
                                    RichText::new(&zeit)
                                        .size(thema::FONT_SIZE_SM)
                                        .color(f.text_muted),
                                );
                            }
                        });
                        if !text.is_empty() {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&text)
                                        .size(thema::FONT_SIZE_MD)
                                        .color(f.text_muted),
                                )
                                .wrap(),
                            );
                        }
                        ui.add_space(thema::SPACE_3);
                    });
                    platz
                })
                .inner;
            let ganz = ui.min_rect();
            if i + 1 < anzahl {
                let x = antwort.center().x;
                let von = antwort.top() + thema::SPACE_3 + thema::SPACE_3;
                let bis = ganz.bottom() + thema::SPACE_2;
                ui.painter().vline(
                    x,
                    von..=bis,
                    Stroke::new(thema::SIZE_BORDER, f.border_strong),
                );
            }
        }
    }

    /// Schritte eines Ablaufs; erledigt, aktuell, offen.
    pub(super) fn steps(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let schritte: Vec<String> = match self.wert(b, "steps", lage.bereich) {
            Value::Array(l) => l
                .iter()
                .map(|s| match s {
                    Value::Object(m) => a2ui::als_text(m.get("title").unwrap_or(&Value::Null)),
                    anderes => a2ui::als_text(anderes),
                })
                .collect(),
            _ => Vec::new(),
        };
        if schritte.is_empty() {
            return;
        }
        let aktuell = a2ui::zahl(&self.wert(b, "current", lage.bereich))
            .unwrap_or(0.0)
            .max(0.0) as usize;
        let breite = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(breite, thema::SPACE_8), Sense::hover());
        let n = schritte.len();
        let fach = rect.width() / n as f32;
        let kreis = thema::SPACE_5;
        let y = rect.top() + kreis / 2.0;
        let maler = ui.painter();
        for (i, titel) in schritte.iter().enumerate() {
            let mitte = egui::pos2(rect.left() + fach * (i as f32 + 0.5), y);
            if i + 1 < n {
                let naechste = rect.left() + fach * (i as f32 + 1.5);
                let farbe = if i < aktuell {
                    f.accent_default
                } else {
                    f.border_strong
                };
                maler.hline(
                    (mitte.x + kreis / 2.0 + thema::SPACE_1)
                        ..=(naechste - kreis / 2.0 - thema::SPACE_1),
                    y,
                    Stroke::new(thema::SIZE_FOCUS, farbe),
                );
            }
            let feld = Rect::from_center_size(mitte, egui::Vec2::splat(kreis));
            let (fuellung, rand, inhalt) = if i < aktuell {
                (f.accent_default, f.accent_default, f.text_on_accent)
            } else if i == aktuell {
                (f.bg_panel, f.accent_default, f.accent_default)
            } else {
                (f.bg_panel, f.border_strong, f.text_muted)
            };
            maler.rect_filled(feld, 0.0, fuellung);
            maler.rect_stroke(
                feld,
                0.0,
                Stroke::new(thema::SIZE_FOCUS, rand),
                egui::StrokeKind::Inside,
            );
            if i < aktuell {
                if let Some(bild) = stil::icon("check", thema::FONT_SIZE_MD, inhalt) {
                    bild.paint_at(
                        ui,
                        Rect::from_center_size(mitte, egui::Vec2::splat(thema::FONT_SIZE_MD)),
                    );
                }
            } else {
                maler.text(
                    mitte,
                    Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    stil::schrift(thema::FONT_SIZE_SM, true),
                    inhalt,
                );
            }
            let farbe = if i == aktuell {
                f.text_default
            } else {
                f.text_muted
            };
            let gesetzt = maler.layout(
                titel.clone(),
                stil::schrift(thema::FONT_SIZE_SM, i == aktuell),
                farbe,
                fach - thema::SPACE_2,
            );
            maler.galley(
                egui::pos2(
                    mitte.x - gesetzt.size().x / 2.0,
                    feld.bottom() + thema::SPACE_2,
                ),
                gesetzt,
                farbe,
            );
        }
    }

    /// Ein Link: öffnet https-Adressen im Browser oder löst eine Aktion aus.
    pub(super) fn link(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let text = self.text_von(b, "text", lage.bereich);
        let adresse = self.text_von(b, "url", lage.bereich);
        let gesetzt = ui.painter().layout_no_wrap(
            text.clone(),
            stil::schrift(thema::FONT_SIZE_MD, false),
            f.accent_default,
        );
        let mit_pfeil = adresse.starts_with("https://");
        let breite = gesetzt.size().x
            + if mit_pfeil {
                thema::FONT_SIZE_SM + thema::SPACE_1
            } else {
                0.0
            };
        let (rect, antwort) =
            ui.allocate_exact_size(egui::vec2(breite, gesetzt.size().y), Sense::click());
        let farbe = if antwort.hovered() {
            f.accent_hover
        } else {
            f.accent_default
        };
        ui.painter().galley(rect.min, gesetzt.clone(), farbe);
        if antwort.hovered() {
            ui.painter().hline(
                rect.left()..=rect.left() + gesetzt.size().x,
                rect.bottom() - thema::SIZE_BORDER,
                Stroke::new(thema::SIZE_BORDER, farbe),
            );
        }
        if mit_pfeil {
            if let Some(bild) = stil::icon("external-link", thema::FONT_SIZE_SM, farbe) {
                bild.paint_at(
                    ui,
                    Rect::from_min_size(
                        egui::pos2(
                            rect.right() - thema::FONT_SIZE_SM,
                            rect.center().y - thema::FONT_SIZE_SM / 2.0,
                        ),
                        egui::Vec2::splat(thema::FONT_SIZE_SM),
                    ),
                );
            }
        }
        antwort.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &text));
        let antwort = antwort.on_hover_cursor(egui::CursorIcon::PointingHand);
        if antwort.clicked() {
            if mit_pfeil {
                ui.ctx().open_url(egui::OpenUrl::new_tab(&adresse));
            }
            self.ausloesen(b, lage.bereich);
        }
    }

    /// Leerer Platz: fest (`size`) oder – mit `weight` in einer Row – der Rest.
    pub(super) fn spacer(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let groesse = stil::abstand(&self.wort(b, "size", lage.bereich, "md"), thema::SPACE_3);
        let wagrecht = ui.layout().is_horizontal();
        let v = if wagrecht {
            egui::vec2(groesse, 0.0)
        } else {
            egui::vec2(0.0, groesse)
        };
        ui.allocate_exact_size(v, Sense::hover());
    }
}
