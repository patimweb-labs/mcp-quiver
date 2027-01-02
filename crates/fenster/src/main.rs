// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! `quiver` — das Client-Fenster.
//!
//! * ohne Argument: Fenster, Kern und Tray
//! * `--background` (weiter auch `--hintergrund`): nur Tray und Kern; das
//!   Fenster öffnet sich auf Wunsch
//! * `--headless`: nur der Kern, ohne Fenster und ohne Tray, bis Strg+C
//! * `--app <id>`: eine installierte Quiver-App als eigenes Fenster öffnen –
//!   in der laufenden Instanz, sonst startet quiver weggelegt und öffnet sie
//! * `--autostart-an`, `--autostart-aus`, `--autostart-stand`: den Autostart
//!   setzen bzw. melden und enden, ohne Fenster und ohne Kern (Skripte, CI,
//!   Fehlersuche)
//!
//! Der MCP-Endpunkt und der Abgleich laufen in allen drei Fällen weiter, auch
//! wenn kein Fenster zu sehen ist.

// Unter Windows kein zusätzliches Konsolenfenster im Release-Bau.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::Write as _;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::mpsc;

use eframe::egui;
use quiver_client::{Kern, KernKonfig};
use quiver_fenster::app::{Fenster, KernZugang};
use quiver_fenster::auftritt::{self, Auftritt, Lage};
use quiver_fenster::ende::{EndeFahne, EndeGrund};
use quiver_fenster::kern::EchterKern;
use quiver_fenster::modell::Sicht;
use quiver_fenster::profil::Einstellungen;
use quiver_fenster::tray::{self, Tray, TrayZustand};
use quiver_fenster::{autostart, ende, instanz, logdatei, logik};

fn main() -> anyhow::Result<()> {
    let argumente = logik::argumente(std::env::args().skip(1));
    // Der Selbsttest vor allem anderen: kein Protokoll, kein Profil, kein
    // Fenster. Er ist die Frage „startet diese Fassung überhaupt?“ (39).
    if argumente.selbsttest {
        println!(
            "quiver {} – Selbsttest in Ordnung",
            quiver_client::CLIENT_VERSION
        );
        return Ok(());
    }
    // Das Protokoll steht vor allem anderen fest, was in eine Datei gehört:
    // beim Anmelden startet quiver ohne Konsole, dort ist stderr leer.
    let konfig = kernkonfig(KernKonfig::standard(), |name| std::env::var(name).ok());
    einrichten_log(&konfig.profil);
    // Der Autostart lässt sich auch ohne Fenster schalten: für Skripte der
    // Verwaltung, für die Fehlersuche und für den Rauchtest in der CI. Das
    // läuft **vor** der Instanzprüfung – es braucht weder Fenster noch Kern
    // noch Profilsperre.
    if let Some(auftrag) = argumente.autostart {
        return autostart_auftrag(auftrag);
    }
    // Nach dem Umzug ist Quiver nur noch der Weg zu WyrmForge: alte
    // Verknüpfungen und der Autostart öffnen es, mit denselben Argumenten.
    if argumente.app_fenster.is_none() && nachfolger_starten(&konfig, argumente.kopflos)? {
        return Ok(());
    }
    // Der Prozess einer Quiver-App: kein Kern, keine Profilsperre – nur das
    // Fenster der App, mit dem Zugang aus stdin.
    if let Some(id) = &argumente.app_fenster {
        return app_fenster(&konfig.profil, id);
    }
    // Nur eine Instanz je Profil (Paket 3): Läuft schon eine, zeigt sie ihr
    // Fenster und dieser Start endet. Erkannt wird sie an der Sperrdatei im
    // Profil; der Port darin ist nur zum Zeigen da. Geprüft wird **vor** dem
    // Umzug der Namen – eine laufende alte Fassung hält noch die alten
    // Sperrdateien.
    // `--app <id>`: läuft quiver schon, öffnet die App dort. Sonst startet
    // quiver weggelegt (nur Tray) und öffnet die App selbst.
    let app = argumente
        .app
        .clone()
        .filter(|id| quiver_app::verknuepfung::gueltige_id(id));
    if let Some(id) = &app {
        if instanz::app_anfordern(&konfig.profil, id).is_ok() {
            EndeGrund::ZweiteInstanz.protokollieren();
            return Ok(());
        }
    } else if !argumente.kopflos && instanz::zeigen_anfordern(&konfig.profil).is_ok() {
        EndeGrund::ZweiteInstanz.protokollieren();
        return Ok(());
    }
    // Der Umzug der Namen (0.7 → 0.8) läuft **im Kern, hinter der
    // Profilsperre** – auch bei `--headless`, wo es keine Instanzprüfung
    // davor gibt. So steckt kein zweiter Prozess mitten im Umzug.
    // Die Aufstellung dieses Prozesses: nur Pfade, die dazu gehören, werden
    // angefasst (Marke, Sicherung, Neustart).
    let eigen = konfig.aufstellung.programm.clone();
    let umzug = konfig.clone();
    // Die neue Fassung hat ihren Start nicht bewiesen: zurück auf die alte.
    if let Some(programm) = quiver_client::update::tausch::rueckfall(&konfig.profil, &eigen) {
        neustart_starten(&programm, &eigen);
        return Ok(());
    }
    if argumente.kopflos {
        return kopflos(konfig);
    }
    // Das Fenster läuft, bis es beendet wird. Danach – und **erst** danach, mit
    // freigegebenem Profil – startet eine neue Fassung (Aufgabe 39).
    let (profil, eigen) = {
        let profil = konfig.profil.clone();
        let eigen = konfig.aufstellung.programm.clone();
        fenster(konfig, argumente.hintergrund || app.is_some(), app)?;
        (profil, eigen)
    };
    if let Some(programm) = quiver_client::update::tausch::neustart_uebernehmen(&profil, &eigen) {
        neustart_starten(&programm, &eigen);
    }
    // Gerade umgezogen: das Profil ist frei, WyrmForge übernimmt es.
    nachfolger_starten(&umzug, false)?;
    Ok(())
}

