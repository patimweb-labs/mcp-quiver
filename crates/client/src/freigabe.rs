// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Die zweite Quelle: das offizielle Release.
//!
//! Das Soll eines Servers sagt, **was** laufen soll. Ob die Bytes eines
//! verteilten Programms von uns stammen, sagt es nicht – ein gekaperter Server
//! (oder eine TLS-Stelle mit eigener CA) könnte eine eigene Datei mit eigener
//! Prüfsumme nennen. Deshalb prüft der Client die Herkunft an einer zweiten,
//! unabhängigen Stelle: der Veröffentlichung auf GitHub.
//!
//! Zwei Auskünfte werden gelesen:
//!
//! * `PROGRAMME.json` (ab Tools 0.3.0): Name, Fassung, System, Architektur,
//!   Größe und SHA-256 je Programm der Fassung.
//! * bei älteren Fassungen `SHA256SUMS` und das Archiv für dieses System; die
//!   Liste (`LISTE.json`) steht dann im Archiv.
//!
//! Ergebnis je Fassung: [`Liste`]. Sie wird im Profil zwischengespeichert
//! ([`Freigabe::liste`], 0600, atomar), damit ein nicht erreichbares GitHub
//! geprüfte Programme nicht anhält.
//!
//! Was der Benutzer **ausdrücklich** bestätigt hat, steht daneben in
//! [`Vertrauen`] – je Prüfsumme eines Programms und je Fingerabdruck eines
//! fremden Befehls. Diese Datei schreibt nur das Fenster.
//!
//! Grenzen für alles, was von GitHub kommt: nur `https`, Weiterleitungen nur
//! zu den Auslieferungs-Hosts, Größen- und Zeitgrenzen, **kein** Geräte-Token
//! und kein anderer Kopf. Ein Testserver auf Loopback ist die einzige Ausnahme
//! ([`Freigabe::mit_basis`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use quiver_domain::{Laufzeit, Programm};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Wo die Programme eines Releases liegen.
pub const TOOLS_BASIS: &str = "https://github.com/patimweb-labs/quiver-tools/releases/download";
/// Wo die Pakete des Clients liegen.
pub const CLIENT_BASIS: &str = "https://github.com/patimweb-labs/mcp-quiver/releases/download";

/// Die Liste der Programme einer Tools-Fassung.
pub const PROGRAMME_DATEI: &str = "PROGRAMME.json";
/// Die Prüfsummen einer Fassung ohne [`PROGRAMME_DATEI`].
pub const PRUEFSUMMEN_DATEI: &str = "SHA256SUMS";
/// Die Programmliste im Archiv älterer Fassungen.
pub const LISTE_DATEI: &str = "LISTE.json";

/// Ab dieser Tools-Fassung gibt es [`PROGRAMME_DATEI`].
pub const MIT_LISTE_AB: (u64, u64) = (0, 3);

/// So groß darf eine Auskunft (Liste, Prüfsummen) höchstens sein.
pub const AUSKUNFT_BYTES_MAX: usize = 4 * 1024 * 1024;
/// So groß darf ein Programm-Archiv höchstens sein.
pub const ARCHIV_BYTES_MAX: u64 = 128 * 1024 * 1024;
/// So lange darf eine Auskunft höchstens dauern.
pub const AUSKUNFT_FRIST: Duration = Duration::from_secs(30);
/// Frist für ein ganzes Archiv (ältere Releases, bis 128 MiB).
pub const ARCHIV_FRIST: Duration = Duration::from_secs(180);
/// So viele Weiterleitungen werden höchstens verfolgt.
pub const WEITERLEITUNGEN_MAX: usize = 5;
/// Nur zu diesen Hosts darf eine Weiterleitung führen.
pub const AUSLIEFERUNG_HOSTS: [&str; 3] = [
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// Ein Programm, wie es im offiziellen Release steht.
///
/// `arch` wird beim Lesen auf die Namen dieses Programms gebracht (`x64`,
/// `arm64`): das Release schreibt `x86_64`/`aarch64`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Eintrag {
    pub name: String,
    #[serde(default)]
    pub version: String,
    pub system: String,
    pub arch: String,
    pub groesse: u64,
    pub sha256: String,
}

/// Die freigegebenen Programme einer Fassung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Liste {
    pub version: String,
    #[serde(default)]
    pub programme: Vec<Eintrag>,
}

impl Liste {
    /// Steht genau dieses Programm (Name, System, Architektur, Prüfsumme) in
    /// der Liste? Nur dann ist es aus dem offiziellen Release.
    pub fn enthaelt(&self, programm: &Programm) -> bool {
        self.programme.iter().any(|eintrag| {
            eintrag.name == programm.name
                && eintrag.system == programm.system
                && eintrag.arch == programm.arch
                && eintrag.sha256 == programm.sha256
                && eintrag.groesse == programm.groesse
        })
    }
}

/// `LISTE.json` aus einem Archiv: System und Architektur stehen **einmal
/// oben** (so schreibt sie `verteilung/paket.sh` von quiver-tools), nicht bei
/// jedem Programm. Steht doch eine Angabe am Programm, gilt sie.
fn archivliste_lesen(text: &[u8]) -> anyhow::Result<Liste> {
    #[derive(Deserialize)]
    struct ArchivEintrag {
        name: String,
        #[serde(default)]
        version: String,
        #[serde(default)]
        system: Option<String>,
        #[serde(default)]
        arch: Option<String>,
        groesse: u64,
        sha256: String,
    }
    #[derive(Deserialize)]
    struct Archivliste {
        version: String,
        #[serde(default)]
        system: Option<String>,
        #[serde(default)]
        arch: Option<String>,
        #[serde(default)]
        programme: Vec<ArchivEintrag>,
    }
    let liste: Archivliste = serde_json::from_slice(text)
        .map_err(|fehler| anyhow::anyhow!("{LISTE_DATEI} im Archiv ist nicht lesbar: {fehler}"))?;
    let mut programme = Vec::new();
    for eintrag in liste.programme {
        let (Some(system), Some(arch)) = (
            eintrag.system.or_else(|| liste.system.clone()),
            eintrag.arch.or_else(|| liste.arch.clone()),
        ) else {
            continue;
        };
        programme.push(Eintrag {
            name: eintrag.name,
            version: eintrag.version,
            system,
            arch,
            groesse: eintrag.groesse,
            sha256: eintrag.sha256,
        });
    }
    Ok(Liste {
        version: liste.version,
        programme,
    })
}

