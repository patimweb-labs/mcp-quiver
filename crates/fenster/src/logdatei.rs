// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Das Protokoll des Clients: auf stderr **und** in eine Datei im Profil.
//!
//! Warum eine Datei? Seit 0.12 startet quiver beim Anmelden mit `--background`,
//! und der Release-Bau ist unter Windows ein Programm ohne Konsole
//! (`windows_subsystem = "windows"`, siehe `main.rs`). Dort geht stderr ins
//! Leere: ein Start, der beim Anmelden früh abbricht — Profil nicht schreibbar,
//! Tray nicht verfügbar, Eintrag von Windows abgeschaltet — hinterlässt keine
//! Spur, und niemand kann nachsehen, warum quiver nicht kam.
//!
//! Deshalb schreibt der Client zusätzlich nach `<profil>/quiver.log`. Die Datei
//! gehört dem Profil und wird wie alles darin auf 0600 gehalten
//! ([`quiver_client::rechte`]). Sie wächst nicht unbegrenzt: ist sie beim Start
//! größer als [`GROESSE_MAX`], beginnt sie neu — ein Protokoll von heute ist
//! mehr wert als eines von vor vier Wochen.

use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Der Name der Protokolldatei im Profil.
pub const DATEI: &str = "quiver.log";

/// So groß darf die Datei werden; darüber beginnt sie beim nächsten Start neu.
pub const GROESSE_MAX: u64 = 4 * 1024 * 1024;

/// Wo die Protokolldatei eines Profils liegt.
pub fn pfad(profil: &Path) -> PathBuf {
    profil.join(DATEI)
}

/// Schreibt auf stderr und — wenn es eine Datei gibt — in die Datei.
///
/// `Clone` ist billig (ein `Arc`): `tracing_subscriber` holt sich den Schreiber
/// für jede Zeile neu ([`tracing_subscriber::fmt::MakeWriter`]).
#[derive(Clone, Default)]
pub struct Schreiber {
    datei: Option<Arc<Mutex<std::fs::File>>>,
}

impl Schreiber {
    /// Öffnen: anlegen, anhängen, notfalls vorher leeren (siehe Modulkopf).
    pub fn neu(pfad: &Path) -> io::Result<Self> {
        if let Some(ordner) = pfad.parent() {
            std::fs::create_dir_all(ordner)?;
        }
        // Der Profilordner gehört 0700 und seine Dateien 0600 — das gilt auch
        // für das Protokoll, und zwar ab der ersten Zeile.
        quiver_client::rechte::umask_setzen();
        if std::fs::metadata(pfad).is_ok_and(|metadaten| metadaten.len() > GROESSE_MAX) {
            std::fs::remove_file(pfad).ok();
        }
        let datei = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(pfad)?;
        quiver_client::rechte::datei_schuetzen(pfad);
        Ok(Self {
            datei: Some(Arc::new(Mutex::new(datei))),
        })
    }

    /// Nur stderr — für den Fall, dass das Profil nicht schreibbar ist.
    pub fn ohne_datei() -> Self {
        Self::default()
    }
}

