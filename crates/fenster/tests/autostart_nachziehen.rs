// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Nachziehen im Zusammenspiel: [`autostart::nachziehen_mit`] liest und
//! schreibt die Datei, die `QUIVER_AUTOSTART_DIR` nennt — **nicht** den echten
//! Autostart-Ordner des Rechners. Ein eigener Testprozess, damit die
//! Umgebungsvariable niemanden sonst stört.
//!
//! Das laufende Programm wird hereingereicht: der Testlauf selbst ist ein
//! Entwickler-Build und dürfte nie nachziehen.

use std::path::{Path, PathBuf};

use quiver_fenster::autostart::{self, Befund};

fn ordner() -> PathBuf {
    let pfad = std::env::temp_dir().join(format!(
        "quiver-autostart-nachziehen-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&pfad).ok();
    std::fs::create_dir_all(&pfad).expect("Ordner");
    pfad
}

/// Der Eintrag, den es auf diesem Rechner wirklich gab: ein Entwickler-Build,
/// den es nicht mehr gibt, mit dem alten Argument.
fn kaputter_eintrag() -> String {
    let alt = Path::new("/Users/ich/quiver/target/release/quiver");
    if cfg!(target_os = "macos") {
        autostart::plist_inhalt(alt).replace(autostart::ARGUMENT, "--hintergrund")
    } else {
        autostart::desktop_inhalt(alt).replace(autostart::ARGUMENT, "--hintergrund")
    }
}

#[test]
fn vorhandener_eintrag_wird_auf_das_laufende_programm_nachgezogen() {
    let ziel = ordner();
    std::env::set_var(autostart::UMGEBUNG, &ziel);
    let programm = Path::new("/Applications/quiver.app/Contents/MacOS/quiver");

    // Kein Eintrag: nichts tun. Autostart schaltet sich nicht von selbst ein.
    assert_eq!(
        autostart::nachziehen_mit(programm, None),
        Befund::Nichts,
        "ohne Eintrag wird nichts angelegt"
    );
    assert!(!autostart::aktiv());

    // Ein kaputter Eintrag wird neu geschrieben — mit dem laufenden Programm
    // und `--background`.
    let datei = autostart::datei().expect("Ziel im Testordner");
    assert!(datei.starts_with(&ziel), "{datei:?} liegt im Testordner");
    std::fs::write(&datei, kaputter_eintrag()).expect("schreibbar");
    assert_eq!(
        autostart::nachziehen_mit(programm, None),
        Befund::Nachziehen(programm.to_path_buf())
    );
    let neu = std::fs::read_to_string(&datei).expect("lesbar");
    assert!(
        neu.contains(&programm.display().to_string()),
        "das laufende Programm steht im Eintrag: {neu}"
    );
    assert!(
        neu.contains(autostart::ARGUMENT),
        "der Eintrag startet im Hintergrund: {neu}"
    );
    assert!(
        !neu.contains("--hintergrund"),
        "das alte Argument ist ersetzt: {neu}"
    );
    assert!(
        !neu.contains("target/release"),
        "der Entwickler-Build ist weg: {neu}"
    );

    // Jetzt passt er und bleibt unangetastet.
    assert_eq!(autostart::nachziehen_mit(programm, None), Befund::Passt);
    assert_eq!(std::fs::read_to_string(&datei).expect("lesbar"), neu);

    // Ein Entwickler-Build zieht nie nach — sonst entstünde genau der Eintrag
    // von vorhin wieder.
    assert_eq!(
        autostart::nachziehen_mit(Path::new("/Users/ich/quiver/target/debug/quiver"), None),
        Befund::Nichts
    );
    assert_eq!(std::fs::read_to_string(&datei).expect("lesbar"), neu);

    // Ein Wegwerf-Pfad (App-Translocation) ebenso wenig.
    assert_eq!(
        autostart::nachziehen_mit(
            Path::new(
                "/private/var/folders/ab/cdef/T/AppTranslocation/9F1E-d/quit/quiver.app/Contents/MacOS/quiver"
            ),
            None
        ),
        Befund::Nichts
    );
    assert_eq!(std::fs::read_to_string(&datei).expect("lesbar"), neu);

    std::fs::remove_dir_all(&ziel).ok();
}
