// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Zeichnet eine A2UI-Oberfläche mit der Formensprache von Quiver: dieselben
//! Tokens, dieselben drei Themes, Hand-Cursor auf allem Klickbaren.
//!
//! Die Darstellung hält keinen Zustand: alles steht im Datenmodell. Was nur
//! die Oberfläche betrifft (gewählter Reiter, offener Dialog, Sortierung),
//! liegt unter `/_ui/<baustein>/…` – ebenfalls im Modell, also bindbar.

mod anzeige;
mod diagramm;
mod eingabe;
mod layout;
mod mehr;
mod raster;
mod tabelle;

use quiver_oberflaeche::egui;
use quiver_oberflaeche::thema::Farben;
use serde_json::{Map, Value};

use crate::a2ui::{self, Baustein, Oberflaeche};

/// Eine Aktion des Nutzers: Name des Ablaufs und sein Kontext.
#[derive(Debug, Clone, PartialEq)]
pub struct Ereignis {
    pub name: String,
    pub kontext: Map<String, Value>,
}

/// So tief dürfen Bausteine geschachtelt sein (Schutz vor Kreisen).
const TIEFE_MAX: usize = 40;

/// Wo ein Baustein gezeichnet wird.
#[derive(Clone, Copy)]
pub(crate) struct Lage<'b> {
    /// Bereich einer Listenvorlage (`/messages/3`), sonst leer.
    pub bereich: &'b str,
    pub tiefe: usize,
    /// In einer Listenzeile: Texte einzeilig, gekürzt, nicht markierbar.
    pub kompakt: bool,
}

impl<'b> Lage<'b> {
    pub fn tiefer(self) -> Self {
        Lage {
            tiefe: self.tiefe + 1,
            ..self
        }
    }
    pub fn im(self, bereich: &'b str) -> Self {
        Lage {
            bereich,
            tiefe: self.tiefe + 1,
            ..self
        }
    }
    pub fn kompakt(self) -> Self {
        Lage {
            kompakt: true,
            tiefe: self.tiefe + 1,
            ..self
        }
    }
}

pub struct Zeichner<'a> {
    pub oberflaeche: &'a Oberflaeche,
    pub daten: &'a mut Value,
    pub f: &'a Farben,
    pub ereignisse: Vec<Ereignis>,
}

