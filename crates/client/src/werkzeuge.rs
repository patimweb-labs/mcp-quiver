// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Die Programme, die der Client vom Server geladen hat (Aufgabe 37).
//!
//! Ablage **neben** dem Profil, in [`Datenorte`]
//! (`dirs::data_local_dir()/mcp-quiver`): Programme unter
//! `tools/<name>/<sha256>/<programm>`, die Daten der Werkzeuge unter
//! `data/<eintrag_id>` (Vertrag „Schlüssel vom Client“). Unter Windows ist das
//! `%LOCALAPPDATA%`, nicht das umherziehende Roaming-Profil. Der Ordner ist `0700`,
//! die Datei `0700` (Windows: nur der Benutzer, über die Rechte des Profils).
//! Ein Programm wird **nie** an einen Pfad vom Server geschrieben: es zählt
//! allein der Name nach [`quiver_domain::ist_verteilt`], und der Ordner darunter
//! ist die Prüfsumme.
//!
//! Geladen wird in eine Zwischendatei im Zielordner: Größe und SHA-256 werden
//! beim Schreiben mitgezählt, danach `fsync`, dann umbenennen – erst dann wird
//! die Datei ausführbar. Ein abgebrochener Ladevorgang hinterlässt so nie ein
//! halbes Programm unter dem richtigen Namen.
//!
//! Vor **jedem** Start wird die Datei erneut geprüft (dieselbe Datei, kein
//! Verweis, Größe und Prüfsumme): stimmt etwas nicht, wird sie neu geladen.
//! Alte Fassungen fallen nach dem ersten erfolgreichen Start weg.
//!
//! Die Prüfsumme allein sagt nur, **dass** die Bytes dieselben sind wie im Soll
//! – nicht, **wer** sie gemacht hat. Deshalb kommt vor Laden und vor jedem
//! Start die zweite Quelle dazu ([`crate::freigabe`]): das offizielle Release
//! oder eine ausdrückliche Bestätigung im Fenster. Ein Programm ohne Freigabe
//! wird weder geladen noch gestartet.
//!
//! `QUIVER_TOOLS_DIR` gilt hier **nicht**: dieser Schalter zeigt auf einen
//! Entwicklungsordner mit flach liegenden Programmen ([`crate::tools`]). Die
//! Ablage in [`Datenorte`] bleibt die Ablage in [`Datenorte`].

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use quiver_domain::{Laufzeit, Programm};
use quiver_protocol::v2;
use sha2::{Digest, Sha256};

use crate::freigabe::{Freigabe, Vertrauen};

/// So lange darf ein Programm-Laden höchstens dauern (große Dateien, langsame
/// Leitung).
pub const LADEN_FRIST: Duration = Duration::from_secs(120);

/// So lange darf das Laden ohne ein einziges Byte schweigen, bevor es
/// abgebrochen wird.
pub const LADEN_STILLSTAND: Duration = Duration::from_secs(30);

/// Warum eine Datei nicht taugt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PruefFehler {
    /// Es gibt sie nicht (mehr).
    Fehlt,
    /// Sie ist ein Verweis oder keine gewöhnliche Datei.
    KeinProgramm,
    /// Sie ist nicht so groß, wie das Soll sagt.
    Groesse { ist: u64, soll: u64 },
    /// Die Prüfsumme stimmt nicht.
    Pruefsumme,
}

impl std::fmt::Display for PruefFehler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PruefFehler::Fehlt => f.write_str("das Programm fehlt"),
            PruefFehler::KeinProgramm => f.write_str("das ist kein Programm"),
            PruefFehler::Groesse { ist, soll } => {
                write!(f, "das Programm ist {ist} statt {soll} Bytes groß")
            }
            PruefFehler::Pruefsumme => f.write_str("die Prüfsumme des Programms stimmt nicht"),
        }
    }
}

/// Wie ein Eintrag zu seinem Programm kommt (Aufgabe 37).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aufloesung {
    /// Kein verteiltes Programm: der Eintrag startet ein fremdes Programm
    /// (`npx`, `uvx`, `docker`, einen festen Pfad).
    Fremd,
    /// Das Programm liegt geprüft bereit und wird von hier gestartet.
    Pfad(PathBuf),
    /// Der Eintrag erwartet ein Programm vom Server, für dieses System gibt es
    /// das aber nicht.
    NichtFuerSystem(String),
    /// Das Programm gehört hierher, die Datei fehlt oder ist beschädigt.
    Beschaedigt(String),
    /// Das Programm ist (noch) nicht freigegeben: `fremd` heißt, die Liste der
    /// Fassung liegt vor und nennt es **nicht**; sonst ist sie noch nicht
    /// geholt.
    NichtFreigegeben {
        name: String,
        version: String,
        sha256: String,
        fremd: bool,
    },
}

/// Den Befehl eines Eintrags zu einem startbaren Programm machen.
///
/// Der einzige Weg, auf dem ein verteiltes Programm zu einem Pfad wird. Ein
/// Programmname vom Server wird nie als Pfad benutzt: der Pfad entsteht aus
/// [`Ablage::pfad`], und die Datei muss die Prüfsumme aus dem Soll tragen.
///
/// Führt der Server das Programm nicht, bleibt ein **vorhandener** fester
/// Pfad: das ist dann das eigene Programm des Betreibers, das wie bisher läuft
/// (Aufgabe 37).
pub fn aufloesen(ablage: &Ablage, programme: &[Programm], laufzeit: &Laufzeit) -> Aufloesung {
    let Some(name) = crate::tools::verteilt_name(laufzeit) else {
        return Aufloesung::Fremd;
    };
    // Entwicklung: ein ausgechecktes Programm geht vor (QUIVER_TOOLS_DIR).
    if let Some(pfad) = crate::tools::im_entwicklungsordner(&name) {
        return Aufloesung::Pfad(pfad);
    }
    let Some(programm) = programme.iter().find(|programm| programm.name == name) else {
        // Der Server führt dieses Programm nicht. Steht im Eintrag ein Pfad,
        // den es auf diesem Gerät gibt, ist das das eigene Programm des
        // Betreibers – es läuft wie jeder andere fremde Befehl, also erst nach
        // einer Bestätigung im Fenster.
        if eigener_pfad(laufzeit).is_some() {
            return Aufloesung::Fremd;
        }
        return Aufloesung::NichtFuerSystem(name);
    };
    match ablage.freigabe_stand(programm) {
        FreigabeStand::Offiziell | FreigabeStand::Bestaetigt => {}
        stand => {
            return Aufloesung::NichtFreigegeben {
                name: programm.name.clone(),
                version: programm.version.clone(),
                sha256: programm.sha256.clone(),
                fremd: stand == FreigabeStand::Fremd,
            }
        }
    }
    match ablage.pruefen(programm) {
        Ok(pfad) => Aufloesung::Pfad(pfad),
        Err(_) => Aufloesung::Beschaedigt(name),
    }
}

