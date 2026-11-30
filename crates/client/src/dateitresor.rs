// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Geheimnisse in einer eigenen, verschlüsselten Datei.
//!
//! Aufbau im Ordner (0700):
//! - `vault.json` – `{"version":1,"nonce":…,"data":…}`, die Daten sind die
//!   Schlüssel/Wert-Liste als JSON, verschlüsselt mit XChaCha20-Poly1305 (0600)
//!
//! Woher der Schlüssel kommt, entscheidet [`Herkunft`]:
//!
//! - **Betrieb** ([`DateiTresor::fuer_profil`]): der Hauptschlüssel liegt im
//!   Schlüsselspeicher des Systems ([`crate::schluesselspeicher`]); der
//!   Tresorschlüssel entsteht daraus per HKDF-SHA256 (Info
//!   `quiver-client-vault/v1`). Neben den Daten liegt damit **kein**
//!   Schlüssel. Liegt am alten Ort noch `vault.key`, wird der Tresor
//!   einmal umgezogen: mit dem alten Schlüssel lesen, mit dem neuen
//!   schreiben, zurücklesen und vergleichen – erst dann verschwindet die
//!   alte Datei.
//! - **Werkzeuge, Entwicklung, Tests** ([`DateiTresor::im_ordner`]):
//!   `vault.key` mit 32 zufälligen Bytes (0600), wie bisher. Daran
//!   ändert sich nichts.
//!
//! Was das schützt – und was nicht: Wer den Benutzer-Account hat, kommt an
//! den Schlüssel (der Schlüsselbund ist für den angemeldeten Benutzer offen).
//! Dagegen hilft nur ein Passwort beim Start. Die Verschlüsselung verhindert,
//! dass beim versehentlichen Lesen der Datei (`cat`, `grep`, ein Agent, eine
//! Sicherung nur von `vault.json`) Klartext herauskommt.
//!
//! Mehrere Prozesse dürfen gleichzeitig schreiben: jede Änderung liest die
//! Datei unter einer Dateisperre neu, ändert einen Wert und ersetzt die Datei
//! atomar (schreiben, dann umbenennen). Die Sperre wird fair vergeben (Fäden
//! eines Prozesses stellen sich an, die Versuche der Prozesse sind gestreut),
//! und sie hat eine Frist, damit ein hängender fremder Prozess den Kern nicht
//! blockiert.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use rand::{Rng, RngCore};

use crate::schluesselspeicher::{Hauptschluessel, Speicherart};

/// So lange wird auf die Sperre des Tresors gewartet, bevor der Aufruf
/// aufgibt. Ohne Frist hing der Kern an einem Vorgang, der nie endet.
///
/// Die Frist ist eine **Notbremse für einen hängenden fremden Prozess**, keine
/// Wartezeit für den gewöhnlichen Betrieb: die Sperre wird fair vergeben (siehe
/// [`DateiTresor::sperren`]), ein Wartender kommt also in der Reihenfolge dran,
/// in der er anklopft. Zehn Sekunden reichen damit auch auf einem ausgelasteten
/// Gerät deutlich zu.
pub const SPERRE_FRIST: Duration = Duration::from_secs(10);
/// Der kürzeste Abstand zwischen zwei Versuchen, die Dateisperre zu bekommen.
const SPERRE_ABSTAND_MIN: Duration = Duration::from_millis(2);
/// Der längste: länger zu schlafen als der Halter braucht, wäre verlorene Zeit.
const SPERRE_ABSTAND_MAX: Duration = Duration::from_millis(40);

/// Eine Sperre je Ordner **innerhalb dieses Prozesses**.
///
/// `flock` gilt von Prozess zu Prozess und ist dort nicht fair: wer zuletzt
/// anklopft, kann ohne Weiteres zuerst drankommen. Ein Gedränge im eigenen Haus
/// braucht es deshalb gar nicht erst – die Fäden eines Prozesses stellen sich
/// hier an, und nur einer von ihnen klopft bei der Datei an. Damit hängt die
/// Wartezeit an der Zahl der **Prozesse**, nicht an der Zahl der Fäden (der
/// Grund, warum `gleichzeitige_schreiber_verlieren_nichts` unter Last
/// scheiterte).
///
/// Die Sperren werden einmal angelegt und bleiben: es gibt einen Eintrag je
/// Tresorordner, und ein Tresorordner lebt, solange das Programm läuft.
static PROZESSSPERREN: Mutex<BTreeMap<PathBuf, &'static Mutex<()>>> = Mutex::new(BTreeMap::new());

/// Die Sperre über alle Prozesse, solange sie lebt.
struct Sperre {
    /// `vault.lock`; das Schließen gibt die Dateisperre frei. Steht
    /// **vor** dem Platz in der Reihe, damit die Datei zuerst freikommt.
    _datei: File,
    /// Der Platz in der Reihe der Fäden dieses Prozesses.
    _prozess: MutexGuard<'static, ()>,
}

/// Woher der Schlüssel des Tresors kommt.
#[derive(Debug, Clone)]
enum Herkunft {
    /// `vault.key` im Ordner – Werkzeuge, Entwicklung, Tests.
    Datei,
    /// Der Hauptschlüssel des Systems (Rückfall: Datei im Profil), mit HKDF
    /// abgeleitet. `Some(profil)` holt ihn beim ersten Zugriff; `None` heißt:
    /// er ist schon eingesetzt (Tests, [`DateiTresor::mit_haupt`]).
    Haupt(Option<PathBuf>),
}

/// Wo der Tresor liegt.
#[derive(Debug, Clone)]
enum Ort {
    /// Ein fester Ordner (Werkzeuge, Tests).
    Fest(PathBuf),
    /// Im Profil: der Ordner wird bei **jedem** Zugriff aufgelöst
    /// (`vault/`, sonst `tresor/`). Ein gemerkter Pfad ginge am Umzug vorbei
    /// und legte neben dem vollen alten Tresor einen leeren neuen an.
    Profil(PathBuf),
}

/// Ein Tresor in einem Ordner.
pub struct DateiTresor {
    ort: Ort,
    /// `Some(text)`, wenn der Tresor nicht lesbar war. Dann wird **nichts**
    /// geschrieben und kein neuer Schlüssel erzeugt, bis der User „Neu
    /// beginnen“ wählt.
    kaputt: Mutex<Option<String>>,
    /// Ein Hinweis ohne Abbruch: der Tresor war nicht lesbar und liegt als
    /// `.unreadable-<time>` daneben, der Tresor läuft leer weiter. Das Fenster
    /// sagt „Anmeldungen neu nötig“.
    hinweis: Mutex<Option<String>>,
    /// Woher der Schlüssel kommt.
    herkunft: Herkunft,
    /// Der aufgelöste Hauptschlüssel (nur bei [`Herkunft::Haupt`]).
    haupt: Mutex<Option<Arc<Hauptschluessel>>>,
    /// Wie lange auf die Sperre gewartet wird ([`SPERRE_FRIST`]); für Tests
    /// kürzer.
    frist: Duration,
}

