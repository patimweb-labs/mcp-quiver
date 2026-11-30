// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Einmaliger Umzug der Namen im Profil (0.7 → 0.8).
//!
//! Bis 0.7 hießen die Dateien und Ordner im Profil deutsch (`zustand.json`,
//! `tresor/`, `protokoll/`). Seit 0.8 sind sie englisch. Damit eine vorhandene
//! Installation **ohne Zutun** weiterläuft, zieht der Client beim ersten Start
//! um: er benennt um, was er selbst geschrieben hat.
//!
//! Die Regeln:
//!
//! - **Umbenennen statt kopieren.** Alles liegt im selben Dateisystem, also
//!   genügt `rename` – es wird nichts kopiert und nichts gelöscht.
//! - **Neu gewinnt.** Gibt es den alten und den neuen Namen, bleibt der neue
//!   stehen; der alte wandert als `<name>.old-<zeit>` daneben.
//! - **Nichts wird gelöscht**, was nicht vorher übernommen wurde.
//! - **Zweimal starten ändert nichts.** Fehlt der alte Name, geschieht nichts.
//! - **Laufende Instanzen werden geschont.** Ist eine alte Sperrdatei noch
//!   gesperrt, bleibt sie liegen; [`crate::profil`] und das Fenster lesen den
//!   alten Namen weiter.
//!
//! Was **nicht** hierher gehört: der Inhalt der JSON-Dateien. Die neuen
//! Schlüssel entstehen beim nächsten Schreiben; gelesen werden alte und neue
//! über `serde(alias = …)`. Ebenso bleibt `data/` unberührt – dieser Ordner
//! gehört den Werkzeugen.

use std::path::{Path, PathBuf};

/// Wie eine Umbenennung ausging.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Umbenannt {
    /// Es gab nichts zu tun (der alte Name fehlt).
    Nichts,
    /// Umbenannt.
    Ja,
    /// Es gab beide; der neue bleibt, der alte liegt jetzt daneben.
    Beiseite(PathBuf),
    /// Ging nicht (etwa gesperrt) – der alte Name bleibt in Gebrauch.
    Gesperrt(String),
}

/// Was der Umzug getan hat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Umzug {
    /// Was umbenannt wurde (alter Name, neuer Name).
    pub umbenannt: Vec<(String, String)>,
    /// Was beiseitegelegt wurde (alter Pfad, neuer Pfad).
    pub beiseite: Vec<(PathBuf, PathBuf)>,
    /// Was nicht ging – mit Grund.
    pub hinweise: Vec<String>,
}

impl Umzug {
    /// Hat der Umzug etwas verändert?
    pub fn hat_geaendert(&self) -> bool {
        !self.umbenannt.is_empty() || !self.beiseite.is_empty()
    }

    /// Ein Hinweis für das Fenster (nur, wenn etwas nicht ging).
    pub fn hinweis(&self) -> Option<String> {
        if self.hinweise.is_empty() {
            return None;
        }
        Some(format!(
            "Beim Umzug des Profils auf die englischen Namen ging etwas nicht: {}",
            self.hinweise.join("; ")
        ))
    }
}

/// Die neuen Namen im Profil (oberste Ebene).
pub const STATE: &str = "state.json";
pub const UI: &str = "ui.json";
pub const UPDATE_PENDING: &str = "update-pending.json";
pub const UPDATE_RESTART: &str = "update-restart.json";
pub const TRUST: &str = "trust.json";
pub const INSTANCE_LOCK: &str = "instance.lock";
pub const INSTANCE_PORT: &str = "instance.port";
pub const CORE_LOCK: &str = "core.lock";
pub const VAULT: &str = "vault";
pub const RELEASES: &str = "releases";
pub const LOGS: &str = "logs";

/// Die alten und neuen Namen im Profil (oberste Ebene).
pub const DATEIEN: &[(&str, &str)] = &[
    ("zustand.json", STATE),
    ("oberflaeche.json", UI),
    ("update-offen.json", UPDATE_PENDING),
    ("update-neustart.json", UPDATE_RESTART),
    ("vertrauen.json", TRUST),
];

/// Die Ordner im Profil.
pub const ORDNER: &[(&str, &str)] = &[("freigabe", RELEASES), ("protokoll", LOGS)];

