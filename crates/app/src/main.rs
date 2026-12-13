// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! `quiver-app` – eine Quiver-App als eigenes Fenster (Spike).
//!
//! ```text
//! quiver-app <app.json>                 App öffnen
//! quiver-app pruefen <app.json>         App-Datei prüfen (für Agenten)
//! quiver-app installieren <app.json>    Ablage, Icon, Startmenü; Token aus QUIVER_TOKEN
//! quiver-app entfernen <id>             wieder weg
//! quiver-app anleitung                  Anleitung für Agenten (Markdown)
//! quiver-app katalog                    Bausteine und Funktionen (JSON)
//! quiver-app icons                      alle Icon-Namen
//! ```
//!
//! Umgebung: `QUIVER_URL` (Vorgabe `http://127.0.0.1:8741/mcp`),
//! `QUIVER_TOKEN` (sonst die Datei `token` im Ordner der App),
//! `QUIVER_THEMA` (`dark`, `light`, `mono`; sonst wie das System).

use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use eframe::egui;
use quiver_app::ansicht::Zeichner;
use quiver_app::laufzeit::{self, Rueckfrage, Zukunft};
use quiver_app::paket::{self, App};
use quiver_app::quiver::Quiver;
use quiver_app::{a2ui, verknuepfung};
use quiver_oberflaeche::bausteine::{self, hauptknopf};
use quiver_oberflaeche::thema::{self, Thema, Ton};
use serde_json::{Map, Value};
use tokio::sync::oneshot;

const URL_VORGABE: &str = "http://127.0.0.1:8741/mcp";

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

struct Fenster {
    app: Arc<App>,
    daten: Arc<Mutex<Value>>,
    werkzeuge: Arc<Quiver>,
    frager: Arc<Frager>,
    fragen: mpsc::Receiver<Frage>,
    offen: Option<Frage>,
    laufzeit: tokio::runtime::Runtime,
    thema: Option<Thema>,
    fest: Option<Thema>,
}

impl Fenster {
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

    fn thema_anwenden(&mut self, ctx: &egui::Context) {
        let gewuenscht = self.fest.unwrap_or(match ctx.system_theme() {
            Some(egui::Theme::Light) => Thema::Hell,
            _ => Thema::Dunkel,
        });
        if self.thema != Some(gewuenscht) {
            thema::anwenden(ctx, gewuenscht);
            self.thema = Some(gewuenscht);
        }
    }
}

