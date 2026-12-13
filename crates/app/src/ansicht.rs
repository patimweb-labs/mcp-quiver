// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Zeichnet eine A2UI-Oberfläche mit den Quiver-Bausteinen: dieselben Tokens,
//! dieselben Themes, Hand-Cursor auf allem Klickbaren. Die Darstellung hält
//! keinen Zustand – alles steht im Datenmodell; Klicks werden zu Ereignissen.

use quiver_oberflaeche::bausteine::{self, eingabefeld, haken, hauptknopf};
use quiver_oberflaeche::egui::{self, RichText, Stroke};
use quiver_oberflaeche::thema::Farben;
use quiver_oberflaeche::thema::{self, fett, Ton};
use serde_json::{Map, Value};

use crate::a2ui::{self, Baustein, Oberflaeche};

/// Eine Aktion des Nutzers: Name des Ablaufs und sein Kontext.
#[derive(Debug, Clone, PartialEq)]
pub struct Ereignis {
    pub name: String,
    pub kontext: Map<String, Value>,
}

/// So tief dürfen Bausteine geschachtelt sein (Schutz vor Kreisen).
const TIEFE_MAX: usize = 32;

pub struct Zeichner<'a> {
    pub oberflaeche: &'a Oberflaeche,
    pub daten: &'a mut Value,
    pub f: &'a Farben,
    pub ereignisse: Vec<Ereignis>,
}

