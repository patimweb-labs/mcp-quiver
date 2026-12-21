// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Startseite für eingebundene Geräte.
use super::{abstand, ergebnis, hinweis, seitenkopf};
use crate::{
    app::Aktion,
    bausteine::{self, Icon},
    logik,
    modell::{Seite, Sicht},
    texte::{t, tf},
};
use eframe::egui;

pub fn zeigen(ui: &mut egui::Ui, s: &mut Sicht, aktionen: &mut Vec<Aktion>) {
    let f = *s.thema.farben();
    let l = s.sprache;
    bausteine::seite(ui, |ui| {
        hinweis(ui, s, aktionen);
        ergebnis(ui, s);
        seitenkopf(ui, s, &t(l, "nav.uebersicht"), &t(l, "start.sub"));
        let (ton, status) = logik::verbindung_status(l, &s.modell.verbindung);
        let (aktiv, gesamt, verbunden) = logik::kennzahlen(&s.modell);
        bausteine::karte(
            ui,
            &f,
            &tf(
                l,
                "start.stand",
                &[&aktiv, &gesamt, &verbunden, &s.apps.len()],
            ),
            None,
            |ui| {
                bausteine::status(ui, &f, ton, &status);
                abstand(ui);
                bausteine::leiste(ui, |ui| {
                    for seite in [
                        Seite::Verbindung,
                        Seite::Tools,
                        Seite::Agenten,
                        Seite::Protokoll,
                    ] {
                        if bausteine::knopf(ui, &f, seite.icon(), &t(l, seite.text_schluessel()))
                            .clicked()
                        {
                            s.seite = seite;
                        }
                    }
                });
            },
        );
        let probleme: Vec<_> = s
            .modell
            .eintraege
            .iter()
            .filter(|e| logik::handlungsbedarf(e))
            .collect();
        if !probleme.is_empty() {
            abstand(ui);
            bausteine::karte(ui, &f, &t(l, "tools.bedarf"), None, |ui| {
                for e in probleme {
                    if bausteine::icon_text_knopf(ui, &f, Icon::Warnung, &e.titel, false).clicked()
                    {
                        s.suche = e.id.als_str().to_string();
                        s.tool_filter = logik::ToolFilter::Alle;
                        s.nur_aktive = false;
                        s.ausgeklappt.insert(e.id.clone());
                        s.seite = Seite::Tools;
                    }
                }
            });
        }
        if !s.apps.is_empty() {
            abstand(ui);
            bausteine::karte(ui, &f, &t(l, "nav.apps"), None, |ui| {
                bausteine::leiste(ui, |ui| {
                    for app in &s.apps {
                        if bausteine::knopf(ui, &f, Icon::Apps, &app.name).clicked() {
                            aktionen.push(Aktion::AppOeffnen { id: app.id.clone() });
                        }
                    }
                });
            });
        }
        if !s.letzte.is_empty() {
            abstand(ui);
            bausteine::karte(ui, &f, &t(l, "start.aktivitaet"), None, |ui| {
                for a in &s.letzte {
                    ui.label(format!(
                        "{} · {} · {} · {}",
                        logik::zeit_text(&a.zeit),
                        a.agent,
                        a.tool,
                        logik::status_text(l, a.status)
                    ));
                }
            });
        }
        abstand(ui);
        bausteine::karte(
            ui,
            &f,
            &format!("mcp-quiver {}", quiver_client::CLIENT_VERSION),
            Some(&t(l, "start.datenschutz")),
            |ui| {
                bausteine::leiste(ui, |ui| {
                    if bausteine::knopf(ui, &f, Icon::Kopieren, &t(l, "start.kopie")).clicked() {
                        ui.ctx().copy_text(logik::diagnose(&s.modell));
                    }
                    if bausteine::knopf(ui, &f, Icon::Datei, &t(l, "start.export")).clicked() {
                        aktionen.push(Aktion::Diagnose);
                    }
                });
            },
        );
    });
}
