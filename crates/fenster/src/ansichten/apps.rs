// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Apps: die installierten Quiver-Apps mit Öffnen, Startmenü, Ordner und
//! Entfernen, oben „App hinzufügen“. Die Liste kommt aus `Sicht.apps`; was
//! auf dem Datenträger liegt, liest das Fenster, nicht die Ansicht.

use eframe::egui::{self, RichText};

use crate::ansichten::{abstand, ergebnis, hinweis, leer, seitenkopf, text};
use crate::app::Aktion;
use crate::bausteine::{self, Icon};
use crate::modell::{AppKarte, AppKatalog, PaketStand, Sicht};
use crate::texte::{t, tf};
use crate::thema::{self, Farben, Ton};

pub fn zeigen(ui: &mut egui::Ui, sicht: &mut Sicht, aktionen: &mut Vec<Aktion>) {
    let f = *sicht.thema.farben();
    let sprache = sicht.sprache;
    bausteine::seite(ui, |ui| {
        hinweis(ui, sicht, aktionen);
        ergebnis(ui, sicht);
        seitenkopf(ui, sicht, &t(sprache, "nav.apps"), &t(sprache, "apps.sub"));
        if bausteine::hauptknopf_mit(ui, &f, Icon::Plus, &t(sprache, "apps.hinzufuegen")).clicked()
        {
            aktionen.push(Aktion::AppHinzufuegen);
        }
        abstand(ui);
        if matches!(
            sicht.modell.verbindung,
            quiver_client::Verbindung::Verbunden { .. }
        ) {
            katalog(ui, &f, sicht, aktionen);
            abstand(ui);
        }
        if sicht.apps.is_empty() {
            bausteine::karte(ui, &f, &t(sprache, "nav.apps"), None, |ui| {
                leer(
                    ui,
                    sicht,
                    &t(sprache, "apps.leer"),
                    &t(sprache, "apps.leer_text"),
                );
            });
            return;
        }
        for (i, app) in sicht.apps.iter().enumerate() {
            if i > 0 {
                ui.add_space(thema::SPACE_3);
            }
            karte(ui, &f, sicht, app, aktionen);
        }
    });
}

fn katalog(ui: &mut egui::Ui, f: &Farben, s: &mut Sicht, aktionen: &mut Vec<Aktion>) {
    let l = s.sprache;
    if matches!(s.katalog, AppKatalog::Laedt) {
        ui.label(t(l, "apps.laedt"));
        return;
    }
    if bausteine::knopf(ui, f, Icon::Neuladen, &t(l, "apps.katalog")).clicked() {
        s.katalog_anfrage += 1;
        s.katalog = AppKatalog::Laedt;
        aktionen.push(Aktion::AppKatalog(s.katalog_anfrage));
        return;
    }
    match &s.katalog {
        AppKatalog::Fehler => {
            ui.label(t(l, "apps.fehler"));
        }
        AppKatalog::Fertig(liste) if liste.is_empty() => {
            ui.label(t(l, "apps.keine"));
        }
        AppKatalog::Fertig(liste) => {
            for a in liste {
                abstand(ui);
                bausteine::karte(ui, f, &a.name, Some(&a.id), |ui| {
                    ui.label(&a.beschreibung);
                    for (name, modus) in &a.rechte {
                        let art = if *modus == quiver_app::paket::Modus::Act {
                            "apps.schreiben"
                        } else {
                            "apps.lesen"
                        };
                        ui.label(tf(l, art, &[name]));
                    }
                    if a.stand == PaketStand::Gleich {
                        ui.label(t(l, "apps.gleich"));
                    } else if s.apps.iter().any(|k| k.id == a.id && k.offen) {
                        ui.label(t(l, "apps.schliessen"));
                    } else {
                        let key = if a.stand == PaketStand::Neu {
                            "apps.installieren"
                        } else {
                            "apps.ersetzen"
                        };
                        if bausteine::knopf(ui, f, Icon::Paket, &t(l, key)).clicked() {
                            aktionen.push(Aktion::AppBeziehen(a.id.clone()));
                        }
                    }
                });
            }
        }
        _ => {}
    }
}

fn karte(ui: &mut egui::Ui, f: &Farben, sicht: &Sicht, app: &AppKarte, aktionen: &mut Vec<Aktion>) {
    let sprache = sicht.sprache;
    egui::Frame::new()
        .fill(f.bg_panel)
        .stroke(egui::Stroke::new(thema::SIZE_BORDER, f.border_subtle))
        .inner_margin(egui::Margin::same(thema::SPACE_4 as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = thema::SPACE_4;
                kachel(ui, f, &app.icon);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = thema::SPACE_1;
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&app.name)
                                .font(egui::FontId::new(thema::FONT_SIZE_LG, thema::fett()))
                                .color(f.text_default),
                        );
                        if app.offen {
                            bausteine::status_klein(ui, f, Ton::Gut, &t(sprache, "apps.offen"));
                        }
                    });
                    if !app.beschreibung.is_empty() {
                        ui.add(egui::Label::new(text(f, &app.beschreibung, Ton::Normal)).wrap());
                    }
                    let mut zeile = tf(sprache, "apps.tools", &[&app.tools.len()]);
                    if app.im_startmenue {
                        zeile = format!("{zeile} · {}", t(sprache, "apps.im_startmenue"));
                    }
                    ui.label(text(f, &zeile, Ton::Leise).small())
                        .on_hover_text(app.tools.join("\n"));
                    ui.add_space(thema::SPACE_2);
                    ui.horizontal(|ui| {
                        if bausteine::hauptknopf_mit(
                            ui,
                            f,
                            Icon::Start,
                            &t(sprache, "apps.oeffnen"),
                        )
                        .clicked()
                        {
                            aktionen.push(Aktion::AppOeffnen { id: app.id.clone() });
                        }
                        if !app.im_startmenue
                            && bausteine::knopf(ui, f, Icon::Plus, &t(sprache, "apps.startmenue"))
                                .clicked()
                        {
                            aktionen.push(Aktion::AppInsStartmenue { id: app.id.clone() });
                        }
                        if bausteine::knopf(ui, f, Icon::Ordner, &t(sprache, "apps.ordner"))
                            .on_hover_text(app.ordner.display().to_string())
                            .clicked()
                        {
                            aktionen.push(Aktion::AppOrdnerOeffnen { id: app.id.clone() });
                        }
                        if bausteine::knopf(ui, f, Icon::Papierkorb, &t(sprache, "apps.entfernen"))
                            .clicked()
                        {
                            aktionen.push(Aktion::AppEntfernen { id: app.id.clone() });
                        }
                    });
                });
            });
        });
}

/// Das App-Icon: das Zeichen auf einer Kachel in der Akzentfarbe – wie im
/// Startmenü.
fn kachel(ui: &mut egui::Ui, f: &Farben, icon: &str) {
    let groesse = thema::SIZE_CONTROL_LG + thema::SPACE_2;
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(groesse), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, f.accent_default);
    if let Some(bild) = quiver_app::stil::icon(icon, thema::FONT_SIZE_XL, f.text_on_accent) {
        bild.paint_at(
            ui,
            egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(thema::FONT_SIZE_XL)),
        );
    }
}
