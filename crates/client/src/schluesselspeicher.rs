// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Wo der **Hauptschlüssel** des Clients liegt: im Schlüsselspeicher des
//! Systems (macOS Schlüsselbund, Windows Anmeldeinformationsverwaltung, Linux
//! Secret Service) – und nur, wenn es den nicht gibt, in einer Datei im Profil.
//!
//! Warum das so ist: der Schlüssel liegt damit **nicht neben** den
//! verschlüsselten Daten. Ein Agent, ein `cat`, eine Sicherung der Dateien im
//! Profil oder der Daten der Werkzeuge bringt keinen Klartext hervor. Die
//! Abfrage des Systems („Immer erlauben“) betrifft genau **ein** Programm –
//! den Client –, nicht jedes Werkzeug.
//!
//! Was das **nicht** schützt: Schadsoftware, die als derselbe Benutzer läuft.
//! Sie kann den Schlüssel genauso abfragen wie der Client. Ein Passwort beim
//! Start wäre der nächste Schritt; er steht hier nicht.
//!
//! Der Schlüssel je Werkzeug und der Schlüssel des eigenen Tresors entstehen
//! per HKDF-SHA256 aus dem Hauptschlüssel ([`ableiten`]); der Hauptschlüssel
//! selbst verlässt dieses Modul nie als Datei, Argument, Umgebungsvariable
//! oder Logzeile.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// Der Dienstname, unter dem der Hauptschlüssel im Systemspeicher steht.
pub const DIENST: &str = "mcp-quiver";
/// Das Konto, unter dem der Hauptschlüssel steht.
pub const KONTO: &str = "master-key";
/// HKDF-Info des eigenen Tresors des Clients.
pub const INFO_CLIENT_TRESOR: &str = "quiver-client-vault/v1";
/// HKDF-Info eines Werkzeugs: `quiver-tool/v1/<eintrag_id>`.
pub const WERKZEUG_PRAEFIX: &str = "quiver-tool/v1/";

/// Der Name der Datei, in der der Hauptschlüssel im Rückfall liegt – derselbe
/// Ort, an dem früher der Schlüssel des Tresors stand.
pub const DATEI_NAME: &str = "vault.key";

/// Die HKDF-Info eines Werkzeugs.
pub fn werkzeug_info(eintrag_id: &str) -> String {
    format!("{WERKZEUG_PRAEFIX}{eintrag_id}")
}

/// Wo ein Geheimnis liegt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Speicherart {
    /// Schlüsselspeicher des Betriebssystems (Schlüsselbund, Credential
    /// Manager, Secret Service).
    System,
    /// Eine Datei im Profil (Rückfall, wenn es keinen Systemspeicher gibt).
    Datei,
}

/// Wo der Hauptschlüssel liegt – und wenn nur als Datei: warum.
///
/// Das ist die Zeile im Fenster („Schlüssel: im Schlüsselbund des Systems“
/// bzw. „nur als Datei geschützt“). Sie enthält nie einen Schlüssel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lage {
    pub art: Speicherart,
    /// Der Grund für den Rückfall auf eine Datei; `None` heißt: keinen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grund: Option<String>,
}

impl Lage {
    pub fn system() -> Self {
        Self {
            art: Speicherart::System,
            grund: None,
        }
    }

    pub fn datei(grund: impl Into<String>) -> Self {
        Self {
            art: Speicherart::Datei,
            grund: Some(grund.into()),
        }
    }
}

/// Ein Ablageort für genau ein 32-Byte-Geheimnis (Dienst + Konto).
///
/// Die Umsetzungen: [`System`] (Schlüsselspeicher des Betriebssystems),
/// [`Datei`] (Rückfall) und [`Speicher`] (nur für Tests – berührt nie den
/// echten Schlüsselbund).
pub trait Schluesselspeicher: Send + Sync {
    /// Wo dieses Geheimnis liegt.
    fn art(&self) -> Speicherart;
    /// Das Geheimnis, oder `None`, wenn noch keines abgelegt ist.
    fn lesen(&self) -> anyhow::Result<Option<[u8; 32]>>;
    /// Das Geheimnis ablegen (überschreibt ein vorhandenes).
    fn schreiben(&self, geheim: &[u8; 32]) -> anyhow::Result<()>;
    /// Das Geheimnis löschen; ein fehlendes Geheimnis ist kein Fehler.
    fn loeschen(&self) -> anyhow::Result<()>;
}