/// Ein fester Pfad aus dem Eintrag, wenn er auf diesem Gerät eine Datei ist.
///
/// Führt der Server das Programm nicht, läuft dieser Pfad wie bisher – das ist
/// das eigene Programm des Betreibers (Aufgabe 37).
pub(crate) fn eigener_pfad(laufzeit: &Laufzeit) -> Option<PathBuf> {
    let Laufzeit::Stdio { befehl, .. } = laufzeit else {
        return None;
    };
    let befehl = befehl.trim();
    if !crate::tools::ist_pfad(befehl) {
        return None;
    }
    let pfad = Path::new(befehl);
    pfad.is_file().then(|| pfad.to_path_buf())
}

/// Eine Laufzeit mit einem festen Programmpfad (Argumente und Umgebung
/// bleiben, wie sie sind).
pub fn mit_pfad(laufzeit: &Laufzeit, pfad: &Path) -> Laufzeit {
    match laufzeit {
        Laufzeit::Stdio {
            argumente,
            umgebung,
            ..
        } => Laufzeit::Stdio {
            befehl: pfad.to_string_lossy().to_string(),
            argumente: argumente.clone(),
            umgebung: umgebung.clone(),
        },
        anderes => anderes.clone(),
    }
}

/// Warum ein Eintrag mit seinem Programm nicht starten kann (Aufgabe 37).
#[derive(Debug, thiserror::Error)]
pub enum StartFehler {
    /// Der Server verteilt das Programm nicht für dieses System. Kein Fehler,
    /// eine Auskunft – ein neuer Versuch ändert nichts.
    #[error("Für dieses System gibt es das Tool nicht.")]
    NichtFuerSystem,
    /// Das Programm fehlt oder ließ sich nicht laden. Ein neuer Versuch kann
    /// helfen (der Server ist vielleicht gerade weg).
    #[error("Das Programm »{0}« lässt sich nicht laden")]
    NichtLadbar(String),
    /// Das Programm steht nicht im offiziellen Release dieses Servers. Starten
    /// darf es nur, wer genau diese Prüfsumme im Fenster bestätigt.
    #[error("Das Programm »{name}« steht nicht im offiziellen Release.")]
    NichtImRelease {
        name: String,
        version: String,
        sha256: String,
    },
    /// Das offizielle Release ist gerade nicht erreichbar. Geprüfte Programme
    /// laufen weiter; dieses wartet.
    #[error("Wird beim offiziellen Release geprüft …")]
    WirdGeprueft,
    /// Ein fremder Befehl ist noch nicht bestätigt.
    #[error("Dieser Befehl ist auf diesem Gerät noch nicht bestätigt.")]
    BefehlNichtBestaetigt { befehl: String, abdruck: String },
}

/// So groß darf ein Programm höchstens sein (dieselbe Grenze wie im Server).
const PROGRAMM_BYTES_MAX: u64 = 128 * 1024 * 1024;

/// So lange wird nach dem Stoppen auf das Ende des Prozesses gewartet, bevor
/// ein Programm gelöscht wird (Aufgabe 37).
///
/// Unter Windows hält ein laufender Prozess seine Datei fest: ein Löschen
/// daneben scheitert **still**, und beim nächsten Start läuft die alte Fassung
/// weiter. Deshalb wird es bis zu dieser Frist erneut versucht.
pub const LOESCHEN_FRIST: Duration = Duration::from_secs(10);
/// Der Abstand zwischen zwei Löschversuchen.
const LOESCHEN_TAKT: Duration = Duration::from_millis(50);

/// Taugt die Angabe des Servers? Name und Prüfsumme werden Teile eines Pfades,
/// deshalb wird beides geprüft, **bevor** ein Ordner angelegt oder angefasst
/// wird: der Name wie in [`quiver_domain::ist_verteilt`], die Prüfsumme genau
/// 64 kleine Hex-Zeichen.
fn angabe_gueltig(programm: &Programm) -> bool {
    quiver_domain::ist_verteilt(&programm.name)
        && programm.sha256.len() == 64
        && programm
            .sha256
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        && programm.groesse <= PROGRAMM_BYTES_MAX
}

/// Was ein Ladevorgang ergeben hat.
#[derive(Debug)]
pub enum Geladen {
    /// Es lag schon richtig da.
    Fertig(PathBuf),
    /// Die geprüfte Zwischendatei wartet auf das Umbenennen.
    Zwischen(PathBuf),
}

/// Wo Programme und Werkzeug-Daten liegen – **nicht** im Profil.
///
/// Im Profil bleiben allein Konfiguration (`state.json`), der eigene Tresor
/// und das Protokoll. Programme und die Daten der Werkzeuge (Anmeldungen,
/// Schlüssel) sind groß, gehören diesem Gerät und nicht dem Benutzerprofil im
/// Netz – deshalb `data_local_dir` (unter Windows `%LOCALAPPDATA%`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Datenorte {
    /// `…/mcp-quiver/tools`
    pub tools: PathBuf,
    /// `…/mcp-quiver/data`
    pub daten: PathBuf,
}

impl Datenorte {
    /// Die Orte dieses Geräts.
    pub fn dieses() -> Self {
        let basis = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("mcp-quiver");
        Self::unter(&basis)
    }

    /// Die Orte unter einer Basis – für Tests und für ein eigenes Profil.
    pub fn unter(basis: &Path) -> Self {
        Self {
            tools: basis.join("tools"),
            daten: basis.join("data"),
        }
    }

    /// Eine Warnung für das Fenster, wenn einer der Ordner auch andere
    /// schreiben lässt (unter Windows die DACL; sonst sagt es nichts).
    pub fn warnung(&self) -> Option<String> {
        for pfad in [&self.tools, &self.daten] {
            if !pfad.exists() {
                continue;
            }
            if let Some(text) = crate::rechte::rechte_warnung(pfad) {
                return Some(text);
            }
        }
        None
    }

    /// Rechte nachziehen: Programme 0700 (ausführbar), alles andere unter
    /// `daten/` 0600, Ordner 0700.
    ///
    /// Dieselbe Prüfung wie im Profil ([`crate::rechte::profil_pruefen`]),
    /// denn hier liegen die Schlüssel der Werkzeuge. `tools/` ist die
    /// Ausnahme: dort muss die Datei **ausführbar** bleiben.
    pub fn pruefen(&self) {
        if self.tools.exists() {
            if let Err(fehler) = crate::rechte::ordner_anlegen(&self.tools) {
                tracing::warn!("{}: {fehler}", self.tools.display());
            }
            crate::rechte::programme_pruefen(&self.tools, 0);
        }
        if self.daten.exists() {
            if let Err(fehler) = crate::rechte::daten_pruefen(&self.daten) {
                tracing::warn!("{}: {fehler}", self.daten.display());
            }
        }
    }
}

