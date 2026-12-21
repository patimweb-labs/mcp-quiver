// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Bedienung: Button, TextField, CheckBox, ChoicePicker, Slider,
//! DateTimeInput – und die gezeichneten Knöpfe, die alle teilen.

use quiver_oberflaeche::egui::{self, Align2, RichText, Sense, Stroke};
use quiver_oberflaeche::thema::{self, Farben};
use serde_json::Value;

use super::{Lage, Zeichner};
use crate::a2ui::{self, Baustein};
use crate::stil;

// ------------------------------------------------------------ Knöpfe

/// Ein Knopf im Maß der Bedienelemente. `variante`: `primary`, `default`,
/// `borderless`, `danger`. Ohne Text wird er ein quadratischer Icon-Knopf.
pub(crate) fn knopf_zeichnen(
    ui: &mut egui::Ui,
    f: &Farben,
    text: &str,
    icon: Option<&str>,
    variante: &str,
    aktiv: bool,
    gewaehlt: bool,
) -> egui::Response {
    let hoehe = thema::SIZE_CONTROL_MD;
    let schrift = stil::schrift(thema::FONT_SIZE_MD, variante == "primary");
    let galerie = ui
        .painter()
        .layout_no_wrap(text.to_string(), schrift.clone(), f.text_default);
    let mit_icon = icon.and_then(stil::icon_svg).is_some();
    let icon_g = thema::FONT_SIZE_LG;
    let breite = if text.is_empty() {
        hoehe
    } else {
        galerie.size().x
            + thema::SIZE_CONTROL_PADDING * 2.0
            + if mit_icon {
                icon_g + thema::SPACE_2
            } else {
                0.0
            }
    };
    let sinn = if aktiv {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, antwort) = ui.allocate_exact_size(egui::vec2(breite, hoehe), sinn);
    let schwebt = aktiv && antwort.hovered();
    let gedrueckt = aktiv && antwort.is_pointer_button_down_on();
    let (fuellung, rand, schriftfarbe, iconfarbe) = if !aktiv {
        (f.bg_raised, f.border_subtle, f.text_faint, f.text_faint)
    } else {
        match variante {
            "primary" => {
                let fl = if gedrueckt {
                    f.accent_pressed
                } else if schwebt {
                    f.accent_hover
                } else {
                    f.accent_default
                };
                (fl, fl, f.text_on_accent, f.text_on_accent)
            }
            "danger" => {
                let fl = if schwebt {
                    stil::getoent(f.status_error, f)
                } else {
                    egui::Color32::TRANSPARENT
                };
                (fl, f.status_error, f.status_error, f.status_error)
            }
            "borderless" => {
                let fl = if gewaehlt {
                    f.bg_selected
                } else if schwebt {
                    f.bg_hover
                } else {
                    egui::Color32::TRANSPARENT
                };
                (
                    fl,
                    fl,
                    f.text_default,
                    if gewaehlt {
                        f.accent_default
                    } else {
                        f.text_muted
                    },
                )
            }
            _ => {
                let fl = if gewaehlt {
                    f.bg_selected
                } else if schwebt {
                    f.bg_hover
                } else {
                    f.bg_raised
                };
                (
                    fl,
                    if schwebt {
                        f.border_strong
                    } else {
                        f.border_subtle
                    },
                    f.text_default,
                    f.text_muted,
                )
            }
        }
    };
    let p = ui.painter();
    p.rect_filled(rect, 0.0, fuellung);
    p.rect_stroke(
        rect,
        0.0,
        Stroke::new(thema::SIZE_BORDER, rand),
        egui::StrokeKind::Inside,
    );
    if antwort.has_focus() {
        p.rect_stroke(
            rect,
            0.0,
            Stroke::new(thema::SIZE_FOCUS, f.focus_ring),
            egui::StrokeKind::Outside,
        );
    }
    let mut x = if text.is_empty() {
        rect.center().x - icon_g / 2.0
    } else {
        rect.left() + thema::SIZE_CONTROL_PADDING
    };
    if let Some(bild) = icon.and_then(|i| stil::icon(i, icon_g, iconfarbe)) {
        bild.paint_at(
            ui,
            egui::Rect::from_min_size(
                egui::pos2(x, rect.center().y - icon_g / 2.0),
                egui::Vec2::splat(icon_g),
            ),
        );
        x += icon_g + thema::SPACE_2;
    }
    if !text.is_empty() {
        let galerie = ui
            .painter()
            .layout_no_wrap(text.to_string(), schrift, schriftfarbe);
        ui.painter().galley(
            egui::pos2(x, rect.center().y - galerie.size().y / 2.0),
            galerie,
            schriftfarbe,
        );
    }
    let name = text.to_string();
    antwort.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, aktiv, &name));
    if aktiv {
        antwort.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        antwort.on_hover_cursor(egui::CursorIcon::NotAllowed)
    }
}

/// Ein Icon-Knopf ohne Rahmen; `name` ist Hinweis und zugänglicher Name.
pub(crate) fn icon_knopf(ui: &mut egui::Ui, f: &Farben, icon: &str, name: &str) -> egui::Response {
    let antwort =
        knopf_zeichnen(ui, f, "", Some(icon), "borderless", true, false).on_hover_text(name);
    let name = name.to_string();
    antwort.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    antwort
}

