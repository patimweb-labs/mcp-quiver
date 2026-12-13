// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Eine laufende App: Datenmodell, Tools über Quiver, Rückfragen, Zeichnen.
//! Dasselbe Stück steckt im eigenständigen `quiver-app` und im Quiver-Client,
//! der Apps als eigene Fenster öffnet.

use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use quiver_oberflaeche::bausteine::{self, hauptknopf};
use quiver_oberflaeche::egui;
use quiver_oberflaeche::thema::{self, Farben, Ton};
use serde_json::{Map, Value};
use tokio::sync::oneshot;

use crate::a2ui;
use crate::ansicht::Zeichner;
use crate::laufzeit::{self, Rueckfrage, Zukunft};
use crate::paket::App;
use crate::quiver::Quiver;

type Frage = (String, oneshot::Sender<bool>);

/// Fragt über das Fenster nach (ein modaler Dialog).
struct Frager {
    senden: Mutex<mpsc::Sender<Frage>>,
    ctx: egui::Context,
}

impl Rueckfrage for Frager {
    fn bestaetigen(&self, frage: String) -> Zukunft<'_, bool> {
        let (ja, antwort) = oneshot::channel();
        let gesendet = self
            .senden
            .lock()
            .map(|s| s.send((frage, ja)).is_ok())
            .unwrap_or(false);
        self.ctx.request_repaint();
        Box::pin(async move { gesendet && antwort.await.unwrap_or(false) })
    }
}

/// Eine geöffnete App.
pub struct Sitzung {
    pub app: Arc<App>,
    daten: Arc<Mutex<Value>>,
    werkzeuge: Arc<Quiver>,
    frager: Arc<Frager>,
    fragen: mpsc::Receiver<Frage>,
    offen: Option<Frage>,
    laufzeit: tokio::runtime::Handle,
}

impl Sitzung {
    /// Öffnen: `token` ist `None`, wenn es keins gibt – dann sagt die
    /// Statuszeile, was fehlt, und `onOpen` läuft nicht.
    pub fn neu(
        app: App,
        url: String,
        token: Option<String>,
        laufzeit: tokio::runtime::Handle,
        ctx: &egui::Context,
    ) -> Self {
        let app = Arc::new(app);
        let daten = Arc::new(Mutex::new(app.oberflaeche.daten.clone()));
        let braucht_token = !app.datei.tools.is_empty();
        if token.is_none() && braucht_token {
            let mut d = daten.lock().unwrap_or_else(|v| v.into_inner());
            a2ui::setzen(
                &mut d,
                laufzeit::STATUS,
                Value::String(
                    "Fehler: kein Zugang zu Quiver. Die App aus dem Quiver-Fenster öffnen \
                     oder einen Agenten koppeln und QUIVER_TOKEN setzen."
                        .into(),
                ),
            );
        }
        let (senden, fragen) = mpsc::channel();
        let sitzung = Self {
            werkzeuge: Arc::new(Quiver::neu(url, token.clone().unwrap_or_default())),
            frager: Arc::new(Frager {
                senden: Mutex::new(senden),
                ctx: ctx.clone(),
            }),
            fragen,
            offen: None,
            app,
            daten,
            laufzeit,
        };
        if token.is_some() || !braucht_token {
            sitzung.beim_oeffnen(ctx);
        }
        sitzung
    }

    /// Die Abläufe aus `onOpen`, nacheinander.
    fn beim_oeffnen(&self, ctx: &egui::Context) {
        let (app, daten, werkzeuge, frager, ctx) = (
            self.app.clone(),
            self.daten.clone(),
            self.werkzeuge.clone(),
            self.frager.clone(),
            ctx.clone(),
        );
        self.laufzeit.spawn(async move {
            for name in &app.datei.on_open {
                let leer = Map::new();
                let ok = laufzeit::ausfuehren(&app, name, &leer, &daten, &*werkzeuge, &*frager)
                    .await
                    .is_ok();
                ctx.request_repaint();
                if !ok {
                    break;
                }
            }
        });
    }

    fn ablauf(&self, name: String, kontext: Map<String, Value>, ctx: &egui::Context) {
        let (app, daten, werkzeuge, frager, ctx) = (
            self.app.clone(),
            self.daten.clone(),
            self.werkzeuge.clone(),
            self.frager.clone(),
            ctx.clone(),
        );
        self.laufzeit.spawn(async move {
            let _ =
                laufzeit::ausfuehren(&app, &name, &kontext, &daten, &*werkzeuge, &*frager).await;
            ctx.request_repaint();
        });
    }