/// Die Fassung ohne führendes `v`.
fn fassung(version: &str) -> &str {
    version.trim().trim_start_matches('v')
}

/// Die Fassung, wie sie in eine Adresse darf: **genau** `Zahl.Zahl.Zahl`.
///
/// Die Angabe kommt vom Server. Alles andere (Schrägstriche, `..`, Zusätze)
/// könnte die Adresse auf ein fremdes Release umlenken – dann prüfte der Client
/// gegen eine Liste, die der Angreifer selbst hinterlegt hat.
fn fassung_streng(version: &str) -> anyhow::Result<&str> {
    let fassung = fassung(version);
    let teile: Vec<&str> = fassung.split('.').collect();
    let gut = teile.len() == 3
        && teile.iter().all(|teil| {
            !teil.is_empty() && teil.len() <= 9 && teil.bytes().all(|b| b.is_ascii_digit())
        });
    if !gut {
        anyhow::bail!(
            "die Fassung »{}« ist keine Release-Fassung",
            fassung_sicher(version)
        );
    }
    Ok(fassung)
}

/// Der Pfadteil einer Fassung (wird Teil eines Dateinamens im Profil).
fn fassung_sicher(version: &str) -> String {
    let sauber: String = fassung(version)
        .chars()
        .take(40)
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if sauber.is_empty() {
        "unbekannt".to_string()
    } else {
        sauber
    }
}

/// Ist diese Fassung älter als [`MIT_LISTE_AB`]? Dann gibt es
/// [`PROGRAMME_DATEI`] noch nicht.
fn braucht_archiv(version: &str) -> bool {
    let mut teile = fassung(version).split('.');
    let zahlen = |teil: Option<&str>| {
        teil.and_then(|teil| {
            let ziffern: String = teil.chars().take_while(char::is_ascii_digit).collect();
            ziffern.parse::<u64>().ok()
        })
    };
    match (zahlen(teile.next()), zahlen(teile.next())) {
        (Some(gross), Some(klein)) => (gross, klein) < MIT_LISTE_AB,
        // Ohne lesbare Fassung lieber die strengere Form: Prüfsummen + Archiv.
        _ => true,
    }
}

/// Die Architektur, wie das Release sie schreibt.
fn arch_release(arch: &str) -> &str {
    match arch {
        "x64" | "x86_64" | "x86" => "x86_64",
        "arm64" | "aarch64" => "aarch64",
        anderes => anderes,
    }
}

/// Die Architektur, wie dieses Programm sie nennt.
fn arch_hier(arch: &str) -> String {
    match arch {
        "x86_64" | "x86" | "x64" => "x64",
        "aarch64" | "arm64" => "arm64",
        anderes => anderes,
    }
    .to_string()
}