/// Ein Reiter: Text, darunter der Akzentbalken, wenn gewählt.
pub(crate) fn reiter_knopf(
    ui: &mut egui::Ui,
    f: &Farben,
    text: &str,
    icon: Option<&str>,
    aktiv: bool,
) -> egui::Response {
    let schrift = stil::schrift(thema::FONT_SIZE_MD, aktiv);
    let galerie = ui
        .painter()
        .layout_no_wrap(text.to_string(), schrift.clone(), f.text_default);
    let mit_icon = icon.and_then(stil::icon_svg).is_some();
    let icon_g = thema::FONT_SIZE_MD;
    let breite = galerie.size().x
        + thema::SPACE_3 * 2.0
        + if mit_icon {
            icon_g + thema::SPACE_2
        } else {
            0.0
        };
    let (rect, antwort) =
        ui.allocate_exact_size(egui::vec2(breite, thema::SIZE_CONTROL_LG), Sense::click());
    let farbe = if aktiv || antwort.hovered() {
        f.text_default
    } else {
        f.text_muted
    };
    if antwort.hovered() && !aktiv {
        ui.painter().rect_filled(rect, 0.0, f.bg_hover);
    }
    let mut x = rect.left() + thema::SPACE_3;
    if let Some(bild) =
        icon.and_then(|i| stil::icon(i, icon_g, if aktiv { f.accent_default } else { farbe }))
    {
        bild.paint_at(
            ui,
            egui::Rect::from_min_size(
                egui::pos2(x, rect.center().y - icon_g / 2.0),
                egui::Vec2::splat(icon_g),
            ),
        );
        x += icon_g + thema::SPACE_2;
    }
    let galerie = ui
        .painter()
        .layout_no_wrap(text.to_string(), schrift, farbe);
    ui.painter().galley(
        egui::pos2(x, rect.center().y - galerie.size().y / 2.0),
        galerie,
        farbe,
    );
    if aktiv {
        let balken = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.bottom() - thema::SIZE_AKZENTBALKEN),
            rect.max,
        );
        ui.painter().rect_filled(balken, 0.0, f.accent_default);
    }
    if antwort.has_focus() {
        ui.painter().rect_stroke(
            rect,
            0.0,
            Stroke::new(thema::SIZE_FOCUS, f.focus_ring),
            egui::StrokeKind::Inside,
        );
    }
    let name = text.to_string();
    antwort.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, aktiv, &name));
    antwort.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Rahmen eines Eingabefelds (Fläche, Rand, Fokus, Fehler). Einzeilige
/// Felder haben genau die Höhe eines Bedienelements.
fn feldrahmen(
    ui: &mut egui::Ui,
    f: &Farben,
    fokus: bool,
    fehler: bool,
    mehrzeilig: bool,
    inhalt: impl FnOnce(&mut egui::Ui) -> egui::Response,
) -> egui::Response {
    let rand = if fehler {
        f.status_error
    } else if fokus {
        f.accent_default
    } else {
        f.border_subtle
    };
    let senkrecht = if mehrzeilig { thema::SPACE_2 } else { 0.0 };
    egui::Frame::new()
        .fill(f.bg_input)
        .stroke(Stroke::new(thema::SIZE_BORDER, rand))
        .inner_margin(egui::Margin::symmetric(
            thema::SPACE_2 as i8,
            senkrecht as i8,
        ))
        .show(ui, |ui| {
            ui.spacing_mut().interact_size.y = thema::SIZE_CONTROL_MD - thema::SIZE_BORDER * 2.0;
            inhalt(ui)
        })
        .inner
}

/// Beschriftung über einem Feld.
fn beschriftung(ui: &mut egui::Ui, f: &Farben, text: &str) -> Option<egui::Id> {
    (!text.is_empty()).then(|| {
        ui.label(
            RichText::new(text)
                .size(thema::FONT_SIZE_SM)
                .color(f.text_muted),
        )
        .id
    })
}

