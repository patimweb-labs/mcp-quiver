// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Anordnung: Column, Row, Grid, List, Card, Tabs, Modal, Divider.

use quiver_oberflaeche::egui::{self, Align, Layout, Stroke};
use quiver_oberflaeche::thema::{self, Farben};
use serde_json::Value;

use super::{
    raster::{self, Aufteilung},
    Lage, Zeichner,
};
use crate::a2ui::{self, Baustein};
use crate::stil;

/// Fläche eines Bereichs: `canvas`, `panel`, `raised`, `none`.
pub(crate) fn flaeche(f: &Farben, name: &str) -> egui::Color32 {
    match name {
        "panel" => f.bg_panel,
        "raised" => f.bg_raised,
        "canvas" => f.bg_canvas,
        _ => egui::Color32::TRANSPARENT,
    }
}

impl Zeichner<'_> {
    fn gewicht(&self, id: &str) -> f32 {
        self.oberflaeche
            .bausteine
            .get(id)
            .and_then(|b| b.eigenschaft("weight"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0) as f32
    }

    pub(super) fn spalte(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let vorgabe = if lage.kompakt {
            thema::SPACE_0
        } else {
            thema::SPACE_3
        };
        let luecke = stil::abstand(&self.wort(b, "gap", lage.bereich, ""), vorgabe);
        let ausrichtung = match self.wort(b, "align", lage.bereich, "stretch").as_str() {
            "center" => Align::Center,
            "end" => Align::Max,
            _ => Align::Min,
        };
        let polster = stil::abstand(&self.wort(b, "padding", lage.bereich, "none"), 0.0);
        egui::Frame::new()
            .inner_margin(egui::Margin::same(polster as i8))
            .show(ui, |ui| {
                ui.with_layout(Layout::top_down(ausrichtung), |ui| {
                    ui.spacing_mut().item_spacing.y = luecke;
                    if b.vorlage().is_some() {
                        for (id, bereich) in self.eintraege(b, lage) {
                            self.baustein(ui, &id, lage.im(&bereich));
                        }
                        return;
                    }
                    let kinder = b.kinder();
                    for kind in &kinder {
                        // Ein gewichtetes Kind (etwa eine Zeile aus Spalten)
                        // füllt die restliche Höhe.
                        if self.gewicht(kind) > 0.0 {
                            let hoehe = ui.available_height();
                            ui.allocate_ui_with_layout(
                                egui::vec2(ui.available_width(), hoehe),
                                Layout::top_down(Align::Min),
                                |ui| {
                                    ui.set_min_height(hoehe);
                                    self.baustein(ui, kind, lage.tiefer());
                                },
                            );
                        } else {
                            self.baustein(ui, kind, lage.tiefer());
                        }
                    }
                });
            });
    }

    pub(super) fn zeile(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        if b.vorlage().is_some() {
            let zellen: Vec<_> = self
                .eintraege(b, lage)
                .into_iter()
                .filter(|(id, bereich)| self.sichtbar(id, bereich))
                .collect();
            let luecke = stil::abstand(&self.wort(b, "gap", lage.bereich, ""), thema::SPACE_2);
            let minimum =
                raster::mindestbreite(&self.wort(b, "minColumnWidth", lage.bereich, "sm"));
            let n = if self.wert(b, "wrap", lage.bereich) == Value::Bool(false) {
                zellen.len().max(1)
            } else {
                raster::spalten(ui.available_width(), luecke, minimum, zellen.len())
            };
            return self.raster(ui, &zellen, n, luecke, lage);
        }
        let kinder: Vec<_> = b
            .kinder()
            .into_iter()
            .filter(|id| self.sichtbar(id, lage.bereich))
            .collect();
        let gewichte: Vec<f32> = kinder.iter().map(|k| self.gewicht(k)).collect();
        let luecke = stil::abstand(&self.wort(b, "gap", lage.bereich, ""), thema::SPACE_2);
        let alle_gewichtet = !kinder.is_empty() && gewichte.iter().all(|g| *g > 0.0);
        if alle_gewichtet {
            let fuellt = lage.tiefe == 1 && self.gewicht(&b.id) > 0.0;
            let standard = if fuellt {
                thema::SIZE_APP_PANE_MIN
            } else {
                raster::mindestbreite("md")
            };
            let minimum = b.eigenschaft("minColumnWidth").map_or(standard, |_| {
                raster::mindestbreite(&self.wort(b, "minColumnWidth", lage.bereich, "md"))
            });
            if self.wert(b, "wrap", lage.bereich) != Value::Bool(false) {
                match raster::aufteilen(ui.available_width(), luecke, &gewichte, minimum, fuellt) {
                    Aufteilung::Nebeneinander => {}
                    Aufteilung::Raster(n) => {
                        let zellen: Vec<_> = kinder
                            .into_iter()
                            .map(|id| (id, lage.bereich.to_owned()))
                            .collect();
                        return self.raster(ui, &zellen, n, luecke, lage);
                    }
                    Aufteilung::Reiter => {
                        let reiter: Vec<_> = kinder
                            .iter()
                            .enumerate()
                            .map(|(i, id)| {
                                let titel = self.oberflaeche.bausteine[id]
                                    .eigenschaft("paneTitle")
                                    .cloned()
                                    .unwrap_or_else(|| Value::from(i + 1));
                                (titel, None, id.clone())
                            })
                            .collect();
                        let index = self.reiterleiste(ui, b, &reiter, lage);
                        return self.spalten(
                            ui,
                            &kinder[index..=index],
                            &[1.0],
                            luecke,
                            true,
                            lage,
                        );
                    }
                }
            }
            return self.spalten(ui, &kinder, &gewichte, luecke, fuellt, lage);
        }
        let senkrecht = match self.wort(b, "align", lage.bereich, "center").as_str() {
            "top" | "start" => Align::Min,
            "bottom" | "end" => Align::Max,
            _ => Align::Center,
        };
        if self.wert(b, "wrap", lage.bereich) == Value::Bool(true) {
            self.umbrechen(ui, &kinder, luecke, senkrecht, lage);
            return;
        }
        let verteilung = self.wort(b, "justify", lage.bereich, "start");
        // Wie Flexbox, in einem Durchlauf: Jedes Kind ist so breit wie im
        // vorigen Durchlauf; was übrig bleibt, bekommt das gewichtete Kind
        // oder es wird Abstand nach `justify`.
        let basis = ui.scope_id();
        let schluessel = |kind: &str| basis.with(("breite", kind));
        let mitte = gewichte.iter().position(|g| *g > 0.0);
        let breiten: Vec<f32> = kinder
            .iter()
            .map(|k| ui.data(|d| d.get_temp::<f32>(schluessel(k))).unwrap_or(0.0))
            .collect();
        let platz = ui.available_width();
        let belegt: f32 = breiten
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != mitte)
            .map(|(_, w)| *w)
            .sum::<f32>()
            + luecke * kinder.len().saturating_sub(1) as f32;
        // Ältere Werkzeugleisten haben kein explizites wrap. Deren feste
        // Bedienelemente dürfen das flexible Feld nicht aus dem Fenster drücken.
        let reserve = if mitte.is_some() { thema::SPACE_8 } else { 0.0 };
        if !lage.kompakt
            && belegt + reserve > platz
            && kinder.len() > 1
            && self.wert(b, "wrap", lage.bereich) != Value::Bool(false)
        {
            ui.push_id("umbruch", |ui| {
                self.umbrechen(ui, &kinder, luecke, senkrecht, lage)
            });
            return;
        }
        let frei = (platz - belegt).max(0.0);
        let (vorne, zwischen) = match (mitte, verteilung.as_str()) {
            (Some(_), _) => (0.0, None),
            (None, "end") => (frei, None),
            (None, "center") => (frei / 2.0, None),
            (None, "spaceBetween") => (0.0, Some(frei)),
            _ => (0.0, None),
        };
        let mitte_breite = frei.max(thema::SPACE_8);
        let ueberschuss = mitte_breite - thema::SPACE_8;
        // Die Höhe der Zeile aus dem vorigen Durchlauf: Nur so lassen sich
        // Kinder verschiedener Höhe an einer Mittellinie ausrichten.
        let hoehen_id = basis.with("hoehe");
        let hoehe: f32 = ui.data(|d| d.get_temp(hoehen_id)).unwrap_or(0.0);
        let mut hoehe_neu: f32 = 0.0;
        let start = egui::vec2(platz, hoehe);
        ui.allocate_ui_with_layout(start, Layout::left_to_right(senkrecht), |ui| {
            ui.spacing_mut().item_spacing.x = luecke;
            if vorne > 0.0 {
                ui.add_space(vorne - luecke);
            }
            for (i, kind) in kinder.iter().enumerate() {
                if i == 1 {
                    if let Some(z) = zwischen {
                        ui.add_space(z - luecke);
                    }
                }
                let r = if Some(i) == mitte {
                    let w = mitte_breite;
                    ui.allocate_ui_with_layout(
                        egui::vec2(w, hoehe),
                        Layout::top_down(Align::Min).with_main_align(match senkrecht {
                            Align::Center => Align::Center,
                            anders => anders,
                        }),
                        |ui| {
                            ui.set_width(w.max(0.0));
                            self.baustein(ui, kind, lage.tiefer());
                        },
                    )
                    .response
                    .rect
                } else {
                    // Rechts vom gewichteten Kind zählt dessen Überschuss
                    // mit: So misst das Kind seine natürliche Breite, statt
                    // sich zusammendrücken zu lassen.
                    let angebot = ui.available_width()
                        + if mitte.is_some_and(|m| i > m) {
                            ueberschuss
                        } else {
                            0.0
                        };
                    ui.allocate_ui_with_layout(
                        egui::vec2(angebot.max(0.0), hoehe),
                        Layout::left_to_right(senkrecht),
                        |ui| {
                            self.baustein(ui, kind, lage.tiefer());
                        },
                    )
                    .response
                    .rect
                };
                hoehe_neu = hoehe_neu.max(r.height());
                if Some(i) != mitte {
                    let id = schluessel(kind);
                    let vorher: Option<f32> = ui.data(|d| d.get_temp(id));
                    if vorher.is_none_or(|v| (v - r.width()).abs() > 0.5) {
                        ui.ctx().request_repaint();
                    }
                    ui.data_mut(|d| d.insert_temp(id, r.width()));
                }
            }
        });
        if (hoehe_neu - hoehe).abs() > 0.5 {
            ui.ctx().request_repaint();
        }
        ui.data_mut(|d| d.insert_temp(hoehen_id, hoehe_neu));
    }

    /// Eine umbrechende Zeile. egui bricht Bereiche (jeder Baustein ist
    /// einer) nicht um; darum verteilt sie die Kinder selbst auf Zeilen –
    /// nach ihrer Breite im vorigen Durchlauf.
    fn umbrechen(
        &mut self,
        ui: &mut egui::Ui,
        kinder: &[String],
        luecke: f32,
        senkrecht: Align,
        lage: Lage<'_>,
    ) {
        let breite = ui.available_width();
        let basis = ui.scope_id();
        let schluessel = |kind: &str| basis.with(("breite", kind));
        let mut zeilen: Vec<Vec<&String>> = vec![Vec::new()];
        let mut x = 0.0;
        for kind in kinder {
            let w: f32 = ui.data(|d| d.get_temp(schluessel(kind))).unwrap_or(0.0);
            if x > 0.0 && x + w > breite {
                zeilen.push(Vec::new());
                x = 0.0;
            }
            zeilen
                .last_mut()
                .expect("eine Zeile gibt es immer")
                .push(kind);
            x += w + luecke;
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = luecke;
            for zeile in zeilen {
                let start = egui::vec2(breite, ui.spacing().interact_size.y);
                ui.allocate_ui_with_layout(start, Layout::left_to_right(senkrecht), |ui| {
                    ui.spacing_mut().item_spacing.x = luecke;
                    for kind in zeile {
                        let r = ui
                            .scope(|ui| self.baustein(ui, kind, lage.tiefer()))
                            .response
                            .rect;
                        let id = schluessel(kind);
                        let vorher: Option<f32> = ui.data(|d| d.get_temp(id));
                        if vorher.is_none_or(|v| (v - r.width()).abs() > 0.5) {
                            // Neue Breite: noch einmal zeichnen, sonst bleibt
                            // die erste (falsche) Verteilung stehen.
                            ui.ctx().request_repaint();
                        }
                        ui.data_mut(|d| d.insert_temp(id, r.width()));
                    }
                });
            }
        });
    }

    /// Kinder mit Gewicht teilen sich die Breite. Füllt die Zeile selbst den
    /// Rest der Höhe (`weight` an der Zeile), werden es Bereiche mit eigener
    /// Bildlaufleiste und Trennlinie – das Gerüst einer App.
    fn spalten(
        &mut self,
        ui: &mut egui::Ui,
        kinder: &[String],
        gewichte: &[f32],
        luecke: f32,
        fuellt: bool,
        lage: Lage<'_>,
    ) {
        let summe: f32 = gewichte.iter().sum();
        let luecken = luecke * (kinder.len().saturating_sub(1)) as f32;
        let breite = (ui.available_width() - luecken).max(0.0);
        let hoehe = if fuellt { ui.available_height() } else { 0.0 };
        let f = self.f;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = if fuellt { 0.0 } else { luecke };
            for (i, (kind, g)) in kinder.iter().zip(gewichte).enumerate() {
                let w = breite * g / summe
                    + if fuellt && i + 1 < kinder.len() {
                        luecke
                    } else {
                        0.0
                    };
                let kb = self.oberflaeche.bausteine.get(kind).cloned();
                let hintergrund = kb
                    .as_ref()
                    .map(|k| flaeche(f, &self.wort(k, "surface", lage.bereich, "none")))
                    .unwrap_or(egui::Color32::TRANSPARENT);
                ui.allocate_ui_with_layout(
                    egui::vec2(w, hoehe),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_width(w.max(0.0));
                        if !fuellt {
                            self.baustein(ui, kind, lage.tiefer());
                            return;
                        }
                        ui.set_min_height(hoehe);
                        let rect = ui.max_rect();
                        ui.painter().rect_filled(rect, 0.0, hintergrund);
                        if i + 1 < kinder.len() {
                            ui.painter().vline(
                                rect.right(),
                                rect.y_range(),
                                Stroke::new(thema::SIZE_BORDER, f.border_subtle),
                            );
                        }
                        egui::ScrollArea::vertical()
                            .id_salt((kind.as_str(), lage.bereich))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                egui::Frame::new()
                                    .inner_margin(egui::Margin::same(thema::SPACE_3 as i8))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width().max(0.0));
                                        self.baustein(ui, kind, lage.tiefer());
                                    });
                            });
                    },
                );
            }
        });
    }

    fn sichtbar(&self, id: &str, bereich: &str) -> bool {
        self.oberflaeche.bausteine.get(id).is_some_and(|b| {
            b.eigenschaft("visible").is_none() || a2ui::wahr(&self.wert(b, "visible", bereich))
        })
    }

    fn raster(
        &mut self,
        ui: &mut egui::Ui,
        zellen: &[(String, String)],
        n: usize,
        luecke: f32,
        lage: Lage<'_>,
    ) {
        let breite = ((ui.available_width() - luecke * (n - 1) as f32) / n as f32).max(0.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = luecke;
            for zeile in zellen.chunks(n) {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = luecke;
                    for (id, bereich) in zeile {
                        ui.allocate_ui_with_layout(
                            egui::vec2(breite, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(breite);
                                self.baustein(ui, id, lage.im(bereich));
                            },
                        );
                    }
                });
            }
        });
    }

    fn eintraege(&self, b: &Baustein, lage: Lage<'_>) -> Vec<(String, String)> {
        match b.vorlage() {
            Some((pfad, vorlage)) => {
                let pfad = a2ui::pfad_im_bereich(&pfad, lage.bereich);
                let anzahl = a2ui::holen(self.daten, &pfad)
                    .as_array()
                    .map_or(0, Vec::len);
                (0..anzahl)
                    .map(|i| (vorlage.clone(), format!("{pfad}/{i}")))
                    .collect()
            }
            None => b
                .kinder()
                .into_iter()
                .map(|k| (k, lage.bereich.to_string()))
                .collect(),
        }
    }

    pub(super) fn liste(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let luecke = stil::abstand(&self.wort(b, "gap", lage.bereich, ""), thema::SPACE_1);
        let linien = self.wert(b, "divider", lage.bereich) == Value::Bool(true);
        let f = self.f;
        let mut eintraege = self.eintraege(b, lage);
        if b.art == "Grid" {
            eintraege.retain(|(id, bereich)| self.sichtbar(id, bereich));
            if !eintraege.is_empty() {
                let maximum = self
                    .wert(b, "columns", lage.bereich)
                    .as_u64()
                    .unwrap_or(4)
                    .clamp(1, 12) as usize;
                let minimum =
                    raster::mindestbreite(&self.wort(b, "minColumnWidth", lage.bereich, "md"));
                let n = raster::spalten(ui.available_width(), luecke, minimum, maximum);
                return self.raster(ui, &eintraege, n, luecke, lage);
            }
        }
        if eintraege.is_empty() {
            let text = self.text_von(b, "emptyText", lage.bereich);
            if !text.is_empty() {
                let icon = self.wort(b, "emptyIcon", lage.bereich, "inbox");
                leer(ui, f, &icon, &text);
            }
            return;
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = if linien { 0.0 } else { luecke };
            for (i, (kind, bereich)) in eintraege.iter().enumerate() {
                if linien && i > 0 {
                    let y = ui.cursor().top();
                    ui.painter().hline(
                        ui.max_rect().x_range(),
                        y,
                        Stroke::new(thema::SIZE_BORDER, f.border_subtle),
                    );
                }
                self.baustein(ui, kind, lage.im(bereich));
            }
        });
    }

    pub(super) fn karte(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let variante = self.wort(b, "variant", lage.bereich, "outlined");
        let polster = stil::abstand(&self.wort(b, "padding", lage.bereich, ""), thema::SPACE_5);
        let titel = self.text_von(b, "title", lage.bereich);
        let unter = self.text_von(b, "subtitle", lage.bereich);
        let icon = self.text_von(b, "icon", lage.bereich);
        let (fuellung, rand) = match variante.as_str() {
            "filled" => (f.bg_raised, f.bg_raised),
            "flat" => (egui::Color32::TRANSPARENT, egui::Color32::TRANSPARENT),
            _ => (f.bg_panel, f.border_subtle),
        };
        let antwort = egui::Frame::new()
            .fill(fuellung)
            .stroke(Stroke::new(thema::SIZE_BORDER, rand))
            .inner_margin(egui::Margin::same(polster as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width().max(0.0));
                // In einer Row erbt die Karte sonst „nebeneinander“.
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.spacing_mut().item_spacing.y = thema::SPACE_3;
                    if !titel.is_empty() {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = thema::SPACE_2;
                            // Das Icon steht mittig auf der ersten Zeile des Titels.
                            if let Some(bild) =
                                stil::icon(&icon, thema::FONT_SIZE_LG, f.accent_default)
                            {
                                let zeile = thema::FONT_SIZE_LG * thema::FONT_LINE_NORMAL;
                                let (platz, _) = ui.allocate_exact_size(
                                    egui::vec2(thema::FONT_SIZE_LG, zeile),
                                    egui::Sense::hover(),
                                );
                                bild.paint_at(
                                    ui,
                                    egui::Rect::from_center_size(
                                        platz.center(),
                                        egui::Vec2::splat(thema::FONT_SIZE_LG),
                                    ),
                                );
                            }
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = thema::SPACE_0;
                                ui.label(
                                    egui::RichText::new(&titel)
                                        .font(stil::schrift(thema::FONT_SIZE_LG, true))
                                        .color(f.text_default),
                                );
                                if !unter.is_empty() {
                                    ui.label(
                                        egui::RichText::new(&unter)
                                            .font(stil::schrift(thema::FONT_SIZE_SM, false))
                                            .color(f.text_muted),
                                    );
                                }
                            });
                        });
                    }
                    if let Some(kind) = b.kind() {
                        self.baustein(ui, kind, lage.tiefer());
                    }
                });
            })
            .response;
        if variante == "accent" {
            let r = antwort.rect;
            ui.painter().rect_filled(
                egui::Rect::from_min_size(r.min, egui::vec2(thema::SIZE_AKZENTBALKEN, r.height())),
                0.0,
                f.accent_default,
            );
        }
    }

    pub(super) fn reiter(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let reiter = b.reiter();
        if reiter.is_empty() {
            return;
        }
        let index = self.reiterleiste(ui, b, &reiter, lage);
        self.baustein(ui, &reiter[index].2, lage.tiefer());
    }

    fn reiterleiste(
        &mut self,
        ui: &mut egui::Ui,
        b: &Baustein,
        reiter: &[(Value, Option<String>, String)],
        lage: Lage<'_>,
    ) -> usize {
        let f = self.f;
        let pfad = self
            .bindung(b, "selected", lage.bereich)
            .unwrap_or_else(|| Self::ui_pfad(b, "tab"));
        let gewaehlt = a2ui::holen(self.daten, &pfad).as_u64().unwrap_or(0) as usize;
        let gewaehlt = gewaehlt.min(reiter.len() - 1);
        let mut neu = None;
        let leiste = ui
            .horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = thema::SPACE_1;
                for (i, (titel, icon, _)) in reiter.iter().enumerate() {
                    let titel = a2ui::als_text(&a2ui::aufloesen(titel, self.daten, lage.bereich));
                    let aktiv = i == gewaehlt;
                    let a = super::eingabe::reiter_knopf(ui, f, &titel, icon.as_deref(), aktiv);
                    if a.clicked() {
                        neu = Some(i);
                    }
                }
            })
            .response;
        ui.painter().hline(
            ui.max_rect().x_range(),
            leiste.rect.bottom(),
            Stroke::new(thema::SIZE_BORDER, f.border_subtle),
        );
        if let Some(i) = neu {
            a2ui::setzen(self.daten, &pfad, Value::from(i));
            self.ausloesen(b, lage.bereich);
        }
        ui.add_space(thema::SPACE_3);
        neu.unwrap_or(gewaehlt)
    }

    pub(super) fn dialog(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let pfad = self
            .bindung(b, "open", lage.bereich)
            .unwrap_or_else(|| Self::ui_pfad(b, "open"));
        if let Some(ausloeser) = b.verweis("trigger").map(str::to_string) {
            let antwort = ui
                .scope(|ui| self.baustein(ui, &ausloeser, lage.tiefer()))
                .response;
            let klick = ui
                .interact(
                    antwort.rect,
                    ui.scope_id().with("ausloeser"),
                    egui::Sense::click(),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if klick.clicked() {
                a2ui::setzen(self.daten, &pfad, Value::Bool(true));
            }
        }
        if !a2ui::wahr(a2ui::holen(self.daten, &pfad)) {
            return;
        }
        let titel = self.text_von(b, "title", lage.bereich);
        let inhalt = b.verweis("content").map(str::to_string);
        let antwort = egui::Modal::new(ui.scope_id().with("dialog"))
            .frame(
                egui::Frame::new()
                    .fill(f.bg_raised)
                    .stroke(Stroke::new(thema::SIZE_BORDER, f.border_strong))
                    .inner_margin(egui::Margin::same(thema::SPACE_5 as i8)),
            )
            .show(ui.ctx(), |ui| {
                ui.set_width(
                    thema::SIZE_DIALOG
                        .min(ui.ctx().content_rect().width() - thema::SPACE_7)
                        .max(0.0),
                );
                let mut zu = false;
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(&titel)
                            .font(stil::schrift(thema::FONT_SIZE_XL, true))
                            .color(f.text_default),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if super::eingabe::icon_knopf(ui, f, "x", "Schließen").clicked() {
                            zu = true;
                        }
                    });
                });
                ui.add_space(thema::SPACE_3);
                if let Some(inhalt) = &inhalt {
                    let hoehe = (ui.ctx().content_rect().height()
                        - thema::SPACE_5 * 2.0
                        - thema::SIZE_CONTROL_LG
                        - thema::SPACE_6)
                        .max(thema::SIZE_CONTROL_MD);
                    egui::ScrollArea::vertical()
                        .max_height(hoehe)
                        .show(ui, |ui| {
                            self.baustein(ui, inhalt, lage.tiefer());
                        });
                }
                zu
            });
        if antwort.inner || antwort.should_close() {
            a2ui::setzen(self.daten, &pfad, Value::Bool(false));
        }
    }

    pub(super) fn leerzustand(&mut self, ui: &mut egui::Ui, b: &Baustein, lage: Lage<'_>) {
        let f = self.f;
        let (symbol, farbe) = match self.wort(b, "kind", lage.bereich, "empty").as_str() {
            "error" => ("circle-alert", f.status_error),
            "noResults" => ("search", f.text_faint),
            _ => ("folder", f.text_faint),
        };
        let icon = self.wort(b, "icon", lage.bereich, symbol);
        let titel = self.text_von(b, "title", lage.bereich);
        let beschreibung = self.text_von(b, "description", lage.bereich);
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(
                thema::SPACE_4 as i8,
                thema::SPACE_7 as i8,
            ))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = thema::SPACE_1;
                    if let Some(bild) = stil::icon(&icon, thema::FONT_SIZE_LG, farbe) {
                        ui.add(bild);
                    }
                    ui.label(
                        egui::RichText::new(titel)
                            .font(stil::schrift(thema::FONT_SIZE_MD, true))
                            .color(f.text_default),
                    );
                    if !beschreibung.is_empty() {
                        ui.label(
                            egui::RichText::new(beschreibung)
                                .font(stil::schrift(thema::FONT_SIZE_SM, false))
                                .color(f.text_muted),
                        );
                    }
                    if let Some(kind) = b.kind() {
                        ui.add_space(thema::SPACE_2);
                        self.baustein(ui, kind, lage.tiefer());
                    }
                });
            });
    }

    pub(super) fn trenner(&mut self, ui: &mut egui::Ui, b: &Baustein) {
        let f = self.f;
        let senkrecht = b.eigenschaft("axis").and_then(Value::as_str) == Some("vertical");
        let strich = Stroke::new(thema::SIZE_BORDER, f.border_subtle);
        if senkrecht {
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(thema::SIZE_BORDER, thema::SIZE_CONTROL_SM),
                egui::Sense::hover(),
            );
            ui.painter().vline(rect.center().x, rect.y_range(), strich);
        } else {
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), thema::SIZE_BORDER),
                egui::Sense::hover(),
            );
            ui.painter().hline(rect.x_range(), rect.center().y, strich);
        }
    }
}

/// Ein leerer Zustand: Icon, Text, mittig.
pub(crate) fn leer(ui: &mut egui::Ui, f: &Farben, icon: &str, text: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(thema::SPACE_6);
        if let Some(bild) = stil::icon(icon, thema::SPACE_6, f.text_faint) {
            ui.add(bild);
        }
        ui.add_space(thema::SPACE_2);
        ui.label(egui::RichText::new(text).color(f.text_muted));
        ui.add_space(thema::SPACE_6);
    });
}
