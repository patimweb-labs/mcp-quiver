// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Die Programme, die der Server an die Geräte verteilt (Aufgabe 37).
//!
//! Der Server führt keine Werkzeuge aus; er hält ihre Programme bereit. Zwei
//! Quellen gibt es, und beide werden ausdrücklich genannt:
//!
//! 1. das **Abbild**: die Archive des festgelegten Releases von quiver-tools
//!    (Aufgabe 38), beim Bauen entpackt und gegen `SHA256SUMS` geprüft, unter
//!    `/opt/quiver/tools/<system>/<arch>/` – im Abbild `root:root` und nur
//!    lesbar;
//! 2. der **Betreiber**: `QUIVER_PROGRAMME` nennt seine Ordner mit
//!    ausdrücklichem Pfad. Was dort liegt, geht vor.
//!
//! Was der Dienstbenutzer selbst beschreiben kann, ist **keine** Quelle: aus
//! einem solchen Ordner liefert der Server nichts aus, und der Start sagt es
//! ([`nur_fremde`]). Der Datenordner gehört dem Dienst (Datenbank, Schlüssel)
//! und taugt deshalb nicht als Ablage für Programme.
//!
//! Gesucht wird in der Reihenfolge der Ordner, und innerhalb eines Ordners geht
//! die genauere Angabe vor: `<system>/<arch>/` vor `<system>/`.
//!
//! Eine `LISTE.json` neben den Programmen nennt Fassung, Größe und Prüfsumme
//! (die Form, die das Release mitbringt):
//!
//! ```json
//! {"version":"1.2.3","programme":[
//!   {"name":"quiver-devops","version":"1.2.3","groesse":1234,"sha256":"…"}
//! ]}
//! ```
//!
//! Fehlt sie (ein Programm, das der Betreiber selbst abgelegt hat), wird die
//! Fassung `unbekannt`, und Größe und Prüfsumme werden aus der Datei gerechnet.
//! Gerechnet wird immer: was in der Liste steht, ist eine Behauptung, die Datei
//! ist die Wahrheit.
//!
//! Kein Name und kein Pfad aus dem Netz wird je zu einem Pfad: gesucht wird
//! nur unter den Namen, die [`quiver_domain::ist_verteilt`] durchlässt.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use quiver_domain::{ist_verteilt, Programm, System};
use sha2::{Digest, Sha256};

/// So groß darf ein Programm höchstens sein (Grenze beim Ausliefern).
pub const PROGRAMM_BYTES_MAX: u64 = 128 * 1024 * 1024;

/// So oft sieht der Server nach, ob sich ein Programm im Ordner geändert hat
/// (Aufgabe 37).
pub const PROGRAMME_ABSTAND: std::time::Duration = std::time::Duration::from_secs(30);

/// Die Fassung, die ein Programm ohne `LISTE.json` bekommt.
pub const OHNE_FASSUNG: &str = "unbekannt";

/// Ein gefundenes Programm samt seiner Datei.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fund {
    pub programm: Programm,
    pub datei: PathBuf,
}

/// Was eine `LISTE.json` je Programm sagt.
#[derive(Debug, Clone, serde::Deserialize)]
struct ListenEintrag {
    name: String,
    #[serde(default)]
    version: Option<String>,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
struct Liste {
    #[serde(default)]
    version: Option<String>,
    #[serde(default, alias = "tools", alias = "programme")]
    programme: Vec<ListenEintrag>,
}

/// Der gemerkte Stand einer Datei: ändert sie sich, wird neu gerechnet.
#[derive(Debug, Clone)]
struct Gerechnet {
    groesse: u64,
    geaendert: Option<SystemTime>,
    sha256: String,
}

impl Gerechnet {
    fn passt(&self, groesse: u64, geaendert: Option<SystemTime>) -> bool {
        self.groesse == groesse && self.geaendert == geaendert
    }
}

/// Die Ablage der Programme.
#[derive(Debug)]
pub struct Ablage {
    /// Die Wurzelordner in der Reihenfolge, in der sie gelten.
    wurzeln: Vec<PathBuf>,
    /// Prüfsummen je Datei, damit nicht bei jeder Anfrage alles neu gerechnet
    /// wird. Der Schlüssel ist der Pfad; was verschwindet, fällt heraus.
    gerechnet: Mutex<BTreeMap<PathBuf, Gerechnet>>,
}

impl Ablage {
    /// Eine Ablage über den genannten Ordnern (die erste gilt zuerst).
    pub fn neu(wurzeln: Vec<PathBuf>) -> Self {
        Self {
            wurzeln,
            gerechnet: Mutex::new(BTreeMap::new()),
        }
    }