impl Zeichner<'_> {
    /// Breite eines Felds: `sm`, `md`, `lg`, `full`; Vorgabe `lg` (höchstens
    /// so breit wie die Felder im Quiver-Fenster).
    fn feldbreite(&self, ui: &egui::Ui, b: &Baustein, bereich: &str) -> f32 {
        let platz = ui.available_width().max(0.0);
        match self
            .wort(
                b,
                "width",
                bereich,
                if b.eigenschaft("weight").is_some() {
                    "full"
                } else {
                    "lg"
                },
            )
            .as_str()
        {
            "sm" => (thema::SPACE_8 * 3.0).min(platz),
            "md" => (thema::SPACE_8 * 5.0).min(platz),
            "full" => platz,
            _ => quiver_oberflaeche::bausteine::FELDBREITE_MAX.min(platz),
        }
    }

    pub(super) fn knopf(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let variante = self.wort(b, "variant", lage.bereich, "default");
        let aktiv =
            self.erfuellt(b, lage.bereich) && !a2ui::wahr(&self.wert(b, "disabled", lage.bereich));
        let gewaehlt = a2ui::wahr(&self.wert(b, "selected", lage.bereich));
        let kind = b
            .kind()
            .and_then(|k| self.oberflaeche.bausteine.get(k))
            .cloned();
        let beschriftung = match (b.eigenschaft("label"), &kind) {
            (Some(_), _) => Some(self.text_von(b, "label", lage.bereich)),
            (None, Some(k)) if k.art == "Text" => Some(self.text_von(k, "text", lage.bereich)),
            _ => None,
        };
        let geklickt = match beschriftung {
            Some(text) => {
                let icon = self.text_von(b, "icon", lage.bereich);
                let icon = (!icon.is_empty()).then_some(icon.as_str());
                knopf_zeichnen(ui, f, &text, icon, &variante, aktiv, gewaehlt).clicked()
            }
            None if kind.is_none() => {
                let icon = self.text_von(b, "icon", lage.bereich);
                let name = self.text_von(b, "tooltip", lage.bereich);
                knopf_zeichnen(ui, f, "", Some(&icon), &variante, aktiv, gewaehlt)
                    .on_hover_text(name)
                    .clicked()
            }
            // Mit beliebigem Kind: eine klickbare Fläche (Listenzeile).
            None => {
                let id = ui.scope_id().with("flaeche");
                let schwebt = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
                let fuellung = if gewaehlt {
                    f.bg_selected
                } else if schwebt {
                    f.bg_hover
                } else {
                    egui::Color32::TRANSPARENT
                };
                let rahmen = egui::Frame::new()
                    .fill(fuellung)
                    .inner_margin(egui::Margin::symmetric(
                        thema::SPACE_3 as i8,
                        thema::SPACE_2 as i8,
                    ))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width().max(0.0));
                        if let Some(k) = &kind {
                            self.baustein(ui, &k.id, lage.kompakt());
                        }
                    })
                    .response;
                if gewaehlt {
                    let r = rahmen.rect;
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(
                            r.min,
                            egui::vec2(thema::SIZE_AKZENTBALKEN, r.height()),
                        ),
                        0.0,
                        f.accent_default,
                    );
                }
                let antwort = ui.interact(rahmen.rect, id, Sense::click());
                if antwort.has_focus() {
                    ui.painter().rect_stroke(
                        rahmen.rect,
                        0.0,
                        Stroke::new(thema::SIZE_FOCUS, f.focus_ring),
                        egui::StrokeKind::Inside,
                    );
                }
                let name = kind
                    .as_ref()
                    .map(|k| self.name_aus_texten(&k.id, lage.bereich, 0))
                    .unwrap_or_default();
                antwort.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Button, aktiv, gewaehlt, &name)
                });
                antwort
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
            }
        };
        if geklickt && aktiv {
            self.ausloesen(b, lage.bereich);
        }
    }

    pub(super) fn eingabe(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let Some(pfad) = self.bindung(b, "value", lage.bereich) else {
            return;
        };
        let titel = self.text_von(b, "label", lage.bereich);
        let platzhalter = self.text_von(b, "placeholder", lage.bereich);
        let variante = self.wort(b, "variant", lage.bereich, "shortText");
        let icon = self.text_von(b, "icon", lage.bereich);
        let breite = self.feldbreite(ui, b, lage.bereich);
        let mut wert = a2ui::als_text(a2ui::holen(self.daten, &pfad));
        let fehler = !wert.is_empty() && !self.erfuellt(b, lage.bereich);
        let fehlertext = self.text_von(b, "errorText", lage.bereich);
        let lang = variante == "longText";
        let id = ui.scope_id().with("feld");
        let fokus = ui.memory(|m| m.has_focus(id));
        let antwort = ui
            .vertical(|ui| {
                ui.spacing_mut().item_spacing.y = thema::SPACE_1;
                ui.set_max_width(breite.max(0.0));
                let titel_id = beschriftung(ui, f, &titel);
                let antwort = feldrahmen(ui, f, fokus, fehler, lang, |ui| {
                    ui.set_width(
                        (breite - thema::SPACE_2 * 2.0 - thema::SIZE_BORDER * 2.0).max(0.0),
                    );
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = thema::SPACE_2;
                        if let Some(bild) = stil::icon(&icon, thema::FONT_SIZE_LG, f.text_muted) {
                            ui.add(bild);
                        }
                        let feld = if lang {
                            egui::TextEdit::multiline(&mut wert).desired_rows(8)
                        } else {
                            egui::TextEdit::singleline(&mut wert)
                                .password(variante == "obscured")
                                .align(egui::Align2::LEFT_CENTER)
                                .min_size(egui::vec2(
                                    0.0,
                                    thema::SIZE_CONTROL_MD - thema::SIZE_BORDER * 2.0,
                                ))
                        };
                        ui.add(
                            feld.id(id)
                                .frame(egui::Frame::NONE)
                                .margin(egui::Margin::ZERO)
                                .hint_text(RichText::new(&platzhalter).color(f.text_faint))
                                .desired_width(f32::INFINITY),
                        )
                    })
                    .inner
                });
                let antwort = match titel_id {
                    Some(id) => antwort.labelled_by(id),
                    None => antwort,
                };
                if fehler && !fehlertext.is_empty() {
                    ui.label(
                        RichText::new(&fehlertext)
                            .size(thema::FONT_SIZE_SM)
                            .color(f.status_error),
                    );
                }
                antwort
            })
            .inner;
        if antwort.changed() {
            let neu = if variante == "number" {
                a2ui::zahl(&Value::String(wert.clone()))
                    .and_then(serde_json::Number::from_f64)
                    .map_or(Value::String(wert), Value::Number)
            } else {
                Value::String(wert)
            };
            a2ui::setzen(self.daten, &pfad, neu);
        }
        if !lang && antwort.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.ausloesen(b, lage.bereich);
        }
    }

    pub(super) fn haken(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let Some(pfad) = self.bindung(b, "value", lage.bereich) else {
            return;
        };
        let an = a2ui::wahr(a2ui::holen(self.daten, &pfad));
        let titel = self.text_von(b, "label", lage.bereich);
        let schalter = self.wort(b, "variant", lage.bereich, "checkbox") == "switch";
        let galerie = ui.painter().layout_no_wrap(
            titel.clone(),
            stil::schrift(thema::FONT_SIZE_MD, false),
            f.text_default,
        );
        let feld = if schalter {
            egui::vec2(
                thema::SPACE_6 + thema::SPACE_1,
                thema::SPACE_4 + thema::SPACE_1,
            )
        } else {
            egui::Vec2::splat(thema::SPACE_4)
        };
        let groesse = egui::vec2(
            feld.x + thema::SPACE_2 + galerie.size().x,
            thema::SIZE_CONTROL_MD,
        );
        let (rect, antwort) = ui.allocate_exact_size(groesse, Sense::click());
        let kasten = egui::Rect::from_min_size(
            egui::pos2(rect.left(), rect.center().y - feld.y / 2.0),
            feld,
        );
        let p = ui.painter();
        let rand = if antwort.hovered() {
            f.accent_default
        } else {
            f.border_strong
        };
        if schalter {
            p.rect_filled(
                kasten,
                0.0,
                if an { f.accent_default } else { f.bg_selected },
            );
            p.rect_stroke(
                kasten,
                0.0,
                Stroke::new(thema::SIZE_BORDER, if an { f.accent_default } else { rand }),
                egui::StrokeKind::Inside,
            );
            let knopf = feld.y - thema::SPACE_1 * 2.0 + thema::SIZE_BORDER * 2.0;
            let x = if an {
                kasten.right() - thema::SPACE_1 + thema::SIZE_BORDER - knopf
            } else {
                kasten.left() + thema::SPACE_1 - thema::SIZE_BORDER
            };
            let k = egui::Rect::from_min_size(
                egui::pos2(x, kasten.center().y - knopf / 2.0),
                egui::Vec2::splat(knopf),
            );
            p.rect_filled(k, 0.0, if an { f.text_on_accent } else { f.text_muted });
        } else {
            p.rect_filled(kasten, 0.0, if an { f.accent_default } else { f.bg_input });
            p.rect_stroke(
                kasten,
                0.0,
                Stroke::new(thema::SIZE_BORDER, if an { f.accent_default } else { rand }),
                egui::StrokeKind::Inside,
            );
            if an {
                if let Some(bild) = stil::icon("check", feld.x - thema::SPACE_1, f.text_on_accent) {
                    bild.paint_at(ui, kasten.shrink(thema::SPACE_1 / 2.0));
                }
            }
        }
        ui.painter().galley(
            egui::pos2(
                kasten.right() + thema::SPACE_2,
                rect.center().y - galerie.size().y / 2.0,
            ),
            galerie,
            f.text_default,
        );
        if antwort.has_focus() {
            ui.painter().rect_stroke(
                kasten,
                0.0,
                Stroke::new(thema::SIZE_FOCUS, f.focus_ring),
                egui::StrokeKind::Outside,
            );
        }
        antwort.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, an, &titel));
        if antwort
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            a2ui::setzen(self.daten, &pfad, Value::Bool(!an));
            self.ausloesen(b, lage.bereich);
        }
    }

    pub(super) fn aktionsmenue(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let bereich = lage.bereich;
        let kinder: Vec<_> = b
            .kinder()
            .iter()
            .filter_map(|id| self.oberflaeche.bausteine.get(id))
            .filter(|k| {
                k.art == "Button"
                    && (k.eigenschaft("visible").is_none()
                        || a2ui::wahr(&self.wert(k, "visible", bereich)))
            })
            .cloned()
            .collect();
        let titel = self.text_von(b, "label", bereich);
        let knopf = ui
            .add_enabled(!kinder.is_empty(), egui::Button::new(titel).truncate())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let popup = egui::Popup::menu(&knopf);
        if popup.is_open() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            knopf.request_focus();
        }
        popup.show(|ui| {
            let mut zeilen = Vec::new();
            for kind in &kinder {
                let aktiv = self.erfuellt(kind, bereich)
                    && !a2ui::wahr(&self.wert(kind, "disabled", bereich));
                let text = self.text_von(kind, "label", bereich);
                let zeile = ui
                    .add_enabled(aktiv, egui::Button::new(&text).truncate())
                    .on_hover_text(text);
                if !aktiv {
                    continue;
                }
                let zeile = zeile.on_hover_cursor(egui::CursorIcon::PointingHand);
                if zeile.clicked() {
                    self.ausloesen(kind, bereich);
                    ui.close();
                    knopf.request_focus();
                    return;
                }
                if zeile.has_focus() {
                    ui.memory_mut(|m| {
                        m.set_focus_lock_filter(
                            zeile.id,
                            egui::EventFilter {
                                vertical_arrows: true,
                                ..Default::default()
                            },
                        )
                    });
                }
                zeilen.push(zeile);
            }
            if zeilen.is_empty() {
                return;
            }
            let n = zeilen.len();
            let index = zeilen
                .iter()
                .position(egui::Response::has_focus)
                .unwrap_or(0);
            let richtung = ui.input_mut(|i| {
                if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown) {
                    1
                } else if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp) {
                    n - 1
                } else {
                    0
                }
            });
            if knopf.clicked() || richtung != 0 {
                zeilen[(index + richtung) % n].request_focus();
            }
        });
    }

    pub(super) fn auswahl(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let Some(pfad) = self.bindung(b, "value", lage.bereich) else {
            return;
        };
        let optionen: Vec<(String, Value)> = match self.wert(b, "options", lage.bereich) {
            Value::Array(liste) => liste
                .iter()
                .map(|o| match o {
                    Value::Object(m) => (
                        a2ui::als_text(&a2ui::aufloesen(
                            m.get("label").unwrap_or(&Value::Null),
                            self.daten,
                            lage.bereich,
                        )),
                        m.get("value").cloned().unwrap_or(Value::Null),
                    ),
                    anderes => (a2ui::als_text(anderes), anderes.clone()),
                })
                .collect(),
            _ => Vec::new(),
        };
        let mehrfach =
            self.wort(b, "variant", lage.bereich, "mutuallyExclusive") == "multipleSelection";
        let jetzt = a2ui::holen(self.daten, &pfad).clone();
        let gewaehlt = |w: &Value| match &jetzt {
            Value::Array(l) => l.contains(w),
            anderes => anderes == w,
        };
        let vorgabe = if mehrfach {
            "chips"
        } else if optionen.len() <= 4 {
            "segmented"
        } else {
            "dropdown"
        };
        let darstellung = self.wort(b, "display", lage.bereich, vorgabe);
        let titel = self.text_von(b, "label", lage.bereich);
        let mut neu: Option<Value> = None;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = thema::SPACE_1;
            let titel_id = beschriftung(ui, f, &titel);
            match darstellung.as_str() {
                "dropdown" | "combobox" => {
                    let suche = darstellung == "combobox";
                    let zustand = Self::ui_pfad(
                        b,
                        &format!("search/{}", pfad.replace('~', "~0").replace('/', "~1")),
                    );
                    let bisher = a2ui::holen(self.daten, &zustand);
                    let offen = suche && bisher.is_object();
                    let mut frage = bisher["query"].as_str().unwrap_or_default().to_owned();
                    let mut index = bisher["index"].as_u64().unwrap_or(0) as usize;
                    let anzeige = optionen
                        .iter()
                        .find(|(_, w)| gewaehlt(w))
                        .map(|(l, _)| l.clone())
                        .unwrap_or_default();
                    let popup = egui::ComboBox::from_id_salt(ui.scope_id().with("auswahl"))
                        .selected_text(anzeige)
                        .truncate()
                        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                        .width(
                            self.feldbreite(ui, b, lage.bereich)
                                .min(thema::SPACE_8 * 5.0),
                        )
                        .show_ui(ui, |ui| {
                            let mut enter = false;
                            let mut bewegt = false;
                            if suche {
                                let feld = ui.add(
                                    egui::TextEdit::singleline(&mut frage)
                                        .hint_text("Suchen …")
                                        .desired_width(ui.available_width()),
                                );
                                if !offen {
                                    feld.request_focus();
                                }
                                if let Some(id) = titel_id {
                                    feld.clone().labelled_by(id);
                                }
                                if feld.changed() {
                                    index = 0;
                                }
                                if feld.has_focus() || feld.lost_focus() {
                                    ui.input(|i| {
                                        enter = i.key_pressed(egui::Key::Enter);
                                        if i.key_pressed(egui::Key::ArrowDown) {
                                            index = index.saturating_add(1);
                                            bewegt = true;
                                        } else if i.key_pressed(egui::Key::ArrowUp) {
                                            index = index.saturating_sub(1);
                                            bewegt = true;
                                        }
                                    });
                                }
                            }
                            let treffer = a2ui::auswahl_treffer(&optionen, &frage);
                            index = index.min(treffer.len().saturating_sub(1));
                            if treffer.is_empty() {
                                ui.label("Keine Treffer");
                            }
                            for (i, (label, w)) in treffer.into_iter().enumerate() {
                                let aktiv = suche && i == index;
                                let zeile = ui
                                    .selectable_label(
                                        if suche { aktiv } else { gewaehlt(w) },
                                        label,
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                if aktiv && bewegt {
                                    zeile.scroll_to_me(None);
                                }
                                if zeile.clicked() || (aktiv && enter) {
                                    neu = Some(w.clone());
                                    ui.close();
                                }
                            }
                        });
                    let antwort = popup
                        .response
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if suche {
                        if popup.inner.is_some()
                            && neu.is_none()
                            && !ui.input(|i| i.key_pressed(egui::Key::Escape))
                        {
                            a2ui::setzen(
                                self.daten,
                                &zustand,
                                serde_json::json!({"query": frage, "index": index}),
                            );
                        } else if offen {
                            a2ui::setzen(self.daten, &zustand, Value::Null);
                            if neu.is_some() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                                antwort.request_focus();
                            }
                        }
                    }
                    if let Some(id) = titel_id {
                        antwort.labelled_by(id);
                    }
                }
                "radio" => {
                    for (label, w) in &optionen {
                        if radio(ui, f, label, gewaehlt(w)).clicked() {
                            neu = Some(w.clone());
                        }
                    }
                }
                "chips" => {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(thema::SPACE_1, thema::SPACE_1);
                        for (label, w) in &optionen {
                            let an = gewaehlt(w);
                            let icon = if an && mehrfach { "check" } else { "" };
                            if super::anzeige::chip_zeichnen(
                                ui,
                                f,
                                label,
                                icon,
                                f.accent_default,
                                "outline",
                                an,
                                true,
                            )
                            .clicked()
                            {
                                neu = Some(w.clone());
                            }
                        }
                    });
                }
                _ => {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        for (label, w) in &optionen {
                            if knopf_zeichnen(ui, f, label, None, "default", true, gewaehlt(w))
                                .clicked()
                            {
                                neu = Some(w.clone());
                            }
                        }
                    });
                }
            }
        });
        if let Some(w) = neu {
            let wert = if mehrfach {
                let mut liste = jetzt.as_array().cloned().unwrap_or_default();
                if let Some(i) = liste.iter().position(|x| x == &w) {
                    liste.remove(i);
                } else {
                    liste.push(w);
                }
                Value::Array(liste)
            } else if jetzt.is_array() {
                Value::Array(vec![w])
            } else {
                w
            };
            a2ui::setzen(self.daten, &pfad, wert);
            self.ausloesen(b, lage.bereich);
        }
    }

    pub(super) fn regler(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let Some(pfad) = self.bindung(b, "value", lage.bereich) else {
            return;
        };
        let min = a2ui::zahl(&self.wert(b, "min", lage.bereich)).unwrap_or(0.0);
        let max = a2ui::zahl(&self.wert(b, "max", lage.bereich))
            .unwrap_or(100.0)
            .max(min);
        let schritt = a2ui::zahl(&self.wert(b, "step", lage.bereich)).unwrap_or(0.0);
        let mut wert = a2ui::zahl(a2ui::holen(self.daten, &pfad))
            .unwrap_or(min)
            .clamp(min, max);
        let titel = self.text_von(b, "label", lage.bereich);
        let breite = self.feldbreite(ui, b, lage.bereich);
        let antwort = ui
            .vertical(|ui| {
                ui.spacing_mut().item_spacing.y = thema::SPACE_1;
                ui.set_max_width(breite.max(0.0));
                ui.horizontal(|ui| {
                    let _ = beschriftung(ui, f, &titel);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(a2ui::zahl_formatieren(
                                &Value::from(wert),
                                None,
                                "decimal",
                                "EUR",
                            ))
                            .size(thema::FONT_SIZE_SM)
                            .color(f.text_default),
                        );
                    });
                });
                regler_zeichnen(ui, f, &mut wert, min, max, schritt, breite, &titel)
            })
            .inner;
        if antwort.changed() {
            let neu = serde_json::Number::from_f64(wert).map_or(Value::Null, Value::Number);
            a2ui::setzen(self.daten, &pfad, neu);
        }
        if antwort.drag_stopped() || (antwort.changed() && !antwort.dragged()) {
            self.ausloesen(b, lage.bereich);
        }
    }

    pub(super) fn datum(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let Some(pfad) = self.bindung(b, "value", lage.bereich) else {
            return;
        };
        let mit_datum = self.wert(b, "enableDate", lage.bereich) != Value::Bool(false);
        let mit_zeit = self.wert(b, "enableTime", lage.bereich) == Value::Bool(true);
        let titel = self.text_von(b, "label", lage.bereich);
        let iso = a2ui::als_text(a2ui::holen(self.daten, &pfad));
        let (tag, zeit) = kalender::zerlegen(&iso);
        let offen_pfad = Self::ui_pfad(b, "open");
        let offen = a2ui::wahr(a2ui::holen(self.daten, &offen_pfad));
        let monat_pfad = Self::ui_pfad(b, "month");
        let mut neu_tag = None;
        let mut neu_zeit = None;
        let mut umschalten = false;
        let mut monat = a2ui::als_text(a2ui::holen(self.daten, &monat_pfad));
        if monat.is_empty() {
            monat = tag
                .map(|(j, m, _)| format!("{j:04}-{m:02}"))
                .unwrap_or_else(|| {
                    let (j, m, _) = kalender::heute();
                    format!("{j:04}-{m:02}")
                });
        }
        let feld = ui
            .vertical(|ui| {
                ui.spacing_mut().item_spacing.y = thema::SPACE_1;
                let _ = beschriftung(ui, f, &titel);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = thema::SPACE_2;
                    if mit_datum {
                        let text = tag
                            .map(|(j, m, t)| format!("{t:02}.{m:02}.{j:04}"))
                            .unwrap_or_else(|| "Datum wählen".into());
                        let farbe = if tag.is_some() {
                            "default"
                        } else {
                            "borderless"
                        };
                        if knopf_zeichnen(ui, f, &text, Some("calendar"), farbe, true, offen)
                            .clicked()
                        {
                            umschalten = true;
                        }
                    }
                    if mit_zeit {
                        let mut z = zeit.clone().unwrap_or_default();
                        let fehler = !z.is_empty() && kalender::zeit_pruefen(&z).is_none();
                        let id = ui.scope_id().with("zeit");
                        let fokus = ui.memory(|m| m.has_focus(id));
                        let antwort = feldrahmen(ui, f, fokus, fehler, false, |ui| {
                            ui.set_width(thema::SPACE_7 + thema::SPACE_2);
                            ui.add(
                                egui::TextEdit::singleline(&mut z)
                                    .id(id)
                                    .frame(egui::Frame::NONE)
                                    .margin(egui::Margin::ZERO)
                                    .hint_text("08:00")
                                    .desired_width(f32::INFINITY),
                            )
                        });
                        if antwort.changed() {
                            if let Some(gut) = kalender::zeit_pruefen(&z) {
                                neu_zeit = Some(gut);
                            }
                        }
                    }
                });
            })
            .response;
        if umschalten {
            a2ui::setzen(self.daten, &offen_pfad, Value::Bool(!offen));
        }
        if offen && mit_datum {
            let bereich = egui::Area::new(ui.scope_id().with("kalender"))
                .order(egui::Order::Foreground)
                .fixed_pos(feld.rect.left_bottom() + egui::vec2(0.0, thema::SPACE_1))
                .show(ui.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(f.bg_raised)
                        .stroke(Stroke::new(thema::SIZE_BORDER, f.border_strong))
                        .inner_margin(egui::Margin::same(thema::SPACE_3 as i8))
                        .show(ui, |ui| kalender::zeichnen(ui, f, &mut monat, tag))
                        .inner
                });
            if let Some(gewaehlt) = bereich.inner {
                neu_tag = Some(gewaehlt);
            }
            a2ui::setzen(self.daten, &monat_pfad, Value::String(monat));
            let draussen = ui.input(|i| i.pointer.any_click())
                && !bereich.response.contains_pointer()
                && !feld.contains_pointer();
            if neu_tag.is_some() || draussen || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                a2ui::setzen(self.daten, &offen_pfad, Value::Bool(false));
            }
        }
        if neu_tag.is_some() || neu_zeit.is_some() {
            let tag = neu_tag.or(tag);
            let zeit = neu_zeit.or(zeit);
            let wert = match (mit_datum, tag, zeit) {
                (true, Some((j, m, t)), Some(z)) if mit_zeit => format!("{j:04}-{m:02}-{t:02}T{z}"),
                (true, Some((j, m, t)), _) => format!("{j:04}-{m:02}-{t:02}"),
                (false, _, Some(z)) => z,
                _ => iso.clone(),
            };
            a2ui::setzen(self.daten, &pfad, Value::String(wert));
            self.ausloesen(b, lage.bereich);
        }
    }
}