impl std::fmt::Debug for DateiTresor {
    /// Nie Werte, nur der Ordner.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DateiTresor")
            .field("ordner", &self.ordner())
            .field("herkunft", &self.herkunft)
            .finish_non_exhaustive()
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Huelle {
    version: u32,
    nonce: String,
    #[serde(alias = "daten")]
    data: String,
}

impl DateiTresor {
    /// Ein Tresor im Ordner `ordner` (wird bei Bedarf angelegt) mit
    /// `vault.key` – so arbeiten die Werkzeuge und die Tests.
    pub fn im_ordner(ordner: impl Into<PathBuf>) -> Self {
        Self::mit_frist(ordner, SPERRE_FRIST)
    }

    /// Ein Tresor mit eigener Frist für die Sperre – nur für Tests: dort soll
    /// ein absichtlich blockierter Tresor nicht zehn Sekunden kosten.
    pub fn mit_frist(ordner: impl Into<PathBuf>, frist: Duration) -> Self {
        Self {
            ort: Ort::Fest(ordner.into()),
            kaputt: Mutex::new(None),
            hinweis: Mutex::new(None),
            herkunft: Herkunft::Datei,
            haupt: Mutex::new(None),
            frist,
        }
    }

    /// Der Tresor des Clients in `<profil>/vault` (früher `tresor/`): der
    /// Schlüssel kommt aus dem Hauptschlüssel des Systems (Rückfall: Datei im
    /// Profil), nicht aus einer Datei neben den Daten.
    pub fn im_profil(profil: impl Into<PathBuf>) -> Self {
        let profil = profil.into();
        Self {
            ort: Ort::Profil(profil.clone()),
            kaputt: Mutex::new(None),
            hinweis: Mutex::new(None),
            herkunft: Herkunft::Haupt(Some(profil)),
            haupt: Mutex::new(None),
            frist: SPERRE_FRIST,
        }
    }

    /// Der Schlüssel eines verteilten Werkzeugs: HKDF aus dem Hauptschlüssel.
    ///
    /// Nur im Betrieb; ein Tresor mit Dateischlüssel gibt keinen heraus (die
    /// Werkzeuge selbst kennen den Vertrag nicht).
    pub fn werkzeug_schluessel(&self, eintrag_id: &str) -> Option<[u8; 32]> {
        if !self.ist_haupt() {
            return None;
        }
        match self.haupt() {
            Ok(haupt) => Some(haupt.werkzeug(eintrag_id)),
            Err(fehler) => {
                tracing::warn!("Kein Hauptschlüssel für {eintrag_id}: {fehler:#}");
                None
            }
        }
    }

    /// Ein Tresor mit einem **vorgegebenen** Hauptschlüssel (Tests): der
    /// Schlüssel kommt aus dem übergebenen [`Hauptschluessel`], nicht aus
    /// einem Schlüsselbund und nicht aus dem Profil.
    pub fn mit_haupt(ordner: impl Into<PathBuf>, haupt: Arc<Hauptschluessel>) -> Self {
        Self {
            ort: Ort::Fest(ordner.into()),
            kaputt: Mutex::new(None),
            hinweis: Mutex::new(None),
            herkunft: Herkunft::Haupt(None),
            haupt: Mutex::new(Some(haupt)),
            frist: SPERRE_FRIST,
        }
    }

    /// Der Ordner des Tresors (aufgelöst: `vault/`, sonst `tresor/`).
    pub fn ordner(&self) -> PathBuf {
        match &self.ort {
            Ort::Fest(ordner) => ordner.clone(),
            Ort::Profil(profil) => crate::migration::tresor(profil),
        }
    }

    /// Eine Datei im Tresorordner (`vault.json`, `vault.key`, `vault.lock`) –
    /// aufgelöst, damit ein liegengebliebener alter Name weiter benutzt wird.
    fn datei(&self, neu: &str) -> PathBuf {
        crate::migration::pfad(&self.ordner(), neu)
    }

    /// Warum der Tresor nicht lesbar ist (für das Fenster).
    pub fn fehler(&self) -> Option<String> {
        self.kaputt
            .lock()
            .unwrap_or_else(|vergiftet| vergiftet.into_inner())
            .clone()
    }

    /// Ein Hinweis ohne Abbruch (für das Fenster): der Tresor war nicht
    /// lesbar, liegt beiseite, und es geht leer weiter. Enthält nie einen Wert.
    pub fn hinweis(&self) -> Option<String> {
        self.hinweis
            .lock()
            .unwrap_or_else(|vergiftet| vergiftet.into_inner())
            .clone()
    }

    /// Woher der Schlüssel kommt (`None` bei einem Tresor mit Dateischlüssel:
    /// dort liegt der Schlüssel neben den Daten, wie bei den Werkzeugen).
    ///
    /// Holt den Hauptschlüssel, wenn er noch nicht geholt ist – das Fenster
    /// zeigt die Zeile damit vom ersten Bild an richtig.
    pub fn lage(&self) -> Option<crate::schluesselspeicher::Lage> {
        if !self.ist_haupt() {
            return None;
        }
        match self.haupt() {
            Ok(haupt) => Some(haupt.lage()),
            Err(fehler) => {
                tracing::warn!("Hauptschlüssel nicht verfügbar: {fehler:#}");
                None
            }
        }
    }

    /// „Neu beginnen“: erst jetzt werden die alten Dateien beiseitegelegt
    /// (`<name>.broken-<time>`), nie überschrieben oder gelöscht. Ist der
    /// Tresor lesbar, geschieht nichts.
    pub fn neu_beginnen(&self) -> anyhow::Result<()> {
        let _sperre = self.sperren()?;
        let mut kaputt = self
            .kaputt
            .lock()
            .unwrap_or_else(|vergiftet| vergiftet.into_inner());
        if kaputt.is_none() {
            return Ok(());
        }
        // `vault.key` ist nur im Datei-Modus der Schlüssel des
        // Tresors. Im Betrieb ist er der **Hauptschlüssel** und bleibt stehen.
        let namen: &[&str] = if self.ist_haupt() {
            &["vault.json"]
        } else {
            &["vault.json", "vault.key"]
        };
        for name in namen {
            let pfad = self.datei(name);
            if pfad.exists() {
                let ziel = kaputt_pfad(&pfad);
                if ziel.exists() {
                    anyhow::bail!(
                        "{} gibt es schon – bitte gleich noch einmal",
                        ziel.display()
                    );
                }
                fs::rename(&pfad, &ziel)?;
            }
        }
        *kaputt = None;
        Ok(())
    }