// ------------------------------------------------------------------ System

/// Der Schlüsselspeicher des Betriebssystems.
///
/// Die Kiste `keyring` (Merkmal `v1`) wählt ihn je System: Schlüsselbund
/// (macOS), Anmeldeinformationsverwaltung (Windows), Secret Service über
/// zbus (Linux, rein in Rust – kein libdbus, kein C). Auf einem System ohne
/// Secret Service meldet schon das Öffnen einen Fehler; der Aufrufer nimmt
/// dann [`Datei`].
///
/// Der Eintrag wird bei jedem Zugriff neu gebildet: er ist billig, und so
/// bleibt dieses Modul `Send + Sync`, ohne eine Verbindung zu halten.
pub struct System;

impl System {
    pub fn neu() -> Self {
        Self
    }

    fn eintrag() -> anyhow::Result<keyring::Entry> {
        keyring::Entry::new(DIENST, KONTO)
            .map_err(|fehler| anyhow::anyhow!("Der Schlüsselspeicher des Systems fehlt: {fehler}"))
    }
}

impl Schluesselspeicher for System {
    fn art(&self) -> Speicherart {
        Speicherart::System
    }

    fn lesen(&self) -> anyhow::Result<Option<[u8; 32]>> {
        abseits(|| match Self::eintrag()?.get_secret() {
            Ok(bytes) => Ok(Some(genau_32(&bytes, "im Schlüsselspeicher des Systems")?)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(fehler) => Err(anyhow::anyhow!(
                "Der Schlüsselspeicher des Systems antwortet nicht: {fehler}"
            )),
        })
    }

    fn schreiben(&self, geheim: &[u8; 32]) -> anyhow::Result<()> {
        let geheim = Zeroizing::new(*geheim);
        abseits(move || {
            Self::eintrag()?.set_secret(&geheim[..]).map_err(|fehler| {
                anyhow::anyhow!("Der Schlüsselspeicher des Systems nimmt nichts an: {fehler}")
            })
        })
    }

    fn loeschen(&self) -> anyhow::Result<()> {
        abseits(|| match Self::eintrag()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(fehler) => Err(anyhow::anyhow!(
                "Der Schlüsselspeicher des Systems löscht nicht: {fehler}"
            )),
        })
    }
}

/// Führt einen Zugriff auf den Schlüsselspeicher in einem eigenen Thread aus.
///
/// Unter Linux baut der Secret-Service-Speicher beim ersten Zugriff einen
/// eigenen Tokio-Lauf und blockiert darauf. Auf einem Thread, der schon in
/// einem Lauf steht (`Kern::starten`), panikt Tokio dann (Issue #93). Ein
/// eigener Thread steht in keinem Lauf. Panikt der Zugriff trotzdem, kommt
/// das als Fehler zurück, und der Aufrufer nimmt den Rückfall auf die Datei.
fn abseits<T, F>(arbeit: F) -> anyhow::Result<T>
where
    F: FnOnce() -> anyhow::Result<T> + Send,
    T: Send,
{
    std::thread::scope(|bereich| {
        bereich.spawn(arbeit).join().unwrap_or_else(|_| {
            Err(anyhow::anyhow!(
                "Der Schlüsselspeicher des Systems ist abgebrochen"
            ))
        })
    })
}

// ------------------------------------------------------------------- Datei

/// Der Rückfall: 32 rohe Bytes in einer Datei (0600, Ordner 0700).
///
/// Nur, wenn der Systemspeicher nicht verfügbar ist. Der Grund steht dann im
/// Fenster – wer das liest, weiß, dass der Schutz schwächer ist.
pub struct Datei {
    pfad: PathBuf,
}

impl Datei {
    pub fn neu(pfad: impl Into<PathBuf>) -> Self {
        Self { pfad: pfad.into() }
    }

