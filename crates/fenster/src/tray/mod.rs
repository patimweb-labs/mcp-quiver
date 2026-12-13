// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Tray-Symbol: Fenster öffnen, Autostart schalten, beenden — auf allen drei
//! Plattformen dieselbe Liste.
//!
//! - Linux: StatusNotifierItem über `ksni` (KDE, GNOME mit AppIndicator, Xfce …)
//! - Windows / macOS: Infobereich bzw. Menüleiste über `tray-icon`
//!
//! Das Menü ist eine Ableitung aus dem Modell ([`crate::logik::tray_menu`]):
//! [`TrayZustand`] hält die Einträge, die Plattform-Teile zeichnen sie nur.
//! Was das Fenster tun soll (zeigen, beenden), geht als [`Befehl`] an die
//! Anwendung in [`crate::app`]; damit funktioniert es auch, wenn das Fenster
//! gerade weggelegt ist.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use eframe::egui;

use crate::logik::TrayEintrag;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::Tray;

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod native;
#[cfg(any(target_os = "windows", target_os = "macos"))]
pub use native::Tray;

/// Andere Plattformen (BSD …): kein Tray; das Fenster bleibt der einzige Weg.
#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub struct Tray;

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
impl Tray {
    pub fn starten(_: TrayZustand) -> Option<Self> {
        None
    }

    pub fn setzen(&self, _: Vec<TrayEintrag>) {}

    pub fn auffrischen(&self) {}
}

pub mod symbol;

/// Wie ein Fenster „weggelegt" wird.
///
/// Unter **Wayland** lässt sich ein Fenster weder verstecken noch wieder
/// hervorholen — es gibt kein `unmap`; dort wird **minimiert**. Unter Windows
/// und macOS wird versteckt (und für das Tray braucht es dort ohnehin eine
/// laufende Ereignisschleife, die es ohne Fenster nicht gäbe). Unter **X11**
/// (auch XWayland) geht Verstecken wie dort, deshalb entscheidet das die
/// Sitzung zur Laufzeit und nicht das Betriebssystem beim Übersetzen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weglegen {
    /// Das Fenster bleibt in der Taskleiste, nur verkleinert.
    Minimieren,
    /// Das Fenster verschwindet ganz — nur das Tray bleibt. Unter Windows nimmt
    /// `ShowWindow(SW_HIDE)` dabei die Schaltfläche aus der Taskleiste mit; ein
    /// eigener Eingriff (`WS_EX_TOOLWINDOW`, `with_taskbar(false)`) ist nicht
    /// nötig — und wäre unter macOS auch keiner, dort schaltet
    /// [`crate::auftritt`] die Aktivierungsrichtlinie um.
    Verstecken,
}

/// Was diese Sitzung kann — reine Funktion, damit sie prüfbar ist.
///
/// `wayland` und `x11` sagen, was die Sitzung anbietet. Ohne beides (etwa in
/// einem Test ohne Bildschirm) bleibt es beim Minimieren: das ist der Fall,
/// der überall funktioniert.
pub const fn weglegen_art(wayland: bool, x11: bool) -> Weglegen {
    if !cfg!(target_os = "linux") {
        return Weglegen::Verstecken;
    }
    if wayland || !x11 {
        Weglegen::Minimieren
    } else {
        Weglegen::Verstecken
    }
}

/// Die Sitzung dieses Prozesses: läuft Wayland, läuft X11?
pub fn sitzung() -> (bool, bool) {
    sitzung_aus(|name| std::env::var(name).ok())
}

/// Wie [`sitzung`], mit nachschlagbarer Umgebung (Test).
///
/// `WAYLAND_DISPLAY` und `XDG_SESSION_TYPE=wayland` stehen für Wayland,
/// `DISPLAY` und `XDG_SESSION_TYPE=x11` für X11.
pub fn sitzung_aus(lesen: impl Fn(&str) -> Option<String>) -> (bool, bool) {
    let gesetzt = |name: &str| lesen(name).is_some_and(|wert| !wert.trim().is_empty());
    let art = lesen("XDG_SESSION_TYPE").unwrap_or_default();
    let wayland = gesetzt("WAYLAND_DISPLAY") || art.trim().eq_ignore_ascii_case("wayland");
    let x11 = gesetzt("DISPLAY") || art.trim().eq_ignore_ascii_case("x11");
    (wayland, x11)
}

/// Was das Fenster tun soll.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Befehl {
    /// Fenster zeigen und in den Vordergrund holen.
    Zeigen,
    /// Kern sauber anhalten und das Programm beenden.
    Beenden,
    /// Autostart ein- oder ausschalten.
    AutostartUmschalten,
    /// Sofort beim Server nachfragen, ob es neue Programme gibt (Nachtrag zu
    /// Aufgabe 37).
    ToolsAktualisieren,
    /// Eine installierte Quiver-App öffnen (`quiver --app <id>`, auch über
    /// die zweite Instanz). Die Kennung ist geprüft.
    AppOeffnen(String),
}

/// Was das Tray-Menü zeigt und wohin seine Klicks gehen. Geteilt zwischen
/// Tray, Anwendung und der Anforderung einer zweiten Instanz.
#[derive(Clone)]
pub struct TrayZustand {
    /// Die Einträge, abgeleitet aus dem Modell (siehe `logik::tray_menu`).
    menu: Arc<Mutex<Vec<TrayEintrag>>>,
    /// Wohin Klicks gehen.
    befehle: Sender<Befehl>,
    /// Womit sich das Fenster wecken lässt (auch wenn es versteckt ist).
    wecker: Arc<Mutex<Option<egui::Context>>>,
}