/// Ein Regler: schmale Spur, Akzent bis zum Wert, eckiger Griff.
/// Mit Pfeiltasten bedienbar, wenn er den Fokus hat.
#[allow(clippy::too_many_arguments)]
fn regler_zeichnen(
    ui: &mut egui::Ui,
    f: &Farben,
    wert: &mut f64,
    min: f64,
    max: f64,
    schritt: f64,
    breite: f32,
    name: &str,
) -> egui::Response {
    let griff = thema::SPACE_4;
    let (rect, mut antwort) = ui.allocate_exact_size(
        egui::vec2(breite, thema::SIZE_CONTROL_SM),
        Sense::click_and_drag(),
    );
    let spur = egui::Rect::from_center_size(
        rect.center(),
        egui::vec2(rect.width() - griff, thema::SPACE_1),
    );
    let spanne = (max - min).max(f64::EPSILON);
    let runden = |w: f64| {
        let w = w.clamp(min, max);
        if schritt > 0.0 {
            (min + ((w - min) / schritt).round() * schritt).clamp(min, max)
        } else {
            w
        }
    };
    let alt = *wert;
    if let Some(p) = antwort.interact_pointer_pos() {
        let anteil = ((p.x - spur.left()) / spur.width()).clamp(0.0, 1.0) as f64;
        *wert = runden(min + anteil * spanne);
    }
    if antwort.has_focus() {
        let tritt = if schritt > 0.0 {
            schritt
        } else {
            spanne / 100.0
        };
        ui.input(|i| {
            if i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowUp) {
                *wert = runden(*wert + tritt);
            }
            if i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowDown) {
                *wert = runden(*wert - tritt);
            }
        });
    }
    if *wert != alt {
        antwort.mark_changed();
    }
    let x = spur.left() + ((*wert - min) / spanne) as f32 * spur.width();
    let p = ui.painter();
    p.rect_filled(spur, 0.0, f.bg_selected);
    p.rect_filled(
        egui::Rect::from_min_max(spur.min, egui::pos2(x, spur.bottom())),
        0.0,
        f.accent_default,
    );
    let g = egui::Rect::from_center_size(egui::pos2(x, rect.center().y), egui::Vec2::splat(griff));
    let aktiv = antwort.hovered() || antwort.dragged();
    p.rect_filled(
        g,
        0.0,
        if aktiv {
            f.accent_hover
        } else {
            f.accent_default
        },
    );
    p.rect_stroke(
        g,
        0.0,
        Stroke::new(thema::SIZE_BORDER * 2.0, f.bg_panel),
        egui::StrokeKind::Inside,
    );
    if antwort.has_focus() {
        p.rect_stroke(
            g,
            0.0,
            Stroke::new(thema::SIZE_FOCUS, f.focus_ring),
            egui::StrokeKind::Outside,
        );
    }
    let name = name.to_string();
    let wert_jetzt = *wert;
    antwort.widget_info(|| egui::WidgetInfo::slider(true, wert_jetzt, &name));
    antwort.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Ein Auswahlpunkt (rund, damit er sich vom Haken unterscheidet).
