// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Quiver-Apps im Client: jede offene App ist ein eigenes Fenster (egui-
//! Viewport) mit eigenem Titel, Icon und `app_id` – für das System ein
//! eigenes Programm. Den Zugang zu Quiver holt der Client selbst (ein Agent
//! „App · <Name>“ mit frischem Token, nur im Speicher); eine Token-Datei gibt
//! es nicht.

use std::collections::BTreeMap;

use eframe::egui;
use quiver_app::paket::App;
use quiver_app::sitzung::Sitzung;
use quiver_app::verknuepfung;
use quiver_oberflaeche::thema::Thema;

/// Eine offene App.
struct Offen {
    viewport: egui::ViewportBuilder,
    sitzung: Sitzung,
}

/// Die offenen Apps und die Laufzeit für ihre Tool-Aufrufe.
#[derive(Default)]
pub struct Apps {
    laufzeit: Option<tokio::runtime::Runtime>,
    offen: BTreeMap<String, Offen>,
}

impl Apps {
    /// Ist die App schon offen?
    pub fn ist_offen(&self, id: &str) -> bool {
        self.offen.contains_key(id)
    }

    /// Eine schon offene App nach vorn holen.
    pub fn nach_vorn(&self, ctx: &egui::Context, id: &str) {
        ctx.send_viewport_cmd_to(viewport_id(id), egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd_to(viewport_id(id), egui::ViewportCommand::Focus);
    }

    /// Eine App öffnen. `token` kommt vom Kern; ohne Token zeigt die App,
    /// was fehlt.
    pub fn oeffnen(
        &mut self,
        ctx: &egui::Context,
        app: App,
        url: String,
        token: Option<String>,
    ) -> Result<(), String> {
        let id = app.datei.id.clone();
        if self.ist_offen(&id) {
            self.nach_vorn(ctx, &id);
            return Ok(());
        }
        if self.laufzeit.is_none() {
            self.laufzeit = Some(
                tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .thread_name("quiver-apps")
                    .enable_all()
                    .build()
                    .map_err(|e| e.to_string())?,
            );
        }
        let handle = self
            .laufzeit
            .as_ref()
            .map(|l| l.handle().clone())
            .ok_or("keine Laufzeit")?;
        let viewport = verknuepfung::viewport(&app);
        let sitzung = Sitzung::neu(app, url, token, handle, ctx);
        self.offen.insert(id, Offen { viewport, sitzung });
        ctx.request_repaint();
        Ok(())
    }

    /// Alle offenen Apps zeichnen; geschlossene fallen weg. Läuft in jedem
    /// Bild des Hauptfensters – auch wenn das weggelegt ist.
    pub fn zeichnen(&mut self, ctx: &egui::Context, thema: Thema) {
        let f = *thema.farben();
        let mut zu = Vec::new();
        for (id, offen) in &mut self.offen {
            let schliessen = ctx.show_viewport_immediate(
                viewport_id(id),
                offen.viewport.clone(),
                |ui, _klasse| {
                    offen.sitzung.zeichnen(ui, f);
                    ui.input(|i| i.viewport().close_requested())
                },
            );
            if schliessen {
                zu.push(id.clone());
            }
        }
        for id in zu {
            self.offen.remove(&id);
        }
    }
}

fn viewport_id(app: &str) -> egui::ViewportId {
    egui::ViewportId::from_hash_of(("quiver-app", app))
}