    /// Alle Programme, die es für dieses System gibt – je Name das, das gelten
    /// würde.
    pub fn fuer(&self, system: &System) -> Vec<Programm> {
        self.finden_alle(system, None)
            .into_iter()
            .map(|fund| fund.programm)
            .collect()
    }

    /// Alle Programme aller Systeme (für die Verwaltung).
    pub fn alle(&self) -> Vec<Programm> {
        let mut alle = Vec::new();
        for system in System::SYSTEME {
            for arch in System::ARCHITEKTUREN {
                let system = System {
                    system: system.to_string(),
                    arch: arch.to_string(),
                };
                alle.extend(self.fuer(&system));
            }
        }
        alle.sort_by(|a, b| (&a.system, &a.arch, &a.name).cmp(&(&b.system, &b.arch, &b.name)));
        alle
    }

    /// Ein Programm für dieses System und diesen Namen ([`ist_verteilt`]).
    pub fn finden(&self, system: &System, name: &str) -> Option<Fund> {
        if !ist_verteilt(name) {
            return None;
        }
        self.finden_alle(system, Some(name)).into_iter().next()
    }

    /// Ein Fingerabdruck über die **Dateien** der Ablage – Name, Größe und
    /// Änderungszeit, ohne Prüfsummen (Aufgabe 37).
    ///
    /// Er ist billig genug für eine Prüfung alle [`PROGRAMME_ABSTAND`]: gerechnet
    /// wird nur, was sich geändert hat (siehe [`Ablage::pruefsumme`]). Ändert er
    /// sich, wird die Revision neu gerechnet und die Geräte werden angestoßen.
    pub fn fingerabdruck(&self) -> String {
        let mut h = Sha256::new();
        for wurzel in &self.wurzeln {
            for system in System::SYSTEME {
                for arch in [
                    None,
                    Some(System::ARCHITEKTUREN[0]),
                    Some(System::ARCHITEKTUREN[1]),
                ] {
                    let ordner = match arch {
                        Some(arch) => wurzel.join(system).join(arch),
                        None => wurzel.join(system),
                    };
                    let Ok(eintraege) = std::fs::read_dir(&ordner) else {
                        continue;
                    };
                    let mut zeilen: Vec<String> = Vec::new();
                    for eintrag in eintraege.flatten() {
                        let Ok(art) = eintrag.file_type() else {
                            continue;
                        };
                        if !art.is_file() {
                            continue;
                        }
                        let Ok(meta) = eintrag.metadata() else {
                            continue;
                        };
                        let geaendert = meta
                            .modified()
                            .ok()
                            .and_then(|zeit| zeit.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|dauer| dauer.as_nanos())
                            .unwrap_or(0);
                        zeilen.push(format!(
                            "{}:{}:{geaendert}",
                            eintrag.path().display(),
                            meta.len()
                        ));
                    }
                    zeilen.sort();
                    for zeile in zeilen {
                        h.update(zeile.as_bytes());
                        h.update(b"\n");
                    }
                }
            }
        }
        hex::encode(h.finalize())
    }