fn radio(ui: &mut egui::Ui, f: &Farben, text: &str, an: bool) -> egui::Response {
    let galerie = ui.painter().layout_no_wrap(
        text.to_string(),
        stil::schrift(thema::FONT_SIZE_MD, false),
        f.text_default,
    );
    let feld = thema::SPACE_4;
    let (rect, antwort) = ui.allocate_exact_size(
        egui::vec2(
            feld + thema::SPACE_2 + galerie.size().x,
            thema::SIZE_CONTROL_SM,
        ),
        Sense::click(),
    );
    let kasten = egui::Rect::from_min_size(
        egui::pos2(rect.left(), rect.center().y - feld / 2.0),
        egui::Vec2::splat(feld),
    );
    let rand = if an || antwort.hovered() {
        f.accent_default
    } else {
        f.border_strong
    };
    // Rund, damit eine Auswahl nie wie ein Haken aussieht.
    let r = feld / 2.0;
    ui.painter().circle(
        kasten.center(),
        r - thema::SIZE_BORDER / 2.0,
        f.bg_input,
        Stroke::new(thema::SIZE_BORDER, rand),
    );
    if an {
        ui.painter()
            .circle_filled(kasten.center(), r - thema::SPACE_1, f.accent_default);
    }
    ui.painter().galley(
        egui::pos2(
            kasten.right() + thema::SPACE_2,
            rect.center().y - galerie.size().y / 2.0,
        ),
        galerie,
        f.text_default,
    );
    let name = text.to_string();
    antwort.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, an, &name));
    antwort.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Kalender ohne Abhängigkeit: Tage seit 1970 nach Howard Hinnant.
