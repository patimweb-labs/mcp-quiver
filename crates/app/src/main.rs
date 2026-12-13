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

use eframe::egui;
use quiver_app::paket::{self, App};
use quiver_app::sitzung::Sitzung;
use quiver_app::verknuepfung;
use quiver_oberflaeche::thema::{self, Thema};

const URL_VORGABE: &str = "http://127.0.0.1:8741/mcp";

struct Fenster {
    sitzung: Sitzung,
    _laufzeit: tokio::runtime::Runtime,
    thema: Option<Thema>,
    fest: Option<Thema>,
}

impl eframe::App for Fenster {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let gewuenscht = self.fest.unwrap_or(match ui.ctx().system_theme() {
            Some(egui::Theme::Light) => Thema::Hell,
            _ => Thema::Dunkel,
        });
        if self.thema != Some(gewuenscht) {
            thema::anwenden(ui.ctx(), gewuenscht);
            self.thema = Some(gewuenscht);
        }
        self.sitzung.zeichnen(ui, *gewuenscht.farben());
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
    let url = std::env::var("QUIVER_URL").unwrap_or_else(|_| URL_VORGABE.to_string());
    let token = token_fuer(&app);
    let fest = std::env::var("QUIVER_THEMA")
        .ok()
        .map(|n| Thema::aus_name(&n));
    let viewport = verknuepfung::viewport(&app);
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
            let laufzeit = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()?;
            let sitzung = Sitzung::neu(app, url, token, laufzeit.handle().clone(), &cc.egui_ctx);
            Ok(Box::new(Fenster {
                sitzung,
                _laufzeit: laufzeit,
                thema: None,
                fest,
            }))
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
            let dateien = verknuepfung::installieren(
                &roh,
                token.as_deref(),
                verknuepfung::Start::Eigenstaendig,
            )?;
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