/// WyrmForge starten, wenn dieses Profil umgezogen ist. `false` heißt: Quiver
/// macht selbst weiter.
fn nachfolger_starten(konfig: &KernKonfig, warten: bool) -> anyhow::Result<bool> {
    use quiver_client::umzug;
    let Some(programm) = umzug::nachfolger(&konfig.profil, &konfig.aufstellung) else {
        return Ok(false);
    };
    // Erst der Autostart, dann das Fenster: startet das Gerät neu, soll
    // WyrmForge dastehen und nicht Quiver.
    if autostart::aktiv() {
        let uebergeben = std::process::Command::new(&programm)
            .arg("--autostart-an")
            .status()
            .is_ok_and(|status| status.success());
        if uebergeben {
            if let Err(fehler) = autostart::setzen(false) {
                tracing::warn!("Autostart von Quiver bleibt an: {fehler:#}");
            }
        }
    }
    let argumente: Vec<String> = std::env::args().skip(1).collect();
    match umzug::starten(&programm, &argumente) {
        Ok(mut kind) => {
            tracing::info!("WyrmForge gestartet (PID {})", kind.id());
            if warten {
                kind.wait()?;
            }
            Ok(true)
        }
        Err(fehler) => {
            tracing::warn!("WyrmForge lässt sich nicht starten: {fehler}");
            Ok(false)
        }
    }
}

/// Eine Quiver-App als eigener Prozess (`--app-fenster <id>`, gestartet vom
/// Client). Je App läuft höchstens einer: die Sperre liegt im App-Ordner.
fn app_fenster(profil: &std::path::Path, id: &str) -> anyhow::Result<()> {
    use quiver_app::verknuepfung;
    let app = verknuepfung::lesen(id).map_err(anyhow::Error::msg)?;
    let ordner = verknuepfung::ordner(id).ok_or_else(|| anyhow::anyhow!("kein Datenordner"))?;
    let sperre = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(ordner.join("fenster.lock"))?;
    if sperre.try_lock().is_err() {
        tracing::info!("{id} ist schon offen");
        return Ok(());
    }
    let (url, token) = quiver_fenster::apps::zugang_lesen(std::io::stdin().lock());
    if url.is_empty() {
        anyhow::bail!("kein Zugang: Apps öffnet der Quiver-Client (quiver --app {id})");
    }
    verknuepfung::prozess_kennung_setzen(id);
    // Das Theme folgt der Einstellung im Quiver-Fenster.
    let thema = Einstellungen::laden(profil).thema();
    quiver_app::sitzung::fenster_zeigen(app, url, token, Some(thema))
        .map_err(anyhow::Error::msg)?;
    drop(sperre);
    Ok(())
}

