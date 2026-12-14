// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Der Update-Hinweis als Toast: eine schwebende Karte **unten rechts** über
//! dem Inhalt (Aufgabe 34, als Toast neu gefasst in Aufgabe 39).
//!
//! Früher stand hier ein Kasten über jeder Seite und schob den Inhalt nach
//! unten; schließen ließ er sich nur mit „Später“ und nur, wenn ein Paket
//! bereitlag. Jetzt schwebt er über der Seite (der Inhalt verschiebt sich
//! nicht mehr), hat ein Kreuz oben rechts und merkt sich die geschlossene
//! Version im Profil.
//!
//! Während des Tauschs steht hier derselbe Fortschritt wie beim Laden der
//! Programme (Ring und Text) — ohne Kreuz, denn es läuft etwas. Was zu sehen
//! ist, entscheidet [`crate::logik::update_toast`]; die Ansicht rechnet nicht
//! und schreibt keinen Text selbst.

use eframe::egui;

use crate::app::Aktion;
use crate::bausteine::{self, Icon};
use crate::logik::UpdateToast;
use crate::modell::Sicht;
use crate::texte::{t, Sprache};
use crate::thema::{self, Farben, Ton};

/// Die Breite des Toasts: `size.control-lg` × 9, also rund 360 px — schmal
/// genug, um auch in einem 560 px breiten Fenster neben dem Seitenrand Platz
/// zu haben.
pub const BREITE: f32 = thema::SIZE_CONTROL_LG * 9.0;

/// Der Toast, wenn es einen zu zeigen gibt. Der Abstand zum Fensterrand ist
/// der Seitenrand ([`bausteine::SEITENRAND`]), damit der Toast auf einer Linie
/// mit dem Inhalt endet.
pub fn zeigen(ctx: &egui::Context, sicht: &mut Sicht) -> Vec<Aktion> {
    let mut aktionen = Vec::new();
    let Some(toast) = sicht.update_toast() else {
        return aktionen;
    };
    let f = *sicht.thema.farben();
    let sprache = sicht.sprache;

    let rand = bausteine::SEITENRAND;
    // Rund 360 px — und weniger, wenn das Fenster samt Rändern nicht so breit
    // ist (dann bleibt der Toast trotzdem innerhalb des Fensters).
    let breite = (ctx.content_rect().width() - 2.0 * rand).min(BREITE);

    // Kurzes Einblenden von unten — nur wenn das Thema Bewegung erlaubt
    // (`animation_time > 0`; bei `0` steht der Toast sofort da).
    // Die Kennung trägt den Text: eine neuere Version blendet neu ein.
    let zeit = ctx.global_style().animation_time;
    let ein = if zeit > 0.0 {
        ctx.animate_bool_with_time(
            egui::Id::unique(("update-toast-einblenden", &toast.titel)),
            true,
            zeit,
        )
    } else {
        1.0
    };
    let versatz = rand + (1.0 - ein) * thema::SPACE_3;

    egui::Area::new(egui::Id::unique("update-toast"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-rand, -versatz))
        .fade_in(false)
        .show(ctx, |ui| {
            ui.multiply_opacity(ein);
            ui.set_max_width(breite);
            egui::Frame::new()
                .fill(f.bg_raised)
                .stroke(egui::Stroke::new(thema::SIZE_BORDER, f.border_strong))
                .corner_radius(egui::CornerRadius::same(thema::RADIUS_MD as u8))
                .inner_margin(egui::Margin::same(thema::SPACE_4 as i8))
                .show(ui, |ui| {
                    ui.set_width(breite - 2.0 * thema::SPACE_4);
                    ui.spacing_mut().item_spacing.y = thema::SPACE_2;
                    if toast.dreht {
                        laeuft(ui, &f, &toast);
                    } else {
                        kopf(ui, &f, &toast, sprache, sicht);
                        if let Some(text) = &toast.text {
                            // Klein darunter — außer bei einem Fehler: der
                            // kann ein Pfad ohne Leerzeichen sein und bricht
                            // deshalb überall (`absatz`).
                            if toast.ton == Ton::Fehler {
                                bausteine::absatz(ui, &f, text.clone(), Ton::Fehler);
                            } else {
                                ui.add(
                                    egui::Label::new(bausteine::text(&f, text, Ton::Leise).small())
                                        .wrap(),
                                );
                            }
                        }
                        knoepfe(ui, &f, &toast, sprache, &mut aktionen);
                    }
                });
        });

    aktionen
}