/// Die Ablage der verteilten Programme und der Werkzeug-Daten.
#[derive(Debug, Clone)]
pub struct Ablage {
    wurzel: PathBuf,
    /// Wo die Daten der Einträge liegen.
    daten: PathBuf,
    freigabe: Freigabe,
    vertrauen: Vertrauen,
}

/// Wie es um die Herkunft eines verteilten Programms steht.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreigabeStand {
    /// Es steht in der Liste des offiziellen Releases dieser Fassung.
    Offiziell,
    /// Der Benutzer hat genau diese Prüfsumme bestätigt.
    Bestaetigt,
    /// Die Liste dieser Fassung wurde noch nicht geholt.
    Unbekannt,
    /// Die Liste liegt vor und nennt dieses Programm nicht.
    Fremd,
}

impl FreigabeStand {
    /// Darf dieses Programm geladen und gestartet werden?
    pub fn erlaubt(self) -> bool {
        matches!(self, FreigabeStand::Offiziell | FreigabeStand::Bestaetigt)
    }
}

impl Ablage {
    /// Die Ablage eines Profils: Programme und Daten aus `orte`, die Freigabe
    /// (Liste, Bestätigungen) im Profil.
    pub fn neu(profil: &Path, orte: Datenorte) -> Self {
        Self {
            wurzel: orte.tools,
            daten: orte.daten,
            freigabe: Freigabe::neu(profil),
            vertrauen: Vertrauen::neu(profil),
        }
    }

    /// Eine Ablage, die ihre Liste von einer anderen Basis holt – **nur** für
    /// Tests auf Loopback.
    pub fn mit_basis(profil: &Path, orte: Datenorte, basis: &str) -> Self {
        Self {
            wurzel: orte.tools,
            daten: orte.daten,
            freigabe: Freigabe::mit_basis(profil, basis),
            vertrauen: Vertrauen::neu(profil),
        }
    }

    /// Die Freigabe (Liste des offiziellen Releases).
    pub fn freigabe(&self) -> &Freigabe {
        &self.freigabe
    }

    /// Was der Benutzer bestätigt hat.
    pub fn vertrauen(&self) -> &Vertrauen {
        &self.vertrauen
    }

    /// Steht dieses Programm im offiziellen Release (oder ist seine Prüfsumme
    /// bestätigt)?
    pub fn freigabe_stand(&self, programm: &Programm) -> FreigabeStand {
        if self.vertrauen.programm(&programm.name, &programm.sha256) {
            return FreigabeStand::Bestaetigt;
        }
        match self.freigabe.gespeichert(&programm.version) {
            Some(liste) if liste.enthaelt(programm) => FreigabeStand::Offiziell,
            Some(_) => FreigabeStand::Fremd,
            None => FreigabeStand::Unbekannt,
        }
    }

    /// Liegt die Liste dieser Fassung schon geprüft im Profil?
    pub fn freigabe_vorhanden(&self, version: &str) -> bool {
        self.freigabe.gespeichert(version).is_some()
    }

    /// Die Liste der Fassung holen, falls sie noch nicht im Profil liegt.
    pub async fn freigabe_holen(
        &self,
        http: &reqwest::Client,
        version: &str,
    ) -> anyhow::Result<crate::freigabe::Liste> {
        self.freigabe.liste(http, version).await
    }

    /// Vor dem Laden: die Herkunft muss feststehen. Nie offen durchwinken.
    async fn freigabe_sichern(
        &self,
        http: &reqwest::Client,
        programm: &Programm,
    ) -> anyhow::Result<()> {
        match self.freigabe_stand(programm) {
            FreigabeStand::Offiziell | FreigabeStand::Bestaetigt => return Ok(()),
            FreigabeStand::Fremd => {
                anyhow::bail!("Das Programm steht nicht im offiziellen Release")
            }
            FreigabeStand::Unbekannt => {}
        }
        self.freigabe_holen(http, &programm.version).await?;
        match self.freigabe_stand(programm) {
            FreigabeStand::Offiziell | FreigabeStand::Bestaetigt => Ok(()),
            FreigabeStand::Fremd => {
                anyhow::bail!("Das Programm steht nicht im offiziellen Release")
            }
            FreigabeStand::Unbekannt => {
                anyhow::bail!("Wird beim offiziellen Release geprüft …")
            }
        }
    }

    /// Die Wurzel der Programme (für Log und Tests).
    pub fn wurzel(&self) -> &Path {
        &self.wurzel
    }

    /// Die Daten eines Eintrags löschen (Entzug, Abmelden). Die Konfiguration
    /// bleibt: sie hängt an der Kennung, nicht an diesen Dateien.
    ///
    /// Gibt zurück, ob der Ordner weg ist. Was ein laufender Prozess noch
    /// hält (Windows), kommt beim nächsten Abgleich und beim nächsten Start
    /// wieder dran.
    pub fn daten_entfernen(&self, id: &quiver_domain::EintragId) -> bool {
        let ordner = self.daten.join(id.als_str());
        match std::fs::remove_dir_all(&ordner) {
            Ok(()) => {
                tracing::info!(eintrag = %id, "Daten des Werkzeugs gelöscht");
                true
            }
            Err(fehler) if fehler.kind() == std::io::ErrorKind::NotFound => true,
            Err(fehler) => {
                tracing::warn!(
                    "{} ließ sich nicht löschen ({fehler}); der nächste Abgleich versucht es erneut",
                    ordner.display()
                );
                false
            }
        }
    }

    /// Daten löschen, die zu keinem Eintrag mehr gehören.
    ///
    /// Angefasst werden nur Ordner, deren Name eine gültige Kennung ist –
    /// nichts anderes. Gibt zurück, wie viele Ordner liegen blieben.
    pub fn daten_aufraeumen(&self, behalten: &BTreeSet<String>) -> usize {
        let Ok(eintraege) = std::fs::read_dir(&self.daten) else {
            return 0;
        };
        let mut offen = 0;
        for eintrag in eintraege.flatten() {
            let name = eintrag.file_name().to_string_lossy().to_string();
            if !quiver_domain::kennung_gueltig(&name) || behalten.contains(&name) {
                continue;
            }
            if !self.daten_entfernen(&quiver_domain::EintragId::neu(name)) {
                offen += 1;
            }
        }
        offen
    }

    /// Alles löschen (Abmelden am Gerät): Programme **und** Daten.
    pub async fn alles_loeschen_mit_daten(&self) {
        self.alles_loeschen().await;
        self.daten_aufraeumen(&BTreeSet::new());
    }

    /// Der Ordner eines Programms (alle Fassungen): `tools/<name>`.
    fn ordner(&self, name: &str) -> PathBuf {
        self.wurzel.join(name)
    }