/// Trägt diese `sha256` die Form einer Prüfsumme?
fn sha256_gueltig(sha256: &str) -> bool {
    sha256.len() == 64
        && sha256
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Die Prüfsumme von Bytes.
fn sha256_von(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// Die Auskunft prüfen und auf die Namen dieses Programms bringen.
fn liste_pruefen(mut liste: Liste, erwartet: &str) -> anyhow::Result<Liste> {
    if fassung(&liste.version) != fassung(erwartet) {
        anyhow::bail!(
            "das Release nennt Fassung {}, erwartet war {}",
            liste.version,
            fassung(erwartet)
        );
    }
    liste.version = fassung(erwartet).to_string();
    liste.programme.retain_mut(|eintrag| {
        eintrag.arch = arch_hier(&eintrag.arch);
        quiver_domain::ist_verteilt(&eintrag.name)
            && eintrag.groesse > 0
            && sha256_gueltig(&eintrag.sha256)
            && quiver_domain::System::SYSTEME.contains(&eintrag.system.as_str())
            && quiver_domain::System::ARCHITEKTUREN.contains(&eintrag.arch.as_str())
    });
    Ok(liste)
}

/// Die Prüfsumme zu einem Dateinamen aus einer `SHA256SUMS`.
fn summe_fuer(texte: &[u8], name: &str) -> Option<String> {
    let text = String::from_utf8_lossy(texte);
    for zeile in text.lines() {
        let mut teile = zeile.split_whitespace();
        let (Some(summe), Some(datei)) = (teile.next(), teile.next()) else {
            continue;
        };
        // `sha256sum` schreibt `*name` für Binärmodus.
        if datei.trim_start_matches('*') != name {
            continue;
        }
        let summe = summe.to_ascii_lowercase();
        if sha256_gueltig(&summe) {
            return Some(summe);
        }
    }
    None
}

// ------------------------------------------------------------ Freigabe

/// Woher die Liste einer Tools-Fassung kommt und wo sie liegt.
#[derive(Debug, Clone)]
pub struct Freigabe {
    profil: PathBuf,
    basis: String,
    /// Nur gesetzt, wenn `basis` auf Loopback zeigt (Tests): dann gilt dessen
    /// Ursprung als erlaubt.
    eigen: Option<reqwest::Url>,
}

impl Freigabe {
    /// Die Freigabe eines Profils. Gefragt wird das offizielle Release.
    pub fn neu(profil: &Path) -> Self {
        Self {
            profil: profil.to_path_buf(),
            basis: TOOLS_BASIS.to_string(),
            eigen: None,
        }
    }

    /// Eine andere Basis – **nur** für Tests auf Loopback.
    ///
    /// Alles andere wird abgelehnt: sonst wäre die zweite Quelle austauschbar.
    pub fn mit_basis(profil: &Path, basis: &str) -> Self {
        let url = reqwest::Url::parse(basis).expect("Basis ist eine Adresse");
        assert!(
            ist_loopback(&url),
            "eine eigene Basis gibt es nur auf Loopback, nicht für {basis}"
        );
        Self {
            profil: profil.to_path_buf(),
            basis: basis.trim_end_matches('/').to_string(),
            eigen: Some(url),
        }
    }

    /// Der Ordner der zwischengespeicherten Listen.
    fn ordner(&self) -> PathBuf {
        // `releases/` oder der alte Name `freigabe/`.
        crate::migration::ordner(&self.profil, crate::migration::RELEASES)
    }

    /// Wo die Liste einer Fassung zwischengespeichert ist.
    pub fn pfad(&self, version: &str) -> PathBuf {
        self.ordner()
            .join(format!("{}.json", fassung_sicher(version)))
    }

    /// Die zwischengespeicherte Liste einer Fassung, falls es sie gibt.
    ///
    /// Was nicht lesbar ist, gilt als nicht vorhanden – dann wird neu gefragt.
    pub fn gespeichert(&self, version: &str) -> Option<Liste> {
        let meta = std::fs::symlink_metadata(self.pfad(version)).ok()?;
        if meta.file_type().is_symlink() || !meta.is_file() {
            return None;
        }
        let text = std::fs::read(self.pfad(version)).ok()?;
        let liste: Liste = serde_json::from_slice(&text).ok()?;
        liste_pruefen(liste, version).ok()
    }

    /// Die Liste einer Fassung: aus dem Profil, sonst vom offiziellen Release.
    ///
    /// Eine nicht erreichbare Veröffentlichung ist ein Fehler und **kein**
    /// Freibrief: der Aufrufer behandelt ihn als „noch nicht geprüft“.
    pub async fn liste(&self, http: &reqwest::Client, version: &str) -> anyhow::Result<Liste> {
        if let Some(liste) = self.gespeichert(version) {
            return Ok(liste);
        }
        let liste = self.holen(http, version).await?;
        self.sichern(&liste)?;
        Ok(liste)
    }

    /// Die Liste im Profil ablegen (0600, atomar).
    fn sichern(&self, liste: &Liste) -> anyhow::Result<()> {
        crate::rechte::ordner_anlegen(&self.ordner())?;
        let text = serde_json::to_vec_pretty(liste)?;
        crate::rechte::schreiben_atomar(&self.pfad(&liste.version), &text)
    }

    /// Die Liste vom Release holen: `PROGRAMME.json` oder, bei älteren
    /// Fassungen, `SHA256SUMS` und das Archiv für dieses System.
    async fn holen(&self, http: &reqwest::Client, version: &str) -> anyhow::Result<Liste> {
        let fassung = fassung_streng(version)?;
        let adresse = format!("{}/v{fassung}", self.basis);
        if !braucht_archiv(fassung) {
            match self
                .get(
                    http,
                    &format!("{adresse}/{PROGRAMME_DATEI}"),
                    AUSKUNFT_BYTES_MAX,
                )
                .await
            {
                Ok(bytes) => {
                    let liste: Liste = serde_json::from_slice(&bytes).map_err(|fehler| {
                        anyhow::anyhow!("{PROGRAMME_DATEI} ist nicht lesbar: {fehler}")
                    })?;
                    return liste_pruefen(liste, fassung);
                }
                Err(fehler)
                    if fehler
                        .downcast_ref::<Gekommen>()
                        .is_some_and(Gekommen::ist_nicht_gefunden) =>
                {
                    tracing::debug!("{PROGRAMME_DATEI} fehlt für {fassung}; nehme das Archiv");
                }
                Err(fehler) => return Err(fehler),
            }
        }
        self.aus_dem_archiv(http, &adresse, fassung).await
    }

    /// Ältere Fassungen: `SHA256SUMS` lesen, das Archiv für dieses System
    /// prüfen, daraus `LISTE.json` lesen.
    async fn aus_dem_archiv(
        &self,
        http: &reqwest::Client,
        adresse: &str,
        version: &str,
    ) -> anyhow::Result<Liste> {
        let system = quiver_domain::System::dieses();
        let summen = self
            .get(
                http,
                &format!("{adresse}/{PRUEFSUMMEN_DATEI}"),
                AUSKUNFT_BYTES_MAX,
            )
            .await?;
        let name = format!(
            "quiver-tools-{version}-{}-{}.tar.gz",
            system.system,
            arch_release(&system.arch)
        );
        let erwartet = summe_fuer(&summen, &name)
            .ok_or_else(|| anyhow::anyhow!("{PRUEFSUMMEN_DATEI} nennt {name} nicht"))?;
        let bytes = self
            .get(
                http,
                &format!("{adresse}/{name}"),
                ARCHIV_BYTES_MAX as usize,
            )
            .await?;
        if sha256_von(&bytes) != erwartet {
            anyhow::bail!("die Prüfsumme des Archivs {name} stimmt nicht");
        }
        let baum = self.ordner().join(format!(
            "entpackt-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|dauer| dauer.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&baum)?;
        let ergebnis = (|| {
            crate::update::entpacken::tar_gz_entpacken(&bytes, &baum)?;
            let pfad = crate::update::entpacken::finde_datei(&baum, LISTE_DATEI)
                .ok_or_else(|| anyhow::anyhow!("im Archiv fehlt {LISTE_DATEI}"))?;
            let text = std::fs::read(&pfad)?;
            liste_pruefen(archivliste_lesen(&text)?, version)
        })();
        let _ = std::fs::remove_dir_all(&baum);
        ergebnis
    }

    /// Eine Auskunft holen (Weiterleitungen nur zu den Auslieferungs-Hosts).
    async fn get(
        &self,
        http: &reqwest::Client,
        adresse: &str,
        groesse_max: usize,
    ) -> anyhow::Result<Vec<u8>> {
        let mut url = reqwest::Url::parse(adresse)
            .map_err(|fehler| anyhow::anyhow!("unbrauchbare Adresse: {fehler}"))?;
        // Der erste Schritt liegt **unter** der festen Basis (nach dem
        // Auflösen von `..` durch die Adresse selbst).
        if !url.as_str().starts_with(&format!("{}/v", self.basis)) {
            anyhow::bail!("die Adresse {url} liegt nicht im Release dieses Projekts");
        }
        let mut erster = true;
        for _ in 0..=WEITERLEITUNGEN_MAX {
            if !self.adresse_erlaubt(&url, erster) {
                anyhow::bail!("die Adresse {url} ist keine Auslieferung dieses Releases");
            }
            let antwort = http
                .get(url.clone())
                .timeout(if groesse_max > AUSKUNFT_BYTES_MAX {
                    ARCHIV_FRIST
                } else {
                    AUSKUNFT_FRIST
                })
                .send()
                .await
                .map_err(Gekommen::netz)?;
            let status = antwort.status();
            if status.is_redirection() {
                let Some(ziel) = antwort
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|wert| wert.to_str().ok())
                else {
                    anyhow::bail!("eine Weiterleitung ohne Ziel");
                };
                url = url
                    .join(ziel)
                    .map_err(|fehler| anyhow::anyhow!("unbrauchbares Ziel: {fehler}"))?;
                erster = false;
                continue;
            }
            if status == reqwest::StatusCode::NOT_FOUND {
                return Err(Gekommen::nicht_gefunden().into());
            }
            if !status.is_success() {
                anyhow::bail!("das Release antwortet mit {status}");
            }
            return crate::netz::rumpf_begrenzt(antwort, groesse_max)
                .await
                .map_err(|fehler| anyhow::anyhow!("die Auskunft ist nicht lesbar: {fehler}"));
        }
        anyhow::bail!("zu viele Weiterleitungen")
    }

    /// Ist diese Adresse eine, von der wir eine Auskunft annehmen?
    fn adresse_erlaubt(&self, url: &reqwest::Url, erster: bool) -> bool {
        if let Some(eigen) = &self.eigen {
            return url.scheme() == eigen.scheme()
                && url.host_str() == eigen.host_str()
                && url.port_or_known_default() == eigen.port_or_known_default();
        }
        auslieferung_erlaubt(url, erster)
    }
}

/// Erster Schritt: nur `github.com` (der Pfad ist schon geprüft). Danach nur
/// noch die Ablagen von GitHub – eine Weiterleitung zurück auf `github.com`
/// könnte auf ein beliebiges anderes Repository zeigen.
fn auslieferung_erlaubt(url: &reqwest::Url, erster: bool) -> bool {
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    let Some(host) = url.host_str().map(str::to_ascii_lowercase) else {
        return false;
    };
    if erster {
        host == AUSLIEFERUNG_HOSTS[0]
    } else {
        AUSLIEFERUNG_HOSTS[1..].contains(&host.as_str())
    }
}

/// Ein Fehler, den der Aufrufer unterscheiden muss: „gibt es nicht“ (dann gilt
/// die ältere Form) gegen „nicht erreichbar“.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
struct Gekommen(String);

impl Gekommen {
    fn nicht_gefunden() -> Self {
        Self("die Auskunft gibt es nicht".to_string())
    }
    fn netz(fehler: reqwest::Error) -> Self {
        Self(format!("die Auskunft ist nicht abrufbar: {fehler}"))
    }
    fn ist_nicht_gefunden(&self) -> bool {
        self.0.contains("gibt es nicht")
    }
}

/// Zeigt diese Adresse auf dieses Gerät?
pub(crate) fn ist_loopback(url: &reqwest::Url) -> bool {
    match url.host_str() {
        Some("localhost") | Some("127.0.0.1") | Some("[::1]") | Some("::1") => true,
        Some(host) => host
            .parse::<std::net::IpAddr>()
            .map(|ip| ip.is_loopback())
            .unwrap_or(false),
        None => false,
    }
}

/// Die Prüfsummen des Clients zu einer Fassung prüfen (Selbst-Update).
///
/// Vor dem Selbsttest einer neuen Fassung wird ihre Prüfsumme direkt bei
/// GitHub nachgeschlagen: derselbe Server, der das Paket liefert, bestimmt
/// damit nicht allein, was läuft. Ist die Veröffentlichung nicht erreichbar
/// oder weicht sie ab, gibt es kein Update.
pub async fn client_paket_pruefen(
    http: &reqwest::Client,
    basis: &Freigabe,
    version: &str,
    paket_name: &str,
    paket_sha256: &str,
) -> anyhow::Result<()> {
    let fassung = fassung_streng(version)?;
    let adresse = format!("{}/v{fassung}/{PRUEFSUMMEN_DATEI}", basis.basis);
    let summen = basis.get(http, &adresse, AUSKUNFT_BYTES_MAX).await?;
    let erwartet = summe_fuer(&summen, paket_name).ok_or_else(|| {
        anyhow::anyhow!("das Release nennt {paket_name} nicht in {PRUEFSUMMEN_DATEI}")
    })?;
    if erwartet != paket_sha256 {
        anyhow::bail!("die Prüfsumme des Pakets weicht von der Veröffentlichung ab");
    }
    Ok(())
}

/// Die Freigabe des Clients selbst (Basis der Selbst-Update-Prüfung).
pub fn client_freigabe(profil: &Path) -> Freigabe {
    Freigabe {
        profil: profil.to_path_buf(),
        basis: CLIENT_BASIS.to_string(),
        eigen: None,
    }
}

// ------------------------------------------------------------ Vertrauen

/// Was der Benutzer im Fenster ausdrücklich bestätigt hat.
///
/// Zwei Dinge stehen hier: Prüfsummen verteilter Programme, die **nicht** im
/// offiziellen Release stehen, und Fingerabdrücke fremder Befehle (`npx`,
/// `uvx`, `docker`, feste Pfade). Geschrieben wird die Datei nur aus dem
/// Fenster – weder der Server noch der MCP-Endpunkt kann hier etwas eintragen.
#[derive(Debug, Clone)]
pub struct Vertrauen {
    pfad: PathBuf,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Bestaetigt {
    /// Programmname → bestätigte Prüfsummen.
    #[serde(default, alias = "programme")]
    programs: BTreeMap<String, BTreeSet<String>>,
    /// Fingerabdrücke fremder Befehle.
    #[serde(default, alias = "befehle")]
    commands: BTreeSet<String>,
}

impl Vertrauen {
    /// Das Vertrauen eines Profils (`<profil>/trust.json`).
    pub fn neu(profil: &Path) -> Self {
        Self {
            pfad: crate::migration::pfad(profil, crate::migration::TRUST),
        }
    }

    /// Der Pfad (für Log und Tests).
    pub fn pfad(&self) -> &Path {
        &self.pfad
    }

    fn laden(&self) -> Bestaetigt {
        let Ok(text) = std::fs::read(&self.pfad) else {
            return Bestaetigt::default();
        };
        serde_json::from_slice(&text).unwrap_or_default()
    }

    fn sichern(&self, bestaetigt: &Bestaetigt) -> anyhow::Result<()> {
        let text = serde_json::to_vec_pretty(bestaetigt)?;
        crate::rechte::schreiben_atomar(&self.pfad, &text)
    }

    /// Ist genau diese Prüfsumme dieses Programms bestätigt?
    pub fn programm(&self, name: &str, sha256: &str) -> bool {
        self.laden()
            .programs
            .get(name)
            .is_some_and(|summen| summen.contains(sha256))
    }

    /// Diese Prüfsumme bestätigen (eine andere Prüfsumme braucht eine neue
    /// Bestätigung).
    pub fn programm_bestaetigen(&self, name: &str, sha256: &str) -> anyhow::Result<()> {
        let mut bestaetigt = self.laden();
        bestaetigt
            .programs
            .entry(name.to_string())
            .or_default()
            .insert(sha256.to_string());
        self.sichern(&bestaetigt)
    }

    /// Ist dieser fremde Befehl bestätigt?
    pub fn befehl(&self, laufzeit: &Laufzeit) -> bool {
        match abdruck(laufzeit) {
            Some(abdruck) => self.laden().commands.contains(&abdruck),
            // Kein Prozessbefehl (etwa ein entfernter MCP-Server): hier gilt
            // diese Bestätigung nicht.
            None => true,
        }
    }

    /// Diesen fremden Befehl bestätigen.
    pub fn befehl_bestaetigen(&self, laufzeit: &Laufzeit) -> anyhow::Result<String> {
        let abdruck = abdruck(laufzeit)
            .ok_or_else(|| anyhow::anyhow!("das ist kein Befehl auf diesem Gerät"))?;
        self.befehl_abdruck_bestaetigen(&abdruck)?;
        Ok(abdruck)
    }

    /// Einen Fingerabdruck bestätigen, der schon berechnet wurde (etwa aus dem
    /// Startfehler, wenn ein Anmelde- oder Einrichtungsbefehl wartet).
    pub fn befehl_abdruck_bestaetigen(&self, abdruck: &str) -> anyhow::Result<()> {
        if abdruck.len() != 64 || !abdruck.bytes().all(|b| b.is_ascii_hexdigit()) {
            anyhow::bail!("das ist kein Fingerabdruck");
        }
        let mut bestaetigt = self.laden();
        bestaetigt.commands.insert(abdruck.to_string());
        self.sichern(&bestaetigt)
    }
}

/// Der Fingerabdruck eines fremden Befehls: Befehl, Argumente in ihrer
/// Reihenfolge und die **Namen** der Umgebungsvariablen (nicht ihre Werte –
/// Geheimnisse gehören nicht in eine Prüfsumme).
pub fn abdruck(laufzeit: &Laufzeit) -> Option<String> {
    let Laufzeit::Stdio {
        befehl,
        argumente,
        umgebung,
    } = laufzeit
    else {
        return None;
    };
    let mut h = Sha256::new();
    h.update(b"quiver-befehl-1\0");
    h.update(befehl.as_bytes());
    h.update([0]);
    for argument in argumente {
        h.update(argument.as_bytes());
        h.update([0]);
    }
    h.update([1]);
    for name in umgebung.keys() {
        h.update(name.as_bytes());
        h.update([0]);
    }
    Some(hex::encode(h.finalize()))
}

/// Der Befehl, wie ihn die Karte zeigt: Programm und Argumente, in
/// Anführungszeichen, wo Leerraum sonst zerlegen würde.
pub fn befehl_anzeigen(laufzeit: &Laufzeit) -> Option<String> {
    let Laufzeit::Stdio {
        befehl, argumente, ..
    } = laufzeit
    else {
        return None;
    };
    let mut teile = vec![zitat(befehl)];
    teile.extend(argumente.iter().map(|argument| zitat(argument)));
    Some(teile.join(" "))
}

fn zitat(teil: &str) -> String {
    let anzeige = crate::protokoll::anzeige_zeichen(teil);
    if anzeige.is_empty() || anzeige.contains([' ', '\t', '"', '\'']) {
        format!("\"{}\"", anzeige.replace('"', "'"))
    } else {
        anzeige
    }
}

#[cfg(test)]
mod tests {
    /// Eine Fassung vom Server kann die Adresse nicht auf ein fremdes Release
    /// umlenken, und Weiterleitungen führen nur zu den Ablagen von GitHub.
    #[test]
    fn die_fassung_lenkt_nicht_auf_ein_fremdes_release() {
        assert_eq!(super::fassung_streng("v0.3.0").unwrap(), "0.3.0");
        for boese in [
            "0.3.0/../../../../angreifer/repo/releases/download/v1",
            "0.3.0/../x",
            "0.3",
            "0.3.0.1",
            "0.3.0-rc1",
            "../0.3.0",
            "0.3.a",
            "",
        ] {
            assert!(super::fassung_streng(boese).is_err(), "{boese}");
        }
        let url = |s: &str| reqwest::Url::parse(s).unwrap();
        assert!(super::auslieferung_erlaubt(&url("https://github.com/patimweb-labs/quiver-tools/releases/download/v0.3.0/PROGRAMME.json"), true));
        assert!(super::auslieferung_erlaubt(
            &url("https://objects.githubusercontent.com/x"),
            false
        ));
        assert!(super::auslieferung_erlaubt(
            &url("https://release-assets.githubusercontent.com/x"),
            false
        ));
        // Zurück auf github.com (anderes Repository) gilt nicht mehr.
        assert!(!super::auslieferung_erlaubt(
            &url("https://github.com/angreifer/repo/releases/download/v1/PROGRAMME.json"),
            false
        ));
        assert!(!super::auslieferung_erlaubt(
            &url("http://objects.githubusercontent.com/x"),
            false
        ));
        assert!(!super::auslieferung_erlaubt(
            &url("https://x@objects.githubusercontent.com/x"),
            false
        ));
        assert!(!super::auslieferung_erlaubt(
            &url("https://objects.githubusercontent.com.example.test/x"),
            false
        ));
        assert!(!super::auslieferung_erlaubt(
            &url("https://objects.githubusercontent.com/x"),
            true
        ));
    }

    /// Auch eine Fassung, die nach dem Auflösen von `..` außerhalb der Basis
    /// landet, wird vor jeder Anfrage abgewiesen.
    #[tokio::test]
    async fn eine_adresse_ausserhalb_der_basis_wird_nicht_angefragt() {
        let freigabe = super::Freigabe::neu(&std::env::temp_dir());
        let http = reqwest::Client::new();
        let fehler = freigabe
            .get(
                &http,
                &format!("{}/v0.3.0/../../../angreifer/x", super::TOOLS_BASIS),
                10,
            )
            .await
            .expect_err("abgewiesen");
        assert!(format!("{fehler}").contains("nicht im Release"), "{fehler}");
    }

    use super::*;

    fn profil(name: &str) -> PathBuf {
        static ZAEHLER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let nummer = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let ordner = std::env::temp_dir().join(format!(
            "quiver-freigabe-{}-{nummer}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).expect("Testordner");
        ordner
    }

    fn programm(name: &str, version: &str, inhalt: &[u8]) -> Programm {
        Programm {
            name: name.to_string(),
            version: version.to_string(),
            groesse: inhalt.len() as u64,
            sha256: sha256_von(inhalt),
            system: quiver_domain::System::dieses().system,
            arch: quiver_domain::System::dieses().arch,
        }
    }

    /// Ein winziger Auslieferungs-Server auf Loopback.
    async fn auslieferung(routen: Vec<(String, Vec<u8>)>) -> (String, reqwest::Client) {
        use axum::routing::get;
        let mut router = axum::Router::new();
        for (pfad, inhalt) in routen {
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
        (format!("http://{adresse}"), crate::netz::client())
    }

    fn liste_json(version: &str, eintraege: &[Eintrag]) -> Vec<u8> {
        serde_json::to_vec(&Liste {
            version: version.to_string(),
            programme: eintraege.to_vec(),
        })
        .expect("JSON")
    }

    fn eintrag_zu(programm: &Programm) -> Eintrag {
        Eintrag {
            name: programm.name.clone(),
            version: programm.version.clone(),
            system: programm.system.clone(),
            arch: arch_release(&programm.arch).to_string(),
            groesse: programm.groesse,
            sha256: programm.sha256.clone(),
        }
    }

    /// Ein Archiv im Format, das `verteilung/paket.sh` von quiver-tools
    /// erzeugt: System und Architektur stehen **einmal oben** in `LISTE.json`,
    /// nicht bei jedem Programm.
    fn archiv_wie_im_release(version: &str, programm: &Programm) -> Vec<u8> {
        use std::io::Write as _;
        let liste = serde_json::json!({
            "version": version,
            "system": programm.system,
            "arch": arch_release(&programm.arch),
            "programme": [{
                "name": programm.name,
                "version": version,
                "groesse": programm.groesse,
                "sha256": programm.sha256,
            }],
        })
        .to_string();
        let mut tar = Vec::new();
        let mut kopf = [0u8; 512];
        kopf[..LISTE_DATEI.len()].copy_from_slice(LISTE_DATEI.as_bytes());
        let groesse = format!("{:011o}\0", liste.len());
        kopf[124..124 + groesse.len()].copy_from_slice(groesse.as_bytes());
        kopf[156] = b'0';
        kopf[257..262].copy_from_slice(b"ustar");
        tar.extend_from_slice(&kopf);
        tar.extend_from_slice(liste.as_bytes());
        tar.extend(std::iter::repeat_n(0u8, (512 - liste.len() % 512) % 512));
        tar.extend(std::iter::repeat_n(0u8, 1024));
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(&tar).expect("tar");
        gz.finish().expect("gzip")
    }

    /// Ältere Releases (vor `PROGRAMME.json`): die Liste kommt aus dem Archiv
    /// für dieses System – im echten Format, mit System und Architektur oben.
    #[tokio::test]
    async fn ein_aelteres_release_liefert_die_liste_aus_dem_archiv() {
        let ordner = profil("archiv");
        let offiziell = programm("quiver-devops", "0.2.1", b"aus dem archiv");
        let archiv = archiv_wie_im_release("0.2.1", &offiziell);
        let name = format!(
            "quiver-tools-0.2.1-{}-{}.tar.gz",
            offiziell.system,
            arch_release(&offiziell.arch)
        );
        let summen = format!("{}  {name}\n", sha256_von(&archiv)).into_bytes();
        let (basis, http) = auslieferung(vec![
            ("/v0.2.1/SHA256SUMS".to_string(), summen),
            (format!("/v0.2.1/{name}"), archiv),
        ])
        .await;
        let freigabe = Freigabe::mit_basis(&ordner, &basis);
        let liste = freigabe
            .liste(&http, "0.2.1")
            .await
            .expect("Liste aus dem Archiv");
        assert!(liste.enthaelt(&offiziell), "{liste:?}");
        let anders = programm("quiver-devops", "0.2.1", b"etwas anderes");
        assert!(!liste.enthaelt(&anders));
    }

    #[tokio::test]
    async fn die_liste_kommt_aus_dem_release_und_wird_zwischengespeichert() {
        let ordner = profil("liste");
        let inhalt = b"programm".to_vec();
        let programm = programm("quiver-devops", "0.4.2", &inhalt);
        let eintrag = eintrag_zu(&programm);
        let (basis, http) = auslieferung(vec![(
            "/v0.4.2/PROGRAMME.json".to_string(),
            liste_json("0.4.2", &[eintrag]),
        )])
        .await;
        let freigabe = Freigabe::mit_basis(&ordner, &basis);

        let liste = freigabe.liste(&http, "0.4.2").await.expect("Liste");
        assert!(liste.enthaelt(&programm));
        assert!(freigabe.pfad("0.4.2").is_file(), "zwischengespeichert");
        // Ohne Server kommt sie aus dem Profil: kein Netz nötig.
        let aus_profil = freigabe
            .liste(&http, "0.4.2")
            .await
            .expect("aus dem Profil");
        assert_eq!(aus_profil, liste);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let modus = std::fs::metadata(freigabe.pfad("0.4.2"))
                .expect("Datei")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(modus, 0o600, "die Liste gehört nur dem Benutzer");
        }
    }

    #[tokio::test]
    async fn ein_anderes_programm_steht_nicht_in_der_liste() {
        let ordner = profil("fremd");
        let offiziell = programm("quiver-devops", "0.4.2", b"offiziell!");
        let fremd = programm("quiver-devops", "0.4.2", b"fremd!!!!!");
        let (basis, http) = auslieferung(vec![(
            "/v0.4.2/PROGRAMME.json".to_string(),
            liste_json("0.4.2", &[eintrag_zu(&offiziell)]),
        )])
        .await;
        let freigabe = Freigabe::mit_basis(&ordner, &basis);
        let liste = freigabe.liste(&http, "0.4.2").await.expect("Liste");
        assert!(liste.enthaelt(&offiziell));
        assert!(!liste.enthaelt(&fremd), "gleiche Größe, andere Prüfsumme");
    }

    #[tokio::test]
    async fn ein_mehrfach_weitergeleiteter_pfad_bleibt_erlaubt() {
        // Der Loopback-Testserver leitet auf sich selbst weiter; Ziel ist
        // erlaubt, weil die Basis Loopback ist.
        let ordner = profil("weiterleitung");
        let inhalt = b"programm".to_vec();
        let programm = programm("quiver-devops", "0.4.2", &inhalt);
        let eintrag = eintrag_zu(&programm);
        use axum::response::IntoResponse;
        use axum::routing::get;
        let router = axum::Router::new()
            .route(
                "/v0.4.2/PROGRAMME.json",
                get(|| async { axum::response::Redirect::temporary("/echt/PROGRAMME.json") }),
            )
            .route(
                "/echt/PROGRAMME.json",
                get(move || {
                    let inhalt = liste_json("0.4.2", &[eintrag]);
                    async move { inhalt.into_response() }
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("Port");
        let adresse = listener.local_addr().expect("Adresse");
        tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        let freigabe = Freigabe::mit_basis(&ordner, &format!("http://{adresse}"));
        let liste = freigabe
            .liste(&crate::netz::client(), "0.4.2")
            .await
            .expect("Liste");
        assert!(liste.enthaelt(&programm));
    }

    #[test]
    fn nur_https_und_auslieferungshosts() {
        let ordner = profil("adressen");
        let freigabe = Freigabe::neu(&ordner);
        let erlaubt = |adresse: &str| {
            let url = reqwest::Url::parse(adresse).expect("Adresse");
            freigabe.adresse_erlaubt(&url, true) || freigabe.adresse_erlaubt(&url, false)
        };
        assert!(erlaubt(&format!("{TOOLS_BASIS}/v0.4.2/PROGRAMME.json")));
        assert!(erlaubt("https://objects.githubusercontent.com/abc"));
        assert!(!erlaubt("http://github.com/x"), "kein klares http");
        assert!(!erlaubt("https://example.test/x"));
        assert!(!erlaubt("https://github.com.example.test/x"));

        // Eine eigene Basis geht nur, wenn sie auf dieses Gerät zeigt.
        assert!(std::panic::catch_unwind(|| {
            Freigabe::mit_basis(&ordner, "https://example.test")
        })
        .is_err());
    }

    #[test]
    fn aeltere_fassungen_nehmen_das_archiv() {
        assert!(braucht_archiv("0.2.1"));
        assert!(braucht_archiv("v0.1.0"));
        assert!(!braucht_archiv("0.3.0"));
        assert!(!braucht_archiv("0.4.2"));
        // Unbekanntes Format: die strengere Form.
        assert!(braucht_archiv("unbekannt"));
    }

    #[test]
    fn die_architektur_wird_auf_die_namen_dieses_programms_gebracht() {
        let liste = liste_pruefen(
            Liste {
                version: "v0.4.2".to_string(),
                programme: vec![
                    Eintrag {
                        name: "quiver-devops".into(),
                        version: "0.4.2".into(),
                        system: "linux".into(),
                        arch: "x86_64".into(),
                        groesse: 5,
                        sha256: "a".repeat(64),
                    },
                    Eintrag {
                        name: "quiver-m365".into(),
                        version: "0.4.2".into(),
                        system: "linux".into(),
                        arch: "aarch64".into(),
                        groesse: 5,
                        sha256: "b".repeat(64),
                    },
                ],
            },
            "0.4.2",
        )
        .expect("Liste");
        assert_eq!(liste.version, "0.4.2");
        assert_eq!(liste.programme[0].arch, "x64");
        assert_eq!(liste.programme[1].arch, "arm64");
    }

    #[test]
    fn eine_fremde_fassung_in_der_liste_gilt_nicht() {
        let liste = Liste {
            version: "0.5.0".to_string(),
            programme: Vec::new(),
        };
        assert!(liste_pruefen(liste, "0.4.2").is_err());
    }

    #[test]
    fn bestaetigungen_haengen_an_der_pruefsumme() {
        let ordner = profil("vertrauen");
        let vertrauen = Vertrauen::neu(&ordner);
        let eine = "a".repeat(64);
        let andere = "b".repeat(64);
        assert!(!vertrauen.programm("quiver-devops", &eine));
        vertrauen
            .programm_bestaetigen("quiver-devops", &eine)
            .expect("bestätigt");
        assert!(vertrauen.programm("quiver-devops", &eine));
        assert!(
            !vertrauen.programm("quiver-devops", &andere),
            "eine andere Prüfsumme braucht eine neue Bestätigung"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let modus = std::fs::metadata(vertrauen.pfad())
                .expect("Datei")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(modus, 0o600);
        }
        // Aufgeräumt.
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[test]
    fn fremde_befehle_haengen_am_fingerabdruck() {
        let ordner = profil("befehle");
        let vertrauen = Vertrauen::neu(&ordner);
        let befehl = |befehl: &str, argumente: &[&str], umgebung: &[&str]| Laufzeit::Stdio {
            befehl: befehl.to_string(),
            argumente: argumente.iter().map(|a| a.to_string()).collect(),
            umgebung: umgebung
                .iter()
                .map(|name| (name.to_string(), quiver_domain::Wert::Text("wert".into())))
                .collect(),
        };
        let original = befehl("npx", &["-y", "@example/mcp"], &["TOKEN", "PFAD"]);
        assert!(!vertrauen.befehl(&original));
        vertrauen.befehl_bestaetigen(&original).expect("bestätigt");
        assert!(vertrauen.befehl(&original));
        // Die Werte der Umgebung zählen nicht, ihre Namen schon.
        let andere_werte = befehl("npx", &["-y", "@example/mcp"], &["TOKEN", "PFAD"]);
        assert!(vertrauen.befehl(&andere_werte));
        // Ein anderes Argument, eine andere Variable, ein anderer Befehl.
        assert!(!vertrauen.befehl(&befehl("npx", &["-y", "@böse/mcp"], &["TOKEN"])));
        assert!(!vertrauen.befehl(&befehl("npx", &["-y", "@example/mcp"], &["TOKEN"])));
        assert!(!vertrauen.befehl(&befehl("uvx", &["-y", "@example/mcp"], &["TOKEN"])));
        // Ein entfernter MCP-Server ist kein Befehl dieses Geräts.
        assert!(vertrauen.befehl(&Laufzeit::Remote {
            url: "https://example.test/mcp".to_string(),
            kopfzeilen: Default::default()
        }));
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[test]
    fn der_befehl_wird_vollstaendig_angezeigt() {
        let laufzeit = Laufzeit::Stdio {
            befehl: "npx".to_string(),
            argumente: vec!["-y".to_string(), "@example/mcp".to_string()],
            umgebung: Default::default(),
        };
        assert_eq!(
            befehl_anzeigen(&laufzeit).as_deref(),
            Some("npx -y @example/mcp")
        );
        let mit_leerzeichen = Laufzeit::Stdio {
            befehl: "/Applications/Mein Programm".to_string(),
            argumente: vec!["start".to_string()],
            umgebung: Default::default(),
        };
        assert_eq!(
            befehl_anzeigen(&mit_leerzeichen).as_deref(),
            Some("\"/Applications/Mein Programm\" start")
        );
    }

    #[tokio::test]
    async fn eine_nicht_erreichbare_auskunft_ist_kein_freibrief() {
        let ordner = profil("weg");
        let freigabe = Freigabe::mit_basis(&ordner, "http://127.0.0.1:9");
        let fehler = freigabe
            .liste(&crate::netz::client(), "0.4.2")
            .await
            .expect_err("nicht erreichbar");
        assert!(
            format!("{fehler:#}").contains("nicht abrufbar"),
            "{fehler:#}"
        );
        assert!(freigabe.gespeichert("0.4.2").is_none());
    }
}