pub(crate) mod kalender {
    use super::*;

    pub type Tag = (i32, u32, u32);

    pub fn tage(j: i32, m: u32, t: u32) -> i64 {
        let j = if m <= 2 { j - 1 } else { j } as i64;
        let ara = j.div_euclid(400);
        let jda = j - ara * 400;
        let m = m as i64;
        let tdj = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + t as i64 - 1;
        let tda = jda * 365 + jda / 4 - jda / 100 + tdj;
        ara * 146097 + tda - 719468
    }

    pub fn aus_tagen(z: i64) -> Tag {
        let z = z + 719468;
        let ara = z.div_euclid(146097);
        let tda = z - ara * 146097;
        let jda = (tda - tda / 1460 + tda / 36524 - tda / 146096) / 365;
        let tdj = tda - (365 * jda + jda / 4 - jda / 100);
        let mp = (5 * tdj + 2) / 153;
        let t = (tdj - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let j = (jda + ara * 400 + if m <= 2 { 1 } else { 0 }) as i32;
        (j, m, t)
    }

    /// Wochentag, 0 = Montag.
    pub fn wochentag(j: i32, m: u32, t: u32) -> u32 {
        (tage(j, m, t) + 3).rem_euclid(7) as u32
    }

    pub fn monatslaenge(j: i32, m: u32) -> u32 {
        let (nj, nm) = if m == 12 { (j + 1, 1) } else { (j, m + 1) };
        (tage(nj, nm, 1) - tage(j, m, 1)) as u32
    }

    pub fn heute() -> Tag {
        let sekunden = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        aus_tagen(sekunden.div_euclid(86_400))
    }

    /// `2026-12-13T08:58` → Tag und Zeit; Teile, die fehlen, sind `None`.
    pub fn zerlegen(iso: &str) -> (Option<Tag>, Option<String>) {
        let (datum, zeit) = match iso.split_once(['T', ' ']) {
            Some((d, z)) => (d, Some(z)),
            None if iso.contains(':') => ("", Some(iso)),
            None => (iso, None),
        };
        let teile: Vec<&str> = datum.split('-').collect();
        let tag = (teile.len() == 3)
            .then(|| {
                Some((
                    teile[0].parse().ok()?,
                    teile[1].parse().ok()?,
                    teile[2].parse().ok()?,
                ))
            })
            .flatten()
            .filter(|(j, m, t): &Tag| {
                (1..=12).contains(m) && *t >= 1 && *t <= monatslaenge(*j, *m)
            });
        (tag, zeit.and_then(zeit_pruefen))
    }

    /// `8:5` → `08:05`; Ungültiges ist `None`.
    pub fn zeit_pruefen(z: &str) -> Option<String> {
        let (h, m) = z.trim().split_once(':')?;
        let h: u32 = h.parse().ok()?;
        let m: u32 = m.get(..2.min(m.len()))?.parse().ok()?;
        (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
    }

    /// Ein Monatsblatt. `monat` ist `JJJJ-MM` und wird beim Blättern
    /// geändert. Liefert den angeklickten Tag.
    pub fn zeichnen(
        ui: &mut egui::Ui,
        f: &Farben,
        monat: &mut String,
        gewaehlt: Option<Tag>,
    ) -> Option<Tag> {
        let (mut j, mut m) = monat
            .split_once('-')
            .and_then(|(j, m)| Some((j.parse::<i32>().ok()?, m.parse::<u32>().ok()?)))
            .filter(|(_, m)| (1..=12).contains(m))
            .unwrap_or_else(|| {
                let (j, m, _) = heute();
                (j, m)
            });
        const MONATE: [&str; 12] = [
            "Januar",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ];
        let zelle = thema::SIZE_CONTROL_MD;
        let mut ergebnis = None;
        ui.horizontal(|ui| {
            if icon_knopf(ui, f, "chevron-left", "Voriger Monat").clicked() {
                (j, m) = if m == 1 { (j - 1, 12) } else { (j, m - 1) };
            }
            ui.add_sized(
                egui::vec2(zelle * 5.0, zelle),
                egui::Label::new(
                    RichText::new(format!("{} {j}", MONATE[(m - 1) as usize]))
                        .font(stil::schrift(thema::FONT_SIZE_MD, true))
                        .color(f.text_default),
                ),
            );
            if icon_knopf(ui, f, "chevron-right", "Nächster Monat").clicked() {
                (j, m) = if m == 12 { (j + 1, 1) } else { (j, m + 1) };
            }
        });
        let heute = heute();
        egui::Grid::new("kalender")
            .spacing(egui::Vec2::ZERO)
            .show(ui, |ui| {
                for name in ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"] {
                    ui.add_sized(
                        egui::vec2(zelle, zelle * 0.8),
                        egui::Label::new(
                            RichText::new(name)
                                .size(thema::FONT_SIZE_XS)
                                .color(f.text_muted),
                        ),
                    );
                }
                ui.end_row();
                let erster = wochentag(j, m, 1);
                let laenge = monatslaenge(j, m);
                for i in 0..42 {
                    let t = i as i64 - erster as i64 + 1;
                    if t >= 1 && t <= laenge as i64 {
                        let tag = (j, m, t as u32);
                        let an = gewaehlt == Some(tag);
                        let (rect, antwort) =
                            ui.allocate_exact_size(egui::Vec2::splat(zelle), Sense::click());
                        let fuellung = if an {
                            f.accent_default
                        } else if antwort.hovered() {
                            f.bg_hover
                        } else {
                            egui::Color32::TRANSPARENT
                        };
                        ui.painter().rect_filled(rect, 0.0, fuellung);
                        if tag == heute && !an {
                            ui.painter().rect_stroke(
                                rect.shrink(thema::SPACE_1 / 2.0),
                                0.0,
                                Stroke::new(thema::SIZE_BORDER, f.accent_default),
                                egui::StrokeKind::Inside,
                            );
                        }
                        let farbe = if an {
                            f.text_on_accent
                        } else if i % 7 >= 5 {
                            f.text_muted
                        } else {
                            f.text_default
                        };
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            t.to_string(),
                            stil::schrift(thema::FONT_SIZE_SM, an),
                            farbe,
                        );
                        if antwort
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            ergebnis = Some(tag);
                        }
                    } else {
                        ui.allocate_exact_size(egui::Vec2::splat(zelle), Sense::hover());
                    }
                    if i % 7 == 6 {
                        ui.end_row();
                    }
                }
            });
        *monat = format!("{j:04}-{m:02}");
        ergebnis
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn tage_hin_und_zurueck_und_wochentage() {
            assert_eq!(tage(1970, 1, 1), 0);
            assert_eq!(aus_tagen(tage(2026, 12, 13)), (2026, 12, 13));
            assert_eq!(wochentag(2026, 12, 13), 6, "13.12.2026 ist ein Sonntag");
            assert_eq!(wochentag(2024, 2, 29), 3, "29.02.2024 ist ein Donnerstag");
            assert_eq!(monatslaenge(2024, 2), 29);
            assert_eq!(monatslaenge(2026, 2), 28);
            assert_eq!(monatslaenge(2026, 12), 31);
        }

        #[test]
        fn zerlegen_und_zeiten() {
            assert_eq!(
                zerlegen("2026-12-13T08:58:00Z"),
                (Some((2026, 12, 13)), Some("08:58".into()))
            );
            assert_eq!(zerlegen("2026-02-30"), (None, None));
            assert_eq!(zerlegen("9:05"), (None, Some("09:05".into())));
            assert_eq!(zeit_pruefen("24:00"), None);
        }
    }
}