    /// Wie viele Programme je System liegen hier? (für den Start ins Log)
    pub fn stand(&self) -> String {
        let mut teile = Vec::new();
        for system in System::SYSTEME {
            for arch in System::ARCHITEKTUREN {
                let system = System {
                    system: system.to_string(),
                    arch: arch.to_string(),
                };
                let anzahl = self.fuer(&system).len();
                if anzahl > 0 {
                    teile.push(format!("{}/{}: {anzahl}", system.system, system.arch));
                }
            }
        }
        if teile.is_empty() {
            format!(
                "keine Programme (gesucht in {})",
                self.wurzeln
                    .iter()
                    .map(|pfad| pfad.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        } else {
            teile.join(", ")
        }
    }

    /// Alle Funde für dieses System; `name` grenzt auf einen Namen ein.
    fn finden_alle(&self, system: &System, name: Option<&str>) -> Vec<Fund> {
        let mut treffer: BTreeMap<String, (usize, usize, Fund)> = BTreeMap::new();
        for (rang, wurzel) in self.wurzeln.iter().enumerate() {
            // Erst die genauere Angabe (mit Architektur), dann die allgemeine.
            // Ein Ordner ohne Architektur (`<ordner>/<system>/`) gilt für
            // **jede** Architektur: das Programm trägt dann die angefragte,
            // nicht eine leere. Sonst fragte der Client mit `arch=x64` und
            // bekäme ein Programm mit `arch=""` – und damit 400 (Aufgabe 37).
            for (genau, arch) in [(1usize, Some(system.arch.as_str())), (0, None)] {
                let ordner = match arch {
                    Some(arch) => wurzel.join(&system.system).join(arch),
                    None => wurzel.join(&system.system),
                };
                let geltende_arch = arch.unwrap_or(system.arch.as_str());
                for programm in self.ordner_lesen(&ordner, &system.system, geltende_arch) {
                    if name.is_some_and(|name| programm.programm.name != name) {
                        continue;
                    }
                    // Eine frühere Quelle (der Betreiber) und, innerhalb einer
                    // Quelle, die genauere Angabe gewinnen.
                    let besser = treffer.get(&programm.programm.name).is_none_or(
                        |(vor_rang, vor_genau, _)| {
                            rang < *vor_rang || (rang == *vor_rang && genau > *vor_genau)
                        },
                    );
                    if besser {
                        treffer.insert(programm.programm.name.clone(), (rang, genau, programm));
                    }
                }
            }
        }
        treffer.into_values().map(|(_, _, fund)| fund).collect()
    }

    /// Die Programme eines Ordners lesen.
    ///
    /// `arch` ist die Architektur, die den Fund trägt: bei `<system>/<arch>/`
    /// die des Ordners, bei `<system>/` die des anfragenden Geräts.
    fn ordner_lesen(&self, ordner: &Path, system: &str, arch: &str) -> Vec<Fund> {
        let Ok(eintraege) = std::fs::read_dir(ordner) else {
            return Vec::new();
        };
        let liste = liste_lesen(ordner);
        let mut funde = Vec::new();
        for eintrag in eintraege.flatten() {
            let pfad = eintrag.path();
            let Ok(art) = eintrag.file_type() else {
                continue;
            };
            // Keine Verweise: was aus dem Ordner herauszeigt, gilt nicht.
            if !art.is_file() {
                continue;
            }
            let Some(dateiname) = pfad.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let name = ohne_endung(dateiname);
            if !ist_verteilt(&name) {
                continue;
            }
            let Ok(metadaten) = eintrag.metadata() else {
                continue;
            };
            if metadaten.len() > PROGRAMM_BYTES_MAX {
                tracing::warn!(
                    "{} ist zu groß für ein Programm ({} Bytes), wird nicht verteilt",
                    pfad.display(),
                    metadaten.len()
                );
                continue;
            }
            let geaendert = metadaten.modified().ok();
            let Some(sha256) = self.pruefsumme(&pfad, metadaten.len(), geaendert) else {
                continue;
            };
            // Die Fassung des Programms, sonst die des ganzen Ordners, sonst
            // „unbekannt“.
            let version = liste
                .programme
                .iter()
                .find(|eintrag| eintrag.name == name)
                .and_then(|eintrag| eintrag.version.clone())
                .or_else(|| liste.version.clone())
                .unwrap_or_else(|| OHNE_FASSUNG.to_string());
            funde.push(Fund {
                programm: Programm {
                    name,
                    version,
                    groesse: metadaten.len(),
                    sha256,
                    system: system.to_string(),
                    arch: arch.to_string(),
                },
                datei: pfad,
            });
        }
        funde
    }

    /// Die Prüfsumme einer Datei – gemerkt, solange Größe und Zeit gleich sind.
    fn pruefsumme(
        &self,
        pfad: &Path,
        groesse: u64,
        geaendert: Option<SystemTime>,
    ) -> Option<String> {
        {
            let karte = crate::sperre(&self.gerechnet);
            if let Some(gemerkten) = karte.get(pfad) {
                if gemerkten.passt(groesse, geaendert) {
                    return Some(gemerkten.sha256.clone());
                }
            }
        }
        let mut datei = std::fs::File::open(pfad).ok()?;
        let mut h = Sha256::new();
        let mut puffer = vec![0u8; 64 * 1024];
        loop {
            use std::io::Read;
            let gelesen = datei.read(&mut puffer).ok()?;
            if gelesen == 0 {
                break;
            }
            h.update(&puffer[..gelesen]);
        }
        let sha256 = hex::encode(h.finalize());
        crate::sperre(&self.gerechnet).insert(
            pfad.to_path_buf(),
            Gerechnet {
                groesse,
                geaendert,
                sha256: sha256.clone(),
            },
        );
        Some(sha256)
    }
}

/// Ein Fingerabdruck der Ablage – auf einer blockierenden Aufgabe, damit das
/// Rechnen keinen async-Faden belegt (Aufgabe 37).
async fn fingerabdruck(ablage: Arc<Ablage>) -> Option<String> {
    tokio::task::spawn_blocking(move || ablage.fingerabdruck())
        .await
        .ok()
}

/// Beobachten, ob sich ein Programm im Ordner geändert hat (Aufgabe 37).
///
/// Alle `abstand` wird der Fingerabdruck der Ablage verglichen (Name, Größe und
/// Änderungszeit – **nicht** die Prüfsummen, das wäre bei jedem Takt teuer).
/// Hat sich etwas geändert, wird `melden` gerufen; der Server stößt damit die
/// Geräte an, und der nächste Abruf rechnet eine neue Revision samt neuer
/// Prüfsumme.
///
/// Gerechnet wird auf einer blockierenden Aufgabe
/// ([`tokio::task::spawn_blocking`]): ein paar hundert Megabyte Prüfsummen
/// dürfen den async-Faden nicht anhalten.
pub async fn beobachten<F>(ablage: Arc<Ablage>, abstand: std::time::Duration, melden: F)
where
    F: Fn(),
{
    let Some(mut letzter) = fingerabdruck(ablage.clone()).await else {
        tracing::warn!("Programme nicht beobachtbar");
        return;
    };
    let mut takt = tokio::time::interval(abstand);
    takt.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // Der erste Takt kommt sofort; der Fingerabdruck ist eben schon gerechnet.
    takt.tick().await;
    loop {
        takt.tick().await;
        let Some(neu) = fingerabdruck(ablage.clone()).await else {
            continue;
        };
        if neu == letzter {
            continue;
        }
        letzter = neu;
        tracing::info!("Ein Programm im Ordner hat sich geändert – Geräte werden angestoßen");
        melden();
    }
}

/// Die `LISTE.json` eines Ordners, falls es sie gibt.
fn liste_lesen(ordner: &Path) -> Liste {
    let Ok(bytes) = std::fs::read(ordner.join("LISTE.json")) else {
        return Liste::default();
    };
    match serde_json::from_slice::<Liste>(&bytes) {
        Ok(liste) => liste,
        Err(fehler) => {
            tracing::warn!(
                "LISTE.json in {} ist nicht lesbar: {fehler}",
                ordner.display()
            );
            Liste::default()
        }
    }
}

// ------------------------------------------------- Auslieferbare Ordner

/// Die Ordner, aus denen der Server ausliefert: nur solche, die der eigene
/// Prozess **nicht** beschreiben kann.
///
/// Geprüft wird mit einer Probe: der Dienst legt eine leere Datei an und
/// entfernt sie wieder. Gelingt das, kann jeder Weg, der im Dienst läuft – oder
/// jeder, der im Container `docker exec` darf – ein Programm austauschen; die
/// Prüfsumme käme dann aus der ausgetauschten Datei, und das Gerät hätte keinen
/// Widerspruch. Solche Ordner fallen mit einer Warnung weg.
///
/// Ordner, die es nicht gibt, bleiben in der Liste: dort liegt nichts, und ein
/// später angelegter Ordner ist wieder eine Frage des Startes.
pub fn nur_fremde(wurzeln: &[std::path::PathBuf]) -> Vec<std::path::PathBuf> {
    let mut aus = Vec::new();
    for wurzel in wurzeln {
        // Der Ordner **und** seine Unterordner `<system>/` und
        // `<system>/<arch>/`: ein beschreibbarer Unterordner unter einem
        // fremden Wurzelordner wäre derselbe Weg.
        if baum_beschreibbar(wurzel, 2) {
            tracing::warn!(
                "{} ist für den Dienstbenutzer beschreibbar – daraus wird nichts \
                 ausgeliefert. Programme gehören root und nur lesbar in ein eigenes \
                 Verzeichnis (QUIVER_PROGRAMME).",
                wurzel.display()
            );
            continue;
        }
        aus.push(wurzel.clone());
    }
    aus
}

/// Ist dieser Ordner oder einer seiner Unterordner (bis `tiefe`) für den
/// Prozess beschreibbar? Verweise werden nicht verfolgt.
fn baum_beschreibbar(ordner: &Path, tiefe: usize) -> bool {
    if ist_beschreibbar(ordner) {
        return true;
    }
    if tiefe == 0 {
        return false;
    }
    let Ok(eintraege) = std::fs::read_dir(ordner) else {
        return false;
    };
    eintraege.flatten().any(|eintrag| {
        eintrag.file_type().is_ok_and(|art| art.is_dir())
            && baum_beschreibbar(&eintrag.path(), tiefe - 1)
    })
}

/// Kann der laufende Prozess in diesem Ordner eine Datei anlegen?
fn ist_beschreibbar(ordner: &Path) -> bool {
    if !ordner.is_dir() {
        return false;
    }
    static ZAEHLER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nummer = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let probe = ordner.join(format!(".quiver-probe-{}-{nummer}", std::process::id()));
    match std::fs::write(&probe, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Der Programmname ohne `.exe` (Windows) – so, wie ihn ein Eintrag nennt.
fn ohne_endung(dateiname: &str) -> String {
    let klein = dateiname.to_ascii_lowercase();
    if klein.ends_with(".exe") {
        dateiname[..dateiname.len() - 4].to_string()
    } else {
        dateiname.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn baum(name: &str) -> PathBuf {
        // Prozessnummer **und** Zähler: eindeutig je Test, und ohne Zeichen,
        // die unter Windows in einem Pfad nicht vorkommen dürfen.
        static ZAEHLER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let nummer = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let ordner = std::env::temp_dir().join(format!(
            "quiver-programme-{}-{nummer}-{name}",
            std::process::id()
        ));
        std::fs::remove_dir_all(&ordner).ok();
        std::fs::create_dir_all(&ordner).expect("Testordner");
        ordner
    }

    fn programm(pfad: &Path, inhalt: &[u8]) {
        std::fs::create_dir_all(pfad.parent().expect("Ordner")).expect("Ordner");
        std::fs::write(pfad, inhalt).expect("Programm");
    }

    fn system(system: &str, arch: &str) -> System {
        System {
            system: system.to_string(),
            arch: arch.to_string(),
        }
    }

    #[test]
    fn ein_programm_wird_mit_groesse_und_pruefsumme_gefunden() {
        let baum = baum("einfach");
        programm(&baum.join("linux/x64/quiver-devops"), b"hallo");
        let ablage = Ablage::neu(vec![baum]);

        let fund = ablage
            .finden(&system("linux", "x64"), "quiver-devops")
            .expect("gefunden");
        assert_eq!(fund.programm.groesse, 5);
        assert_eq!(fund.programm.sha256, hex::encode(Sha256::digest(b"hallo")));
        assert_eq!(fund.programm.version, OHNE_FASSUNG);
        assert!(fund.datei.ends_with("quiver-devops"));

        // Ein anderes System hat es nicht.
        assert!(ablage
            .finden(&system("macos", "arm64"), "quiver-devops")
            .is_none());
        // Fremde Namen werden nicht verteilt.
        assert!(ablage.finden(&system("linux", "x64"), "npx").is_none());
        assert!(ablage
            .finden(&system("linux", "x64"), "../../etc/passwd")
            .is_none());
    }

    #[test]
    fn die_genauere_angabe_geht_vor_und_die_liste_nennt_die_fassung() {
        let baum = baum("genau");
        programm(&baum.join("linux/quiver-devops"), b"allgemein");
        programm(&baum.join("linux/x64/quiver-devops"), b"genau");
        std::fs::write(
            baum.join("linux/x64/LISTE.json"),
            br#"{"version":"1.2.3","programme":[
                {"name":"quiver-devops","version":"1.2.3","groesse":5,"sha256":"egal"}
            ]}"#,
        )
        .expect("Liste");

        let ablage = Ablage::neu(vec![baum]);
        let fund = ablage
            .finden(&system("linux", "x64"), "quiver-devops")
            .expect("gefunden");
        assert_eq!(fund.programm.sha256, hex::encode(Sha256::digest(b"genau")));
        assert_eq!(fund.programm.version, "1.2.3");

        // Ohne genauere Angabe gilt die allgemeine.
        let fund = ablage
            .finden(&system("linux", "arm64"), "quiver-devops")
            .expect("gefunden");
        assert_eq!(
            fund.programm.sha256,
            hex::encode(Sha256::digest(b"allgemein"))
        );
        assert_eq!(fund.programm.version, OHNE_FASSUNG);
    }

    #[test]
    fn der_betreiber_geht_vor_dem_abbild() {
        let betreiber = baum("betreiber");
        let abbild = baum("abbild");
        programm(&betreiber.join("linux/quiver-devops"), b"betreiber");
        programm(&abbild.join("linux/x64/quiver-devops"), b"abbild");
        let ablage = Ablage::neu(vec![betreiber, abbild]);
        let fund = ablage
            .finden(&system("linux", "x64"), "quiver-devops")
            .expect("gefunden");
        assert_eq!(
            fund.programm.sha256,
            hex::encode(Sha256::digest(b"betreiber"))
        );
    }

    #[test]
    fn eine_geaenderte_datei_bekommt_eine_neue_pruefsumme() {
        let baum = baum("aenderung");
        let pfad = baum.join("linux/x64/quiver-devops");
        programm(&pfad, b"alt");
        let ablage = Ablage::neu(vec![baum]);
        let alt = ablage
            .finden(&system("linux", "x64"), "quiver-devops")
            .expect("gefunden")
            .programm
            .sha256;

        // Gleiche Länge, andere Zeit: die Prüfsumme wird neu gerechnet.
        std::thread::sleep(std::time::Duration::from_millis(10));
        programm(&pfad, b"neu");
        let neu = ablage
            .finden(&system("linux", "x64"), "quiver-devops")
            .expect("gefunden")
            .programm
            .sha256;
        assert_ne!(alt, neu);
    }

    #[test]
    fn verweise_und_fremde_namen_gelten_nicht() {
        let baum = baum("verweis");
        let draussen = baum.join("draussen/quiver-boese");
        programm(&draussen, b"boese");
        std::fs::create_dir_all(baum.join("linux/x64")).expect("Ordner");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&draussen, baum.join("linux/x64/quiver-boese"))
            .expect("Verweis");
        programm(&baum.join("linux/x64/npx"), b"fremd");

        let ablage = Ablage::neu(vec![baum]);
        #[cfg(unix)]
        assert!(ablage
            .finden(&system("linux", "x64"), "quiver-boese")
            .is_none());
        assert!(ablage.finden(&system("linux", "x64"), "npx").is_none());
    }

    #[test]
    fn windows_programme_tragen_exe_und_heissen_ohne() {
        let baum = baum("windows");
        programm(&baum.join("windows/x64/quiver-devops.exe"), b"exe");
        let ablage = Ablage::neu(vec![baum]);
        let fund = ablage
            .finden(&system("windows", "x64"), "quiver-devops")
            .expect("gefunden");
        assert_eq!(fund.programm.name, "quiver-devops");
        assert!(fund.datei.ends_with("quiver-devops.exe"));
    }

    /// Ein Ordner ohne Architektur (`<system>/`) gilt für jede Architektur
    /// dieses Systems: der Client fragt mit `arch=x64` und muss ein Programm
    /// mit `arch=x64` bekommen, nicht mit einem leeren Feld (Aufgabe 37) –
    /// sonst läuft die Anfrage in ein 400.
    #[test]
    fn ein_programm_ohne_architektur_traegt_die_angefragte() {
        let baum = baum("ohne-arch");
        programm(&baum.join("linux/quiver-devops"), b"allgemein");
        let ablage = Ablage::neu(vec![baum]);

        for arch in System::ARCHITEKTUREN {
            let gefragt = system("linux", arch);
            let fund = ablage.finden(&gefragt, "quiver-devops").expect("gefunden");
            assert_eq!(fund.programm.arch, arch, "die angefragte Architektur");
            assert_eq!(fund.programm.system, "linux");
            assert_eq!(
                fund.programm.sha256,
                hex::encode(Sha256::digest(b"allgemein"))
            );
        }
        // Ein anderes System hat es nicht.
        assert!(ablage
            .finden(&system("macos", "arm64"), "quiver-devops")
            .is_none());
    }

    /// Der Fingerabdruck der Ablage ändert sich mit Größe oder Zeit einer
    /// Datei – ohne dass Prüfsummen gerechnet werden (Aufgabe 37: Prüfung alle
    /// 30 Sekunden, dann Geräte anstoßen).
    #[test]
    fn der_fingerabdruck_bemerkt_eine_geaenderte_datei() {
        let baum = baum("fingerabdruck");
        let pfad = baum.join("linux/x64/quiver-devops");
        programm(&pfad, b"alt");
        let ablage = Ablage::neu(vec![baum.clone()]);
        let vorher = ablage.fingerabdruck();
        assert_eq!(vorher, ablage.fingerabdruck(), "gleich bleibt gleich");

        // Andere Größe: der Fingerabdruck ändert sich.
        programm(&pfad, b"viel laenger");
        assert_ne!(vorher, ablage.fingerabdruck());
    }

    /// Beobachten: eine geänderte Datei stößt die Geräte an, eine unveränderte
    /// nicht (Aufgabe 37).
    #[tokio::test]
    async fn eine_geaenderte_datei_stoesst_die_geraete_an() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let baum = baum("beobachten");
        let pfad = baum.join("linux/x64/quiver-devops");
        programm(&pfad, b"alt");
        let ablage = Arc::new(Ablage::neu(vec![baum.clone()]));
        let anzahl = Arc::new(AtomicUsize::new(0));
        let zaehler = anzahl.clone();
        let aufgabe = tokio::spawn(beobachten(
            ablage.clone(),
            std::time::Duration::from_millis(20),
            move || {
                zaehler.fetch_add(1, Ordering::SeqCst);
            },
        ));

        // Ohne Änderung: nichts.
        tokio::time::sleep(std::time::Duration::from_millis(120)).await;
        assert_eq!(anzahl.load(Ordering::SeqCst), 0, "nichts geändert");

        // Geändert: mindestens ein Anstoß.
        programm(&pfad, b"neu und anders");
        let frist = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while anzahl.load(Ordering::SeqCst) == 0 {
            assert!(
                std::time::Instant::now() < frist,
                "die Änderung wurde nicht gemeldet"
            );
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        aufgabe.abort();
    }

    /// Ein Ordner, den der Dienst selbst beschreiben kann, ist keine Quelle:
    /// daraus wird nichts ausgeliefert. Ein nur lesbarer Ordner bleibt.
    #[cfg(unix)]
    #[test]
    fn nur_ordner_die_der_dienst_nicht_beschreiben_kann() {
        use std::os::unix::fs::PermissionsExt;

        let schreibbar = baum("schreibbar");
        programm(&schreibbar.join("linux/x64/quiver-devops"), b"austauschbar");
        let lesbar = baum("lesbar");
        programm(&lesbar.join("linux/x64/quiver-devops"), b"geschuetzt");
        // Ein dritter Baum: die Wurzel ist geschützt, ein Unterordner nicht.
        let halb = baum("halb");
        programm(&halb.join("linux/x64/quiver-devops"), b"halb");
        let rechte = |pfad: &Path, modus: u32| {
            std::fs::set_permissions(pfad, std::fs::Permissions::from_mode(modus)).expect("Rechte")
        };
        for ordner in [
            lesbar.join("linux/x64"),
            lesbar.join("linux"),
            lesbar.clone(),
        ] {
            rechte(&ordner, 0o555);
        }
        rechte(&halb, 0o555);

        // Als root sind die Bits wirkungslos; dann sagt der Test nichts aus.
        if std::fs::write(lesbar.join(".probe"), b"").is_ok() {
            let _ = std::fs::remove_file(lesbar.join(".probe"));
            let _ = std::fs::set_permissions(&lesbar, std::fs::Permissions::from_mode(0o755));
            let _ = std::fs::remove_dir_all(&schreibbar);
            let _ = std::fs::remove_dir_all(&lesbar);
            return;
        }

        let aus = nur_fremde(&[schreibbar.clone(), lesbar.clone(), halb.clone()]);
        assert_eq!(
            aus,
            vec![lesbar.clone()],
            "nur der ganz geschützte Ordner bleibt – auch ein beschreibbarer Unterordner zählt"
        );
        // Aus dem verworfenen Ordner kommt auch nichts: er ist gar nicht mehr
        // in der Ablage.
        let ablage = Ablage::neu(aus);
        assert!(ablage
            .finden(&system("linux", "x64"), "quiver-devops")
            .is_some());
        assert!(!schreibbar.join(".quiver-probe").exists());

        for ordner in [
            lesbar.clone(),
            lesbar.join("linux"),
            lesbar.join("linux/x64"),
            halb.clone(),
        ] {
            let _ = std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o755));
        }
        let _ = std::fs::remove_dir_all(&schreibbar);
        let _ = std::fs::remove_dir_all(&lesbar);
        let _ = std::fs::remove_dir_all(&halb);
    }

    #[test]
    fn ohne_programme_sagt_der_stand_wo_gesucht_wurde() {
        let baum = baum("leer");
        let ablage = Ablage::neu(vec![baum.clone()]);
        let stand = ablage.stand();
        assert!(stand.contains("keine Programme"), "{stand}");
        assert!(stand.contains(&baum.display().to_string()), "{stand}");
        assert!(ablage.alle().is_empty());
    }
}
