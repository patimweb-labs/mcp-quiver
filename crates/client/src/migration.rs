// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Einmaliger Umzug der Namen im Profil (0.7 → 0.8) – und der Rückfall darauf.
//!
//! Bis 0.7 hießen die Dateien und Ordner im Profil deutsch (`zustand.json`,
//! `tresor/`, `protokoll/`). Seit 0.8 sind sie englisch. Damit eine vorhandene
//! Installation **ohne Zutun** weiterläuft, zieht der Client beim ersten Start
//! um: er benennt um, was er selbst geschrieben hat.
//!
//! Der Umzug ist **kein Vorgang, auf den sich alles verlässt**. Ein `rename`
//! kann scheitern – unter Windows hält ein Virenscanner oder eine Sicherung die
//! Datei kurz offen. Deshalb liest und schreibt **jede** Stelle ihre Dateien
//! über den Auflöser ([`pfad`], [`ordner`], [`tresor`], [`im_tresor`]):
//! existiert der neue Name, gilt er; existiert nur der alte, gilt der alte –
//! zum Lesen **und** zum Schreiben. Beim nächsten Start versucht der Umzug es
//! erneut. Ein misslungener Umzug kostet damit nichts.
//!
//! Die Regel für „beide Namen liegen da“ – sie darf nie Geheimnisse
//! unzugänglich machen:
//!
//! 1. Der neue Name ist da und **nicht leer** → er gilt.
//! 2. Sonst ist der alte da und nicht leer → er gilt. Der neue ist dann
//!    frisch angelegt (etwa von einer Fassung, die den alten nicht gefunden
//!    hat) und hat nichts, was zu verlieren wäre.
//! 3. Sonst der neue, wenn er da ist (eine leere Datei ist ein Anfang).
//! 4. Sonst der alte.
//! 5. Sonst der neue (der nächste Schreibvorgang legt ihn an).
//!
//! „Nicht leer“ heißt bei einer Datei: mehr als null Bytes. Bei einem Ordner:
//! mindestens ein Eintrag; beim Tresor: eine nicht leere Tresordatei
//! (`vault.json` bzw. `tresor.json`) – eine frische Sperrdatei allein macht
//! einen leeren Tresor nicht zum Gewinner.
//!
//! Und der Umzug selbst legt bei „beide da“ **nichts** beiseite: er warnt nur
//! und lässt beide liegen. Den alten als `<name>.old-<zeit>` wegzuräumen wäre
//! nur gefahrlos, wenn der neue nachweislich gelesen werden kann – beim Tresor
//! heißt das entschlüsselbar und mit mindestens so vielen Einträgen wie der
//! alte. Diesen Nachweis kann nur der Tresor führen, nicht dieses Modul; also
//! bleibt der alte liegen, bis der Benutzer ihn selbst wegräumt. Lieber eine
//! überflüssige Datei als ein unzugängliches Geheimnis.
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
    /// Es gab beide; es wird nichts verschoben, der Auflöser entscheidet.
    Beide,
    /// Ging nicht (etwa gesperrt) – der alte Name bleibt in Gebrauch.
    Gesperrt(String),
}

/// Was der Umzug getan hat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Umzug {
    /// Was umbenannt wurde (alter Name, neuer Name).
    pub umbenannt: Vec<(String, String)>,
    /// Was nicht ging oder auffiel – mit Grund.
    pub hinweise: Vec<String>,
}

impl Umzug {
    /// Hat der Umzug etwas verändert?
    pub fn hat_geaendert(&self) -> bool {
        !self.umbenannt.is_empty()
    }