    pub fn lesen(&self, schluessel: &str) -> anyhow::Result<Option<String>> {
        let _sperre = self.sperren()?;
        Ok(self.laden()?.get(schluessel).cloned())
    }

    /// Viele Schlüssel in **einem** Zugriff: eine Sperre, eine Entschlüsselung.
    pub fn werte_laden(&self, schluessel: &[String]) -> anyhow::Result<BTreeMap<String, String>> {
        let _sperre = self.sperren()?;
        let werte = self.laden()?;
        Ok(schluessel
            .iter()
            .filter_map(|name| werte.get(name).map(|wert| (name.clone(), wert.clone())))
            .collect())
    }

    pub fn schreiben(&self, schluessel: &str, wert: &str) -> anyhow::Result<()> {
        let _sperre = self.sperren()?;
        let mut werte = self.laden()?;
        werte.insert(schluessel.to_string(), wert.to_string());
        self.speichern(&werte)
    }

    pub fn loeschen(&self, schluessel: &str) -> anyhow::Result<()> {
        let _sperre = self.sperren()?;
        let mut werte = self.laden()?;
        if werte.remove(schluessel).is_some() {
            self.speichern(&werte)?;
        }
        Ok(())
    }

    // ------------------------------------------------------------ innen

    fn ordner_anlegen(&self) -> anyhow::Result<()> {
        crate::rechte::ordner_anlegen(&self.ordner())?;
        Ok(())
    }

    /// Die Sperre des Tresors, solange der Wert lebt: erst im Prozess, dann
    /// über alle Prozesse (`vault.lock`).
    ///
    /// Mit Frist: hängt ein anderer Prozess, gibt der Aufruf auf, statt zu
    /// warten, bis das Programm beendet wird. Die Wartezeit selbst ist fair,
    /// weil die Versuche gestreut sind: ohne Streuung wachen alle Wartenden im
    /// Gleichtakt auf, einer gewinnt und die übrigen verlieren wieder – unter
    /// Last kam so ein Faden nie an die Reihe und der Tresor meldete
    /// „gerade gesperrt“.
    fn sperren(&self) -> anyhow::Result<Sperre> {
        self.ordner_anlegen()?;
        let ordner = self.ordner();
        let prozess = prozesssperre(&ordner);
        let prozess = prozess
            .lock()
            .unwrap_or_else(|vergiftet| vergiftet.into_inner());

        let pfad = crate::migration::pfad(&ordner, crate::migration::VAULT_LOCK);
        let datei = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&pfad)?;
        // Auch die Sperrdatei gehört nur dem Benutzer (0644 wäre zu offen).
        crate::rechte::datei_schuetzen(&pfad);

        let beginn = Instant::now();
        let mut abstand = SPERRE_ABSTAND_MIN;
        loop {
            match datei.try_lock() {
                Ok(()) => {
                    return Ok(Sperre {
                        _datei: datei,
                        _prozess: prozess,
                    })
                }
                Err(std::fs::TryLockError::WouldBlock) => {}
                Err(fehler) => return Err(fehler.into()),
            }
            let rest = self.frist.saturating_sub(beginn.elapsed());
            if rest.is_zero() {
                anyhow::bail!("Der Tresor ist gerade gesperrt – bitte gleich noch einmal");
            }
            let streuung = abstand.mul_f64(rand::rng().random::<f64>());
            std::thread::sleep((abstand + streuung).min(rest));
            abstand = (abstand * 2).min(SPERRE_ABSTAND_MAX);
        }
    }

    /// Der Zustand des Tresors, wenn er nicht lesbar ist. `Ok(())` heißt:
    /// alles in Ordnung.
    fn pruefen(&self) -> anyhow::Result<()> {
        match self
            .kaputt
            .lock()
            .unwrap_or_else(|vergiftet| vergiftet.into_inner())
            .clone()
        {
            Some(text) => anyhow::bail!(text),
            None => Ok(()),
        }
    }

    /// Den Tresor als unlesbar kennzeichnen. Die Dateien bleiben **unberührt**:
    /// wer den Schlüssel oder eine Sicherung zurückspielt, kann nach einem
    /// Neustart weiterarbeiten, und ein Neustart beginnt nie still von vorn.
    fn kaputt(&self, text: impl Into<String>) -> anyhow::Error {
        let text = text.into();
        tracing::warn!("Tresor nicht lesbar: {text}");
        *self
            .kaputt
            .lock()
            .unwrap_or_else(|vergiftet| vergiftet.into_inner()) = Some(text.clone());
        anyhow::anyhow!("{text} – Datei zurückspielen und neu starten oder „Neu beginnen“ wählen")
    }

    /// Liegt der Schlüssel im Systemspeicher (Betrieb) statt daneben?
    fn ist_haupt(&self) -> bool {
        matches!(self.herkunft, Herkunft::Haupt(_))
    }

    /// Der Hauptschlüssel, beim ersten Zugriff geholt.
    ///
    /// Er wird gemerkt: der Schlüsselbund wird je Lauf genau einmal gefragt,
    /// nicht je Wert.
    fn haupt(&self) -> anyhow::Result<Arc<Hauptschluessel>> {
        if let Some(haupt) = self
            .haupt
            .lock()
            .unwrap_or_else(|vergiftet| vergiftet.into_inner())
            .as_ref()
        {
            return Ok(haupt.clone());
        }
        let profil = match &self.herkunft {
            Herkunft::Haupt(Some(profil)) => profil.clone(),
            // Ohne Profil gibt es nichts zu holen: der Schlüssel wurde
            // eingesetzt (`mit_haupt`) – dann ist er oben schon da.
            _ => anyhow::bail!("Der Hauptschlüssel ist nicht gesetzt"),
        };
        let haupt = Arc::new(crate::schluesselspeicher::oeffnen(&profil)?);
        *self
            .haupt
            .lock()
            .unwrap_or_else(|vergiftet| vergiftet.into_inner()) = Some(haupt.clone());
        Ok(haupt)
    }

    /// Der Schlüssel des Tresors: HKDF aus dem Hauptschlüssel (Betrieb) oder
    /// `vault.key` (Werkzeuge, Entwicklung, Tests).
    fn schluessel(&self) -> anyhow::Result<[u8; 32]> {
        self.pruefen()?;
        if self.ist_haupt() {
            return Ok(self.haupt()?.client_tresor());
        }
        self.dateischluessel()
    }