impl TrayZustand {
    pub fn neu(befehle: Sender<Befehl>) -> Self {
        Self {
            menu: Arc::default(),
            befehle,
            wecker: Arc::default(),
        }
    }

    /// Das Fenster wecken: nur dann läuft `App::logic`, wenn nichts zu sehen ist.
    pub fn wecken_mit(&self, ctx: egui::Context) {
        *self.wecker.lock().unwrap_or_else(|e| e.into_inner()) = Some(ctx);
    }

    /// Die Einträge setzen — nur, wenn sie sich geändert haben.
    pub fn setzen(&self, eintraege: Vec<TrayEintrag>) {
        let mut menu = self.menu.lock().unwrap_or_else(|e| e.into_inner());
        if *menu != eintraege {
            *menu = eintraege;
        }
    }

    pub fn menu(&self) -> Vec<TrayEintrag> {
        self.menu.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Einen Befehl abgeben und das Fenster wecken, damit es ihn ausführt.
    pub fn senden(&self, befehl: Befehl) {
        let _ = self.befehle.send(befehl);
        self.wecken();
    }

    fn wecken(&self) {
        if let Some(ctx) = self
            .wecker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            ctx.request_repaint();
        }
    }
}

/// Das Fenster zeigen und nach vorn holen.
pub fn zeigen(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
}

/// Das Fenster weggelegt — der Kern läuft weiter (AGENTS.md: Hintergrundbetrieb).
pub fn weglegen(ctx: &egui::Context) {
    ctx.send_viewport_cmd(weglegen_befehl());
}

/// Der Befehl, der das Fenster weglegt. Eigene Funktion, damit ein Test ihn
/// mit dem vergleichen kann, den die Anwendung wirklich schickt.
///
/// Unter Windows ist `Visible(false)` das, was die Taskleiste leert (siehe
/// [`Weglegen::Verstecken`]); unter macOS kommt die Umschaltung der
/// Aktivierungsrichtlinie hinzu ([`crate::auftritt::anwenden`]), weil Dock und
/// Cmd+Tab nicht am Fenster hängen, sondern an der Anwendung.
pub fn weglegen_befehl() -> egui::ViewportCommand {
    match weglegen_art_from_env() {
        Weglegen::Minimieren => egui::ViewportCommand::Minimized(true),
        Weglegen::Verstecken => egui::ViewportCommand::Visible(false),
    }
}

fn weglegen_art_from_env() -> Weglegen {
    let (wayland, x11) = sitzung();
    weglegen_art(wayland, x11)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wayland kann nicht verstecken: dort wird minimiert. Sonst wird
    /// versteckt — und das Fenster verschwindet aus der Taskleiste.
    #[test]
    fn verstecken_nur_wo_die_sitzung_es_kann() {
        if !cfg!(target_os = "linux") {
            // macOS und Windows: die Sitzungsart spielt keine Rolle.
            for (wayland, x11) in [(true, true), (true, false), (false, true), (false, false)] {
                assert_eq!(
                    weglegen_art(wayland, x11),
                    Weglegen::Verstecken,
                    "nur unter Linux hängt es an der Sitzung"
                );
            }
            return;
        }
        // Wayland: immer minimieren, auch mit XWayland.
        assert_eq!(weglegen_art(true, true), Weglegen::Minimieren);
        assert_eq!(weglegen_art(true, false), Weglegen::Minimieren);
        // X11 ohne Wayland: verstecken.
        assert_eq!(weglegen_art(false, true), Weglegen::Verstecken);
        // Ohne Bildschirm (Test, Server): der Weg, der überall funktioniert.
        assert_eq!(weglegen_art(false, false), Weglegen::Minimieren);
    }

    /// Die Sitzung wird an der Umgebung erkannt, nicht am Betriebssystem.
    #[test]
    fn die_sitzung_kommt_aus_der_umgebung() {
        let umgebung = |werte: Vec<(&'static str, &'static str)>| {
            move |name: &str| {
                werte
                    .iter()
                    .find(|(schluessel, _)| *schluessel == name)
                    .map(|(_, wert)| (*wert).to_string())
            }
        };
        // Wayland-Sitzung mit XWayland: Wayland gewinnt.
        assert_eq!(
            sitzung_aus(umgebung(vec![
                ("WAYLAND_DISPLAY", "wayland-0"),
                ("DISPLAY", ":0"),
            ])),
            (true, true)
        );
        // X11-Sitzung: kein Wayland.
        assert_eq!(
            sitzung_aus(umgebung(vec![("DISPLAY", ":0")])),
            (false, true)
        );
        // Was die Sitzung selbst sagt, gilt auch ohne Anzeige-Variablen.
        assert_eq!(
            sitzung_aus(umgebung(vec![("XDG_SESSION_TYPE", "wayland")])),
            (true, false)
        );
        assert_eq!(
            sitzung_aus(umgebung(vec![("XDG_SESSION_TYPE", "x11")])),
            (false, true)
        );
        // Nichts gesetzt: keine Sitzung, kein Verstecken.
        assert_eq!(sitzung_aus(umgebung(vec![])), (false, false));
        // Leere Werte zählen nicht als Angabe.
        assert_eq!(
            sitzung_aus(umgebung(vec![("WAYLAND_DISPLAY", "  ")])),
            (false, false)
        );
    }

    /// Der Befehl zum Weglegen und der, den die Anwendung schickt, sind
    /// derselbe — der Test in `app` vergleicht damit.
    #[test]
    fn weglegen_schickt_entweder_minimieren_oder_verstecken() {
        let befehl = weglegen_befehl();
        assert!(
            befehl == egui::ViewportCommand::Minimized(true)
                || befehl == egui::ViewportCommand::Visible(false),
            "unerwarteter Befehl: {befehl:?}"
        );
    }
}
