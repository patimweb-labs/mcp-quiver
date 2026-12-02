// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Wie quiver nach außen auftritt: mit offenem Fenster wie ein normales
//! Programm (Dock, Cmd+Tab, Taskleiste) oder weggelegt **nur** im Tray bzw. in
//! der Menüleiste.
//!
//! Unter macOS entscheidet die **Aktivierungsrichtlinie** der Anwendung
//! (`NSApplicationActivationPolicy`) darüber, ob ein Dock-Symbol und ein
//! Eintrag in Cmd+Tab erscheinen. Sie lässt sich zur Laufzeit umschalten —
//! deshalb steht in `verteilung/macos/Info.plist.in` weiterhin
//! `LSUIElement=false` (siehe den Kommentar dort).
//!
//! Unter Windows und Linux folgt dasselbe aus dem Fenster selbst: ein mit
//! `Visible(false)` weggelegtes Fenster nimmt seine Schaltfläche aus der
//! Taskleiste mit (`ShowWindow(SW_HIDE)`), ein minimiertes bleibt darin. Dort
//! gibt es also nichts umzuschalten — der Auftritt ist trotzdem derselbe und
//! wird hier beschrieben, damit die drei Plattformen *eine* Sprache sprechen.
//!
//! Die Entscheidung ist eine reine Funktion ([`Auftritt::aus_lage`]): sie lässt
//! sich ohne Fenster prüfen (AGENTS.md §2.4), das Umschalten selbst steht in
//! [`anwenden`].

/// Wo das Fenster gerade steht.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lage {
    /// Das Fenster ist zu sehen.
    Gezeigt,
    /// Das Fenster ist weggelegt — quiver lebt nur im Tray.
    Weggelegt,
}

impl Lage {
    /// Aus dem Schalter „Fenster offen?“ (Start mit `--background`).
    pub const fn aus_fenster(offen: bool) -> Self {
        if offen {
            Lage::Gezeigt
        } else {
            Lage::Weggelegt
        }
    }
}

/// Wie quiver nach außen auftritt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auftritt {
    /// Fenster offen: Dock-Symbol, Cmd+Tab, Taskleisteneintrag.
    Vordergrund,
    /// Fenster weggelegt: nur das Symbol im Tray bzw. in der Menüleiste.
    Hintergrund,
}

impl Auftritt {
    /// Der Auftritt folgt aus der Lage des Fensters — er ist keine eigene
    /// Entscheidung (AGENTS.md §2.3).
    pub const fn aus_lage(lage: Lage) -> Self {
        match lage {
            Lage::Gezeigt => Auftritt::Vordergrund,
            Lage::Weggelegt => Auftritt::Hintergrund,
        }
    }

    /// Steht quiver im Dock (macOS) bzw. in der Taskleiste (Windows, Linux)?
    /// Nur im Vordergrund — im Hintergrund ist das Tray der einzige Ort.
    pub const fn in_taskleiste(self) -> bool {
        matches!(self, Auftritt::Vordergrund)
    }

    /// Ist quiver nur im Tray zu sehen?
    pub const fn nur_im_tray(self) -> bool {
        !self.in_taskleiste()
    }

    /// Beim Wechsel nach vorn die Anwendung aktivieren? Nur dann gibt es ein
    /// Fenster, das den Fokus haben kann.
    pub const fn aktivieren(self) -> bool {
        self.in_taskleiste()
    }

    /// Die Aktivierungsrichtlinie unter macOS.
    pub const fn policy(self) -> Policy {
        match self {
            Auftritt::Vordergrund => Policy::Regular,
            Auftritt::Hintergrund => Policy::Accessory,
        }
    }
}

/// `NSApplicationActivationPolicy` in zwei Werten: `Regular` heißt „normales
/// Programm mit Dock-Symbol“, `Accessory` „nur Menüleiste“.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    Regular,
    Accessory,
}

/// Den Auftritt anwenden.
///
/// Reihenfolge unter macOS: erst die Richtlinie, dann aktivieren. Umgekehrt
/// entstünde ein Fenster ohne Menüleiste bzw. ohne Fokus — die bekannte Falle
/// beim Wechsel `Accessory` → `Regular`.
pub fn anwenden(auftritt: Auftritt) {
    #[cfg(target_os = "macos")]
    macos::anwenden(auftritt);
    #[cfg(not(target_os = "macos"))]
    {
        // Windows und Linux: die Taskleiste folgt dem Fenster selbst
        // (`weglegen` in `tray::mod`), hier gibt es nichts zu schalten.
        let _ = auftritt;
    }
}