impl Write for Schreiber {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        // stderr darf fehlen (Programm ohne Konsole): das ist kein Fehler.
        let _ = io::stderr().write_all(buf);
        if let Some(datei) = &self.datei {
            let mut datei = datei.lock().unwrap_or_else(|fehler| fehler.into_inner());
            datei.write_all(buf)?;
            // Sofort schreiben: ein Absturz kurz danach soll noch im Protokoll
            // stehen, sonst wäre die Datei für die Fehlersuche wertlos.
            datei.flush()?;
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let _ = io::stderr().flush();
        if let Some(datei) = &self.datei {
            let mut datei = datei.lock().unwrap_or_else(|fehler| fehler.into_inner());
            datei.flush()?;
        }
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Schreiber {
    type Writer = Self;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Das Protokoll einrichten: `RUST_LOG` gilt weiter, sonst Stufe `info`.
///
/// Wird **vor** dem Fenster und vor dem Kern aufgerufen, damit auch ein früher
/// Abbruch in der Datei steht.
pub fn einrichten(profil: &Path) {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let ziel = pfad(profil);
    let schreiber = match Schreiber::neu(&ziel) {
        Ok(schreiber) => schreiber,
        Err(fehler) => {
            // Kein Profil, kein Recht: dann eben nur stderr. Das darf den
            // Start nicht verhindern.
            eprintln!("Protokoll {} nicht schreibbar: {fehler}", ziel.display());
            Schreiber::ohne_datei()
        }
    };
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        // Farbe nur im Terminal: in der Datei wären die Steuerzeichen Müll.
        .with_ansi(io::stderr().is_terminal())
        .with_writer(schreiber)
        .init();
    tracing::debug!(protokoll = %ziel.display(), "Protokoll eingerichtet");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ordner(tag: &str) -> PathBuf {
        let stempel = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("Systemzeit nach 1970")
            .as_nanos();
        static ZAEHLER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let nummer = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let ort = std::env::temp_dir().join(format!(
            "quiver-logdatei-{}-{tag}-{stempel}-{nummer}",
            std::process::id()
        ));
        std::fs::create_dir_all(&ort).expect("Ordner");
        ort
    }

    #[test]
    fn zeilen_landen_in_der_datei_und_haengen_an() {
        let ort = ordner("anhaengen");
        let ziel = pfad(&ort);
        assert_eq!(ziel, ort.join(DATEI));

        let mut schreiber = Schreiber::neu(&ziel).expect("schreibbar");
        schreiber.write_all(b"erste Zeile\n").expect("schreibbar");
        schreiber.flush().expect("schreibbar");
        // Ein zweiter Start hängt an, statt zu überschreiben.
        let mut zweiter = Schreiber::neu(&ziel).expect("schreibbar");
        zweiter.write_all(b"zweite Zeile\n").expect("schreibbar");
        zweiter.flush().expect("schreibbar");

        let text = std::fs::read_to_string(&ziel).expect("lesbar");
        assert!(text.contains("erste Zeile"), "{text}");
        assert!(text.contains("zweite Zeile"), "{text}");
        std::fs::remove_dir_all(&ort).ok();
    }

    /// Ist die Datei zu groß, beginnt sie beim Start neu — sie wächst nicht
    /// unbegrenzt.
    #[test]
    fn zu_grosse_datei_beginnt_neu() {
        let ort = ordner("rotation");
        let ziel = pfad(&ort);
        let alt = vec![b'x'; (GROESSE_MAX + 1) as usize];
        std::fs::write(&ziel, &alt).expect("schreibbar");
        assert!(std::fs::metadata(&ziel).expect("da").len() > GROESSE_MAX);

        let mut schreiber = Schreiber::neu(&ziel).expect("schreibbar");
        schreiber.write_all(b"neu\n").expect("schreibbar");
        schreiber.flush().expect("schreibbar");
        assert_eq!(std::fs::read_to_string(&ziel).expect("lesbar"), "neu\n");
        std::fs::remove_dir_all(&ort).ok();
    }

    /// Ohne Profil schreibt der Schreiber nur nach stderr — und zwar ohne
    /// Fehler (ein Programm ohne Konsole hat auch kein stderr).
    #[test]
    fn ohne_datei_geht_es_weiter() {
        let mut schreiber = Schreiber::ohne_datei();
        assert_eq!(schreiber.write(b"nur stderr\n").expect("geht"), 11);
        schreiber.flush().expect("geht");
    }

    /// Ein fehlendes Profil wird angelegt: das Protokoll entsteht vor dem Kern.
    #[test]
    fn fehlender_ordner_wird_angelegt() {
        let basis = ordner("anlegen");
        let ort = basis.join("noch/nicht/da");
        let ziel = pfad(&ort);
        assert!(!ziel.exists());
        Schreiber::neu(&ziel).expect("schreibbar");
        assert!(ziel.is_file(), "{ziel:?} fehlt");
        std::fs::remove_dir_all(&basis).ok();
    }
}