    /// Der Pfad einer bestimmten Fassung: `tools/<name>/<sha256>/<programm>`.
    ///
    /// Der Programmname ist der Name des Eintrags, unter Windows mit `.exe` –
    /// nie etwas, das der Server schickt.
    pub fn pfad(&self, programm: &Programm) -> PathBuf {
        self.ordner(&programm.name)
            .join(&programm.sha256)
            .join(format!("{}{}", programm.name, std::env::consts::EXE_SUFFIX))
    }

    /// Prüfen, ob diese Fassung da und unversehrt ist.
    pub fn pruefen(&self, programm: &Programm) -> Result<PathBuf, PruefFehler> {
        if !angabe_gueltig(programm) {
            return Err(PruefFehler::KeinProgramm);
        }
        let pfad = self.pfad(programm);
        let meta = std::fs::symlink_metadata(&pfad).map_err(|_| PruefFehler::Fehlt)?;
        // Kein Verweis: was nach draußen zeigt, ist kein Programm dieser Ablage.
        if meta.file_type().is_symlink() || !meta.is_file() {
            return Err(PruefFehler::KeinProgramm);
        }
        if meta.len() != programm.groesse {
            return Err(PruefFehler::Groesse {
                ist: meta.len(),
                soll: programm.groesse,
            });
        }
        let sha256 = datei_sha256(&pfad).map_err(|_| PruefFehler::Fehlt)?;
        if sha256 != programm.sha256 {
            return Err(PruefFehler::Pruefsumme);
        }
        Ok(pfad)
    }

    /// Gibt es diese Fassung, und stimmt sie? (`None` heißt: nein)
    pub fn vorhanden(&self, programm: &Programm) -> Option<PathBuf> {
        self.pruefen(programm).ok()
    }

    /// Ein Programm vom Server laden, prüfen und ablegen.
    ///
    /// Danach steht es unter [`Ablage::pfad`] und ist ausführbar. Was schon
    /// richtig daliegt, wird nicht erneut geladen.
    pub async fn holen(
        &self,
        client: &reqwest::Client,
        server: &str,
        token: &str,
        programm: &Programm,
    ) -> anyhow::Result<PathBuf> {
        self.holen_mit(client, server, token, programm, |_| {})
            .await
    }

    /// Wie [`Ablage::holen`], meldet aber nach jedem Stück die geladene Menge
    /// (`fortschritt`), damit die Karte den Anteil zeigen kann.
    pub async fn holen_mit(
        &self,
        client: &reqwest::Client,
        server: &str,
        token: &str,
        programm: &Programm,
        fortschritt: impl FnMut(u64),
    ) -> anyhow::Result<PathBuf> {
        let geladen = self
            .laden_mit(client, server, token, programm, fortschritt)
            .await?;
        self.ablegen(programm, geladen)
    }

    /// Laden und prüfen, aber **noch nicht** an seinen Platz legen.
    ///
    /// Der Netzweg gehört nicht unter eine Sperre: ein hängender Server hielte
    /// sonst jeden anderen Eintrag an. Das Umbenennen macht danach
    /// [`Ablage::ablegen`].
    pub async fn laden_mit(
        &self,
        client: &reqwest::Client,
        server: &str,
        token: &str,
        programm: &Programm,
        mut fortschritt: impl FnMut(u64),
    ) -> anyhow::Result<Geladen> {
        if !angabe_gueltig(programm) {
            anyhow::bail!("Der Server nennt ein ungültiges Programm");
        }
        if let Ok(pfad) = self.pruefen(programm) {
            return Ok(Geladen::Fertig(pfad));
        }
        // Die Herkunft steht vor dem ersten Byte fest: was nicht freigegeben
        // ist, wird gar nicht erst geholt.
        self.freigabe_sichern(&crate::netz::client(), programm)
            .await?;
        let ziel = self.pfad(programm);
        let ordner = ziel.parent().expect("die Ablage hat einen Ordner");
        std::fs::create_dir_all(self.ordner(&programm.name))?;
        std::fs::create_dir_all(ordner)?;
        rechte(&self.wurzel, 0o700)?;
        rechte(&self.ordner(&programm.name), 0o700)?;
        rechte(ordner, 0o700)?;

        // Die Anfrage: nur Name und System – kein Pfad, keine Weiterleitung.
        let antwort = client
            .get(format!(
                "{server}{}",
                v2::DEVICE_TOOLS.replace("{name}", &programm.name)
            ))
            .bearer_auth(token)
            .query(&[
                ("system", programm.system.as_str()),
                ("arch", programm.arch.as_str()),
            ])
            .timeout(LADEN_FRIST)
            .send()
            .await
            .map_err(|fehler| anyhow::anyhow!("Programm nicht abholbar: {fehler}"))?;
        // Ein Entzug während des Ladens ist ein 403 und damit derselbe Fehler
        // wie beim Soll: der Aufrufer behandelt ihn gleich.
        let antwort = crate::abgleich::pruefen(antwort).await?;
        if let Some(laenge) = antwort.content_length() {
            if laenge != programm.groesse {
                anyhow::bail!(
                    "Der Server schickt {laenge} Bytes, angekündigt waren {}",
                    programm.groesse
                );
            }
        }

        // Zwischendatei im Zielordner: dasselbe Dateisystem, ein Umbenennen
        // ohne Kopie.
        let zwischen = ordner.join(format!(
            ".laden-{}-{}-{}",
            programm.sha256,
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|dauer| dauer.as_nanos())
                .unwrap_or(0)
        ));
        let mut datei = {
            let mut bauer = tokio::fs::OpenOptions::new();
            bauer.create_new(true).write(true);
            #[cfg(unix)]
            bauer.mode(0o600);
            bauer.open(&zwischen).await?
        };
        let ergebnis = schreiben(&mut datei, antwort, programm, &mut fortschritt).await;
        drop(datei);
        if let Err(fehler) = ergebnis {
            let _ = tokio::fs::remove_file(&zwischen).await;
            return Err(fehler);
        }
        Ok(Geladen::Zwischen(zwischen))
    }

    /// Die geprüfte Zwischendatei an ihren Platz legen (umbenennen, Rechte).
    ///
    /// Das ist der einzige Schritt, der eine Sperre braucht: er dauert nicht
    /// und kann nichts hängen lassen.
    pub fn ablegen(&self, programm: &Programm, geladen: Geladen) -> anyhow::Result<PathBuf> {
        let zwischen = match geladen {
            Geladen::Fertig(pfad) => return Ok(pfad),
            Geladen::Zwischen(zwischen) => zwischen,
        };
        let ziel = self.pfad(programm);
        // Umbenennen: von hier an ist es das Programm. Erst jetzt die Rechte.
        if let Ok(meta) = std::fs::symlink_metadata(&ziel) {
            if meta.file_type().is_symlink() || meta.is_file() {
                // Eine kaputte Fassung, die dieselbe Prüfsumme trägt, gibt es
                // nicht – aber ein Verweis darf nicht im Weg stehen.
                let _ = std::fs::remove_file(&ziel);
            }
        }
        std::fs::rename(&zwischen, &ziel)
            .map_err(|fehler| anyhow::anyhow!("Programm nicht ablegbar: {fehler}"))?;
        rechte(&ziel, 0o700)?;
        ordner_sync(ziel.parent().unwrap_or(&self.wurzel));
        Ok(ziel)
    }

    /// Ein Programm löschen und dabei auf das Ende des Prozesses warten.
    ///
    /// `stoppe_in` bricht nur ab; der Prozess lebt noch einen Augenblick (und
    /// unter Windows hält er seine Datei so lange fest). Deshalb wird bis
    /// [`LOESCHEN_FRIST`] erneut versucht. `false` heißt: es liegt noch da –
    /// der nächste Abgleich und der nächste Start versuchen es wieder.
    pub async fn loeschen_warten(&self, name: &str) -> bool {
        if !quiver_domain::ist_verteilt(name) {
            return true;
        }
        self.ordner_warten(&self.ordner(name), name).await
    }

    /// Einen Ordner löschen, bis er weg ist (oder die Frist um ist).
    async fn ordner_warten(&self, ordner: &Path, name: &str) -> bool {
        let ende = std::time::Instant::now() + LOESCHEN_FRIST;
        loop {
            match std::fs::remove_dir_all(ordner) {
                Ok(()) => {
                    tracing::info!("Programm {name} gelöscht");
                    return true;
                }
                Err(fehler) if fehler.kind() == std::io::ErrorKind::NotFound => return true,
                Err(fehler) => {
                    if std::time::Instant::now() >= ende {
                        tracing::warn!(
                            "Programm {name} ließ sich nicht löschen ({fehler}); \
                             der nächste Abgleich versucht es erneut"
                        );
                        return false;
                    }
                    tokio::time::sleep(LOESCHEN_TAKT).await;
                }
            }
        }
    }

    /// Alte Fassungen eines Programms löschen – nach dem ersten erfolgreichen
    /// Start (Aufgabe 37).
    /// `false` heißt: eine alte Fassung ließ sich (noch) nicht löschen.
    pub fn alte_fassungen(&self, name: &str, behalten: &str) -> bool {
        let ordner = self.ordner(name);
        let Ok(eintraege) = std::fs::read_dir(&ordner) else {
            return true;
        };
        let mut alles = true;
        for eintrag in eintraege.flatten() {
            let pfad = eintrag.path();
            if !eintrag.file_type().map(|art| art.is_dir()).unwrap_or(false) {
                continue;
            }
            if eintrag.file_name().to_string_lossy() == behalten {
                continue;
            }
            if std::fs::remove_dir_all(&pfad).is_ok() {
                tracing::info!("alte Fassung von {name} gelöscht");
            } else {
                alles = false;
            }
        }
        alles
    }

    /// Alle Programme löschen, die nicht mehr im Soll stehen (Aufgabe 37).
    ///
    /// Die Konfiguration bleibt: was der User eingetragen hat, hängt an der
    /// Kennung des Eintrags und nicht an der Datei. Es werden nur Ordner
    /// angefasst, die wie verteilte Programme heißen – nichts anderes.
    ///
    /// Je Programm wird gewartet, bis der Prozess seine Datei freigibt; was
    /// nach [`LOESCHEN_FRIST`] noch da ist, kommt beim nächsten Abgleich und
    /// beim nächsten Start wieder dran.
    pub async fn aufraeumen(&self, behalten: &BTreeSet<String>) -> usize {
        let Ok(eintraege) = std::fs::read_dir(&self.wurzel) else {
            return 0;
        };
        let mut offen = 0;
        for eintrag in eintraege.flatten() {
            let name = eintrag.file_name().to_string_lossy().to_string();
            if !quiver_domain::ist_verteilt(&name) || behalten.contains(&name) {
                continue;
            }
            if !self.loeschen_warten(&name).await {
                offen += 1;
            }
        }
        offen
    }

    /// Ein Programm löschen (alle Fassungen) – wartet auf das Prozessende.
    pub async fn loeschen(&self, name: &str) {
        self.loeschen_warten(name).await;
    }

    /// Alles löschen (Abmelden am Gerät, Aufgabe 37). Die Konfiguration bleibt.
    pub async fn alles_loeschen(&self) {
        self.aufraeumen(&BTreeSet::new()).await;
    }
}