    /// Der alte Schlüssel aus der Datei neben den Daten.
    fn dateischluessel(&self) -> anyhow::Result<[u8; 32]> {
        let pfad = self.datei(crate::migration::VAULT_KEY);
        match fs::read(&pfad) {
            Ok(bytes) => bytes
                .try_into()
                .map_err(|_| self.kaputt(format!("{} ist beschädigt", pfad.display()))),
            Err(fehler) if fehler.kind() == std::io::ErrorKind::NotFound => {
                // Ein Tresor **ohne** Schlüssel wird nie stillschweigend mit
                // einem neuen Schlüssel überschrieben: die Werte wären sonst
                // endgültig verloren, ohne dass es jemand merkt.
                if self.datei(crate::migration::VAULT_DATA).exists() {
                    return Err(self.kaputt("Der Schlüssel des Tresors fehlt"));
                }
                let mut neu = [0u8; 32];
                rand::rng().fill_bytes(&mut neu);
                schreiben_atomar(&pfad, &neu)?;
                Ok(neu)
            }
            Err(fehler) => Err(fehler.into()),
        }
    }

    fn laden(&self) -> anyhow::Result<BTreeMap<String, String>> {
        self.pruefen()?;
        let pfad = self.datei(crate::migration::VAULT_DATA);
        let text = match fs::read_to_string(&pfad) {
            Ok(text) => text,
            Err(fehler) if fehler.kind() == std::io::ErrorKind::NotFound => {
                return Ok(BTreeMap::new())
            }
            Err(fehler) => return Err(fehler.into()),
        };
        let schluessel = self.schluessel()?;
        match oeffnen_mit(&text, &schluessel) {
            Ok(werte) => Ok(werte),
            // Im Betrieb heißt „passt nicht“: vielleicht der alte
            // Dateischlüssel. Dann wird einmal umgezogen; sonst ist die Datei
            // beiseitezulegen und es geht leer weiter.
            Err(_) if self.ist_haupt() => {
                if let Some(alt) = self.alten_schluessel_lesen() {
                    if let Ok(werte) = oeffnen_mit(&text, &alt) {
                        match self.umziehen(&werte, &alt, &pfad) {
                            Ok(()) => {
                                tracing::info!(
                                    "Tresor auf den Hauptschlüssel umgezogen ({} Werte)",
                                    werte.len()
                                );
                                return Ok(werte);
                            }
                            Err(fehler) => return Err(fehler),
                        }
                    }
                }
                self.beiseitelegen(&pfad)
            }
            Err(Oeffnen::Beschaedigt) => {
                Err(self.kaputt(format!("{} ist beschädigt", pfad.display())))
            }
            Err(Oeffnen::FalscherSchluessel) => Err(self.kaputt(format!(
                "{} lässt sich nicht entschlüsseln (passt vault.key?)",
                pfad.display()
            ))),
        }
    }

    /// Den alten Schlüssel neben den Daten lesen, wenn es ihn gibt.
    fn alten_schluessel_lesen(&self) -> Option<[u8; 32]> {
        let bytes = fs::read(self.datei(crate::migration::VAULT_KEY)).ok()?;
        bytes.try_into().ok()
    }

    /// Einmaliger Umzug von `vault.key` auf den Hauptschlüssel.
    ///
    /// Mit dem alten Schlüssel lesen (das ist schon geschehen), mit dem neuen
    /// schreiben, zurücklesen und vergleichen – **erst dann** verschwindet die
    /// alte Datei. Schlägt etwas fehl, wird der alte Stand mit dem alten
    /// Schlüssel zurückgeschrieben: es bleibt, wie es war, und der Fehler wird
    /// gemeldet.
    fn umziehen(
        &self,
        werte: &BTreeMap<String, String>,
        alt: &[u8; 32],
        pfad: &Path,
    ) -> anyhow::Result<()> {
        let neu = self.schluessel()?;
        if let Err(fehler) = self.speichern_mit(werte, &neu) {
            let _ = self.speichern_mit(werte, alt);
            tracing::warn!("Umzug des Tresors fehlgeschlagen: {fehler:#}");
            return Err(fehler);
        }
        let zurueck = fs::read_to_string(pfad)
            .ok()
            .and_then(|text| oeffnen_mit(&text, &neu).ok());
        if zurueck.as_ref() != Some(werte) {
            let _ = self.speichern_mit(werte, alt);
            tracing::warn!("Umzug des Tresors nicht bestätigt – der alte Stand bleibt");
            anyhow::bail!("Der Umzug des Tresors ließ sich nicht bestätigen");
        }
        // Erst jetzt: liegt der Hauptschlüssel im Systemspeicher, braucht es
        // die Datei daneben nicht mehr. Ist er selbst die Datei (Rückfall),
        // bleibt sie – sie **ist** dann der Hauptschlüssel.
        let system = self
            .haupt
            .lock()
            .unwrap_or_else(|vergiftet| vergiftet.into_inner())
            .as_ref()
            .is_some_and(|haupt| haupt.art() == Speicherart::System);
        if system {
            let datei = self.datei(crate::migration::VAULT_KEY);
            match fs::remove_file(&datei) {
                Ok(()) => tracing::info!("alter Dateischlüssel des Tresors entfernt"),
                Err(fehler) if fehler.kind() == std::io::ErrorKind::NotFound => {}
                Err(fehler) => {
                    tracing::warn!("{} ließ sich nicht entfernen: {fehler}", datei.display())
                }
            }
        }
        Ok(())
    }

    /// Die Datei ist nicht lesbar: beiseitelegen (nie löschen), leer
    /// weiterlaufen und den Hinweis für das Fenster setzen.
    ///
    /// Lässt sich die Datei nicht beiseitelegen, wird **nichts** geschrieben
    /// (sonst ginge der alte Stand verloren) – dann gilt der Tresor als
    /// kaputt und das Fenster bietet „Neu beginnen“ an.
    fn beiseitelegen(&self, pfad: &Path) -> anyhow::Result<BTreeMap<String, String>> {
        let ziel = unlesbar_pfad(pfad);
        let name = ziel
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        match fs::rename(pfad, &ziel) {
            Ok(()) => {
                let text = format!(
                    "Der Tresor war nicht lesbar und liegt als {name} daneben –                      Anmeldungen sind neu nötig"
                );
                tracing::warn!("{text}");
                *self
                    .hinweis
                    .lock()
                    .unwrap_or_else(|vergiftet| vergiftet.into_inner()) = Some(text);
                Ok(BTreeMap::new())
            }
            Err(fehler) => Err(self.kaputt(format!(
                "{} ist nicht lesbar und ließ sich nicht beiseitelegen: {fehler}",
                pfad.display()
            ))),
        }
    }

    fn speichern(&self, werte: &BTreeMap<String, String>) -> anyhow::Result<()> {
        let schluessel = self.schluessel()?;
        self.speichern_mit(werte, &schluessel)
    }