    /// Ein Bild: Statuszeile (nur wenn sie etwas zu sagen hat), Oberfläche,
    /// offene Rückfrage.
    pub fn zeichnen(&mut self, ui: &mut egui::Ui, f: Farben) {
        let ctx = ui.ctx().clone();
        if self.offen.is_none() {
            self.offen = self.fragen.try_recv().ok();
        }
        let (status, beschaeftigt) = {
            let d = self.daten.lock().unwrap_or_else(|v| v.into_inner());
            (
                a2ui::als_text(a2ui::holen(&d, laufzeit::STATUS)),
                a2ui::wahr(a2ui::holen(&d, laufzeit::BESCHAEFTIGT)),
            )
        };
        if beschaeftigt || !status.is_empty() {
            statuszeile(ui, &f, &status, beschaeftigt);
        }
        let ereignisse = egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(f.bg_canvas)
                    .inner_margin(egui::Margin::same(thema::SPACE_4 as i8)),
            )
            .show(ui, |ui| {
                let mut d = self.daten.lock().unwrap_or_else(|v| v.into_inner());
                let mut z = Zeichner {
                    oberflaeche: &self.app.oberflaeche,
                    daten: &mut d,
                    f: &f,
                    ereignisse: Vec::new(),
                };
                z.zeichnen(ui);
                z.ereignisse
            })
            .inner;
        for e in ereignisse {
            self.ablauf(e.name, e.kontext, &ctx);
        }
        self.rueckfrage(&ctx, &f);
    }

    fn rueckfrage(&mut self, ctx: &egui::Context, f: &Farben) {
        let mut antwort = None;
        if let Some((frage, _)) = &self.offen {
            egui::Modal::new(egui::Id::unique("rueckfrage")).show(ctx, |ui| {
                ui.set_max_width(bausteine::FELDBREITE_MAX);
                ui.label(
                    egui::RichText::new("Bestätigen")
                        .font(egui::FontId::new(thema::FONT_SIZE_LG, thema::fett())),
                );
                ui.add_space(thema::SPACE_2);
                ui.label(frage.as_str());
                ui.add_space(thema::SPACE_4);
                ui.horizontal(|ui| {
                    if hauptknopf(ui, f, "Ausführen").clicked() {
                        antwort = Some(true);
                    }
                    if ui.button("Abbrechen").clicked()
                        || ui.input(|i| i.key_pressed(egui::Key::Escape))
                    {
                        antwort = Some(false);
                    }
                });
            });
        }
        if let Some(ja) = antwort {
            if let Some((_, sender)) = self.offen.take() {
                let _ = sender.send(ja);
            }
        }
    }
}

fn statuszeile(ui: &mut egui::Ui, f: &Farben, status: &str, beschaeftigt: bool) {
    let fehler = status.starts_with("Fehler");
    let ctx = ui.ctx().clone();
    egui::Panel::bottom("status")
        .frame(
            egui::Frame::new()
                .fill(f.bg_panel)
                .stroke(egui::Stroke::new(thema::SIZE_BORDER, f.border_subtle))
                .inner_margin(egui::Margin::symmetric(
                    thema::SPACE_4 as i8,
                    thema::SPACE_2 as i8,
                )),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = thema::SPACE_2;
                if beschaeftigt {
                    ui.add(
                        egui::Spinner::new()
                            .size(thema::FONT_SIZE_MD)
                            .color(f.accent_default),
                    );
                    ctx.request_repaint_after(Duration::from_millis(100));
                } else {
                    let (icon, farbe) = if fehler {
                        ("circle-alert", f.status_error)
                    } else {
                        ("info", f.text_muted)
                    };
                    if let Some(bild) = crate::stil::icon(icon, thema::FONT_SIZE_MD, farbe) {
                        ui.add(bild);
                    }
                }
                let ton = if fehler { Ton::Fehler } else { Ton::Leise };
                ui.label(bausteine::text(f, status, ton));
            });
        });
}

/// Eine App als eigenes Programmfenster: eigener Prozess, eigenes Symbol in
/// Taskleiste und Dock (eframe setzt das Icon zur Laufzeit), `app_id` für
/// Wayland und X11. Läuft, bis das Fenster zu ist.
///
/// `thema`: fest (aus den Einstellungen des Clients) oder `None` = wie das
/// System.
pub fn fenster_zeigen(
    app: App,
    url: String,
    token: Option<String>,
    thema: Option<thema::Thema>,
) -> Result<(), String> {
    struct Fenster {
        sitzung: Sitzung,
        _laufzeit: tokio::runtime::Runtime,
        angewandt: Option<thema::Thema>,
        fest: Option<thema::Thema>,
    }
    impl eframe::App for Fenster {
        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            let gewuenscht = self.fest.unwrap_or(match ui.ctx().system_theme() {
                Some(egui::Theme::Light) => thema::Thema::Hell,
                _ => thema::Thema::Dunkel,
            });
            if self.angewandt != Some(gewuenscht) {
                thema::anwenden(ui.ctx(), gewuenscht);
                self.angewandt = Some(gewuenscht);
            }
            self.sitzung.zeichnen(ui, *gewuenscht.farben());
        }
    }

    let optionen = eframe::NativeOptions {
        viewport: crate::verknuepfung::viewport(&app),
        ..Default::default()
    };
    let name = app.datei.name.clone();
    eframe::run_native(
        &name,
        optionen,
        Box::new(move |cc| {
            // Nicht `einrichten`: dort fängt das Hauptfenster Cmd+Q ab. Eine
            // App ist ein eigenes Programm, Cmd+Q / Strg+Q beendet sie.
            thema::schriften(&cc.egui_ctx);
            egui_extras::install_image_loaders(&cc.egui_ctx);
            let laufzeit = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .thread_name("quiver-app")
                .enable_all()
                .build()?;
            let sitzung = Sitzung::neu(app, url, token, laufzeit.handle().clone(), &cc.egui_ctx);
            Ok(Box::new(Fenster {
                sitzung,
                _laufzeit: laufzeit,
                angewandt: None,
                fest: thema,
            }))
        }),
    )
    .map_err(|e| e.to_string())
}