    /// Die Datei im Profil (`<profil>/vault/vault.key`, früher
    /// `tresor/tresor.schluessel`).
    pub fn im_profil(profil: &Path) -> Self {
        Self::neu(crate::migration::im_tresor(profil, DATEI_NAME))
    }

    pub fn pfad(&self) -> &Path {
        &self.pfad
    }
}

impl Schluesselspeicher for Datei {
    fn art(&self) -> Speicherart {
        Speicherart::Datei
    }

    fn lesen(&self) -> anyhow::Result<Option<[u8; 32]>> {
        match std::fs::read(&self.pfad) {
            Ok(bytes) => Ok(Some(genau_32(&bytes, &self.pfad.display().to_string())?)),
            Err(fehler) if fehler.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(fehler) => Err(anyhow::anyhow!(
                "{} ist nicht lesbar: {fehler}",
                self.pfad.display()
            )),
        }
    }

    fn schreiben(&self, geheim: &[u8; 32]) -> anyhow::Result<()> {
        crate::rechte::schreiben_atomar(&self.pfad, geheim)
    }

    fn loeschen(&self) -> anyhow::Result<()> {
        match std::fs::remove_file(&self.pfad) {
            Ok(()) => Ok(()),
            Err(fehler) if fehler.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(fehler) => Err(fehler.into()),
        }
    }
}

/// Im Arbeitsspeicher – für Tests und Läufe ohne Spuren. Berührt den echten
/// Schlüsselbund nie.
pub struct Speicher {
    inhalt: Mutex<Option<[u8; 32]>>,
    /// Was `art()` sagt (Tests prüfen beide Fälle).
    art: Speicherart,
    /// `true`: jeder Zugriff scheitert („Speicher nicht verfügbar“).
    kaputt: bool,
}

impl Default for Speicher {
    fn default() -> Self {
        Self {
            inhalt: Mutex::new(None),
            art: Speicherart::System,
            kaputt: false,
        }
    }
}

impl Speicher {
    /// Ein leerer Speicher, der sich wie der Systemspeicher meldet.
    pub fn neu() -> Self {
        Self::default()
    }

    /// Ein Speicher mit einer anderen Meldung (Rückfall-Fall).
    pub fn mit_art(art: Speicherart) -> Self {
        Self {
            art,
            ..Self::default()
        }
    }

    /// Ein Speicher, der nicht verfügbar ist – so verhält sich ein Linux ohne
    /// Secret Service.
    pub fn nicht_verfuegbar() -> Self {
        Self {
            kaputt: true,
            ..Self::default()
        }
    }

    /// Ein Speicher mit einem bekannten Geheimnis (für Umzüge im Test).
    pub fn mit_geheim(geheim: [u8; 32]) -> Self {
        Self {
            inhalt: Mutex::new(Some(geheim)),
            ..Self::default()
        }
    }

    /// Was gerade drin liegt (für Prüfungen).
    pub fn geheim(&self) -> Option<[u8; 32]> {
        *self
            .inhalt
            .lock()
            .unwrap_or_else(|vergiftet| vergiftet.into_inner())
    }

    fn fehler(&self) -> anyhow::Result<()> {
        if self.kaputt {
            anyhow::bail!("Der Schlüsselspeicher des Systems ist nicht verfügbar");
        }
        Ok(())
    }
}

impl Schluesselspeicher for Speicher {
    fn art(&self) -> Speicherart {
        self.art
    }

    fn lesen(&self) -> anyhow::Result<Option<[u8; 32]>> {
        self.fehler()?;
        Ok(self.geheim())
    }

    fn schreiben(&self, geheim: &[u8; 32]) -> anyhow::Result<()> {
        self.fehler()?;
        *self
            .inhalt
            .lock()
            .unwrap_or_else(|vergiftet| vergiftet.into_inner()) = Some(*geheim);
        Ok(())
    }

    fn loeschen(&self) -> anyhow::Result<()> {
        self.fehler()?;
        *self
            .inhalt
            .lock()
            .unwrap_or_else(|vergiftet| vergiftet.into_inner()) = None;
        Ok(())
    }
}

// ----------------------------------------------------------- Hauptschlüssel

