// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Anzeige: Text, Icon, Image, Video/AudioPlayer, Avatar, Chip, Stat,
//! Progress.

use base64::Engine;
use quiver_oberflaeche::egui::{self, Align2, RichText, Sense, Stroke};
use quiver_oberflaeche::thema::{self, Farben};
use serde_json::Value;

use super::{Lage, Zeichner};
use crate::a2ui::{self, Baustein};
use crate::stil;

impl Zeichner<'_> {
    pub(super) fn text(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let inhalt = self.text_von(b, "text", lage.bereich);
        let variante = self.wort(b, "variant", lage.bereich, "body");
        let stark = a2ui::wahr(&self.wert(b, "strong", lage.bereich));
        let ton = self.wort(b, "tone", lage.bereich, "");
        let (groesse, fett, vorgabe_ton) = match variante.as_str() {
            "h1" => (thema::FONT_SIZE_2XL, true, "default"),
            "h2" => (thema::FONT_SIZE_XL, true, "default"),
            "h3" => (thema::FONT_SIZE_LG, true, "default"),
            "h4" | "h5" => (thema::FONT_SIZE_MD, true, "default"),
            "caption" => (thema::FONT_SIZE_SM, stark, "muted"),
            "overline" => (thema::FONT_SIZE_XS, true, "muted"),
            _ => (thema::FONT_SIZE_MD, stark, "default"),
        };
        let farbe = stil::ton(f, if ton.is_empty() { vorgabe_ton } else { &ton });
        let inhalt = if variante == "overline" {
            inhalt.to_uppercase()
        } else {
            inhalt
        };
        let mut text = RichText::new(inhalt).color(farbe);
        text = if variante == "code" {
            text.monospace()
        } else {
            text.font(stil::schrift(groesse, fett))
        };
        let einzeilig = lage.kompakt || self.wert(b, "maxLines", lage.bereich) == 1;
        let label = egui::Label::new(text).selectable(!lage.kompakt);
        ui.add(if einzeilig {
            label.truncate()
        } else {
            label.wrap()
        });
    }

    pub(super) fn icon(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let name = self.text_von(b, "name", lage.bereich);
        let groesse = stil::schriftgroesse(&self.wort(b, "size", lage.bereich, "lg"));
        let farbe = stil::ton(self.f, &self.wort(b, "tone", lage.bereich, "muted"));
        match stil::icon(&name, groesse, farbe) {
            Some(bild) => {
                ui.add(bild);
            }
            None => {
                ui.add_space(groesse);
            }
        }
    }

    pub(super) fn bild(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let adresse = self.text_von(b, "url", lage.bereich);
        let alt = self.text_von(b, "alt", lage.bereich);
        let variante = self.wort(b, "variant", lage.bereich, "mediumFeature");
        let breite = ui.available_width();
        let groesse = match variante.as_str() {
            "icon" => egui::vec2(thema::SPACE_5, thema::SPACE_5),
            "avatar" => egui::vec2(thema::SIZE_CONTROL_LG, thema::SIZE_CONTROL_LG),
            "smallFeature" => egui::vec2(thema::SPACE_8 * 1.5, thema::SPACE_8 * 1.5),
            "largeFeature" => egui::vec2(breite, thema::SPACE_8 * 4.0),
            "header" => egui::vec2(breite, thema::SPACE_8 * 3.0),
            _ => egui::vec2(breite.min(thema::SPACE_8 * 5.0), thema::SPACE_8 * 2.5),
        };
        let quelle = if let Some(daten) = adresse.strip_prefix("data:") {
            daten.split_once(";base64,").and_then(|(art, roh)| {
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(roh.trim())
                    .ok()?;
                let endung = if art.contains("svg") { "svg" } else { "png" };
                Some(egui::ImageSource::Bytes {
                    uri: format!("bytes://quiver-app/{}.{endung}", b.id).into(),
                    bytes: egui::load::Bytes::Shared(bytes.into()),
                })
            })
        } else if adresse.starts_with("file://") {
            Some(egui::ImageSource::Uri(adresse.clone().into()))
        } else {
            None
        };
        match quelle {
            Some(quelle) => {
                let passung = self.wort(b, "fit", lage.bereich, "contain");
                let bild = egui::Image::new(quelle).alt_text(alt);
                let bild = if passung == "cover" {
                    bild.fit_to_exact_size(groesse).maintain_aspect_ratio(false)
                } else {
                    bild.max_size(groesse)
                };
                ui.add(bild);
            }
            None => {
                // Bilder aus dem Netz lädt die App nicht selbst (kein Abfluss
                // von Daten über Bildadressen): ein Platzhalter, der öffnet.
                let (rect, antwort) = ui.allocate_exact_size(groesse, Sense::click());
                ui.painter().rect_filled(rect, 0.0, f.bg_raised);
                ui.painter().rect_stroke(
                    rect,
                    0.0,
                    Stroke::new(thema::SIZE_BORDER, f.border_subtle),
                    egui::StrokeKind::Inside,
                );
                if let Some(bild) = stil::icon("image", thema::SPACE_5, f.text_faint) {
                    bild.paint_at(
                        ui,
                        egui::Rect::from_center_size(
                            rect.center(),
                            egui::Vec2::splat(thema::SPACE_5),
                        ),
                    );
                }
                if adresse.starts_with("https://") {
                    let antwort = antwort
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text(&adresse);
                    if antwort.clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(&adresse));
                    }
                }
            }
        }
    }

    pub(super) fn medium(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let adresse = self.text_von(b, "url", lage.bereich);
        let titel = self.text_von(b, "title", lage.bereich);
        let titel = if titel.is_empty() {
            adresse.rsplit('/').next().unwrap_or("").to_string()
        } else {
            titel
        };
        let icon = if b.art == "Video" { "video" } else { "music" };
        egui::Frame::new()
            .fill(f.bg_panel)
            .stroke(Stroke::new(thema::SIZE_BORDER, f.border_subtle))
            .inner_margin(egui::Margin::same(thema::SPACE_3 as i8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = thema::SPACE_3;
                    let (rect, _) = ui.allocate_exact_size(
                        egui::Vec2::splat(thema::SIZE_CONTROL_LG),
                        Sense::hover(),
                    );
                    ui.painter()
                        .rect_filled(rect, 0.0, stil::getoent(f.accent_default, f));
                    if let Some(bild) = stil::icon(icon, thema::FONT_SIZE_XL, f.accent_default) {
                        bild.paint_at(
                            ui,
                            egui::Rect::from_center_size(
                                rect.center(),
                                egui::Vec2::splat(thema::FONT_SIZE_XL),
                            ),
                        );
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(&titel)
                                .font(stil::schrift(thema::FONT_SIZE_MD, true))
                                .color(f.text_default),
                        );
                        ui.label(
                            RichText::new(if b.art == "Video" { "Video" } else { "Audio" })
                                .color(f.text_muted)
                                .size(thema::FONT_SIZE_SM),
                        );
                    });
                    if adresse.starts_with("https://") {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if super::eingabe::knopf_zeichnen(
                                ui,
                                f,
                                "Abspielen",
                                Some("play"),
                                "default",
                                true,
                                false,
                            )
                            .clicked()
                            {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(&adresse));
                            }
                        });
                    }
                });
            });
    }

    pub(super) fn avatar(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let name = self.text_von(b, "name", lage.bereich);
        let groesse = match self.wort(b, "size", lage.bereich, "md").as_str() {
            "sm" => thema::SIZE_CONTROL_SM,
            "lg" => thema::SPACE_7,
            _ => thema::SIZE_CONTROL_LG,
        };
        avatar_zeichnen(ui, self.f, &name, groesse);
    }

    pub(super) fn chip(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let text = self.text_von(
            b,
            if b.eigenschaft("text").is_some() {
                "text"
            } else {
                "label"
            },
            lage.bereich,
        );
        let farbe = stil::ton(f, &self.wort(b, "tone", lage.bereich, "default"));
        let icon = self.text_von(b, "icon", lage.bereich);
        let variante = self.wort(b, "variant", lage.bereich, "soft");
        let gewaehlt = a2ui::wahr(&self.wert(b, "selected", lage.bereich));
        let klickbar = b.eigenschaft("action").is_some();
        let antwort = chip_zeichnen(ui, f, &text, &icon, farbe, &variante, gewaehlt, klickbar);
        if klickbar && antwort.clicked() {
            self.ausloesen(b, lage.bereich);
        }
    }

    pub(super) fn kennzahl(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let titel = self.text_von(b, "label", lage.bereich);
        let roh = self.wert(b, "value", lage.bereich);
        let format = self.wort(b, "format", lage.bereich, "");
        let format = if format.is_empty() && roh.is_number() {
            "decimal".to_string()
        } else {
            format
        };
        let wert = if format.is_empty() || a2ui::zahl(&roh).is_none() {
            a2ui::als_text(&roh)
        } else {
            a2ui::zahl_formatieren(&roh, None, &format, "EUR")
        };
        let delta = self.wert(b, "delta", lage.bereich);
        let delta_text = match (&delta, a2ui::zahl(&delta)) {
            (Value::Number(_), Some(z)) => {
                let prozent =
                    a2ui::zahl_formatieren(&Value::from(z.abs()), Some(1), "percent", "EUR");
                format!("{}{prozent}", if z >= 0.0 { "+" } else { "−" })
            }
            _ => a2ui::als_text(&delta),
        };
        let richtung = match self.wort(b, "trend", lage.bereich, "").as_str() {
            "" => match a2ui::zahl(&delta) {
                Some(z) if z > 0.0 => "up",
                Some(z) if z < 0.0 => "down",
                _ => "flat",
            }
            .to_string(),
            anderes => anderes.to_string(),
        };
        let hinweis = self.text_von(b, "caption", lage.bereich);
        let icon = self.text_von(b, "icon", lage.bereich);
        // Verlauf als Sparkline: Zahlen oder Objekte mit Feld `trendField`.
        let feld = self.wort(b, "trendField", lage.bereich, "value");
        let verlauf: Vec<f64> = match self.wert(b, "trendData", lage.bereich) {
            Value::Array(l) => l
                .iter()
                .filter_map(|e| a2ui::zahl(e.get(&feld).unwrap_or(e)))
                .collect(),
            _ => Vec::new(),
        };
        let anteil = super::diagramm::einblenden(ui, ui.scope_id().with(("stat", &b.id)));
        egui::Frame::new()
            .fill(f.bg_panel)
            .stroke(Stroke::new(thema::SIZE_BORDER, f.border_subtle))
            .inner_margin(egui::Margin::same(thema::SPACE_4 as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width().max(0.0));
                ui.spacing_mut().item_spacing.y = thema::SPACE_1;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(titel.to_uppercase())
                            .font(stil::schrift(thema::FONT_SIZE_XS, true))
                            .color(f.text_muted),
                    );
                    if let Some(bild) = stil::icon(&icon, thema::FONT_SIZE_LG, f.text_faint) {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add(bild)
                        });
                    }
                });
                ui.add(
                    egui::Label::new(
                        RichText::new(wert)
                            .font(stil::schrift(thema::FONT_SIZE_2XL, true))
                            .color(f.text_default),
                    )
                    .truncate(),
                );
                if !delta_text.is_empty() || !hinweis.is_empty() {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = thema::SPACE_1;
                        if !delta_text.is_empty() {
                            let (farbe, zeichen) = match richtung.as_str() {
                                "up" => (f.status_ok, "trending-up"),
                                "down" => (f.status_error, "trending-down"),
                                _ => (f.text_muted, "arrow-up-down"),
                            };
                            if let Some(bild) = stil::icon(zeichen, thema::FONT_SIZE_MD, farbe) {
                                ui.add(bild);
                            }
                            ui.label(
                                RichText::new(delta_text)
                                    .font(stil::schrift(thema::FONT_SIZE_SM, true))
                                    .color(farbe),
                            );
                        }
                        if !hinweis.is_empty() {
                            ui.label(
                                RichText::new(hinweis)
                                    .size(thema::FONT_SIZE_SM)
                                    .color(f.text_muted),
                            );
                        }
                    });
                }
                if verlauf.len() > 1 {
                    ui.add_space(thema::SPACE_2);
                    let farbe = match richtung.as_str() {
                        "down" => f.status_error,
                        "up" => f.accent_default,
                        _ => f.text_muted,
                    };
                    super::diagramm::sparkline(ui, f, &verlauf, farbe, thema::SPACE_7, anteil);
                }
            });
    }

    pub(super) fn fortschritt(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let wert = a2ui::zahl(&self.wert(b, "value", lage.bereich));
        let hoechst = a2ui::zahl(&self.wert(b, "max", lage.bereich))
            .unwrap_or(1.0)
            .max(f64::EPSILON);
        let titel = self.text_von(b, "label", lage.bereich);
        let farbe = stil::ton(f, &self.wort(b, "tone", lage.bereich, "accent"));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = thema::SPACE_1;
            if !titel.is_empty() || wert.is_some() {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&titel)
                            .size(thema::FONT_SIZE_SM)
                            .color(f.text_muted),
                    );
                    if let Some(w) = wert {
                        let anteil = (w / hoechst).clamp(0.0, 1.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(a2ui::zahl_formatieren(
                                    &Value::from(anteil),
                                    Some(0),
                                    "percent",
                                    "EUR",
                                ))
                                .size(thema::FONT_SIZE_SM)
                                .color(f.text_default),
                            );
                        });
                    }
                });
            }
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), thema::SPACE_1),
                Sense::hover(),
            );
            ui.painter().rect_filled(rect, 0.0, f.bg_selected);
            match wert {
                Some(w) => {
                    let anteil = (w / hoechst).clamp(0.0, 1.0) as f32;
                    let voll = egui::Rect::from_min_size(
                        rect.min,
                        egui::vec2(rect.width() * anteil, rect.height()),
                    );
                    ui.painter().rect_filled(voll, 0.0, farbe);
                }
                None => {
                    // Unbestimmt: ein Balken läuft durch.
                    let zeit = ui.input(|i| i.time) as f32;
                    let breite = rect.width() * 0.3;
                    let x = rect.left() + ((zeit * 0.8).fract() * (rect.width() + breite)) - breite;
                    let teil = egui::Rect::from_min_max(
                        egui::pos2(x.max(rect.left()), rect.top()),
                        egui::pos2((x + breite).min(rect.right()), rect.bottom()),
                    );
                    ui.painter().rect_filled(teil, 0.0, farbe);
                    ui.ctx().request_repaint();
                }
            }
        });
    }
}