    fn speichern_mit(
        &self,
        werte: &BTreeMap<String, String>,
        schluessel: &[u8; 32],
    ) -> anyhow::Result<()> {
        let mut nonce = [0u8; 24];
        rand::rng().fill_bytes(&mut nonce);
        let klar = serde_json::to_vec(werte)?;
        let daten = XChaCha20Poly1305::new(Key::from_slice(schluessel))
            .encrypt(XNonce::from_slice(&nonce), klar.as_ref())
            .map_err(|_| anyhow::anyhow!("Verschlüsseln fehlgeschlagen"))?;
        let huelle = Huelle {
            version: 1,
            nonce: B64.encode(nonce),
            data: B64.encode(daten),
        };
        schreiben_atomar(
            &self.datei(crate::migration::VAULT_DATA),
            serde_json::to_string(&huelle)?.as_bytes(),
        )
    }
}

/// Warum sich eine Hülle nicht öffnen ließ.
#[derive(Debug)]
enum Oeffnen {
    /// Kein gültiges JSON, falsche Nonce, kein JSON im Klartext.
    Beschaedigt,
    /// Die Entschlüsselung ist gescheitert: der Schlüssel passt nicht.
    FalscherSchluessel,
}

/// Eine Hülle mit einem Schlüssel öffnen.
fn oeffnen_mit(text: &str, schluessel: &[u8; 32]) -> Result<BTreeMap<String, String>, Oeffnen> {
    let huelle: Huelle = serde_json::from_str(text).map_err(|_| Oeffnen::Beschaedigt)?;
    let nonce = B64
        .decode(&huelle.nonce)
        .ok()
        .filter(|nonce| nonce.len() == 24)
        .ok_or(Oeffnen::Beschaedigt)?;
    let daten = B64.decode(&huelle.data).map_err(|_| Oeffnen::Beschaedigt)?;
    let klar = XChaCha20Poly1305::new(Key::from_slice(schluessel))
        .decrypt(XNonce::from_slice(&nonce), daten.as_ref())
        .map_err(|_| Oeffnen::FalscherSchluessel)?;
    serde_json::from_slice(&klar).map_err(|_| Oeffnen::Beschaedigt)
}

/// Die Sperre für einen Ordner im eigenen Prozess (siehe
/// [`PROZESSSPERREN`]).
///
/// Der Schlüssel ist der echte Ordner, damit zwei Schreibweisen desselben
/// Pfades (etwa mit `..` darin) in derselben Reihe stehen. Gibt es den Ordner
/// noch nicht, gilt der Pfad, wie er dasteht – er wird gleich angelegt, und
/// dann stimmen beide.
fn prozesssperre(ordner: &Path) -> &'static Mutex<()> {
    let schluessel = ordner
        .canonicalize()
        .unwrap_or_else(|_| ordner.to_path_buf());
    let mut karte = PROZESSSPERREN
        .lock()
        .unwrap_or_else(|vergiftet| vergiftet.into_inner());
    karte
        .entry(schluessel)
        .or_insert_with(|| Box::leak(Box::new(Mutex::new(()))))
}

/// Der Name, unter dem ein kaputter Tresor liegen bleibt:
/// `vault.json.broken-20260102T030405Z`.
fn kaputt_pfad(pfad: &Path) -> PathBuf {
    let mut name = pfad.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".broken-{}", stempel()));
    pfad.with_file_name(name)
}

/// Der Name, unter dem ein nicht lesbarer Tresor im Betrieb liegen bleibt:
/// `vault.json.unreadable-20260102T030405Z`.
fn unlesbar_pfad(pfad: &Path) -> PathBuf {
    let mut name = pfad.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".unreadable-{}", stempel()));
    pfad.with_file_name(name)
}

/// Ein Zeitstempel für Dateinamen, ohne Uhr: `20260102T030405Z`.
fn stempel() -> String {
    let sekunden = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|dauer| dauer.as_secs())
        .unwrap_or_default();
    let tage = i64::try_from(sekunden / 86_400).unwrap_or_default();
    let rest = sekunden % 86_400;
    let (jahr, monat, tag) = zivil(tage);
    format!(
        "{jahr:04}{monat:02}{tag:02}T{:02}{:02}{:02}Z",
        rest / 3600,
        (rest % 3600) / 60,
        rest % 60
    )
}

/// Tage seit 1970 → Jahr, Monat, Tag (Howard Hinnant).
fn zivil(tage: i64) -> (i64, u32, u32) {
    let z = tage + 719_468;
    let aera = z.div_euclid(146_097);
    let jahreszeit = z.rem_euclid(146_097);
    let jahr_des_zeitalters =
        (jahreszeit - jahreszeit / 1_460 + jahreszeit / 36_524 - jahreszeit / 146_096) / 365;
    let jahr = jahr_des_zeitalters + aera * 400;
    let tag_des_jahres = jahreszeit
        - (365 * jahr_des_zeitalters + jahr_des_zeitalters / 4 - jahr_des_zeitalters / 100);
    let monatsteil = (5 * tag_des_jahres + 2) / 153;
    let tag = u32::try_from(tag_des_jahres - (153 * monatsteil + 2) / 5 + 1).unwrap_or_default();
    let monat = u32::try_from(if monatsteil < 10 {
        monatsteil + 3
    } else {
        monatsteil - 9
    })
    .unwrap_or_default();
    (jahr + i64::from(monat <= 2), monat, tag)
}