    /// Ein Hinweis für das Fenster (nur, wenn etwas nicht ging oder auffiel).
    pub fn hinweis(&self) -> Option<String> {
        if self.hinweise.is_empty() {
            return None;
        }
        Some(format!(
            "Beim Umzug des Profils auf die englischen Namen gab es etwas zu beachten: {}",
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

/// Die Dateien im Tresor-Ordner.
pub const VAULT_DATA: &str = "vault.json";
pub const VAULT_KEY: &str = "vault.key";
pub const VAULT_LOCK: &str = "vault.lock";
/// Ihre Namen bis 0.7.
pub const TRESOR_DATA_ALT: &str = "tresor.json";
pub const TRESOR_KEY_ALT: &str = "tresor.schluessel";
pub const TRESOR_LOCK_ALT: &str = "tresor.sperre";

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

/// Die Sperrdateien im Profil und ihre Namen bis 0.7.
pub const INSTANCE_LOCK_ALT: &str = "instanz.sperre";
pub const INSTANCE_PORT_ALT: &str = "instanz.port";
pub const CORE_LOCK_ALT: &str = "kern.sperre";

/// Die Sperrdateien im Profil.
pub const SPERREN: &[(&str, &str)] = &[
    (INSTANCE_LOCK_ALT, INSTANCE_LOCK),
    (INSTANCE_PORT_ALT, INSTANCE_PORT),
    (CORE_LOCK_ALT, CORE_LOCK),
];

/// Der Tresorordner.
pub const TRESOR: (&str, &str) = ("tresor", VAULT);

/// Die Dateien im Tresor-Ordner (nach dem Umzug des Ordners).
pub const TRESOR_DATEIEN: &[(&str, &str)] = &[
    (TRESOR_DATA_ALT, VAULT_DATA),
    (TRESOR_LOCK_ALT, VAULT_LOCK),
    (TRESOR_KEY_ALT, VAULT_KEY),
];

/// Der alte Name zu einem neuen – falls es einen gibt.
fn alter_name(neu: &str) -> Option<&'static str> {
    DATEIEN
        .iter()
        .chain(ORDNER)
        .chain(SPERREN)
        .chain(TRESOR_DATEIEN)
        .find(|(_, neuer)| *neuer == neu)
        .map(|(alter, _)| *alter)
}

/// Eine Datei zählt als „da“, wenn sie existiert und nicht leer ist.
///
/// Eine leere Datei ist ein frisch angelegter Anfang und darf einen alten
/// Stand mit Inhalt nicht verdrängen.
fn datei_brauchbar(pfad: &Path) -> bool {
    std::fs::metadata(pfad).is_ok_and(|meta| meta.is_file() && meta.len() > 0)
}

/// Ein Ordner zählt als „da“, wenn er mindestens einen Eintrag hat.
fn ordner_brauchbar(pfad: &Path) -> bool {
    std::fs::read_dir(pfad).is_ok_and(|mut eintraege| eintraege.next().is_some())
}

/// Der aufgelöste Pfad einer umgezogenen **Datei** in `basis`.
///
/// `neu` ist der neue Name (etwa [`STATE`]); der alte wird in den Tabellen
/// gesucht. Existiert nur der alte, wird er zurückgegeben – zum Lesen **und**
/// zum Schreiben. Siehe Modulkopf für die Regel bei „beide da“.
pub fn pfad(basis: &Path, neu: &str) -> PathBuf {
    aufloesen(basis, neu, datei_brauchbar)
}

/// Der aufgelöste Pfad eines umgezogenen **Ordners** in `basis`.
pub fn ordner(basis: &Path, neu: &str) -> PathBuf {
    aufloesen(basis, neu, ordner_brauchbar)
}

fn aufloesen(basis: &Path, neu: &str, brauchbar: fn(&Path) -> bool) -> PathBuf {
    let neu_pfad = basis.join(neu);
    let Some(alt) = alter_name(neu) else {
        return neu_pfad;
    };
    let alt_pfad = basis.join(alt);
    if brauchbar(&neu_pfad) {
        return neu_pfad;
    }
    if brauchbar(&alt_pfad) {
        return alt_pfad;
    }
    if neu_pfad.exists() {
        return neu_pfad;
    }
    if alt_pfad.exists() {
        return alt_pfad;
    }
    neu_pfad
}

/// Der Tresorordner eines Profils (`<profil>/vault` oder `<profil>/tresor`).
///
/// Ein Ordner mit einer unlesbaren oder leeren Tresordatei gilt **nicht** als
/// brauchbar: sonst würde ein frisch angelegter, leerer Tresor den vollen
/// verdrängen. Eine Sperrdatei allein zählt nicht.
pub fn tresor(profil: &Path) -> PathBuf {
    let neu = profil.join(VAULT);
    let alt = profil.join(TRESOR.0);
    if tresor_brauchbar(&neu) {
        return neu;
    }
    if tresor_brauchbar(&alt) {
        return alt;
    }
    if neu.is_dir() {
        return neu;
    }
    if alt.is_dir() {
        return alt;
    }
    neu
}

/// Nur eine nicht leere Tresordatei zählt – eine Sperrdatei allein nicht.
fn tresor_brauchbar(ordner: &Path) -> bool {
    datei_brauchbar(&ordner.join(VAULT_DATA)) || datei_brauchbar(&ordner.join(TRESOR_DATA_ALT))
}

/// Der aufgelöste Pfad einer Datei im Tresorordner eines Profils.
///
/// Löst beide Ebenen: den Ordner (`vault`/`tresor`) und die Datei darin
/// (`vault.json`/`tresor.json`, `vault.key`/`tresor.schluessel`,
/// `vault.lock`/`tresor.sperre`).
pub fn im_tresor(profil: &Path, neu: &str) -> PathBuf {
    pfad(&tresor(profil), neu)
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

/// Wie umbenannt wird. In Tests ersetzbar, damit ein gesperrtes `rename`
/// (Windows: Virenscanner, Sicherung) nachgestellt werden kann.
type Umbenennen<'a> = &'a dyn Fn(&Path, &Path) -> std::io::Result<()>;

/// Einen alten Namen auf den neuen bringen.
///
/// `gesperrt_pruefen` ist für Sperrdateien: sie werden nicht angefasst, solange
/// eine laufende Fassung sie hält.
fn umbenennen(
    alt: &Path,
    neu: &Path,
    gesperrt_pruefen: bool,
    rename: Umbenennen<'_>,
    umzug: &mut Umzug,
) -> Umbenannt {
    let alt_da = std::fs::symlink_metadata(alt).is_ok();
    let neu_da = std::fs::symlink_metadata(neu).is_ok();
    if !alt_da {
        return Umbenannt::Nichts;
    }
    if neu_da {
        // Beide da: nichts wird verschoben. Ob der neue oder der alte gilt,
        // entscheidet der Auflöser (siehe Modulkopf) – und zwar bei jedem
        // Zugriff neu. Ein `.old-…` wäre hier ein Verlustrisiko.
        let text = format!(
            "{} und {} liegen beide da; nichts wird verschoben",
            alt.display(),
            neu.display()
        );
        tracing::warn!("{text}");
        umzug.hinweise.push(text);
        return Umbenannt::Beide;
    }
    if gesperrt_pruefen && !ist_frei(alt) {
        let text = format!(
            "{} wird noch benutzt; er bleibt vorerst liegen",
            alt.display()
        );
        tracing::info!("{text}");
        umzug.hinweise.push(text.clone());
        return Umbenannt::Gesperrt(text);
    }
    match rename(alt, neu) {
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

/// Die Namen im Profil von 0.7 auf 0.8 umziehen.
///
/// Zweimal aufrufen ist harmlos: beim zweiten Mal gibt es die alten Namen
/// nicht mehr.
pub fn profil_migrieren(profil: &Path) -> Umzug {
    profil_migrieren_mit(profil, |alt, neu| std::fs::rename(alt, neu))
}

/// Wie [`profil_migrieren`], aber mit einer eigenen Umbenenn-Funktion.
///
/// Nur für Tests: so lässt sich ein gesperrtes `rename` nachstellen, ohne
/// Rechte zu verbiegen.
pub fn profil_migrieren_mit(
    profil: &Path,
    rename: impl Fn(&Path, &Path) -> std::io::Result<()>,
) -> Umzug {
    let rename: Umbenennen<'_> = &rename;
    let mut umzug = Umzug::default();
    if !profil.is_dir() {
        return umzug;
    }

    // Zuerst die Sperrdateien prüfen: solange eine alte Fassung läuft, wird
    // ihre Sperre nicht angefasst.
    for (alt, neu) in SPERREN {
        let alt = profil.join(alt);
        let neu = profil.join(neu);
        let ist_sperre = alt.file_name().is_some_and(|name| {
            let name = name.to_string_lossy();
            name.ends_with(".sperre") || name.ends_with(".lock")
        });
        let _ = umbenennen(&alt, &neu, ist_sperre, rename, &mut umzug);
    }

    for (alt, neu) in DATEIEN {
        let _ = umbenennen(
            &profil.join(alt),
            &profil.join(neu),
            false,
            rename,
            &mut umzug,
        );
    }

    for (alt, neu) in ORDNER {
        let alt_pfad = profil.join(alt);
        let neu_pfad = profil.join(neu);
        match umbenennen(&alt_pfad, &neu_pfad, false, rename, &mut umzug) {
            Umbenannt::Ja | Umbenannt::Nichts => {
                // Der Ordner heißt neu (eben umbenannt oder schon vorher).
                // Vielleicht tragen die Dateien darin noch deutsche Namen
                // (Abbruch mitten im Umzug).
                let _ = ordner_inhalt_umbenennen(&neu_pfad, alt, rename, &mut umzug);
            }
            // Beide da: der Auflöser entscheidet, es wird nichts angefasst.
            Umbenannt::Beide | Umbenannt::Gesperrt(_) => {}
        }
    }

    // Der Tresor zuletzt: erst der Ordner, dann seine Dateien.
    let alt_tresor = profil.join(TRESOR.0);
    let neu_tresor = profil.join(VAULT);
    match umbenennen(&alt_tresor, &neu_tresor, false, rename, &mut umzug) {
        Umbenannt::Ja | Umbenannt::Nichts => {
            for (alt, neu) in TRESOR_DATEIEN {
                let _ = umbenennen(
                    &neu_tresor.join(alt),
                    &neu_tresor.join(neu),
                    alt.ends_with(".sperre"),
                    rename,
                    &mut umzug,
                );
            }
        }
        // Beide da: der Auflöser entscheidet; der alte bleibt vollständig
        // liegen. Ein gesperrter Ordner ebenso.
        Umbenannt::Beide | Umbenannt::Gesperrt(_) => {}
    }

    if umzug.hat_geaendert() {
        tracing::info!(
            "Profil auf die englischen Namen umgezogen: {} Namen",
            umzug.umbenannt.len()
        );
    }
    umzug
}

/// Die Dateien in einem umbenannten Ordner nachziehen.
fn ordner_inhalt_umbenennen(
    ordner: &Path,
    alt_name: &str,
    rename: Umbenennen<'_>,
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
            // Beide da: nichts verschieben, nur melden. Der Leser kennt beide
            // Namen, es geht also nichts verloren.
            let text = format!(
                "{} und {} liegen beide da; nichts wird verschoben",
                alt_pfad.display(),
                neu_pfad.display()
            );
            tracing::warn!("{text}");
            umzug.hinweise.push(text);
            continue;
        }
        if rename(&alt_pfad, &neu_pfad).is_ok() {
            umzug.umbenannt.push((name, neu));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_ordner(tag: &str) -> PathBuf {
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

    /// Ein Tresor im alten Stand: Ordner `tresor`, Dateien mit deutschen
    /// Namen.
    fn alter_tresor(profil: &Path, werte: &[(&str, &str)]) {
        let tresor_ordner = profil.join("tresor");
        let dateitresor = crate::dateitresor::DateiTresor::im_ordner(&tresor_ordner);
        for (schluessel, wert) in werte {
            dateitresor.schreiben(schluessel, wert).expect("Tresor");
        }
        for (neu, alt) in [
            ("vault.json", "tresor.json"),
            ("vault.key", "tresor.schluessel"),
        ] {
            std::fs::rename(tresor_ordner.join(neu), tresor_ordner.join(alt)).expect("alter Name");
        }
    }

    /// Ein `rename`, das immer scheitert – wie ein Virenscanner unter Windows.
    fn gesperrt(_alt: &Path, _neu: &Path) -> std::io::Result<()> {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "von einem anderen Prozess gehalten",
        ))
    }

    #[test]
    fn ein_altes_profil_zieht_um() {
        let profil = temp_ordner("alt");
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
        let profil = temp_ordner("zweimal");
        std::fs::write(profil.join("zustand.json"), "{}").unwrap();
        let erst = profil_migrieren(&profil);
        assert!(erst.hat_geaendert());
        let zweit = profil_migrieren(&profil);
        assert!(!zweit.hat_geaendert(), "{zweit:?}");
        assert_eq!(zweit.hinweis(), None);
        assert!(profil.join("state.json").is_file());
    }

    #[test]
    fn liegt_beides_da_wird_nichts_verschoben() {
        let profil = temp_ordner("beides");
        std::fs::write(profil.join("zustand.json"), "alt").unwrap();
        std::fs::write(profil.join("state.json"), "neu").unwrap();

        let umzug = profil_migrieren(&profil);
        assert!(!umzug.hat_geaendert(), "{umzug:?}");
        assert!(umzug.hinweis().is_some(), "es wird gewarnt");

        // Beide bleiben, wo sie sind: kein `.old-…`, nichts gelöscht.
        assert_eq!(
            std::fs::read_to_string(profil.join("zustand.json")).unwrap(),
            "alt"
        );
        assert_eq!(
            std::fs::read_to_string(profil.join("state.json")).unwrap(),
            "neu"
        );
        let daneben: Vec<String> = std::fs::read_dir(&profil)
            .unwrap()
            .flatten()
            .map(|eintrag| eintrag.file_name().to_string_lossy().to_string())
            .filter(|name| name.contains(".old-"))
            .collect();
        assert!(daneben.is_empty(), "{daneben:?}");

        // Der neue, nicht leere Stand gilt.
        assert_eq!(pfad(&profil, STATE), profil.join("state.json"));
    }

    #[test]
    fn der_tresor_bleibt_vollstaendig() {
        let profil = temp_ordner("tresor");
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

    // ------------------------------------------------------------ Auflöser

    #[test]
    fn der_aufloeser_nimmt_den_neuen_namen_wenn_es_ihn_gibt() {
        let profil = temp_ordner("aufloeser-neu");
        std::fs::write(profil.join("zustand.json"), "alt").unwrap();
        std::fs::write(profil.join("state.json"), "neu").unwrap();
        assert_eq!(pfad(&profil, STATE), profil.join("state.json"));

        std::fs::create_dir_all(profil.join("protokoll")).unwrap();
        std::fs::write(profil.join("protokoll/aufrufe-2026-01-02.jsonl"), "a").unwrap();
        std::fs::create_dir_all(profil.join("logs")).unwrap();
        std::fs::write(profil.join("logs/calls-2026-01-02.jsonl"), "b").unwrap();
        assert_eq!(ordner(&profil, LOGS), profil.join("logs"));
    }

    #[test]
    fn der_aufloeser_nimmt_den_alten_namen_wenn_es_nur_ihn_gibt() {
        let profil = temp_ordner("aufloeser-alt");
        std::fs::write(profil.join("zustand.json"), "alt").unwrap();
        assert_eq!(pfad(&profil, STATE), profil.join("zustand.json"));

        std::fs::create_dir_all(profil.join("protokoll")).unwrap();
        std::fs::write(profil.join("protokoll/aufrufe-2026-01-02.jsonl"), "a").unwrap();
        assert_eq!(ordner(&profil, LOGS), profil.join("protokoll"));
    }

    #[test]
    fn der_aufloeser_nimmt_den_neuen_namen_wenn_beide_fehlen() {
        let profil = temp_ordner("aufloeser-keiner");
        assert_eq!(pfad(&profil, STATE), profil.join("state.json"));
        assert_eq!(ordner(&profil, LOGS), profil.join("logs"));
        assert_eq!(tresor(&profil), profil.join("vault"));
    }

    #[test]
    fn ein_leerer_neuer_name_verdraengt_den_alten_nicht() {
        let profil = temp_ordner("aufloeser-leer");
        std::fs::write(profil.join("zustand.json"), "alt").unwrap();
        std::fs::write(profil.join("state.json"), "").unwrap();
        assert_eq!(pfad(&profil, STATE), profil.join("zustand.json"));

        // Beide leer: der neue ist der Anfang.
        std::fs::write(profil.join("zustand.json"), "").unwrap();
        assert_eq!(pfad(&profil, STATE), profil.join("state.json"));
    }

    // ------------------------------------------- Umzug mit Hindernissen

    /// Ein gescheitertes `rename` (Windows: Virenscanner) darf nichts
    /// verlieren: der Client liest und schreibt über die alten Namen weiter,
    /// und es entsteht **kein** leerer neuer Tresor.
    #[test]
    fn ein_gescheitertes_rename_laesst_alles_weiterlaufen() {
        let profil = temp_ordner("gesperrt");
        std::fs::write(profil.join("zustand.json"), r#"{"user":"alt"}"#).unwrap();
        alter_tresor(&profil, &[("geraet-token", "geheim-4711")]);

        let umzug = profil_migrieren_mit(&profil, gesperrt);
        assert!(!umzug.hat_geaendert(), "{umzug:?}");
        assert!(umzug.hinweise.len() >= 2, "{umzug:?}");

        // Alles liegt unverändert da …
        assert!(profil.join("zustand.json").is_file());
        assert!(profil.join("tresor/tresor.json").is_file());
        // … und der Auflöser findet es, statt leer anzufangen.
        assert_eq!(pfad(&profil, STATE), profil.join("zustand.json"));
        assert_eq!(tresor(&profil), profil.join("tresor"));
        assert_eq!(
            im_tresor(&profil, VAULT_DATA),
            profil.join("tresor/tresor.json")
        );
        assert_eq!(
            im_tresor(&profil, VAULT_KEY),
            profil.join("tresor/tresor.schluessel")
        );
        assert!(!profil.join("vault").exists(), "kein leerer neuer Tresor");

        // Zustand: lesbar und beschreibbar.
        let (stand, hinweis) = crate::profil::Profil::laden_mit_hinweis(&profil);
        assert_eq!(stand.benutzer.as_deref(), Some("alt"));
        assert_eq!(hinweis, None);
        stand.speichern(&profil).expect("schreibbar");
        assert!(profil.join("zustand.json").is_file());
        assert!(!profil.join("state.json").exists());

        // Tresor: lesbar und beschreibbar.
        let dateitresor = crate::dateitresor::DateiTresor::im_ordner(tresor(&profil));
        assert_eq!(
            dateitresor
                .lesen("geraet-token")
                .expect("lesbar")
                .as_deref(),
            Some("geheim-4711")
        );
        dateitresor.schreiben("neu", "wert").expect("schreibbar");
        assert!(profil.join("tresor/tresor.json").is_file());
        assert!(!profil.join("vault").exists());
    }

    /// Beim nächsten Start ohne Hindernis klappt der Umzug, und es steht
    /// dasselbe drin wie vorher.
    #[test]
    fn der_naechste_start_zieht_das_liegengebliebene_um() {
        let profil = temp_ordner("nachgeholt");
        std::fs::write(profil.join("zustand.json"), r#"{"user":"alt"}"#).unwrap();
        alter_tresor(&profil, &[("geraet-token", "geheim-4711")]);

        let umzug = profil_migrieren_mit(&profil, gesperrt);
        assert!(!umzug.hat_geaendert());

        let zweit = profil_migrieren(&profil);
        assert!(zweit.hat_geaendert(), "{zweit:?}");
        assert!(profil.join("state.json").is_file());
        assert!(!profil.join("zustand.json").exists());
        assert_eq!(
            std::fs::read_to_string(profil.join("state.json")).unwrap(),
            r#"{"user":"alt"}"#
        );
        assert!(profil.join("vault/vault.json").is_file());
        assert!(!profil.join("tresor").exists());

        let dateitresor = crate::dateitresor::DateiTresor::im_ordner(tresor(&profil));
        assert_eq!(
            dateitresor
                .lesen("geraet-token")
                .expect("lesbar")
                .as_deref(),
            Some("geheim-4711")
        );
    }

    /// Der Ordner ist umgezogen, die Dateien darin nicht: der Tresor ist
    /// trotzdem lesbar, weil der Auflöser beide Dateinamen kennt.
    #[test]
    fn ein_alter_dateiname_im_neuen_ordner_bleibt_lesbar() {
        let profil = temp_ordner("halber-umzug");
        alter_tresor(&profil, &[("geraet-token", "geheim-4711")]);
        std::fs::rename(profil.join("tresor"), profil.join("vault")).unwrap();

        assert_eq!(tresor(&profil), profil.join("vault"));
        assert_eq!(
            im_tresor(&profil, VAULT_DATA),
            profil.join("vault/tresor.json")
        );
        let dateitresor = crate::dateitresor::DateiTresor::im_ordner(tresor(&profil));
        assert_eq!(
            dateitresor
                .lesen("geraet-token")
                .expect("lesbar")
                .as_deref(),
            Some("geheim-4711")
        );

        // Der nächste Umzug zieht die Dateien nach.
        let umzug = profil_migrieren(&profil);
        assert!(umzug.hat_geaendert(), "{umzug:?}");
        assert!(profil.join("vault/vault.json").is_file());
        assert!(profil.join("vault/vault.key").is_file());
        assert!(!profil.join("vault/tresor.json").exists());
        let dateitresor = crate::dateitresor::DateiTresor::im_ordner(tresor(&profil));
        assert_eq!(
            dateitresor
                .lesen("geraet-token")
                .expect("lesbar")
                .as_deref(),
            Some("geheim-4711")
        );
    }

    /// Alt und neu liegen da, der neue ist leer: der alte Inhalt bleibt
    /// erreichbar und wird nicht beiseitegelegt.
    #[test]
    fn ein_leerer_neuer_tresor_wirft_den_alten_nicht_weg() {
        let profil = temp_ordner("leerer-neuer-tresor");
        alter_tresor(&profil, &[("geraet-token", "geheim-4711")]);
        std::fs::create_dir_all(profil.join("vault")).unwrap();
        std::fs::write(profil.join("vault/vault.json"), "").unwrap();
        std::fs::write(profil.join("vault/vault.lock"), "").unwrap();

        let umzug = profil_migrieren(&profil);
        assert!(!umzug.hat_geaendert(), "{umzug:?}");
        assert!(profil.join("tresor/tresor.json").is_file(), "nichts weg");

        assert_eq!(tresor(&profil), profil.join("tresor"));
        let dateitresor = crate::dateitresor::DateiTresor::im_ordner(tresor(&profil));
        assert_eq!(
            dateitresor
                .lesen("geraet-token")
                .expect("lesbar")
                .as_deref(),
            Some("geheim-4711")
        );
    }

    /// Dieselbe Lage bei einer Datei: der leere neue Zustand verdrängt den
    /// alten nicht.
    #[test]
    fn ein_leerer_neuer_zustand_wirft_den_alten_nicht_weg() {
        let profil = temp_ordner("leerer-neuer-zustand");
        std::fs::write(profil.join("zustand.json"), r#"{"user":"alt"}"#).unwrap();
        std::fs::write(profil.join("state.json"), "").unwrap();

        let umzug = profil_migrieren(&profil);
        assert!(!umzug.hat_geaendert(), "{umzug:?}");
        assert!(profil.join("zustand.json").is_file());

        let (stand, hinweis) = crate::profil::Profil::laden_mit_hinweis(&profil);
        assert_eq!(stand.benutzer.as_deref(), Some("alt"));
        assert_eq!(hinweis, None);
    }
}