/// Eine neue Fassung starten, ohne auf sie zu warten.
///
/// Sie läuft ohne Argumente: der Benutzer sieht nach dem Update dasselbe
/// Fenster wie vorher, der Tray ist wieder da, und das Profil ist dasselbe
/// (der Kern liest es beim Start).
fn neustart_starten(programm: &std::path::Path, eigen: &std::path::Path) {
    // Letzte Wache: gestartet wird nur das Programm dieser Installation. Was
    // ein Pfad aus einer Datei sagt, entscheidet nicht darüber, was läuft.
    if programm != eigen {
        tracing::warn!(
            "{} gehört nicht zu dieser Installation; es wird nicht gestartet",
            programm.display()
        );
        return;
    }
    match std::process::Command::new(programm).spawn() {
        Ok(kind) => tracing::info!("neue Fassung gestartet (PID {})", kind.id()),
        Err(fehler) => tracing::warn!(
            "die neue Fassung {} lässt sich nicht starten: {fehler}",
            programm.display()
        ),
    }
}

/// Protokoll nach stderr **und** in die Datei im Profil (siehe
/// [`quiver_fenster::logdatei`]). Stufe über `RUST_LOG`.
fn einrichten_log(profil: &std::path::Path) {
    logdatei::einrichten(profil);
}

/// `--autostart-an`, `--autostart-aus`, `--autostart-stand`: den Eintrag
/// setzen bzw. melden und enden.
///
/// Dieselbe Programmlogik wie der Schalter im Fenster und im Tray — nur ohne
/// Klick. Die Antwort steht auf stdout **und** im Protokoll: im Release-Bau
/// unter Windows gibt es keine Konsole, dort ist die Datei der einzige Ort.
fn autostart_auftrag(auftrag: logik::Autostart) -> anyhow::Result<()> {
    if let Some(an) = match auftrag {
        logik::Autostart::An => Some(true),
        logik::Autostart::Aus => Some(false),
        logik::Autostart::Stand => None,
    } {
        autostart::setzen(an)?;
    }
    let an = autostart::aktiv();
    let wort = if an { "an" } else { "aus" };
    // stdout darf fehlen (Release-Bau unter Windows, von Hand gestartet):
    // dann steht die Antwort wenigstens im Protokoll.
    let _ = writeln!(std::io::stdout(), "Autostart {wort}");
    tracing::info!(autostart = an, auftrag = ?auftrag, "Autostart {wort}");
    Ok(())
}

/// Die Konfiguration aus der Umgebung: `QUIVER_PROFILE` verlegt den
/// Profilordner, `QUIVER_MCP_ADDRESS` den MCP-Endpunkt (anderer Port, damit
/// zwei Instanzen — etwa eine Demo und eine zum Ausprobieren — nebeneinander
/// arbeiten können) und `QUIVER_VAULT=memory` nimmt einen Tresor im
/// Arbeitsspeicher statt der Tresor-Datei (zum Ausprobieren ohne Spuren).
///
/// Die alten Namen aus 0.7 (`QUIVER_PROFIL`, `QUIVER_MCP_ADRESSE`,
/// `QUIVER_TRESOR`) werden weiter gelesen und gewinnen, wenn sie gesetzt sind.
fn kernkonfig(mut konfig: KernKonfig, lesen: impl Fn(&str) -> Option<String>) -> KernKonfig {
    let lesen_alt = |neu: &str, alt: &str| quiver_domain::env::with_legacy_aus(&lesen, neu, alt);
    if let Some(pfad) =
        lesen_alt("QUIVER_PROFILE", "QUIVER_PROFIL").filter(|pfad| !pfad.trim().is_empty())
    {
        konfig.profil = PathBuf::from(pfad.trim());
        // WyrmForge übernimmt nur das übliche Profil.
        konfig.umzug_quelle = None;
        // Ein eigenes Profil hat seinen eigenen Tresor.
        konfig.tresor =
            std::sync::Arc::new(quiver_client::DateiTresor::fuer_profil(&konfig.profil));
        // … und seine eigenen Programme und Werkzeug-Daten. Sonst würden zwei
        // Instanzen (Demo und Alltag, siehe `docs/client.de.md`) dieselben
        // Dateien im Datenordner des Geräts tauschen. Der Hauptschlüssel
        // bleibt der des Geräts: er hängt nicht am Profil.
        konfig.datenorte = quiver_client::Datenorte::unter(&konfig.profil);
    }
    if let Some(wert) = lesen_alt("QUIVER_MCP_ADDRESS", "QUIVER_MCP_ADRESSE") {
        match wert.trim().parse::<SocketAddr>() {
            Ok(adresse) => konfig.mcp_adresse = adresse,
            Err(fehler) => tracing::warn!(
                "QUIVER_MCP_ADDRESS ist keine Adresse ({fehler}); bleibe bei {}",
                konfig.mcp_adresse
            ),
        }
    }
    if lesen_alt("QUIVER_VAULT", "QUIVER_TRESOR").is_some_and(|wert| {
        let wert = wert.trim();
        wert == "memory" || wert == "speicher"
    }) {
        konfig.tresor = std::sync::Arc::new(quiver_client::SpeicherTresor::neu());
    }
    konfig
}