/// Erst in eine temporäre Datei (0600), dann umbenennen – nie halb geschrieben.
///
/// Auch der Export der Einstellungen (Aufgabe 15) schreibt so: die Datei
/// gehört von Anfang an nur dem Benutzer. Die Umsetzung steht in
/// [`crate::rechte::schreiben_atomar`], damit es nur einen Weg gibt.
pub(crate) fn schreiben_atomar(pfad: &Path, inhalt: &[u8]) -> anyhow::Result<()> {
    crate::rechte::schreiben_atomar(pfad, inhalt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rundlauf_und_kein_klartext_auf_der_platte() {
        let ordner = tempfile::tempdir().unwrap();
        let tresor = DateiTresor::im_ordner(ordner.path().join("t"));
        assert_eq!(tresor.lesen("a").unwrap(), None);
        tresor.schreiben("a", "streng-geheim-4711").unwrap();
        tresor.schreiben("b", "zwei").unwrap();
        assert_eq!(
            tresor.lesen("a").unwrap().as_deref(),
            Some("streng-geheim-4711")
        );

        // Ein zweiter Tresor auf demselben Ordner (anderer Prozess) sieht es.
        let zweiter = DateiTresor::im_ordner(ordner.path().join("t"));
        assert_eq!(zweiter.lesen("b").unwrap().as_deref(), Some("zwei"));

        let roh = fs::read_to_string(ordner.path().join("t/vault.json")).unwrap();
        assert!(!roh.contains("streng-geheim"), "Klartext in der Datei");
        assert!(!roh.contains("\"a\""), "Schlüsselnamen im Klartext");

        tresor.loeschen("a").unwrap();
        assert_eq!(zweiter.lesen("a").unwrap(), None);
        tresor.loeschen("gibt-es-nicht").unwrap();
    }

    /// Der Tresor im Profil löst seinen Ordner bei **jedem** Zugriff auf: ein
    /// `tresor/` mit Inhalt gilt, ein leerer `vault/` daneben nicht – und ein
    /// späterer Umzug wird mitgemacht, statt einen leeren Tresor anzulegen.
    #[test]
    fn der_tresorordner_wird_bei_jedem_zugriff_aufgeloest() {
        let ordner = tempfile::tempdir().unwrap();
        let profil = ordner.path();
        fs::create_dir_all(profil.join("tresor")).unwrap();
        fs::write(profil.join("tresor/tresor.json"), "geheim").unwrap();
        let tresor = DateiTresor::im_profil(profil);
        assert_eq!(tresor.ordner(), profil.join("tresor"));

        // Ein leerer neuer Ordner daneben ändert nichts.
        fs::create_dir_all(profil.join("vault")).unwrap();
        fs::write(profil.join("vault/vault.json"), "").unwrap();
        assert_eq!(tresor.ordner(), profil.join("tresor"));

        // Nach dem Umzug gilt der neue Name – ohne dass jemand den Pfad
        // nachziehen musste.
        fs::remove_dir_all(profil.join("vault")).unwrap();
        fs::rename(profil.join("tresor"), profil.join("vault")).unwrap();
        assert_eq!(tresor.ordner(), profil.join("vault"));
    }

    #[cfg(unix)]
    #[test]
    fn nur_der_benutzer_darf_lesen() {
        use std::os::unix::fs::PermissionsExt;
        let ordner = tempfile::tempdir().unwrap();
        let tresor = DateiTresor::im_ordner(ordner.path().join("t"));
        tresor.schreiben("a", "x").unwrap();
        for (datei, soll) in [("", 0o700), ("vault.json", 0o600), ("vault.key", 0o600)] {
            let modus = fs::metadata(ordner.path().join("t").join(datei))
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(modus, soll, "{datei}");
        }
    }

    #[test]
    fn ein_falscher_schluessel_wird_gemeldet_ohne_inhalt() {
        let ordner = tempfile::tempdir().unwrap();
        let tresor = DateiTresor::im_ordner(ordner.path());
        tresor.schreiben("a", "streng-geheim-4711").unwrap();
        fs::write(ordner.path().join("vault.key"), [7u8; 32]).unwrap();
        let fehler = tresor.lesen("a").unwrap_err().to_string();
        assert!(fehler.contains("entschlüsseln"), "{fehler}");
        assert!(!fehler.contains("streng-geheim"));
    }

    #[test]
    fn gleichzeitige_schreiber_verlieren_nichts() {
        let ordner = tempfile::tempdir().unwrap();
        let pfad = ordner.path().to_path_buf();
        let faeden: Vec<_> = (0..8)
            .map(|nummer| {
                let pfad = pfad.clone();
                std::thread::spawn(move || {
                    let tresor = DateiTresor::im_ordner(pfad);
                    for runde in 0..10 {
                        tresor
                            .schreiben(&format!("{nummer}-{runde}"), "x")
                            .expect("kein Schreibvorgang geht verloren");
                    }
                })
            })
            .collect();
        for faden in faeden {
            faden.join().unwrap();
        }
        let tresor = DateiTresor::im_ordner(pfad);
        for nummer in 0..8 {
            for runde in 0..10 {
                assert!(tresor
                    .lesen(&format!("{nummer}-{runde}"))
                    .unwrap()
                    .is_some());
            }
        }
    }

    // ---------------------------------------------------------- Paket 3

    /// Fehlt der Schlüssel, obwohl ein Tresor da ist, wird **kein** neuer
    /// erzeugt: die Werte wären sonst endgültig verloren. Die alten Dateien
    /// bleiben als `.broken-<time>` liegen.
    #[test]
    fn ein_fehler_der_schluessel_erzeugt_keinen_neuen() {
        let ordner = tempfile::tempdir().unwrap();
        let tresor = DateiTresor::im_ordner(ordner.path());
        tresor.schreiben("a", "streng-geheim-4711").unwrap();
        fs::remove_file(ordner.path().join("vault.key")).unwrap();

        let fehler = tresor.lesen("a").unwrap_err().to_string();
        assert!(fehler.contains("Schlüssel"), "{fehler}");
        assert!(
            !ordner.path().join("vault.key").exists(),
            "kein neuer Schlüssel"
        );
        // Nichts verschoben: den Schlüssel zurückzuspielen genügt.
        assert!(ordner.path().join("vault.json").exists());
        assert!(tresor.schreiben("b", "x").is_err(), "nichts überschrieben");
    }

    /// Auch ein **neuer** Prozess beginnt nicht still von vorn, und mit dem
    /// zurückgespielten Schlüssel ist alles wieder da.
    #[test]
    fn ein_neustart_beginnt_nicht_von_vorn_und_der_schluessel_hilft() {
        let ordner = tempfile::tempdir().unwrap();
        let schluessel = ordner.path().join("vault.key");
        DateiTresor::im_ordner(ordner.path())
            .schreiben("a", "streng-geheim-4711")
            .unwrap();
        let gesichert = fs::read(&schluessel).unwrap();
        fs::remove_file(&schluessel).unwrap();
        assert!(DateiTresor::im_ordner(ordner.path()).lesen("a").is_err());
        let neu = DateiTresor::im_ordner(ordner.path());
        assert!(neu.lesen("a").is_err());
        assert!(neu.schreiben("b", "x").is_err());
        fs::write(&schluessel, gesichert).unwrap();
        assert_eq!(
            DateiTresor::im_ordner(ordner.path())
                .lesen("a")
                .unwrap()
                .as_deref(),
            Some("streng-geheim-4711")
        );
    }

    /// „Neu beginnen“ ohne Fehler fasst nichts an.
    #[test]
    fn neu_beginnen_ohne_fehler_laesst_alles_stehen() {
        let ordner = tempfile::tempdir().unwrap();
        let tresor = DateiTresor::im_ordner(ordner.path());
        tresor.schreiben("a", "x").unwrap();
        tresor.neu_beginnen().unwrap();
        assert_eq!(tresor.lesen("a").unwrap().as_deref(), Some("x"));
    }

    /// Ein kaputter Tresor verhindert den Start nicht: der Fehler steht im
    /// Zustand, nichts wird überschrieben, und erst „Neu beginnen“ schreibt
    /// wieder.
    #[test]
    fn ein_kaputter_tresor_meldet_sich_und_wartet_auf_neu_beginnen() {
        let ordner = tempfile::tempdir().unwrap();
        let tresor = DateiTresor::im_ordner(ordner.path());
        tresor.schreiben("a", "streng-geheim-4711").unwrap();
        fs::write(ordner.path().join("vault.json"), "kein json").unwrap();

        assert!(tresor.lesen("a").is_err(), "nicht lesbar");
        let fehler = tresor.fehler().expect("der Zustand kennt den Fehler");
        assert!(fehler.contains("beschädigt"), "{fehler}");
        assert!(
            tresor.schreiben("b", "x").is_err(),
            "ohne „Neu beginnen“ wird nichts geschrieben"
        );
        assert_eq!(
            fs::read_to_string(ordner.path().join("vault.json")).unwrap(),
            "kein json",
            "vor „Neu beginnen“ bleibt alles, wie es ist"
        );

        // „Neu beginnen“ räumt den Zustand weg; danach geht es weiter.
        tresor.neu_beginnen().unwrap();
        assert_eq!(tresor.fehler(), None);
        // Die kaputte Datei liegt vollständig daneben.
        let kaputt: Vec<_> = fs::read_dir(ordner.path())
            .unwrap()
            .flatten()
            .map(|eintrag| eintrag.file_name().to_string_lossy().to_string())
            .filter(|name| name.starts_with("vault.json.broken-"))
            .collect();
        assert_eq!(kaputt.len(), 1, "{kaputt:?}");
        assert_eq!(
            fs::read_to_string(ordner.path().join(&kaputt[0])).unwrap(),
            "kein json",
            "nichts wird überschrieben"
        );
        tresor.schreiben("c", "neu").unwrap();
        assert_eq!(tresor.lesen("c").unwrap().as_deref(), Some("neu"));
        assert_eq!(tresor.lesen("a").unwrap(), None, "der alte Wert ist weg");
    }

    /// Ein Abgleich liest den Tresor **einmal** – `werte_laden` liefert alle
    /// gesuchten Schlüssel in einem Zugriff.
    #[test]
    fn viele_werte_kommen_in_einem_zugriff() {
        let ordner = tempfile::tempdir().unwrap();
        let tresor = DateiTresor::im_ordner(ordner.path());
        tresor.schreiben("wert/a/rot", "eins").unwrap();
        tresor.schreiben("wert/a/blau", "zwei").unwrap();
        let gesucht = vec![
            "wert/a/rot".to_string(),
            "wert/a/blau".to_string(),
            "wert/a/gruen".to_string(),
        ];
        let werte = tresor.werte_laden(&gesucht).unwrap();
        assert_eq!(werte.len(), 2);
        assert_eq!(werte["wert/a/rot"], "eins");
        assert_eq!(werte["wert/a/blau"], "zwei");
    }

    /// Die Sperre hat eine Frist: hängt ein anderer Schreiber, gibt der Aufruf
    /// auf, statt den Kern zu blockieren. Hier mit einer kurzen Frist, damit
    /// der Test nicht zehn Sekunden kostet.
    #[test]
    fn die_sperre_hat_eine_frist() {
        let ordner = tempfile::tempdir().unwrap();
        let frist = Duration::from_millis(200);
        let tresor = DateiTresor::mit_frist(ordner.path(), frist);
        tresor.schreiben("a", "x").unwrap();
        // Ein anderer Prozess (hier ein Faden mit eigenem Deskriptor) hält die
        // Sperre.
        let pfad = ordner.path().join("vault.lock");
        let halter = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&pfad)
            .unwrap();
        halter.lock().unwrap();
        let beginn = std::time::Instant::now();
        let fehler = tresor.lesen("a").unwrap_err().to_string();
        assert!(fehler.contains("gesperrt"), "{fehler}");
        assert!(
            beginn.elapsed() >= frist,
            "es wurde gewartet, aber nicht ewig: {:?}",
            beginn.elapsed()
        );
        assert!(
            beginn.elapsed() < frist * 5,
            "die Frist gilt: {:?}",
            beginn.elapsed()
        );
        halter.unlock().unwrap();
        assert_eq!(tresor.lesen("a").unwrap().as_deref(), Some("x"));
    }

    // ------------------------------------------------- Hauptschlüssel (Betrieb)

    /// Ein Tresor wie im Betrieb: der Schlüssel kommt aus dem Systemspeicher.
    fn betrieb(profil: &Path, speicher: Arc<crate::schluesselspeicher::Speicher>) -> DateiTresor {
        let haupt =
            crate::schluesselspeicher::oeffnen_mit(profil, Some(speicher)).expect("Hauptschlüssel");
        DateiTresor::mit_haupt(profil.join("vault"), Arc::new(haupt))
    }

    /// Der Umzug: die Werte bleiben, der alte Dateischlüssel verschwindet, und
    /// danach liest und schreibt der Tresor mit dem Hauptschlüssel.
    #[test]
    fn der_tresor_zieht_auf_den_hauptschluessel_um() {
        let ordner = tempfile::tempdir().unwrap();
        let profil = ordner.path().join("profil");
        std::fs::create_dir_all(&profil).unwrap();

        // Der alte Stand: Dateischlüssel neben den Daten (so schrieben es die
        // Werkzeuge und die früheren Client-Fassungen).
        let alt = DateiTresor::im_ordner(profil.join("vault"));
        alt.schreiben("geraet-token", "streng-geheim-4711").unwrap();
        alt.schreiben("wert/a", "zwei").unwrap();
        let alter_schluessel = profil.join("vault/vault.key");
        assert!(alter_schluessel.is_file(), "der alte Schlüssel liegt da");

        // Der neue Stand: Hauptschlüssel im Systemspeicher (Attrappe).
        let speicher = Arc::new(crate::schluesselspeicher::Speicher::neu());
        let neu = betrieb(&profil, speicher.clone());
        assert_eq!(neu.lage().map(|lage| lage.art), Some(Speicherart::System));
        assert_eq!(
            neu.lesen("geraet-token").unwrap().as_deref(),
            Some("streng-geheim-4711"),
            "die Werte bleiben"
        );
        assert_eq!(neu.lesen("wert/a").unwrap().as_deref(), Some("zwei"));
        assert!(
            !alter_schluessel.exists(),
            "der alte Dateischlüssel ist weg – der Hauptschlüssel liegt nicht daneben"
        );

        // Ein zweiter Start liest denselben Stand (kein erneuter Umzug).
        let nochmal = betrieb(&profil, speicher);
        assert_eq!(
            nochmal.lesen("geraet-token").unwrap().as_deref(),
            Some("streng-geheim-4711")
        );
        // Und Schreiben geht weiter.
        nochmal.schreiben("geraet-token", "neu").unwrap();
        assert_eq!(
            nochmal.lesen("geraet-token").unwrap().as_deref(),
            Some("neu")
        );
    }

    /// Ein kaputter Tresor im Betrieb: beiseitelegen (nie löschen), leer
    /// weiterlaufen, Hinweis für das Fenster. Kein „Neu beginnen“ nötig.
    #[test]
    fn ein_kaputter_tresor_wird_beiseitegelegt_und_bleibt_erhalten() {
        let ordner = tempfile::tempdir().unwrap();
        let profil = ordner.path().join("profil");
        std::fs::create_dir_all(profil.join("vault")).unwrap();
        std::fs::write(profil.join("vault/vault.json"), "kein json").unwrap();

        let tresor = betrieb(
            &profil,
            Arc::new(crate::schluesselspeicher::Speicher::neu()),
        );
        assert_eq!(tresor.lesen("a").unwrap(), None, "leer weiter");
        assert_eq!(tresor.fehler(), None, "kein „Neu beginnen“ nötig");
        let hinweis = tresor.hinweis().expect("Hinweis für das Fenster");
        assert!(hinweis.contains("Anmeldungen"), "{hinweis}");
        assert!(hinweis.contains("unreadable"), "{hinweis}");

        // Die alte Datei liegt vollständig daneben und wurde nicht gelöscht.
        let beiseite: Vec<String> = fs::read_dir(profil.join("vault"))
            .unwrap()
            .flatten()
            .map(|eintrag| eintrag.file_name().to_string_lossy().to_string())
            .filter(|name| name.starts_with("vault.json.unreadable-"))
            .collect();
        assert_eq!(beiseite.len(), 1, "{beiseite:?}");
        assert_eq!(
            fs::read_to_string(profil.join("vault").join(&beiseite[0])).unwrap(),
            "kein json"
        );

        // Danach lässt sich wieder schreiben (neue Anmeldung).
        tresor.schreiben("a", "neu").unwrap();
        assert_eq!(tresor.lesen("a").unwrap().as_deref(), Some("neu"));
    }

    /// Passt der Hauptschlüssel nicht (etwa ein neuer Schlüsselbund), wird die
    /// Datei beiseitegelegt – nie gelöscht, nie ein Absturz.
    #[test]
    fn ein_fremder_hauptschluessel_legt_die_datei_beiseite() {
        let ordner = tempfile::tempdir().unwrap();
        let profil = ordner.path().join("profil");
        std::fs::create_dir_all(&profil).unwrap();
        std::fs::write(profil.join("vault").join("vault.json"), "").ok();

        // Mit Schlüssel A schreiben …
        let a = betrieb(
            &profil,
            Arc::new(crate::schluesselspeicher::Speicher::mit_geheim([1u8; 32])),
        );
        fs::create_dir_all(profil.join("vault")).unwrap();
        a.schreiben("wert", "geheim-4711").unwrap();

        // … mit Schlüssel B lesen: unlesbar, also beiseite und leer weiter.
        let b = betrieb(
            &profil,
            Arc::new(crate::schluesselspeicher::Speicher::mit_geheim([2u8; 32])),
        );
        assert_eq!(b.lesen("wert").unwrap(), None);
        assert!(b.hinweis().is_some(), "der Hinweis steht für das Fenster");
        let beiseite = fs::read_dir(profil.join("vault"))
            .unwrap()
            .flatten()
            .any(|eintrag| {
                eintrag
                    .file_name()
                    .to_string_lossy()
                    .starts_with("vault.json.unreadable-")
            });
        assert!(beiseite, "die alte Datei bleibt liegen");
    }

    /// Liegt der Hauptschlüssel selbst in der Datei (Rückfall ohne
    /// Schlüsselbund), bleibt sie stehen – sie **ist** der Hauptschlüssel.
    #[test]
    fn im_rueckfall_bleibt_die_datei_der_hauptschluessel() {
        let ordner = tempfile::tempdir().unwrap();
        let profil = ordner.path().join("profil");
        std::fs::create_dir_all(&profil).unwrap();
        // Alter Stand mit Dateischlüssel.
        DateiTresor::im_ordner(profil.join("vault"))
            .schreiben("geraet-token", "geheim-4711")
            .unwrap();
        let schluessel = profil.join("vault/vault.key");

        // Kein Systemspeicher: der Hauptschlüssel **ist** die Datei.
        let haupt = crate::schluesselspeicher::oeffnen_mit(
            &profil,
            Some(Arc::new(
                crate::schluesselspeicher::Speicher::nicht_verfuegbar(),
            )),
        )
        .expect("Rückfall");
        assert_eq!(haupt.art(), Speicherart::Datei);
        let tresor = DateiTresor::mit_haupt(profil.join("vault"), Arc::new(haupt));
        assert_eq!(
            tresor.lesen("geraet-token").unwrap().as_deref(),
            Some("geheim-4711")
        );
        assert!(
            schluessel.is_file(),
            "im Rückfall bleibt die Datei: sie ist der Hauptschlüssel"
        );
        assert_eq!(tresor.lage().map(|lage| lage.art), Some(Speicherart::Datei));
    }

    /// Ein Tresor mit Dateischlüssel (Werkzeuge, Entwicklung) meldet keine
    /// Schlüssellage und gibt keinen Werkzeugschlüssel heraus.
    #[test]
    fn ein_dateischluessel_tresor_kennt_keinen_hauptschluessel() {
        let ordner = tempfile::tempdir().unwrap();
        let tresor = DateiTresor::im_ordner(ordner.path());
        tresor.schreiben("a", "x").unwrap();
        assert_eq!(tresor.lage(), None);
        assert_eq!(tresor.werkzeug_schluessel("postfach"), None);
        assert_eq!(tresor.hinweis(), None);
    }

    /// Die Sperre ist fair: Fäden desselben Prozesses stellen sich an, statt
    /// sich um die Dateisperre zu prüfen. Unter Last kam vorher ein Faden nie
    /// an die Reihe und der Tresor meldete „gerade gesperrt“.
    #[test]
    fn viele_schreiber_kommen_alle_dran() {
        let ordner = tempfile::tempdir().unwrap();
        let pfad = ordner.path().to_path_buf();
        let faeden: Vec<_> = (0..16)
            .map(|nummer| {
                let pfad = pfad.clone();
                std::thread::spawn(move || {
                    let tresor = DateiTresor::mit_frist(pfad, Duration::from_millis(500));
                    for runde in 0..5 {
                        tresor.schreiben(&format!("{nummer}-{runde}"), "x").unwrap();
                    }
                })
            })
            .collect();
        for faden in faeden {
            faden.join().expect("kein Faden lief in die Frist");
        }
    }
}