/// Den alten Ordner `<profil>/tools` aufräumen (best effort).
///
/// Bis zum Vertrag „Schlüssel vom Client“ lagen die Programme im Profil; jetzt
/// liegen sie unter [`Datenorte::tools`]. Erst **nach** dem Laden am neuen Ort
/// wird der alte Ordner entfernt – schlägt es fehl (Windows hält eine laufende
/// Datei fest), bleibt er liegen und der nächste Abgleich versucht es erneut.
pub fn alten_ordner_aufraeumen(profil: &Path, orte: &Datenorte) {
    let alt = profil.join("tools");
    // Nicht den neuen Ordner löschen: mit `QUIVER_PROFIL` können beide
    // zusammenfallen.
    if alt == orte.tools || !alt.exists() {
        return;
    }
    match std::fs::remove_dir_all(&alt) {
        Ok(()) => tracing::info!("alter Programmordner {} entfernt", alt.display()),
        Err(fehler) => tracing::info!(
            "alter Programmordner {} bleibt liegen ({fehler}); der nächste Abgleich versucht es erneut",
            alt.display()
        ),
    }
}

/// Den Rumpf in die Zwischendatei schreiben, dabei Größe und Prüfsumme prüfen.
async fn schreiben(
    datei: &mut tokio::fs::File,
    antwort: reqwest::Response,
    programm: &Programm,
    fortschritt: &mut impl FnMut(u64),
) -> anyhow::Result<()> {
    use futures_util::StreamExt;
    use tokio::io::AsyncWriteExt;

    let mut h = Sha256::new();
    let mut gesamt: u64 = 0;
    let mut strom = antwort.bytes_stream();
    loop {
        // Ein Server, der tröpfelt oder schweigt, hält den Eintrag nicht fest:
        // ohne ein Byte für [`LADEN_STILLSTAND`] bricht das Laden ab.
        let stueck = match tokio::time::timeout(LADEN_STILLSTAND, strom.next()).await {
            Ok(Some(stueck)) => {
                stueck.map_err(|fehler| anyhow::anyhow!("Laden abgebrochen: {fehler}"))?
            }
            Ok(None) => break,
            Err(_) => anyhow::bail!(
                "Das Laden kommt nicht voran ({} s ohne Daten)",
                LADEN_STILLSTAND.as_secs()
            ),
        };
        gesamt = gesamt.saturating_add(stueck.len() as u64);
        if gesamt > programm.groesse {
            anyhow::bail!(
                "Der Server schickt mehr als angekündigt ({} Bytes)",
                programm.groesse
            );
        }
        h.update(&stueck);
        datei.write_all(&stueck).await?;
        fortschritt(gesamt);
    }
    if gesamt != programm.groesse {
        anyhow::bail!(
            "Das Programm kam unvollständig ({gesamt} von {} Bytes)",
            programm.groesse
        );
    }
    let sha256 = hex::encode(h.finalize());
    if sha256 != programm.sha256 {
        anyhow::bail!("Die Prüfsumme des geladenen Programms stimmt nicht");
    }
    datei.flush().await?;
    datei.sync_all().await?;
    Ok(())
}