/// Der Hauptschlüssel des Geräts: 32 Byte, einmal erzeugt, danach gelesen.
///
/// Er liegt im Systemspeicher (oder im Rückfall in einer Datei) und wird im
/// Arbeitsspeicher überschrieben, wenn er nicht mehr gebraucht wird
/// ([`zeroize`]).
pub struct Hauptschluessel {
    geheim: Zeroizing<[u8; 32]>,
    speicher: Arc<dyn Schluesselspeicher>,
    grund: Option<String>,
}

impl std::fmt::Debug for Hauptschluessel {
    /// Nie der Schlüssel, nur wo er liegt.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hauptschluessel")
            .field("art", &self.art())
            .finish_non_exhaustive()
    }
}

impl Hauptschluessel {
    /// Wo der Schlüssel liegt.
    pub fn art(&self) -> Speicherart {
        self.speicher.art()
    }

    /// Wo er liegt, und wenn nur als Datei: warum.
    pub fn lage(&self) -> Lage {
        Lage {
            art: self.art(),
            grund: self.grund.clone(),
        }
    }

    /// Der Schlüssel eines Werkzeugs: HKDF-SHA256(Haupt, salt = leer,
    /// info = `quiver-tool/v1/<eintrag_id>`).
    pub fn werkzeug(&self, eintrag_id: &str) -> [u8; 32] {
        ableiten(&self.geheim, &werkzeug_info(eintrag_id))
    }

    /// Der Schlüssel des eigenen Tresors: HKDF-SHA256(Haupt, salt = leer,
    /// info = `quiver-client-vault/v1`).
    pub fn client_tresor(&self) -> [u8; 32] {
        ableiten(&self.geheim, INFO_CLIENT_TRESOR)
    }
}

/// Einen Schlüssel aus dem Hauptschlüssel ableiten (HKDF-SHA256, salt leer).
///
/// Dieselbe Ableitung benutzen Client und Werkzeug – nur die Info
/// unterscheidet sie, deshalb ist der Schlüssel je Eintrag verschieden und
/// trotzdem immer derselbe.
pub fn ableiten(haupt: &[u8; 32], info: &str) -> [u8; 32] {
    let hkdf = hkdf::Hkdf::<sha2::Sha256>::new(None, haupt);
    let mut okm = [0u8; 32];
    // 32 Byte liegen weit unter der Grenze von HKDF-Expand (255 × 32).
    hkdf.expand(info.as_bytes(), &mut okm)
        .expect("32 Byte sind für HKDF-SHA256 zulässig");
    okm
}

/// Den Hauptschlüssel öffnen: Systemspeicher zuerst, Datei nur als Rückfall.
///
/// Liegt im Systemspeicher noch nichts, wird ein Schlüssel erzeugt (32 Byte
/// aus [`rand::rngs::OsRng`]) und dort abgelegt. Scheitert der Systemspeicher,
/// entsteht der Schlüssel in der Datei im Profil; der Grund steht in
/// [`Hauptschluessel::lage`].
pub fn oeffnen(profil: &Path) -> anyhow::Result<Hauptschluessel> {
    oeffnen_mit(profil, Some(Arc::new(System::neu())))
}

/// Wie [`oeffnen`], aber mit einem vorgegebenen „Systemspeicher“ – Tests
/// setzen hier [`Speicher`] ein und berühren so nie den echten Schlüsselbund.
pub fn oeffnen_mit(
    profil: &Path,
    system: Option<Arc<dyn Schluesselspeicher>>,
) -> anyhow::Result<Hauptschluessel> {
    let mut grund = None;
    if let Some(system) = system {
        match laden_oder_erzeugen(system.as_ref()) {
            Ok(geheim) => {
                return Ok(Hauptschluessel {
                    geheim: Zeroizing::new(geheim),
                    speicher: system,
                    grund: None,
                })
            }
            Err(fehler) => {
                // Kein Abbruch: der Rückfall ist der Weg, den der Client
                // gehen soll. Der Grund wird gemeldet, nicht verschwiegen.
                tracing::warn!("Kein Schlüsselspeicher des Systems: {fehler:#}");
                grund = Some(format!("{fehler:#}"));
            }
        }
    }
    let datei = Arc::new(Datei::im_profil(profil));
    let geheim = laden_oder_erzeugen(datei.as_ref()).map_err(|fehler| {
        anyhow::anyhow!(
            "Der Hauptschlüssel lässt sich nicht ablegen ({}): {fehler:#}",
            datei.pfad().display()
        )
    })?;
    tracing::warn!("Hauptschlüssel liegt als Datei; der Schutz ist schwächer");
    Ok(Hauptschluessel {
        geheim: Zeroizing::new(geheim),
        speicher: datei,
        grund,
    })
}