/// Die Dateien im Tresor-Ordner (nach dem Umzug des Ordners).
pub const TRESOR_DATEIEN: &[(&str, &str)] = &[
    ("tresor.json", "vault.json"),
    ("tresor.sperre", "vault.lock"),
    ("tresor.schluessel", "vault.key"),
];

/// Ein Zeitstempel für `<name>.old-<zeit>`.
fn stempel() -> String {
    let sekunden = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|dauer| dauer.as_secs())
        .unwrap_or_default();
    format!("{sekunden}")
}

/// Den alten Namen beiseitelegen: `<name>.old-<zeit>`, ohne zu überschreiben.
fn beiseite_pfad(pfad: &Path) -> PathBuf {
    let basis = stempel();
    let mut versuch = 0u32;
    loop {
        let mut name = pfad.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".old-{basis}"));
        if versuch > 0 {
            name.push(format!("-{versuch}"));
        }
        let ziel = pfad.with_file_name(name);
        if !ziel.exists() {
            return ziel;
        }
        versuch = versuch.saturating_add(1);
    }
}

/// Ist die Datei gerade gesperrt (etwa von einer laufenden alten Fassung)?
///
/// Eine fehlende Datei gilt als frei, eine nicht prüfbare als gesperrt – im
/// Zweifel wird nichts angefasst.
pub(crate) fn ist_frei(pfad: &Path) -> bool {
    match std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(pfad)
    {
        Ok(datei) => match datei.try_lock() {
            Ok(()) => {
                let _ = datei.unlock();
                true
            }
            Err(_) => false,
        },
        Err(fehler) if fehler.kind() == std::io::ErrorKind::NotFound => true,
        Err(_) => false,
    }
}

/// Einen alten Namen auf den neuen bringen.
///
/// `gesperrt_pruefen` ist für Sperrdateien: sie werden nicht angefasst, solange
/// eine laufende Fassung sie hält.
fn umbenennen(alt: &Path, neu: &Path, gesperrt_pruefen: bool, umzug: &mut Umzug) -> Umbenannt {
    let alt_da = std::fs::symlink_metadata(alt).is_ok();
    let neu_da = std::fs::symlink_metadata(neu).is_ok();
    if !alt_da {
        return Umbenannt::Nichts;
    }
    if neu_da {
        // Beide da: der neue Name ist die Wahrheit. Der alte wandert daneben.
        let ziel = beiseite_pfad(alt);
        match std::fs::rename(alt, &ziel) {
            Ok(()) => {
                umzug.beiseite.push((alt.to_path_buf(), ziel.clone()));
                tracing::warn!(
                    "{} und {} liegen beide da; {} bleibt, {} liegt jetzt daneben",
                    alt.display(),
                    neu.display(),
                    neu.display(),
                    ziel.display()
                );
                Umbenannt::Beiseite(ziel)
            }
            Err(fehler) => {
                let text = format!("{} ließ sich nicht beiseitelegen: {fehler}", alt.display());
                tracing::warn!("{text}");
                umzug.hinweise.push(text);
                Umbenannt::Gesperrt(fehler.to_string())
            }
        }
    } else {
        if gesperrt_pruefen && !ist_frei(alt) {
            let text = format!(
                "{} wird noch benutzt; er bleibt vorerst liegen",
                alt.display()
            );
            tracing::info!("{text}");
            umzug.hinweise.push(text.clone());
            return Umbenannt::Gesperrt(text);
        }
        match std::fs::rename(alt, neu) {
            Ok(()) => {
                umzug.umbenannt.push((
                    alt.file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_default(),
                    neu.file_name()
                        .map(|name| name.to_string_lossy().to_string())
                        .unwrap_or_default(),
                ));
                Umbenannt::Ja
            }
            Err(fehler) => {
                let text = format!(
                    "{} ließ sich nicht nach {} umbenennen: {fehler}",
                    alt.display(),
                    neu.display()
                );
                tracing::warn!("{text}");
                umzug.hinweise.push(text);
                Umbenannt::Gesperrt(fehler.to_string())
            }
        }
    }
}