impl Zeichner<'_> {
    pub fn zeichnen(&mut self, ui: &mut egui::Ui) {
        if self.oberflaeche.wurzel().is_none() {
            return;
        }
        let lage = Lage {
            bereich: "",
            tiefe: 0,
            kompakt: false,
        };
        // Ein Gerüst mit eigenen Bereichen (eine gewichtete Zeile unter der
        // Wurzel) scrollt selbst; jede andere Seite scrollt als Ganzes.
        if self.hat_geruest() {
            self.baustein(ui, "root", lage);
        } else {
            egui::ScrollArea::vertical()
                .id_salt("seite")
                .auto_shrink([false, true])
                // Am Schreibtisch scrollt das Rad, nicht das Ziehen: Ziehen
                // gehört Texten und Reglern.
                .scroll_source(
                    egui::scroll_area::ScrollSource::MOUSE_WHEEL
                        | egui::scroll_area::ScrollSource::SCROLL_BAR,
                )
                .show(ui, |ui| {
                    ui.set_width(ui.available_width().max(0.0));
                    self.baustein(ui, "root", lage);
                });
        }
    }

    fn hat_geruest(&self) -> bool {
        let Some(wurzel) = self.oberflaeche.bausteine.get("root") else {
            return false;
        };
        let gewichtet = |id: &String| {
            self.oberflaeche
                .bausteine
                .get(id)
                .is_some_and(|b| b.art == "Row" && b.eigenschaft("weight").is_some())
        };
        wurzel.kinder().iter().any(gewichtet)
    }

    /// Zugänglicher Name aus den Texten eines Teilbaums (für Flächen, die
    /// als Knopf dienen, etwa Listenzeilen).
    pub(crate) fn name_aus_texten(&self, id: &str, bereich: &str, tiefe: usize) -> String {
        let Some(b) = self.oberflaeche.bausteine.get(id) else {
            return String::new();
        };
        if tiefe > 6 {
            return String::new();
        }
        if b.eigenschaft("visible").is_some() && !a2ui::wahr(&self.wert(b, "visible", bereich)) {
            return String::new();
        }
        match b.art.as_str() {
            "Text" => self.text_von(b, "text", bereich),
            "Avatar" | "Icon" => String::new(),
            _ => b
                .kinder()
                .iter()
                .map(|k| self.name_aus_texten(k, bereich, tiefe + 1))
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(", "),
        }
    }

    pub(crate) fn baustein(&mut self, ui: &mut egui::Ui, id: &str, lage: Lage<'_>) {
        if lage.tiefe > TIEFE_MAX {
            return;
        }
        let Some(b) = self.oberflaeche.bausteine.get(id).cloned() else {
            return;
        };
        if b.eigenschaft("visible").is_some()
            && !a2ui::wahr(&self.wert(&b, "visible", lage.bereich))
        {
            return;
        }
        ui.push_id((id, lage.bereich), |ui| match b.art.as_str() {
            "Column" => self.spalte(ui, &b, lage),
            "Row" => self.zeile(ui, &b, lage),
            "List" | "Grid" => self.liste(ui, &b, lage),
            "Card" => self.karte(ui, &b, lage),
            "Tabs" => self.reiter(ui, &b, lage),
            "Modal" => self.dialog(ui, &b, lage),
            "Divider" => self.trenner(ui, &b),
            "Text" => self.text(ui, &b, lage),
            "Icon" => self.icon(ui, &b, lage),
            "Image" => self.bild(ui, &b, lage),
            "Video" | "AudioPlayer" => self.medium(ui, &b, lage),
            "Avatar" => self.avatar(ui, &b, lage),
            "Chip" => self.chip(ui, &b, lage),
            "Stat" => self.kennzahl(ui, &b, lage),
            "Progress" => self.fortschritt(ui, &b, lage),
            "ActionMenu" => self.aktionsmenue(ui, &b, lage),
            "Button" => self.knopf(ui, &b, lage),
            "TextField" => self.eingabe(ui, &b, lage),
            "CheckBox" => self.haken(ui, &b, lage),
            "ChoicePicker" => self.auswahl(ui, &b, lage),
            "Slider" => self.regler(ui, &b, lage),
            "DateTimeInput" => self.datum(ui, &b, lage),
            "Table" => self.tabelle(ui, &b, lage),
            "Chart" => self.diagramm(ui, &b, lage),
            "Gauge" => self.gauge(ui, &b, lage),
            "NavItem" => self.nav_item(ui, &b, lage),
            "Badge" => self.badge(ui, &b, lage),
            "EmptyState" => self.leerzustand(ui, &b, lage),
            "Alert" => self.alert(ui, &b, lage),
            "Accordion" => self.accordion(ui, &b, lage),
            "KeyValue" => self.key_value(ui, &b, lage),
            "Timeline" => self.timeline(ui, &b, lage),
            "Steps" => self.steps(ui, &b, lage),
            "Link" => self.link(ui, &b, lage),
            "Spacer" => self.spacer(ui, &b, lage),
            _ => {}
        });
    }

    // ---------------------------------------------------------- Hilfen

    pub(crate) fn wert(&self, b: &Baustein, name: &str, bereich: &str) -> Value {
        b.eigenschaft(name)
            .map(|v| a2ui::aufloesen(v, self.daten, bereich))
            .unwrap_or(Value::Null)
    }

    pub(crate) fn text_von(&self, b: &Baustein, name: &str, bereich: &str) -> String {
        a2ui::als_text(&self.wert(b, name, bereich))
    }

    /// Ein Wort-Wert (Variante, Ton, Größe) mit Vorgabe.
    pub(crate) fn wort(&self, b: &Baustein, name: &str, bereich: &str, vorgabe: &str) -> String {
        match self.wert(b, name, bereich) {
            Value::String(s) if !s.is_empty() => s,
            _ => vorgabe.to_string(),
        }
    }

    /// Der Pfad hinter einer Zwei-Wege-Bindung.
    pub(crate) fn bindung(&self, b: &Baustein, name: &str, bereich: &str) -> Option<String> {
        b.eigenschaft(name)
            .and_then(|v| a2ui::bindungspfad(v, bereich))
    }

    /// Zustand nur der Oberfläche, im Modell unter `/_ui/<id>/<name>`.
    pub(crate) fn ui_pfad(b: &Baustein, name: &str) -> String {
        let id = b.id.replace('~', "~0").replace('/', "~1");
        format!("/_ui/{id}/{name}")
    }

    /// Sind alle `checks` erfüllt? (Ohne `checks`: ja.)
    pub(crate) fn erfuellt(&self, b: &Baustein, bereich: &str) -> bool {
        match b.eigenschaft("checks") {
            Some(Value::Array(pruefungen)) => pruefungen
                .iter()
                .all(|p| a2ui::wahr(&a2ui::aufloesen(p, self.daten, bereich))),
            _ => true,
        }
    }

    /// Die Aktion eines Bausteins als Ereignis (Kontext aufgelöst).
    pub(crate) fn ausloesen(&mut self, b: &Baustein, bereich: &str) {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    pub(crate) fn durchlauf(
        o: &Oberflaeche,
        daten: &mut Value,
        ctx: &egui::Context,
        events: Vec<egui::Event>,
    ) -> (Vec<Ereignis>, egui::Rect) {
        let f = quiver_oberflaeche::thema::Thema::Dunkel.farben();
        let mut ereignisse = Vec::new();
        let mut flaeche = egui::Rect::NOTHING;
        let zeit = ctx.input(|i| i.time) + 0.1;
        let eingaben = egui::RawInput {
            time: Some(zeit),
            events,
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1000.0, 700.0),
            )),
            ..Default::default()
        };
        let mut ausgabe = ctx.run_ui(eingaben, |ui| {
            let mut z = Zeichner {
                oberflaeche: o,
                daten,
                f,
                ereignisse: Vec::new(),
            };
            z.zeichnen(ui);
            ereignisse = z.ereignisse;
            flaeche = ui.min_rect();
        });
        // Ohne Grafikkarte: die Texturen werden nie hochgeladen.
        ausgabe.textures_delta.clear();
        (ereignisse, flaeche)
    }

    fn klick(
        ctx: &egui::Context,
        o: &Oberflaeche,
        daten: &mut Value,
        punkt: egui::Pos2,
    ) -> Vec<Ereignis> {
        let taste = |gedrueckt| egui::Event::PointerButton {
            pos: punkt,
            button: egui::PointerButton::Primary,
            pressed: gedrueckt,
            modifiers: egui::Modifiers::NONE,
        };
        durchlauf(
            o,
            daten,
            ctx,
            vec![egui::Event::PointerMoved(punkt), taste(true)],
        );
        durchlauf(o, daten, ctx, vec![taste(false)]).0
    }

    /// Ein Klick auf die zweite Zeile wird ein Ereignis mit ihrem Kontext –
    /// gezeichnet in echten egui-Durchläufen ohne Fenster.
    #[test]
    fn ein_klick_wird_ein_ereignis_mit_kontext() {
        let o = a2ui::erstellen(&json!({
            "surfaceId": "s", "catalogId": a2ui::KATALOG,
            "components": [
                {"id": "root", "component": "List", "children": {"path": "/l", "componentId": "z"}},
                {"id": "z", "component": "Button", "variant": "borderless", "child": "t",
                 "action": {"event": {"name": "waehlen", "context": {"n": {"@path": "n"}}}}},
                {"id": "t", "component": "Text", "text": {"@path": "n"}}
            ],
            "dataModel": {"l": [{"n": "eins"}, {"n": "zwei"}]}
        }))
        .expect("gültig");
        let mut daten = o.daten.clone();
        let ctx = egui::Context::default();
        let (erst, r) = durchlauf(&o, &mut daten, &ctx, Vec::new());
        // Wie im Fenster: ein zweiter Durchlauf, damit die Seite ihre
        // Höhe kennt.
        let r2 = durchlauf(&o, &mut daten, &ctx, Vec::new()).1;
        let r = r.union(r2);
        assert!(erst.is_empty());
        let danach = klick(
            &ctx,
            &o,
            &mut daten,
            egui::pos2(r.left() + 10.0, r.bottom() - 10.0),
        );
        assert_eq!(
            danach,
            vec![Ereignis {
                name: "waehlen".into(),
                kontext: [("n".to_string(), json!("zwei"))].into_iter().collect()
            }]
        );
    }

    /// Jeder Baustein des Katalogs lässt sich zeichnen, auch mit leeren oder
    /// unpassenden Daten – nichts stürzt ab.
    #[test]
    fn die_galerie_zeichnet_jeden_baustein() {
        let roh = include_str!("../../beispiele/galerie.json");
        let app = crate::paket::lesen(roh).expect("Galerie gültig");
        let arten: std::collections::BTreeSet<&str> = app
            .oberflaeche
            .bausteine
            .values()
            .map(|b| b.art.as_str())
            .collect();
        for art in a2ui::ARTEN {
            assert!(arten.contains(art), "Galerie zeigt „{art}“ nicht");
        }
        let ctx = egui::Context::default();
        let mut daten = app.oberflaeche.daten.clone();
        for _ in 0..3 {
            durchlauf(&app.oberflaeche, &mut daten, &ctx, Vec::new());
        }
        let mut leer = json!({});
        durchlauf(&app.oberflaeche, &mut leer, &ctx, Vec::new());
    }

    #[test]
    fn checks_sperren_bis_alles_erfuellt_ist() {
        let o = a2ui::erstellen(&json!({
            "surfaceId": "s", "catalogId": a2ui::KATALOG,
            "components": [
                {"id": "root", "component": "Button", "label": "Senden",
                 "checks": [{"@call": "not", "args": {"value": {"@call": "isEmpty", "args": {"value": {"@path": "/an"}}}}}],
                 "action": {"event": {"name": "senden"}}}
            ],
            "dataModel": {"an": ""}
        }))
        .expect("gültig");
        let mut daten = o.daten.clone();
        let ctx = egui::Context::default();
        let (_, r) = durchlauf(&o, &mut daten, &ctx, Vec::new());
        assert!(
            klick(
                &ctx,
                &o,
                &mut daten,
                egui::pos2(r.left() + 8.0, r.center().y)
            )
            .is_empty(),
            "gesperrt"
        );
        daten["an"] = json!("a@b.de");
        // Wie im Fenster: einmal zeichnen, bevor der Klick kommt.
        durchlauf(&o, &mut daten, &ctx, Vec::new());
        assert_eq!(
            klick(
                &ctx,
                &o,
                &mut daten,
                egui::pos2(r.left() + 8.0, r.center().y)
            )
            .len(),
            1,
            "frei"
        );
    }

    /// Eine umbrechende Zeile in einer halben Karte bleibt in ihrer Spalte.
    #[test]
    fn eine_umbrechende_zeile_bleibt_in_ihrer_spalte() {
        let o = a2ui::erstellen(&json!({
            "surfaceId": "s", "catalogId": a2ui::KATALOG,
            "components": [
                {"id": "root", "component": "Row", "children": ["a", "b"]},
                {"id": "a", "component": "Card", "weight": 1, "child": "ta"},
                {"id": "ta", "component": "Text", "text": "x"},
                {"id": "b", "component": "Card", "weight": 1, "child": "z"},
                {"id": "z", "component": "Row", "wrap": true, "children": ["k1", "k2", "k3", "k4", "k5"]},
                {"id": "k1", "component": "Button", "label": "Absenden lang lang"},
                {"id": "k2", "component": "Button", "label": "Entwurf lang lang"},
                {"id": "k3", "component": "Button", "label": "Abbrechen"},
                {"id": "k4", "component": "Button", "label": "Löschen"},
                {"id": "k5", "component": "Button", "icon": "x"}
            ]
        }))
        .expect("gültig");
        let ctx = egui::Context::default();
        let mut daten = o.daten.clone();
        let mut flaeche = egui::Rect::NOTHING;
        for _ in 0..3 {
            flaeche = durchlauf(&o, &mut daten, &ctx, Vec::new()).1;
        }
        assert!(flaeche.width() <= 1000.0, "zu breit: {flaeche:?}");
    }

    /// Mini-Mail passt mit Daten in ein Fenster von 1000 Punkten Breite.
    #[test]
    fn mini_mail_passt_ins_fenster() {
        let roh = include_str!("../../beispiele/mini-mail.json");
        let app = crate::paket::lesen(roh).expect("gültig");
        let mut daten = app.oberflaeche.daten.clone();
        daten["mailboxes"] = json!([{"name": "INBOX"}, {"name": "Sent"}, {"name": "Archiv/2025/Rechnungen und Belege"}]);
        daten["messages"] = json!([{"uid": 1, "from": "Anna Berg <anna@example.org>", "subject": "Ein sehr langer Betreff, der nie umbrechen darf, egal wie lang er wird", "date": "Fr, 12.12.2026", "unread": true}]);
        let ctx = egui::Context::default();
        for i in 0..4 {
            let r = durchlauf(&app.oberflaeche, &mut daten, &ctx, Vec::new()).1;
            eprintln!("Durchlauf {i}: {r:?}");
            if i > 1 {
                assert!(r.width() <= 1000.5, "zu breit: {r:?}");
            }
        }
    }
}