impl eframe::App for Fenster {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.thema_anwenden(&ctx);
        let f = self.thema.unwrap_or_default().farben();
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
        // Die Statuszeile gibt es nur, wenn sie etwas zu sagen hat.
        if beschaeftigt || !status.is_empty() {
            let fehler = status.starts_with("Fehler");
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
                            if let Some(bild) =
                                quiver_app::stil::icon(icon, thema::FONT_SIZE_MD, farbe)
                            {
                                ui.add(bild);
                            }
                        }
                        let ton = if fehler { Ton::Fehler } else { Ton::Leise };
                        ui.label(bausteine::text(f, status, ton));
                    });
                });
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
                    f,
                    ereignisse: Vec::new(),
                };
                z.zeichnen(ui);
                z.ereignisse
            })
            .inner;
        for e in ereignisse {
            self.ablauf(e.name, e.kontext, &ctx);
        }

        let mut antwort = None;
        if let Some((frage, _)) = &self.offen {
            egui::Modal::new(egui::Id::unique("rueckfrage")).show(&ctx, |ui| {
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

fn app_lesen(pfad: &str) -> Result<(App, String), String> {
    let roh = std::fs::read_to_string(pfad).map_err(|e| format!("{pfad}: {e}"))?;
    Ok((paket::lesen(&roh)?, roh))
}

fn token_fuer(app: &App) -> Option<String> {
    std::env::var("QUIVER_TOKEN")
        .ok()
        .filter(|t| !t.trim().is_empty())
        .or_else(|| {
            let pfad = verknuepfung::ordner(&app.datei.id)?.join("token");
            std::fs::read_to_string(pfad)
                .ok()
                .map(|t| t.trim().to_string())
        })
}

fn oeffnen(pfad: &str) -> Result<(), String> {
    let (app, _) = app_lesen(pfad)?;
    let app = Arc::new(app);
    let url = std::env::var("QUIVER_URL").unwrap_or_else(|_| URL_VORGABE.to_string());
    let token = token_fuer(&app);
    let fest = std::env::var("QUIVER_THEMA")
        .ok()
        .map(|n| Thema::aus_name(&n));
    let daten = Arc::new(Mutex::new(app.oberflaeche.daten.clone()));
    let braucht_token = !app.datei.tools.is_empty();
    if token.is_none() && braucht_token {
        let mut d = daten.lock().unwrap_or_else(|v| v.into_inner());
        a2ui::setzen(
            &mut d,
            laufzeit::STATUS,
            Value::String(format!(
                "Fehler: kein Token. Im Quiver-Fenster unter „Agenten“ einen Agenten „{}“ koppeln und die App mit QUIVER_TOKEN installieren.",
                app.datei.id
            )),
        );
    }
    let werkzeuge = Arc::new(Quiver::neu(url, token.clone().unwrap_or_default()));

    let mut viewport = egui::ViewportBuilder::default()
        .with_title(&app.datei.name)
        .with_app_id(verknuepfung::system_id(&app.datei.id))
        .with_inner_size([1100.0, 720.0])
        .with_min_inner_size([640.0, 420.0]);
    if let Ok((rgba, _)) = verknuepfung::icon_raster(&app.datei.icon) {
        viewport = viewport.with_icon(Arc::new(egui::IconData {
            rgba,
            width: verknuepfung::ICON_PX,
            height: verknuepfung::ICON_PX,
        }));
    }
    let optionen = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let name = app.datei.name.clone();
    eframe::run_native(
        &name,
        optionen,
        Box::new(move |cc| {
            thema::schriften(&cc.egui_ctx);
            egui_extras::install_image_loaders(&cc.egui_ctx);
            let (senden, fragen) = mpsc::channel();
            let frager = Arc::new(Frager {
                senden: Mutex::new(senden),
                ctx: cc.egui_ctx.clone(),
            });
            let laufzeit = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()?;
            let fenster = Fenster {
                app: app.clone(),
                daten,
                werkzeuge,
                frager,
                fragen,
                offen: None,
                laufzeit,
                thema: None,
                fest,
            };
            if token.is_some() || !braucht_token {
                // Beim Öffnen: die Abläufe aus `onOpen` nacheinander.
                let (app, daten, werkzeuge, frager, ctx) = (
                    fenster.app.clone(),
                    fenster.daten.clone(),
                    fenster.werkzeuge.clone(),
                    fenster.frager.clone(),
                    cc.egui_ctx.clone(),
                );
                fenster.laufzeit.spawn(async move {
                    for name in &app.datei.on_open {
                        let leer = Map::new();
                        if laufzeit::ausfuehren(&app, name, &leer, &daten, &*werkzeuge, &*frager)
                            .await
                            .is_err()
                        {
                            break;
                        }
                        ctx.request_repaint();
                    }
                    ctx.request_repaint();
                });
            }
            Ok(Box::new(fenster))
        }),
    )
    .map_err(|e| e.to_string())
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    let argumente: Vec<String> = std::env::args().skip(1).collect();
    let ergebnis = match argumente.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["pruefen", pfad] => app_lesen(pfad).map(|(app, _)| {
            println!(
                "„{}“ ist gültig: {} Bausteine, {} Tools, {} Abläufe.",
                app.datei.name,
                app.oberflaeche.bausteine.len(),
                app.datei.tools.len(),
                app.datei.actions.len()
            );
        }),
        ["installieren", pfad] => app_lesen(pfad).and_then(|(_, roh)| {
            let token = std::env::var("QUIVER_TOKEN").ok().filter(|t| !t.trim().is_empty());
            let dateien = verknuepfung::installieren(&roh, token.as_deref())?;
            for datei in dateien {
                println!("{}", datei.display());
            }
            Ok(())
        }),
        ["entfernen", id] => verknuepfung::entfernen(id),
        ["anleitung"] => {
            print!("{}", quiver_app::ANLEITUNG);
            Ok(())
        }
        ["katalog"] => {
            print!("{}", quiver_app::KATALOG_JSON);
            Ok(())
        }
        ["icons"] => {
            for (name, _) in quiver_app::stil::ICONS {
                println!("{name}");
            }
            Ok(())
        }
        [pfad] if !pfad.starts_with('-') => oeffnen(pfad),
        _ => Err("Aufruf: quiver-app <app.json> | pruefen <app.json> | installieren <app.json> | entfernen <id> | anleitung | katalog | icons".into()),
    };
    if let Err(fehler) = ergebnis {
        eprintln!("quiver-app: {fehler}");
        std::process::exit(1);
    }
}