/// Die Namen im Profil von 0.7 auf 0.8 umziehen.
///
/// Zweimal aufrufen ist harmlos: beim zweiten Mal gibt es die alten Namen
/// nicht mehr.
pub fn profil_migrieren(profil: &Path) -> Umzug {
    let mut umzug = Umzug::default();
    if !profil.is_dir() {
        return umzug;
    }

    // Zuerst die Sperrdateien prüfen: solange eine alte Fassung läuft, wird
    // ihre Sperre nicht angefasst.
    for (alt, neu) in [
        ("instanz.sperre", INSTANCE_LOCK),
        ("instanz.port", INSTANCE_PORT),
        ("kern.sperre", CORE_LOCK),
    ] {
        let alt = profil.join(alt);
        let neu = profil.join(neu);
        let ist_sperre = alt.file_name().is_some_and(|name| {
            let name = name.to_string_lossy();
            name.ends_with(".sperre") || name.ends_with(".lock")
        });
        let _ = umbenennen(&alt, &neu, ist_sperre, &mut umzug);
    }

    for (alt, neu) in DATEIEN {
        let _ = umbenennen(&profil.join(alt), &profil.join(neu), false, &mut umzug);
    }

    for (alt, neu) in ORDNER {
        let alt_pfad = profil.join(alt);
        let neu_pfad = profil.join(neu);
        match umbenennen(&alt_pfad, &neu_pfad, false, &mut umzug) {
            Umbenannt::Ja => {
                // Die Dateien im Ordner tragen ebenfalls deutsche Namen.
                let _ = ordner_inhalt_umbenennen(&neu_pfad, alt, &mut umzug);
            }
            Umbenannt::Beiseite(_) => {
                // Der alte Ordner liegt jetzt daneben. Was dort drin ist,
                // bleibt lesbar, wird aber nicht mehr benutzt.
            }
            Umbenannt::Nichts => {
                // Vielleicht wurde der Ordner schon umbenannt, die Dateien
                // darin aber noch nicht (Abbruch mitten im Umzug).
                let _ = ordner_inhalt_umbenennen(&neu_pfad, alt, &mut umzug);
            }
            Umbenannt::Gesperrt(_) => {}
        }
    }

    // Der Tresor zuletzt: erst der Ordner, dann seine Dateien.
    let alt_tresor = profil.join("tresor");
    let neu_tresor = profil.join(VAULT);
    match umbenennen(&alt_tresor, &neu_tresor, false, &mut umzug) {
        Umbenannt::Ja | Umbenannt::Nichts => {
            for (alt, neu) in TRESOR_DATEIEN {
                let _ = umbenennen(
                    &neu_tresor.join(alt),
                    &neu_tresor.join(neu),
                    alt.ends_with(".sperre"),
                    &mut umzug,
                );
            }
        }
        Umbenannt::Beiseite(_) => {
            // Der neue Tresor gilt. Der alte bleibt vollständig liegen.
        }
        Umbenannt::Gesperrt(_) => {}
    }

    if umzug.hat_geaendert() {
        tracing::info!(
            "Profil auf die englischen Namen umgezogen: {} Dateien, {} beiseitegelegt",
            umzug.umbenannt.len(),
            umzug.beiseite.len()
        );
    }
    umzug
}