/// Läuft der Tausch (oder ist er durch)? Ring und Text wie beim Laden der
/// Programme — kein Kreuz, keine Knöpfe.
fn laeuft(ui: &mut egui::Ui, f: &Farben, toast: &UpdateToast) {
    if ui.style().animation_time > 0.0 {
        bausteine::status_dreht(ui, f, toast.ton, &toast.titel);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    } else {
        // Ohne Bewegung dreht sich nichts: dann steht der Text für sich.
        bausteine::status(ui, f, toast.ton, &toast.titel);
    }
}

/// Die Kopfzeile: Zeichen, Titel und — ganz rechts — das Kreuz. Alles steht
/// mittig auf einer Linie; das Kreuz ist ein festes Quadrat am rechten Rand.
fn kopf(ui: &mut egui::Ui, f: &Farben, toast: &UpdateToast, sprache: Sprache, sicht: &mut Sicht) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = thema::SPACE_2;
        let icon = match toast.ton {
            Ton::Fehler => Icon::Hinweis,
            _ => Icon::Paket,
        };
        bausteine::icon(ui, f, icon, toast.ton);
        // Das Kreuz bekommt seinen Platz vorab: sonst nähme der umbrechende
        // Titel die ganze Zeile und schöbe es aus der Karte.
        let platz = if toast.schliessen {
            thema::SIZE_CONTROL_SM + thema::SPACE_2
        } else {
            0.0
        };
        let titel_breite = (ui.available_width() - platz).max(0.0);
        ui.scope(|ui| {
            ui.set_max_width(titel_breite);
            ui.label(
                egui::RichText::new(&toast.titel)
                    .font(egui::FontId::new(thema::FONT_SIZE_MD, thema::fett()))
                    .color(thema::ton(f, toast.ton)),
            );
        });
        if toast.schliessen {
            // Den Rest der Zeile freilassen, damit das Kreuz rechts sitzt.
            let frei = ui.available_width() - thema::SIZE_CONTROL_SM;
            if frei > 0.0 {
                ui.add_space(frei);
            }
            // Der Name ist Hinweis **und** zugänglicher Name des Kreuzes.
            let name = t(sprache, "update.schliessen");
            if bausteine::schliessen_knopf(ui, f, &name).clicked() {
                sicht.update_toast_schliessen();
            }
        }
    });
}

/// „Jetzt aktualisieren“ (falls angeboten), der Link auf die Änderungen und
/// „Erneut prüfen“ — umbrechend, damit auf 360 px alles Platz findet.
fn knoepfe(
    ui: &mut egui::Ui,
    f: &Farben,
    toast: &UpdateToast,
    sprache: Sprache,
    aktionen: &mut Vec<Aktion>,
) {
    bausteine::leiste(ui, |ui| {
        // Die Hauptaktion zuerst und mit Akzent; der Link steht zuletzt, damit
        // er allein umbricht statt einen Knopf zu verdrängen.
        if toast.installieren
            && bausteine::hauptknopf_mit(ui, f, Icon::Herunterladen, &t(sprache, "update.jetzt"))
                .clicked()
        {
            aktionen.push(Aktion::UpdateInstallieren);
        }
        if bausteine::knopf(ui, f, Icon::Neuladen, &t(sprache, "update.pruefen")).clicked() {
            aktionen.push(Aktion::UpdatePruefen);
        }
        // Der Link führt zur Veröffentlichung; geöffnet wird er vom System,
        // nicht von quiver.
        if let Some(link) = &toast.aenderungen {
            ui.add(egui::Hyperlink::from_label_and_url(
                bausteine::text(f, t(sprache, "update.aenderungen"), Ton::Leise).small(),
                link,
            ));
        }
    });
}