/// Nur der Kern, ohne Fenster: Strg+C beendet ihn.
fn kopflos(konfig: KernKonfig) -> anyhow::Result<()> {
    let laufzeit = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let eigen = konfig.aufstellung.programm.clone();
    let kern = laufzeit.block_on(Kern::starten(konfig.clone()))?;
    quiver_client::update::tausch::bestaetigen(&konfig.profil, &eigen);
    tracing::info!("quiver läuft ohne Fenster — Strg+C oder SIGTERM beendet.");
    // Ohne Fenster endet der Lauf auch nach einem automatischen Update
    // (Aufgabe 44): danach startet die neue Fassung wie im Fenster.
    let mut modell = kern.modell();
    let getauscht = async move {
        loop {
            if modell.borrow_and_update().update.endet() {
                return;
            }
            if modell.changed().await.is_err() {
                std::future::pending::<()>().await;
            }
        }
    };
    laufzeit.block_on(async {
        tokio::select! {
            grund = ende::warte_auf_signal() => grund.protokollieren(),
            _ = getauscht => tracing::info!("Update eingespielt — quiver startet neu."),
        }
    });
    laufzeit.block_on(kern.beenden());
    if let Some(programm) =
        quiver_client::update::tausch::neustart_uebernehmen(&konfig.profil, &eigen)
    {
        neustart_starten(&programm, &eigen);
    }
    nachfolger_starten(&konfig, true)?;
    Ok(())
}