/// Lesen, sonst erzeugen und ablegen.
fn laden_oder_erzeugen(speicher: &dyn Schluesselspeicher) -> anyhow::Result<[u8; 32]> {
    if let Some(geheim) = speicher.lesen()? {
        return Ok(geheim);
    }
    use rand::TryRngCore as _;

    let mut geheim = Zeroizing::new([0u8; 32]);
    // Der Zufall kommt vom Betriebssystem (OsRng), nie aus einem festen
    // Startwert. Ohne Zufall gibt es keinen Schlüssel – lieber ein Fehler als
    // ein schwacher Schlüssel.
    let mut zufall = rand::rngs::OsRng;
    zufall
        .try_fill_bytes(&mut geheim[..])
        .map_err(|fehler| anyhow::anyhow!("Kein Zufall vom System: {fehler}"))?;
    speicher.schreiben(&geheim)?;
    Ok(*geheim)
}

/// Genau 32 Byte, sonst ein Fehler mit Ort – nie ein abgeschnittener Schlüssel.
fn genau_32(bytes: &[u8], ort: &str) -> anyhow::Result<[u8; 32]> {
    bytes
        .try_into()
        .map_err(|_| anyhow::anyhow!("Der Hauptschlüssel {ort} hat {} statt 32 Byte", bytes.len()))
}

#[cfg(test)]
mod tests {
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn ein_blockierender_zugriff_klappt_auch_in_einem_lauf() {
        // So arbeitet der Secret-Service-Speicher unter Linux: er blockiert
        // auf einem eigenen Lauf. Ohne `abseits` panikt das hier (Issue #93).
        let wert = super::abseits(|| {
            let lauf = tokio::runtime::Builder::new_current_thread().build()?;
            Ok(lauf.block_on(async { 32 }))
        })
        .expect("der Zugriff läuft");
        assert_eq!(wert, 32);
    }

    #[test]
    fn ein_panik_im_speicher_wird_ein_fehler() {
        let ergebnis: anyhow::Result<()> = super::abseits(|| panic!("Speicher kaputt"));
        let text = format!("{:#}", ergebnis.expect_err("ein Fehler statt Panik"));
        assert!(text.contains("abgebrochen"), "{text}");
    }

    use super::*;

    fn profil() -> tempfile::TempDir {
        tempfile::tempdir().expect("Testordner")
    }

    #[test]
    fn der_hauptschluessel_wird_einmal_erzeugt_und_dann_gelesen() {
        let ordner = profil();
        let speicher = Arc::new(Speicher::neu());
        let erst = oeffnen_mit(ordner.path(), Some(speicher.clone())).expect("geöffnet");
        assert_eq!(erst.art(), Speicherart::System);
        let geheim = speicher.geheim().expect("abgelegt");
        assert_ne!(geheim, [0u8; 32], "kein Nullschlüssel");

        // Ein zweiter Start liest denselben Schlüssel – und legt keinen neuen an.
        let zweit = oeffnen_mit(ordner.path(), Some(speicher.clone())).expect("geöffnet");
        assert_eq!(zweit.client_tresor(), erst.client_tresor());
        assert_eq!(speicher.geheim(), Some(geheim));
    }