/// Die Richtlinie wirklich umschalten (macOS).
#[cfg(target_os = "macos")]
mod macos {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};

    use super::{Auftritt, Policy};

    pub(super) fn anwenden(auftritt: Auftritt) {
        // Die Richtlinie gehört auf den Hauptfaden; eframe lässt die Anwendung
        // dort laufen, und von dort kommen alle Aufrufe hierher. Von einem
        // anderen Faden aus wäre es ein Fehler des Systems — dann bleibt
        // lieber alles, wie es ist, statt abzustürzen.
        let Some(hauptfaden) = MainThreadMarker::new() else {
            tracing::warn!("Auftritt nicht gesetzt: nicht der Hauptfaden");
            return;
        };
        let app = NSApplication::sharedApplication(hauptfaden);
        let policy = match auftritt.policy() {
            Policy::Regular => NSApplicationActivationPolicy::Regular,
            Policy::Accessory => NSApplicationActivationPolicy::Accessory,
        };
        // Der Rückgabewert sagt nur, ob AppKit die Richtlinie übernommen hat;
        // ändert sich nichts, ist das kein Fehler.
        let _ = app.setActivationPolicy(policy);
        if auftritt.aktivieren() {
            // `activateIgnoringOtherApps` ist seit macOS 14 veraltet, tut aber
            // auch dort noch, was wir brauchen (winit macht es genauso).
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offenes_fenster_steht_im_dock_und_in_der_taskleiste() {
        let auftritt = Auftritt::aus_lage(Lage::Gezeigt);
        assert_eq!(auftritt, Auftritt::Vordergrund);
        assert!(auftritt.in_taskleiste(), "Dock bzw. Taskleiste");
        assert!(!auftritt.nur_im_tray());
        assert!(auftritt.aktivieren(), "das Fenster soll nach vorn");
        assert_eq!(auftritt.policy(), Policy::Regular);
    }

    #[test]
    fn weggelegt_ist_nur_das_tray_zu_sehen() {
        let auftritt = Auftritt::aus_lage(Lage::Weggelegt);
        assert_eq!(auftritt, Auftritt::Hintergrund);
        assert!(
            !auftritt.in_taskleiste(),
            "kein Dock- und kein Taskleistensymbol"
        );
        assert!(auftritt.nur_im_tray());
        assert!(!auftritt.aktivieren(), "nichts zu aktivieren");
        assert_eq!(auftritt.policy(), Policy::Accessory);
    }

    #[test]
    fn der_start_entscheidet_die_lage() {
        // `--background` (Autostart): weggelegt, also nur Menüleiste.
        assert_eq!(Lage::aus_fenster(false), Lage::Weggelegt);
        assert_eq!(
            Auftritt::aus_lage(Lage::aus_fenster(false)).policy(),
            Policy::Accessory
        );
        // Von Hand gestartet: Fenster, Dock, Cmd+Tab.
        assert_eq!(Lage::aus_fenster(true), Lage::Gezeigt);
        assert_eq!(
            Auftritt::aus_lage(Lage::aus_fenster(true)).policy(),
            Policy::Regular
        );
    }

    #[test]
    fn jeder_auftritt_hat_eine_eigene_richtlinie() {
        assert_ne!(Policy::Regular, Policy::Accessory);
        assert_ne!(Auftritt::Vordergrund, Auftritt::Hintergrund);
        // Zweimal derselbe Auftritt bleibt derselbe (kein Umschalten).
        assert_eq!(
            Auftritt::aus_lage(Lage::Weggelegt),
            Auftritt::aus_lage(Lage::Weggelegt)
        );
    }

    /// Das Anwenden darf ohne Fenster nichts tun — und nicht abstürzen.
    #[test]
    fn anwenden_ohne_fenster_ist_folgenlos() {
        anwenden(Auftritt::Hintergrund);
        anwenden(Auftritt::Vordergrund);
    }
}