/// Fenster, Kern und Tray. Das Fenster ist auch mit `--hintergrund` da, nur
/// weggelegt: `tray-icon` braucht unter macOS und Windows eine laufende
/// Ereignisschleife, und „Fenster öffnen" soll sie nicht erst starten müssen.
fn fenster(konfig: KernKonfig, hintergrund: bool, app: Option<String>) -> anyhow::Result<()> {
    let einstellungen = Einstellungen::laden(&konfig.profil);
    let profil = konfig.profil.clone();

    // Ein Kanal für alles, was von außen kommt: Tray-Klicks und die Bitte
    // einer zweiten Instanz, das Fenster zu zeigen.
    let (befehl_sender, befehl_empfaenger) = mpsc::channel();
    let zustand = TrayZustand::neu(befehl_sender);
    if let Some(id) = app {
        zustand.senden(tray::Befehl::AppOeffnen(id));
    }
    let waechter = match instanz::Waechter::belegen(&konfig.profil, zustand.clone()) {
        Ok(waechter) => Some(waechter),
        Err(fehler) => {
            // Die Sperrdatei ist besetzt, antwortet aber nicht — dann läuft
            // keine Instanz, die das Fenster zeigen könnte; quiver startet
            // trotzdem.
            tracing::warn!("kein Wächter für die zweite Instanz: {fehler}");
            None
        }
    };
    // Der Wächter lebt bis zum Ende von `fenster()`; sein Faden horcht im
    // Hintergrund weiter auf „Fenster zeigen".
    if let Some(waechter) = &waechter {
        tracing::debug!("zweite Instanz meldet sich auf {}", waechter.adresse());
    }

    let eigen = konfig.aufstellung.programm.clone();
    let kern = EchterKern::starten(konfig.clone())?;
    // Die Fassung läuft: der Tausch ist bewiesen, Marke und Sicherung weg.
    quiver_client::update::tausch::bestaetigen(&konfig.profil, &eigen);
    let mut sicht = Sicht::neu(kern.modell(), &einstellungen);
    // Vorgaben der Firma (Aufgabe 34 §3) haben Vorrang vor dem Profil: der
    // Autostart wird gesetzt (nicht nur angezeigt), die Server-Adresse ist fest.
    // Ohne Vorgabe bleibt der Eintrag, wie der Benutzer ihn gestellt hat — er
    // wird aber auf dieses Programm nachgezogen, wenn er auf ein anderes zeigt
    // (`autostart::nachziehen`); eingeschaltet wird dabei nichts.
    sicht.autostart = match sicht.modell.vorgaben.autostart {
        Some(an) => {
            if let Err(fehler) = autostart::setzen(an) {
                tracing::warn!("Autostart laut Vorgabe nicht setzbar: {fehler:#}");
            }
            an
        }
        None => {
            autostart::nachziehen();
            autostart::aktiv()
        }
    };
    let ende_fahne = EndeFahne::neu();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("mcp-quiver")
        .with_app_id("de.weppelmann.mcp-quiver")
        .with_inner_size([1000.0, 720.0])
        .with_min_inner_size([560.0, 460.0]);
    // Das App-Icon (Fensterkopf, Taskleiste, Dock beim Start aus dem Terminal).
    // Im Dock zeichnet macOS das Bild randlos; Apples Raster lässt der Kachel
    // 824 von 1024. Ohne den Rand wäre quiver größer als alle anderen.
    let app_icon: &[u8] = if cfg!(target_os = "macos") {
        include_bytes!("../../../assets/marke/quiver-dock.png")
    } else {
        include_bytes!("../../../assets/marke/quiver-dunkel-256.png")
    };
    match eframe::icon_data::from_png_bytes(app_icon) {
        Ok(icon) => viewport = viewport.with_icon(std::sync::Arc::new(icon)),
        Err(fehler) => tracing::warn!("App-Icon nicht lesbar: {fehler}"),
    }
    if hintergrund {
        viewport = viewport.with_visible(false).with_active(false);
    }
    // Wie quiver nach außen auftritt: beim Start im Hintergrund ohne Dock- und
    // Taskleistensymbol, von Hand gestartet als normales Programm.
    let lage = Lage::aus_fenster(!hintergrund);
    let optionen = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let ergebnis = eframe::run_native(
        "mcp-quiver",
        optionen,
        Box::new(move |cc| {
            quiver_oberflaeche::einrichten(&cc.egui_ctx);
            // Die Aktivierungsrichtlinie steht fest, bevor das erste Bild
            // gezeichnet wird: sonst blitzt beim Anmelden ein Dock-Symbol auf.
            auftritt::anwenden(Auftritt::aus_lage(lage));
            kern.wecken(cc.egui_ctx.clone());
            zustand.wecken_mit(cc.egui_ctx.clone());
            // Das Menü steht schon beim ersten Aufbau — sonst wäre es einen
            // Augenblick lang leer.
            zustand.setzen(logik::tray_menu(
                &sicht.modell,
                sicht.autostart,
                sicht.sprache,
            ));
            let tray = Tray::starten(zustand.clone());
            // Ohne Tray gäbe es keinen Weg zum Fenster — dann gleich zeigen,
            // auch wenn der Hintergrund gewünscht war. Und dann steht quiver
            // auch im Dock und in der Taskleiste: es ist der einzige Weg.
            let lage = match &tray {
                Some(_) => lage,
                None => {
                    tracing::warn!("kein Tray — das Fenster ist der einzige Weg zu quiver.");
                    auftritt::anwenden(Auftritt::Vordergrund);
                    tray::zeigen(&cc.egui_ctx);
                    Lage::Gezeigt
                }
            };
            // Signale (Strg+C, SIGTERM) beenden geordnet und stehen mit
            // Ursache im Protokoll.
            ende::signal_faden(cc.egui_ctx.clone(), ende_fahne.clone(), kern.anhalter());
            let fenster = Fenster::neu(kern, sicht, Some(profil))
                .mit_autostart(Box::new(autostart::setzen))
                .mit_tray(tray, befehl_empfaenger)
                .mit_ende(ende_fahne.clone())
                .mit_lage(lage);
            Ok(Box::new(fenster))
        }),
    );
    // Ein Start ohne Grafik scheitert **hier** und nirgends sonst: unter Windows
    // bringt ein System ohne Treiber (VM, RDP-Sitzung) nur den GDI-Treiber mit
    // OpenGL 1.1 mit, eframe zeichnet über glow und braucht 2.0. Der Release-Bau
    // hat keine Konsole — ohne diese Zeile bleibt als Spur nur „Exitcode 1".
    if let Err(fehler) = &ergebnis {
        tracing::error!("Fenster nicht startbar: {fehler}");
        if let Some(hinweis) = grafik_hinweis(&fehler.to_string()) {
            tracing::error!("{hinweis}");
        }
    }
    ergebnis.map_err(|fehler| anyhow::anyhow!("Fenster nicht startbar: {fehler}"))
}