    #[test]
    fn ohne_systemspeicher_wird_der_schluessel_eine_datei() {
        let ordner = profil();
        let haupt = oeffnen_mit(ordner.path(), Some(Arc::new(Speicher::nicht_verfuegbar())))
            .expect("Rückfall");
        assert_eq!(haupt.art(), Speicherart::Datei, "art() meldet den Rückfall");
        let lage = haupt.lage();
        assert_eq!(lage.art, Speicherart::Datei);
        assert!(
            lage.grund
                .as_deref()
                .is_some_and(|grund| grund.contains("nicht verfügbar")),
            "{lage:?}"
        );
        // Die Datei liegt im Profil, ist 32 Byte groß und gehört nur dem
        // Benutzer.
        let pfad = ordner.path().join(crate::migration::VAULT).join(DATEI_NAME);
        assert_eq!(std::fs::read(&pfad).expect("Datei").len(), 32);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let modus = std::fs::metadata(&pfad)
                .expect("Rechte")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(modus, 0o600, "{modus:o}");
        }

        // Auch der Rückfall liest beim nächsten Start denselben Schlüssel.
        let nochmal = oeffnen_mit(ordner.path(), Some(Arc::new(Speicher::nicht_verfuegbar())))
            .expect("Rückfall");
        assert_eq!(nochmal.client_tresor(), haupt.client_tresor());
    }

    #[test]
    fn ohne_angabe_eines_systemspeichers_geht_es_direkt_auf_die_datei() {
        let ordner = profil();
        let haupt = oeffnen_mit(ordner.path(), None).expect("Datei");
        assert_eq!(haupt.art(), Speicherart::Datei);
        assert_eq!(haupt.lage().grund, None, "ohne Versuch kein Grund");
    }

    #[test]
    fn hkdf_ist_je_eintrag_verschieden_und_deterministisch() {
        let haupt = [7u8; 32];
        let a = ableiten(&haupt, &werkzeug_info("postfach"));
        let a_nochmal = ableiten(&haupt, &werkzeug_info("postfach"));
        let b = ableiten(&haupt, &werkzeug_info("wiki"));
        assert_eq!(a, a_nochmal, "dieselbe Info, derselbe Schlüssel");
        assert_ne!(a, b, "andere Einträge, andere Schlüssel");
        assert_ne!(
            a,
            ableiten(&haupt, INFO_CLIENT_TRESOR),
            "der eigene Tresor hat einen eigenen Schlüssel"
        );
        assert_ne!(
            ableiten(&haupt, INFO_CLIENT_TRESOR),
            ableiten(&[8u8; 32], INFO_CLIENT_TRESOR),
            "ein anderer Hauptschlüssel ergibt einen anderen Schlüssel"
        );
        // RFC 5869: HKDF ist nicht der Hauptschlüssel selbst.
        assert_ne!(a, haupt);
    }

    #[test]
    fn der_werkzeugschluessel_haengt_an_der_kennung() {
        let ordner = profil();
        let speicher = Speicher::mit_geheim([3u8; 32]);
        let haupt = oeffnen_mit(ordner.path(), Some(Arc::new(speicher))).expect("geöffnet");
        assert_eq!(
            haupt.werkzeug("postfach"),
            ableiten(&[3u8; 32], "quiver-tool/v1/postfach")
        );
        assert_eq!(
            haupt.client_tresor(),
            ableiten(&[3u8; 32], INFO_CLIENT_TRESOR)
        );
        assert_ne!(haupt.werkzeug("postfach"), haupt.werkzeug("wiki"));
    }

    #[test]
    fn ein_kaputter_speicher_liefert_keinen_schluessel() {
        let speicher = Speicher::nicht_verfuegbar();
        let fehler = speicher.lesen().expect_err("nicht verfügbar");
        assert!(fehler.to_string().contains("nicht verfügbar"), "{fehler}");
        assert!(speicher.loeschen().is_err());
    }

    #[test]
    fn eine_datei_mit_falscher_laenge_wird_gemeldet() {
        let ordner = profil();
        // Zu kurz: kein Schlüssel, sondern ein Fehler.
        let haupt = oeffnen_mit(ordner.path(), None).expect("Datei");
        assert_eq!(haupt.art(), Speicherart::Datei);
        let pfad = ordner.path().join(crate::migration::VAULT).join(DATEI_NAME);
        std::fs::write(&pfad, [1u8; 5]).expect("schreibbar");
        let fehler = Datei::neu(&pfad).lesen().expect_err("zu kurz");
        assert!(fehler.to_string().contains("32 Byte"), "{fehler}");
    }
}