/// Ein Avatar: Initialen auf einer ruhigen Fläche in der Farbe des Namens.
pub(crate) fn avatar_zeichnen(ui: &mut egui::Ui, f: &Farben, name: &str, groesse: f32) {
    let (rect, antwort) = ui.allocate_exact_size(egui::Vec2::splat(groesse), Sense::hover());
    let farbe = stil::farbe_fuer(name, f);
    ui.painter().rect_filled(rect, 0.0, stil::getoent(farbe, f));
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        stil::initialen(name),
        stil::schrift(groesse * 0.36, true),
        farbe,
    );
    let name = name.to_string();
    antwort.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &name));
}

/// Ein Chip: kleines Etikett in einem Ton, optional klickbar.
#[allow(clippy::too_many_arguments)]
pub(crate) fn chip_zeichnen(
    ui: &mut egui::Ui,
    f: &Farben,
    text: &str,
    icon: &str,
    farbe: egui::Color32,
    variante: &str,
    gewaehlt: bool,
    klickbar: bool,
) -> egui::Response {
    let schrift = stil::schrift(thema::FONT_SIZE_SM, true);
    let galerie = ui
        .painter()
        .layout_no_wrap(text.to_string(), schrift, farbe);
    let icon_breite = if stil::icon_svg(icon).is_some() {
        thema::FONT_SIZE_SM + thema::SPACE_1
    } else {
        0.0
    };
    let groesse = egui::vec2(
        galerie.size().x + icon_breite + thema::SPACE_2 * 2.0,
        thema::SPACE_5,
    );
    let sinn = if klickbar {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, antwort) = ui.allocate_exact_size(groesse, sinn);
    let schwebt = klickbar && antwort.hovered();
    let (fuellung, rand, schriftfarbe) = match (variante, gewaehlt) {
        (_, true) | ("solid", _) => (farbe, farbe, f.text_on_accent),
        ("outline", _) => (
            egui::Color32::TRANSPARENT,
            if schwebt { farbe } else { f.border_strong },
            farbe,
        ),
        _ => (
            stil::getoent(farbe, f),
            if schwebt {
                farbe
            } else {
                stil::getoent(farbe, f)
            },
            farbe,
        ),
    };
    let p = ui.painter();
    p.rect_filled(rect, 0.0, fuellung);
    p.rect_stroke(
        rect,
        0.0,
        Stroke::new(thema::SIZE_BORDER, rand),
        egui::StrokeKind::Inside,
    );
    let mut x = rect.left() + thema::SPACE_2;
    if let Some(bild) = stil::icon(icon, thema::FONT_SIZE_SM, schriftfarbe) {
        bild.paint_at(
            ui,
            egui::Rect::from_min_size(
                egui::pos2(x, rect.center().y - thema::FONT_SIZE_SM / 2.0),
                egui::Vec2::splat(thema::FONT_SIZE_SM),
            ),
        );
        x += icon_breite;
    }
    let galerie = ui.painter().layout_no_wrap(
        text.to_string(),
        stil::schrift(thema::FONT_SIZE_SM, true),
        schriftfarbe,
    );
    ui.painter().galley(
        egui::pos2(x, rect.center().y - galerie.size().y / 2.0),
        galerie,
        schriftfarbe,
    );
    let text = text.to_string();
    let rolle = if klickbar {
        egui::Role::Button
    } else {
        egui::Role::Label
    };
    antwort.widget_info(|| egui::WidgetInfo::labeled(rolle, true, &text));
    if klickbar {
        antwort.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        antwort
    }
}