impl Zeichner<'_> {
    pub fn zeichnen(&mut self, ui: &mut egui::Ui) {
        if self.oberflaeche.wurzel().is_some() {
            self.baustein(ui, "root", "", 0, false);
        }
    }

    fn wert(&self, b: &Baustein, name: &str, bereich: &str) -> Value {
        b.eigenschaft(name)
            .map(|v| a2ui::aufloesen(v, self.daten, bereich))
            .unwrap_or(Value::Null)
    }

    fn text(&self, b: &Baustein, name: &str, bereich: &str) -> String {
        a2ui::als_text(&self.wert(b, name, bereich))
    }

    fn sichtbar(&self, b: &Baustein, bereich: &str) -> bool {
        b.eigenschaft("visible")
            .is_none_or(|_| a2ui::wahr(&self.wert(b, "visible", bereich)))
    }

    /// Die Aktion eines Bausteins als Ereignis (Kontext aufgelöst).
    fn ereignis(&mut self, b: &Baustein, bereich: &str) {
        let Some(ereignis) = b.eigenschaft("action").and_then(|a| a.get("event")) else {
            return;
        };
        let Some(name) = ereignis.get("name").and_then(Value::as_str) else {
            return;
        };
        let kontext = ereignis
            .get("context")
            .and_then(Value::as_object)
            .map(|k| {
                k.iter()
                    .map(|(n, v)| (n.clone(), a2ui::aufloesen(v, self.daten, bereich)))
                    .collect()
            })
            .unwrap_or_default();
        self.ereignisse.push(Ereignis {
            name: name.to_string(),
            kontext,
        });
    }

    fn baustein(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        bereich: &str,
        tiefe: usize,
        kompakt: bool,
    ) {
        if tiefe > TIEFE_MAX {
            return;
        }
        let Some(b) = self.oberflaeche.bausteine.get(id).cloned() else {
            return;
        };
        if !self.sichtbar(&b, bereich) {
            return;
        }
        ui.push_id((id, bereich), |ui| match b.art.as_str() {
            "Column" => self.spalte(ui, &b, bereich, tiefe, kompakt),
            "Row" => self.zeile(ui, &b, bereich, tiefe),
            "List" => self.liste(ui, &b, bereich, tiefe),
            "Card" => self.karte(ui, &b, bereich, tiefe),
            "Text" => self.text_baustein(ui, &b, bereich, kompakt),
            "TextField" => self.eingabe(ui, &b, bereich),
            "CheckBox" => self.haken(ui, &b, bereich),
            "Button" => self.knopf(ui, &b, bereich, tiefe),
            "Divider" => {
                ui.separator();
            }
            _ => {}
        });
    }

    /// `kompakt` (in einer Listenzeile): Texte einzeilig und gekürzt.
    fn spalte(
        &mut self,
        ui: &mut egui::Ui,
        b: &Baustein,
        bereich: &str,
        tiefe: usize,
        kompakt: bool,
    ) {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = if kompakt { 0.0 } else { thema::SPACE_2 };
            for kind in b.kinder() {
                self.baustein(ui, &kind, bereich, tiefe + 1, kompakt);
            }
        });
    }

    /// Eine Zeile. Tragen Kinder `weight`, teilen sie sich die Breite und
    /// die ganze verfügbare Höhe; jedes bekommt seine eigene Bildlaufleiste.
    fn zeile(&mut self, ui: &mut egui::Ui, b: &Baustein, bereich: &str, tiefe: usize) {
        let kinder = b.kinder();
        let gewichte: Vec<f32> = kinder
            .iter()
            .map(|k| {
                self.oberflaeche
                    .bausteine
                    .get(k)
                    .and_then(|kb| kb.eigenschaft("weight"))
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0) as f32
            })
            .collect();
        let summe: f32 = gewichte.iter().sum();
        // Spalten mit eigener Bildlaufleiste nur, wenn **alle** Kinder ein
        // Gewicht tragen; sonst ist es eine Zeile aus Bedienelementen.
        if kinder.is_empty() || gewichte.iter().any(|g| *g <= 0.0) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = thema::SPACE_2;
                for kind in &kinder {
                    self.baustein(ui, kind, bereich, tiefe + 1, false);
                }
            });
            return;
        }
        let hoehe = ui.available_height();
        let mut bauer = egui_extras::StripBuilder::new(ui);
        for g in &gewichte {
            bauer = bauer.size(
                egui_extras::Size::relative(g.max(0.01) / summe).at_least(thema::SPACE_8 * 2.0),
            );
        }
        bauer.horizontal(|mut streifen| {
            for kind in &kinder {
                streifen.cell(|ui| {
                    ui.set_min_height(hoehe);
                    egui::Frame::new()
                        .inner_margin(egui::Margin::same(thema::SPACE_2 as i8))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .id_salt((kind.as_str(), bereich))
                                .auto_shrink([false, false])
                                .show(ui, |ui| self.baustein(ui, kind, bereich, tiefe + 1, false));
                        });
                });
            }
        });
    }

    fn liste(&mut self, ui: &mut egui::Ui, b: &Baustein, bereich: &str, tiefe: usize) {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = thema::SPACE_1;
            if let Some((pfad, vorlage)) = b.vorlage() {
                let pfad = a2ui::pfad_im_bereich(&pfad, bereich);
                let anzahl = a2ui::holen(self.daten, &pfad)
                    .as_array()
                    .map_or(0, Vec::len);
                for i in 0..anzahl {
                    self.baustein(ui, &vorlage, &format!("{pfad}/{i}"), tiefe + 1, false);
                }
            } else {
                for kind in b.kinder() {
                    self.baustein(ui, &kind, bereich, tiefe + 1, false);
                }
            }
        });
    }

    fn karte(&mut self, ui: &mut egui::Ui, b: &Baustein, bereich: &str, tiefe: usize) {
        egui::Frame::new()
            .fill(self.f.bg_panel)
            .stroke(Stroke::new(thema::SIZE_BORDER, self.f.border_subtle))
            .corner_radius(egui::CornerRadius::same(thema::RADIUS_MD as u8))
            .inner_margin(egui::Margin::same(thema::SPACE_4 as i8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                if let Some(kind) = b.kind() {
                    self.baustein(ui, kind, bereich, tiefe + 1, false);
                }
            });
    }

    fn text_baustein(&mut self, ui: &mut egui::Ui, b: &Baustein, bereich: &str, kompakt: bool) {
        let inhalt = self.text(b, "text", bereich);
        let stark = a2ui::wahr(&self.wert(b, "strong", bereich));
        let variante = b
            .eigenschaft("variant")
            .and_then(Value::as_str)
            .unwrap_or("body");
        let text = match variante {
            "h1" => RichText::new(inhalt).font(egui::FontId::new(thema::FONT_SIZE_XL, fett())),
            "h2" => RichText::new(inhalt).font(egui::FontId::new(thema::FONT_SIZE_LG, fett())),
            "h3" => RichText::new(inhalt).font(egui::FontId::new(thema::FONT_SIZE_MD, fett())),
            "caption" => bausteine::text(self.f, inhalt, Ton::Leise),
            _ if stark => {
                RichText::new(inhalt).font(egui::FontId::new(thema::FONT_SIZE_MD, fett()))
            }
            _ => bausteine::text(self.f, inhalt, Ton::Normal),
        };
        let label = egui::Label::new(text).selectable(!kompakt);
        ui.add(if kompakt {
            label.truncate()
        } else {
            label.wrap()
        });
    }

    fn eingabe(&mut self, ui: &mut egui::Ui, b: &Baustein, bereich: &str) {
        let Some(pfad) = b
            .eigenschaft("value")
            .and_then(|v| a2ui::bindungspfad(v, bereich))
        else {
            return;
        };
        let beschriftung = self.text(b, "label", bereich);
        let mut wert = a2ui::als_text(a2ui::holen(self.daten, &pfad));
        let lang = b.eigenschaft("variant").and_then(Value::as_str) == Some("longText");
        let antwort = ui
            .vertical(|ui| {
                ui.spacing_mut().item_spacing.y = thema::SPACE_1;
                if lang && !beschriftung.is_empty() {
                    ui.label(bausteine::text(self.f, beschriftung.clone(), Ton::Leise));
                }
                if lang {
                    ui.add(
                        egui::TextEdit::multiline(&mut wert)
                            .desired_rows(10)
                            .desired_width(f32::INFINITY),
                    )
                } else {
                    let breite = bausteine::FELDBREITE_MAX.min(ui.available_width());
                    ui.add(
                        eingabefeld(&mut wert)
                            .hint_text(beschriftung)
                            .desired_width(breite),
                    )
                }
            })
            .inner;
        if antwort.changed() {
            a2ui::setzen(self.daten, &pfad, Value::String(wert));
        }
        if !lang && antwort.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.ereignis(b, bereich);
        }
    }

    fn haken(&mut self, ui: &mut egui::Ui, b: &Baustein, bereich: &str) {
        let Some(pfad) = b
            .eigenschaft("value")
            .and_then(|v| a2ui::bindungspfad(v, bereich))
        else {
            return;
        };
        let mut an = a2ui::wahr(a2ui::holen(self.daten, &pfad));
        let beschriftung = self.text(b, "label", bereich);
        if haken(ui, &mut an, &beschriftung).changed() {
            a2ui::setzen(self.daten, &pfad, Value::Bool(an));
            self.ereignis(b, bereich);
        }
    }

    fn knopf(&mut self, ui: &mut egui::Ui, b: &Baustein, bereich: &str, tiefe: usize) {
        let variante = b
            .eigenschaft("variant")
            .and_then(Value::as_str)
            .unwrap_or("default");
        let kind = b
            .kind()
            .and_then(|k| self.oberflaeche.bausteine.get(k))
            .cloned();
        let geklickt = match (&kind, variante) {
            // Ein Knopf mit Text: ein echter Knopf aus dem Bausatz.
            (Some(k), "primary" | "default") if k.art == "Text" => {
                let beschriftung = self.text(k, "text", bereich);
                if variante == "primary" {
                    hauptknopf(ui, self.f, &beschriftung).clicked()
                } else {
                    ui.button(beschriftung).clicked()
                }
            }
            // Sonst eine klickbare Fläche (Listenzeile) mit dem Kind darin.
            _ => {
                let gewaehlt = a2ui::wahr(&self.wert(b, "selected", bereich));
                let id = ui.scope_id().with("flaeche");
                let schwebt = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
                let fuellung = if gewaehlt {
                    self.f.bg_selected
                } else if schwebt {
                    self.f.bg_hover
                } else {
                    egui::Color32::TRANSPARENT
                };
                let antwort = egui::Frame::new()
                    .fill(fuellung)
                    .corner_radius(egui::CornerRadius::same(thema::RADIUS_MD as u8))
                    .inner_margin(egui::Margin::symmetric(
                        thema::SPACE_2 as i8,
                        thema::SPACE_1 as i8,
                    ))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        if let Some(k) = &kind {
                            self.baustein(ui, &k.id, bereich, tiefe + 1, true);
                        }
                    })
                    .response;
                ui.interact(antwort.rect, id, egui::Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
            }
        };
        if geklickt {
            self.ereignis(b, bereich);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn oberflaeche() -> Oberflaeche {
        a2ui::erstellen(&json!({
            "surfaceId": "s", "catalogId": a2ui::KATALOG,
            "components": [
                {"id": "root", "component": "List", "children": {"path": "/l", "componentId": "z"}},
                {"id": "z", "component": "Button", "variant": "borderless", "child": "t",
                 "action": {"event": {"name": "waehlen", "context": {"n": {"@path": "n"}}}}},
                {"id": "t", "component": "Text", "text": {"@path": "n"}}
            ],
            "dataModel": {"l": [{"n": "eins"}, {"n": "zwei"}]}
        }))
        .expect("gültig")
    }

    /// Ein Klick auf die zweite Zeile wird ein Ereignis mit ihrem Kontext –
    /// gezeichnet in einem echten egui-Durchlauf ohne Fenster.
    #[test]
    fn ein_klick_wird_ein_ereignis_mit_kontext() {
        let o = oberflaeche();
        let mut daten = o.daten.clone();
        let ctx = egui::Context::default();
        let f = quiver_oberflaeche::thema::Thema::Dunkel.farben();
        let mut zeichnen = |ctx: &egui::Context, eingaben: egui::RawInput| {
            let mut ereignisse = Vec::new();
            let mut rechtecke = Vec::new();
            let mut ausgabe = ctx.run_ui(eingaben, |ui| {
                let mut z = Zeichner {
                    oberflaeche: &o,
                    daten: &mut daten,
                    f,
                    ereignisse: Vec::new(),
                };
                z.zeichnen(ui);
                ereignisse = z.ereignisse;
                rechtecke.push(ui.min_rect());
            });
            // Ohne Grafikkarte: die Texturen werden nie hochgeladen.
            ausgabe.textures_delta.clear();
            (ereignisse, rechtecke)
        };
        let (erst, rechtecke) = zeichnen(&ctx, egui::RawInput::default());
        assert!(erst.is_empty());
        // Ein Klick unten in die gezeichnete Fläche trifft die zweite Zeile.
        let r = rechtecke[0];
        let punkt = egui::pos2(r.center().x, r.bottom() - 2.0);
        let klick = |gedrueckt| egui::Event::PointerButton {
            pos: punkt,
            button: egui::PointerButton::Primary,
            pressed: gedrueckt,
            modifiers: egui::Modifiers::NONE,
        };
        let eingaben = |events| egui::RawInput {
            events,
            ..Default::default()
        };
        let _ = zeichnen(
            &ctx,
            eingaben(vec![egui::Event::PointerMoved(punkt), klick(true)]),
        );
        let (danach, _) = zeichnen(&ctx, eingaben(vec![klick(false)]));
        assert_eq!(
            danach,
            vec![Ereignis {
                name: "waehlen".into(),
                kontext: [("n".to_string(), json!("zwei"))].into_iter().collect()
            }]
        );
    }
}