/// Was neben der Fehlermeldung im Protokoll steht, wenn es an der Grafik lag.
///
/// Geprüft wird der Text des Fehlers, nicht der Rechner: dieselbe Ursache soll
/// dieselbe Zeile ergeben, egal ob sie von glow, glutin oder dem Systemtreiber
/// gemeldet wird. `None` heißt „kein bekannter Fall“ — dann bleibt es beim
/// Fehler selbst, statt einen Hinweis zu raten.
fn grafik_hinweis(fehler: &str) -> Option<&'static str> {
    let klein = fehler.to_lowercase();
    if klein.contains("opengl") {
        Some(
            "Grafik: OpenGL 2.0 fehlt — der Grafiktreiber dieses Systems kann es nicht. \
             Einen Grafiktreiber installieren, oder die Sitzung lokal statt über RDP starten.",
        )
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aus<'a>(werte: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            werte
                .iter()
                .find(|(schluessel, _)| *schluessel == name)
                .map(|(_, wert)| wert.to_string())
        }
    }

    /// Der Fehlertext von eframe kommt von der Kiste darunter und ist nicht
    /// unsere Sache — erkannt wird er trotzdem, und ein fremder Fehler bekommt
    /// keinen Grafik-Hinweis angehängt.
    #[test]
    fn grafikfehler_bekommt_einen_hinweis() {
        let echt = "egui_glow: OpenGL: egui_glow requires opengl 2.0+.";
        let hinweis = grafik_hinweis(echt).expect("bekannter Fall");
        assert!(hinweis.contains("Grafiktreiber"), "{hinweis}");
        assert!(grafik_hinweis("Das Profil ist gesperrt").is_none());
    }

    #[test]
    fn konfiguration_kommt_aus_der_umgebung() {
        let standard = KernKonfig::standard();
        // Ohne Variablen bleibt es beim Standard.
        let gleich = kernkonfig(standard.clone(), aus(&[]));
        assert_eq!(gleich.mcp_adresse, standard.mcp_adresse);
        assert_eq!(gleich.profil, standard.profil);

        // Eigener Port und eigenes Profil: so laufen Demo und Versuch nebeneinander.
        let eigen = kernkonfig(
            standard.clone(),
            aus(&[
                ("QUIVER_MCP_ADDRESS", "127.0.0.1:18741"),
                ("QUIVER_PROFILE", " /tmp/quiver-test "),
            ]),
        );
        assert_eq!(eigen.mcp_adresse.port(), 18741);
        assert_eq!(eigen.profil, PathBuf::from("/tmp/quiver-test"));

        // Unsinn in der Adresse ändert nichts, statt den Start zu verhindern.
        let unsinn = kernkonfig(
            standard.clone(),
            aus(&[("QUIVER_MCP_ADDRESS", "kein-port")]),
        );
        assert_eq!(unsinn.mcp_adresse, standard.mcp_adresse);

        // Leeres Profil zählt nicht als Angabe.
        let leer = kernkonfig(standard.clone(), aus(&[("QUIVER_PROFILE", "  ")]));
        assert_eq!(leer.profil, standard.profil);

        // Tresor im Speicher: keine Tresor-Datei, keine Nachfrage des Systems.
        let speicher = kernkonfig(standard.clone(), aus(&[("QUIVER_VAULT", "memory")]));
        speicher
            .tresor
            .schreiben("probe", "wert")
            .expect("beschreibbar");
        assert_eq!(
            speicher.tresor.lesen("probe").expect("lesbar").as_deref(),
            Some("wert")
        );
    }
}