/// Die Dateien in einem umbenannten Ordner nachziehen.
fn ordner_inhalt_umbenennen(
    ordner: &Path,
    alt_name: &str,
    umzug: &mut Umzug,
) -> std::io::Result<()> {
    let Ok(eintraege) = std::fs::read_dir(ordner) else {
        return Ok(());
    };
    let mut namen: Vec<String> = eintraege
        .flatten()
        .map(|eintrag| eintrag.file_name().to_string_lossy().to_string())
        .collect();
    namen.sort();
    for name in namen {
        let neu = match (alt_name, name.as_str()) {
            // Protokoll: aufrufe-2026-01-02.jsonl → calls-2026-01-02.jsonl
            ("protokoll", _) if name.starts_with("aufrufe-") => {
                format!("calls-{}", name.trim_start_matches("aufrufe-"))
            }
            ("protokoll", _) if name.starts_with("prozesse-") => {
                format!("processes-{}", name.trim_start_matches("prozesse-"))
            }
            _ => continue,
        };
        let alt_pfad = ordner.join(&name);
        let neu_pfad = ordner.join(&neu);
        if neu_pfad.exists() {
            // Beide da: der neue Name gilt, der alte wandert daneben.
            let ziel = beiseite_pfad(&alt_pfad);
            if std::fs::rename(&alt_pfad, &ziel).is_ok() {
                umzug.beiseite.push((alt_pfad, ziel));
            }
            continue;
        }
        if std::fs::rename(&alt_pfad, &neu_pfad).is_ok() {
            umzug.umbenannt.push((name, neu));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ordner(tag: &str) -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
        let nummer = ZAEHLER.fetch_add(1, Ordering::SeqCst);
        let stempel = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|dauer| dauer.as_nanos())
            .unwrap_or_default();
        let pfad = std::env::temp_dir().join(format!(
            "quiver-migration-{}-{tag}-{nummer}-{stempel}",
            std::process::id()
        ));
        std::fs::remove_dir_all(&pfad).ok();
        std::fs::create_dir_all(&pfad).expect("Ordner");
        pfad
    }

    #[test]
    fn ein_altes_profil_zieht_um() {
        let profil = ordner("alt");
        std::fs::write(profil.join("zustand.json"), "{}").unwrap();
        std::fs::write(profil.join("oberflaeche.json"), "{}").unwrap();
        std::fs::write(profil.join("vertrauen.json"), "{}").unwrap();
        std::fs::write(profil.join("update-offen.json"), "{}").unwrap();
        std::fs::write(profil.join("update-neustart.json"), "{}").unwrap();
        std::fs::create_dir_all(profil.join("tresor")).unwrap();
        std::fs::write(profil.join("tresor/tresor.json"), "{}").unwrap();
        std::fs::write(profil.join("tresor/tresor.schluessel"), "x").unwrap();
        std::fs::create_dir_all(profil.join("protokoll")).unwrap();
        std::fs::write(profil.join("protokoll/aufrufe-2026-01-02.jsonl"), "{}").unwrap();
        std::fs::write(profil.join("protokoll/prozesse-2026-01-02.jsonl"), "{}").unwrap();
        std::fs::create_dir_all(profil.join("freigabe")).unwrap();
        std::fs::write(profil.join("freigabe/0.4.2.json"), "{}").unwrap();

        let umzug = profil_migrieren(&profil);
        assert!(umzug.hat_geaendert(), "{umzug:?}");
        for name in [
            "state.json",
            "ui.json",
            "trust.json",
            "update-pending.json",
            "update-restart.json",
        ] {
            assert!(profil.join(name).is_file(), "{name} fehlt");
        }
        assert!(profil.join("vault/vault.json").is_file());
        assert!(profil.join("vault/vault.key").is_file());
        assert!(!profil.join("tresor").exists());
        assert!(profil.join("logs/calls-2026-01-02.jsonl").is_file());
        assert!(profil.join("logs/processes-2026-01-02.jsonl").is_file());
        assert!(profil.join("releases/0.4.2.json").is_file());
        assert!(!profil.join("protokoll").exists());
        assert!(!profil.join("freigabe").exists());
        assert!(!profil.join("zustand.json").exists());
    }

    #[test]
    fn ein_zweiter_umzug_aendert_nichts() {
        let profil = ordner("zweimal");
        std::fs::write(profil.join("zustand.json"), "{}").unwrap();
        let erst = profil_migrieren(&profil);
        assert!(erst.hat_geaendert());
        let zweit = profil_migrieren(&profil);
        assert!(!zweit.hat_geaendert(), "{zweit:?}");
        assert!(profil.join("state.json").is_file());
    }

    #[test]
    fn liegt_beides_da_gewinnt_der_neue_name() {
        let profil = ordner("beides");
        std::fs::write(profil.join("zustand.json"), "alt").unwrap();
        std::fs::write(profil.join("state.json"), "neu").unwrap();

        let umzug = profil_migrieren(&profil);
        assert_eq!(
            std::fs::read_to_string(profil.join("state.json")).unwrap(),
            "neu"
        );
        assert_eq!(umzug.beiseite.len(), 1);
        let (alt, ziel) = &umzug.beiseite[0];
        assert_eq!(alt, &profil.join("zustand.json"));
        assert!(ziel.is_file());
        assert_eq!(std::fs::read_to_string(ziel).unwrap(), "alt");
    }

    #[test]
    fn der_tresor_bleibt_vollstaendig() {
        let profil = ordner("tresor");
        std::fs::create_dir_all(profil.join("tresor")).unwrap();
        std::fs::write(profil.join("tresor/tresor.json"), "geheim").unwrap();
        std::fs::write(profil.join("tresor/tresor.sperre"), "").unwrap();

        profil_migrieren(&profil);
        assert_eq!(
            std::fs::read_to_string(profil.join("vault/vault.json")).unwrap(),
            "geheim"
        );
        assert!(profil.join("vault/vault.lock").exists());
        assert!(!profil.join("tresor").exists());
    }
}