/// Die Prüfsumme einer Datei.
fn datei_sha256(pfad: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut datei = std::fs::File::open(pfad)?;
    let mut h = Sha256::new();
    let mut puffer = vec![0u8; 64 * 1024];
    loop {
        let gelesen = datei.read(&mut puffer)?;
        if gelesen == 0 {
            break;
        }
        h.update(&puffer[..gelesen]);
    }
    Ok(hex::encode(h.finalize()))
}

/// Rechte setzen: Bits auf Unix, unter Windows die DACL des Benutzers.
fn rechte(pfad: &Path, modus: u32) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(pfad, std::fs::Permissions::from_mode(modus))?;
    }
    #[cfg(not(unix))]
    {
        let _ = modus;
        crate::rechte::dacl_nur_benutzer(pfad)?;
    }
    Ok(())
}

/// Den Ordner nach dem Umbenennen synchronisieren (Linux/macOS; Windows kann
/// einen Ordner nicht als Datei öffnen – dort ist es nicht nötig).
fn ordner_sync(ordner: &Path) {
    #[cfg(unix)]
    if let Ok(datei) = std::fs::File::open(ordner) {
        let _ = datei.sync_all();
    }
    #[cfg(not(unix))]
    let _ = ordner;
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
            "quiver-ablage-{}-{nummer}-{name}",
            std::process::id()
        ));
        std::fs::remove_dir_all(&ordner).ok();
        std::fs::create_dir_all(&ordner).expect("Testordner");
        ordner
    }

    fn programm(name: &str, inhalt: &[u8]) -> Programm {
        Programm {
            name: name.to_string(),
            version: "1.0.0".to_string(),
            groesse: inhalt.len() as u64,
            sha256: hex::encode(Sha256::digest(inhalt)),
            system: "linux".to_string(),
            arch: "x64".to_string(),
        }
    }

    /// Ein winziger Server, der ein Programm ausliefert (oder einen Fehler)
    /// und die Liste der Fassung – wie das offizielle Release.
    async fn server(
        koerper: Vec<u8>,
        status: axum::http::StatusCode,
        liste: Option<Programm>,
    ) -> String {
        use axum::routing::get;
        let mut router = axum::Router::new().route(
            "/api/v2/device/tools/{name}",
            get({
                let koerper = koerper.clone();
                move || {
                    let koerper = koerper.clone();
                    async move {
                        (
                            status,
                            [(axum::http::header::CONTENT_TYPE, "application/octet-stream")],
                            koerper,
                        )
                    }
                }
            }),
        );
        if let Some(programm) = liste {
            let inhalt = serde_json::to_vec(&crate::freigabe::Liste {
                version: programm.version.clone(),
                programme: vec![crate::freigabe::Eintrag {
                    name: programm.name.clone(),
                    version: programm.version.clone(),
                    system: programm.system.clone(),
                    arch: programm.arch.clone(),
                    groesse: programm.groesse,
                    sha256: programm.sha256.clone(),
                }],
            })
            .expect("JSON");
            let pfad = format!("/v{}/PROGRAMME.json", programm.version);
            router = router.route(
                &pfad,
                get(move || {
                    let inhalt = inhalt.clone();
                    async move { inhalt }
                }),
            );
        }
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("Port");
        let adresse = listener.local_addr().expect("Adresse");
        tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        format!("http://{adresse}")
    }

    #[tokio::test]
    async fn ein_programm_wird_geladen_geprueft_und_abgelegt() {
        let wurzel = baum("laden");
        let inhalt = b"#!/bin/sh\necho hallo\n".to_vec();
        let programm = programm("quiver-devops", &inhalt);
        let basis = server(
            inhalt.clone(),
            axum::http::StatusCode::OK,
            Some(programm.clone()),
        )
        .await;
        let ablage = Ablage::mit_basis(&wurzel, Datenorte::unter(&wurzel), &basis);

        let pfad = ablage
            .holen(&crate::netz::client(), &basis, "token", &programm)
            .await
            .expect("geladen");
        assert!(pfad.starts_with(wurzel.join("tools").join("quiver-devops")));
        assert_eq!(std::fs::read(&pfad).expect("Datei"), inhalt);
        assert!(pfad.to_string_lossy().contains(&programm.sha256));
        // Zweimal laden lädt nicht neu, sondern nimmt, was schon stimmt.
        let nochmal = ablage
            .holen(&crate::netz::client(), &basis, "token", &programm)
            .await
            .expect("schon da");
        assert_eq!(nochmal, pfad);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let rechte = std::fs::metadata(&pfad).expect("Rechte").permissions();
            assert_eq!(
                rechte.mode() & 0o777,
                0o700,
                "ausführbar nur für den Benutzer"
            );
        }
    }

    #[tokio::test]
    async fn eine_falsche_pruefsumme_wird_nicht_abgelegt() {
        let wurzel = baum("pruefsumme");
        // Gleiche Länge, anderer Inhalt: nur die Prüfsumme kann das merken.
        let inhalt = b"richtig".to_vec();
        let programm = programm("quiver-devops", &inhalt);
        let basis = server(
            b"falsch!".to_vec(),
            axum::http::StatusCode::OK,
            Some(programm.clone()),
        )
        .await;
        let ablage = Ablage::mit_basis(&wurzel, Datenorte::unter(&wurzel), &basis);
        let fehler = ablage
            .holen(&crate::netz::client(), &basis, "token", &programm)
            .await
            .expect_err("muss scheitern");
        let text = format!("{fehler:#}");
        assert!(text.contains("Prüfsumme"), "{text}");
        assert!(ablage.vorhanden(&programm).is_none());
        // Keine halbe Datei unter dem richtigen Namen.
        let ordner = ablage.pfad(&programm);
        assert!(!ordner.exists(), "{} liegt da", ordner.display());
    }

    /// Steht das Programm nicht im offiziellen Release, wird es **nicht**
    /// geladen – auch wenn der Server es anbietet und die Prüfsumme stimmt.
    #[tokio::test]
    async fn ein_nicht_freigegebenes_programm_wird_nicht_geladen() {
        let wurzel = baum("fremd");
        let inhalt = b"fremder code".to_vec();
        // Das Release nennt ein anderes Programm (gleicher Name, andere
        // Prüfsumme) – der Server schickt seine eigene Datei.
        let offiziell = programm("quiver-devops", b"offizieller code");
        let programm = programm("quiver-devops", &inhalt);
        let basis = server(
            inhalt.clone(),
            axum::http::StatusCode::OK,
            Some(offiziell.clone()),
        )
        .await;
        let ablage = Ablage::mit_basis(&wurzel, Datenorte::unter(&wurzel), &basis);
        // Vorher weiß der Client es noch nicht; nach der Liste steht fest,
        // dass dieses Programm nicht dabei ist.
        ablage
            .freigabe_holen(&crate::netz::client(), &programm.version)
            .await
            .expect("Liste");
        assert_eq!(ablage.freigabe_stand(&programm), FreigabeStand::Fremd);
        let fehler = ablage
            .holen(&crate::netz::client(), &basis, "token", &programm)
            .await
            .expect_err("nicht freigegeben");
        let text = format!("{fehler:#}");
        assert!(text.contains("offiziellen Release"), "{text}");
        assert!(ablage.vorhanden(&programm).is_none());
        assert!(!ablage.pfad(&programm).exists());
        // Auch das Auflösen gibt keinen Pfad her.
        assert!(matches!(
            aufloesen(
                &ablage,
                std::slice::from_ref(&programm),
                &Laufzeit::Stdio {
                    befehl: "quiver-devops".into(),
                    argumente: Vec::new(),
                    umgebung: Default::default(),
                }
            ),
            Aufloesung::NichtFreigegeben { fremd: true, .. }
        ));
    }

    /// Hat der Benutzer genau diese Prüfsumme bestätigt, darf das Programm
    /// laden und starten – ohne Release.
    #[tokio::test]
    async fn eine_bestaetigte_pruefsumme_darf_geladen_werden() {
        let wurzel = baum("bestaetigt");
        let inhalt = b"eigenes programm".to_vec();
        let offiziell = programm("quiver-devops", b"offizieller code");
        let programm = programm("quiver-devops", &inhalt);
        let basis = server(inhalt.clone(), axum::http::StatusCode::OK, Some(offiziell)).await;
        let ablage = Ablage::mit_basis(&wurzel, Datenorte::unter(&wurzel), &basis);
        // Erst die Liste holen (sie nennt das Programm nicht), dann bestätigen.
        ablage
            .freigabe_holen(&crate::netz::client(), &programm.version)
            .await
            .expect("Liste");
        assert_eq!(ablage.freigabe_stand(&programm), FreigabeStand::Fremd);
        ablage
            .vertrauen()
            .programm_bestaetigen(&programm.name, &programm.sha256)
            .expect("bestätigt");
        assert_eq!(ablage.freigabe_stand(&programm), FreigabeStand::Bestaetigt);
        let pfad = ablage
            .holen(&crate::netz::client(), &basis, "token", &programm)
            .await
            .expect("geladen");
        assert_eq!(std::fs::read(&pfad).expect("Datei"), inhalt);
    }

    /// Ist das Release nicht erreichbar, wartet ein neues Programm – es wird
    /// **nicht** offen durchgewunken.
    #[tokio::test]
    async fn ohne_erreichbares_release_wartet_ein_neues_programm() {
        let wurzel = baum("wartet");
        let programm = programm("quiver-devops", b"programm");
        let ablage = Ablage::mit_basis(&wurzel, Datenorte::unter(&wurzel), "http://127.0.0.1:9");
        let fehler = ablage
            .holen(
                &crate::netz::client(),
                "http://127.0.0.1:9",
                "token",
                &programm,
            )
            .await
            .expect_err("kein Freibrief");
        let text = format!("{fehler:#}");
        assert!(text.contains("nicht abrufbar"), "{text}");
        assert!(!ablage.pfad(&programm).exists());
    }

    #[tokio::test]
    async fn eine_zu_kurze_antwort_wird_erkannt() {
        let wurzel = baum("kurz");
        let inhalt = b"0123456789".to_vec();
        let programm = programm("quiver-devops", &inhalt);
        let basis = server(
            b"012".to_vec(),
            axum::http::StatusCode::OK,
            Some(programm.clone()),
        )
        .await;
        let ablage = Ablage::mit_basis(&wurzel, Datenorte::unter(&wurzel), &basis);
        let fehler = ablage
            .holen(&crate::netz::client(), &basis, "token", &programm)
            .await
            .expect_err("muss scheitern");
        let text = format!("{fehler:#}");
        assert!(
            text.contains("unvollständig") || text.contains("schickt"),
            "{text}"
        );
        assert!(ablage.vorhanden(&programm).is_none());
    }

    /// Name und Prüfsumme kommen vom Server und werden Teile eines Pfades: was
    /// nicht genau passt, legt weder einen Ordner an noch wird etwas abgerufen.
    #[tokio::test]
    async fn eine_ungueltige_angabe_legt_keinen_ordner_an() {
        let profil = baum("ungueltig");
        let ablage = Ablage::neu(&profil, Datenorte::unter(&profil));
        let gut = programm("quiver-devops", b"hallo");
        let aussen = baum("aussen");
        let mut faelle = Vec::new();
        for sha256 in [
            "../../../aussen".to_string(),
            aussen.to_string_lossy().to_string(),
            "A".repeat(64),
            "a".repeat(63),
            String::new(),
        ] {
            faelle.push(Programm {
                sha256,
                ..gut.clone()
            });
        }
        for name in [
            "../quiver-devops",
            " quiver-devops",
            "quiver-devops ",
            "devops",
        ] {
            faelle.push(Programm {
                name: name.to_string(),
                ..gut.clone()
            });
        }
        faelle.push(Programm {
            groesse: PROGRAMM_BYTES_MAX + 1,
            ..gut.clone()
        });
        for fall in faelle {
            assert_eq!(ablage.pruefen(&fall), Err(PruefFehler::KeinProgramm));
            let fehler = ablage
                .holen(&reqwest::Client::new(), "http://127.0.0.1:9", "t", &fall)
                .await
                .expect_err("abgelehnt");
            assert!(
                format!("{fehler}").contains("ungültiges Programm"),
                "{fehler}"
            );
        }
        assert!(!ablage.wurzel().exists());
        assert_eq!(std::fs::read_dir(&aussen).unwrap().count(), 0);
    }

    #[test]
    fn eine_manipulierte_datei_faellt_bei_der_pruefung_durch() {
        let wurzel = baum("manipuliert");
        let ablage = Ablage::neu(&wurzel, Datenorte::unter(&wurzel));
        let inhalt = b"original".to_vec();
        let programm = programm("quiver-devops", &inhalt);
        let pfad = ablage.pfad(&programm);
        std::fs::create_dir_all(pfad.parent().expect("Ordner")).expect("Ordner");
        std::fs::write(&pfad, b"geaendert").expect("Datei");
        assert!(matches!(
            ablage.pruefen(&programm),
            Err(PruefFehler::Groesse { .. }) | Err(PruefFehler::Pruefsumme)
        ));
        // Gleiche Länge, anderer Inhalt: die Prüfsumme fällt auf.
        std::fs::write(&pfad, b"geaender").expect("Datei");
        assert_eq!(ablage.pruefen(&programm), Err(PruefFehler::Pruefsumme));
    }

    #[cfg(unix)]
    #[test]
    fn ein_verweis_gilt_nicht_als_programm() {
        let wurzel = baum("verweis");
        let ablage = Ablage::neu(&wurzel, Datenorte::unter(&wurzel));
        let inhalt = b"original".to_vec();
        let programm = programm("quiver-devops", &inhalt);
        let pfad = ablage.pfad(&programm);
        std::fs::create_dir_all(pfad.parent().expect("Ordner")).expect("Ordner");
        std::fs::write(&pfad, &inhalt).expect("Datei");
        let ziel = wurzel.join("woanders");
        std::fs::rename(&pfad, &ziel).expect("verschieben");
        std::os::unix::fs::symlink(&ziel, &pfad).expect("Verweis");
        assert_eq!(ablage.pruefen(&programm), Err(PruefFehler::KeinProgramm));
    }

    #[tokio::test]
    async fn alte_fassungen_und_nicht_zugewiesene_programme_werden_geloescht() {
        let wurzel = baum("aufraeumen");
        let ablage = Ablage::neu(&wurzel, Datenorte::unter(&wurzel));
        let alt = programm("quiver-devops", b"alt");
        let neu = programm("quiver-m365", b"neu");
        for programm in [&alt, &neu] {
            let pfad = ablage.pfad(programm);
            std::fs::create_dir_all(pfad.parent().expect("Ordner")).expect("Ordner");
            std::fs::write(&pfad, b"x").expect("Datei");
        }
        // Der Eintrag bleibt, aber in einer anderen Fassung.
        let andere = Programm {
            sha256: "f".repeat(64),
            ..alt.clone()
        };
        let pfad = ablage.pfad(&andere);
        std::fs::create_dir_all(pfad.parent().expect("Ordner")).expect("Ordner");
        std::fs::write(&pfad, b"x").expect("Datei");

        ablage.alte_fassungen("quiver-devops", &alt.sha256);
        assert!(ablage.pfad(&alt).exists(), "die geltende Kennung bleibt");
        assert!(!ablage.pfad(&andere).exists(), "die alte Fassung ist weg");

        // Nur noch quiver-devops ist zugewiesen: quiver-m365 verschwindet.
        ablage
            .aufraeumen(&BTreeSet::from(["quiver-devops".to_string()]))
            .await;
        assert!(ablage.ordner("quiver-devops").is_dir());
        assert!(!ablage.ordner("quiver-m365").exists());

        // Abmelden: alles weg, nichts anderes im Ordner wird angefasst.
        let fremd = wurzel.join("tools").join("meine-notizen");
        std::fs::create_dir_all(&fremd).expect("Ordner");
        ablage.alles_loeschen().await;
        assert!(!ablage.ordner("quiver-devops").exists());
        assert!(fremd.exists(), "fremde Ordner bleiben");
    }

    /// Die Daten eines entzogenen Eintrags verschwinden (`data/<id>`), die
    /// Konfiguration bleibt. Angefasst wird nur, was wie eine Kennung heißt.
    #[tokio::test]
    async fn die_daten_eines_entzogenen_eintrags_verschwinden() {
        let wurzel = baum("daten");
        let ablage = Ablage::neu(&wurzel, Datenorte::unter(&wurzel));
        let anlegen = |name: &str| {
            let ordner = wurzel.join("data").join(name);
            std::fs::create_dir_all(&ordner).expect("Ordner");
            std::fs::write(ordner.join("anmeldung.json"), b"{}").expect("Datei");
            ordner
        };
        let postfach = anlegen("postfach");
        let wiki = anlegen("wiki");
        // Kein gültiger Name einer Kennung: das ist nicht unsere Ablage.
        let fremd = anlegen("Meine-Notizen");

        // Nur „postfach“ ist noch zugewiesen.
        ablage.daten_aufraeumen(&BTreeSet::from(["postfach".to_string()]));
        assert!(postfach.is_dir(), "noch zugewiesen, also bleibt es");
        assert!(!wiki.exists(), "kein Eintrag mehr, also weg");
        assert!(fremd.is_dir(), "fremde Ordner bleiben");

        // Entzug: die Daten gehen, ein zweiter Versuch ist kein Fehler.
        assert!(ablage.daten_entfernen(&quiver_domain::EintragId::neu("postfach")));
        assert!(!postfach.exists());
        assert!(ablage.daten_entfernen(&quiver_domain::EintragId::neu("postfach")));

        // Abmelden am Gerät räumt auch die Daten ab.
        let wieder = anlegen("postfach");
        ablage.alles_loeschen_mit_daten().await;
        assert!(!wieder.exists());
        assert!(fremd.is_dir(), "fremde Ordner bleiben auch hier");
    }

    /// Nach dem Stoppen ist der Prozess nicht sofort tot: unter Windows hält er
    /// seine Datei fest. Das Löschen wartet deshalb und versucht es erneut –
    /// statt still zu scheitern und die alte Fassung liegen zu lassen.
    ///
    /// Nachgestellt mit einem Ordner, der für einen Augenblick nicht löschbar
    /// ist (`0o500`): ein einzelner Versuch scheiterte, das Warten kommt durch.
    #[cfg(unix)]
    #[tokio::test]
    async fn das_loeschen_versucht_es_bis_zum_ende_des_prozesses_erneut() {
        use std::os::unix::fs::PermissionsExt;

        let wurzel = baum("loeschen-warten");
        let ablage = Ablage::neu(&wurzel, Datenorte::unter(&wurzel));
        let programm = programm("quiver-devops", b"hallo");
        let pfad = ablage.pfad(&programm);
        let ordner = pfad.parent().expect("Ordner").to_path_buf();
        std::fs::create_dir_all(&ordner).expect("Ordner");
        std::fs::write(&pfad, b"hallo").expect("Datei");

        // Solange der Ordner nur lesbar ist, lässt sich nichts darin löschen
        // (unter Windows: solange der Prozess die Datei hält).
        std::fs::set_permissions(&ordner, std::fs::Permissions::from_mode(0o500)).expect("Rechte");
        let frei = ordner.clone();
        let geber = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            std::fs::set_permissions(&frei, std::fs::Permissions::from_mode(0o700))
                .expect("Rechte");
        });
        let weg = ablage.loeschen_warten("quiver-devops").await;
        geber.join().expect("Geber");
        assert!(weg, "das Programm ist gelöscht");
        assert!(!ablage.ordner("quiver-devops").exists());

        // Und wenn es schon weg ist, ist das kein Fehler.
        assert!(ablage.loeschen_warten("quiver-devops").await);
        // Fremde Namen werden nicht angefasst.
        assert!(ablage.loeschen_warten("meine-notizen").await);
    }
}
