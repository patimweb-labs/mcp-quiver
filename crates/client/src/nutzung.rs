// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Anonyme Nutzungsstatistik (Aufgabe 41): zählen, behalten, einmal am Tag
//! senden.
//!
//! Der Betreiber soll sehen, **welche Werkzeuge gut genutzt werden und welche
//! nicht**. Mehr nicht: gezählt wird je Tag (UTC), Eintrag, Werkzeug und Agent;
//! gesendet werden Summen. Was **nie** entsteht:
//!
//! - keine Argumente, keine Antworten, keine Fehlertexte,
//! - keine Geräte-, Benutzer-, Host- oder Sitzungskennung (im Bericht steht
//!   nicht einmal die Adresse des Servers),
//! - kein einzelner Aufruf – nur die Zahl je Dauerklasse.
//!
//! Drei Regeln, die den Betrieb nicht stören dürfen:
//!
//! - **Zählen kostet nichts.** Es passiert im Arbeitsspeicher, hinter einer
//!   Sperre, in derselben Zeile wie das Protokoll. Ein Fehler beim Zählen darf
//!   einen Werkzeugaufruf nie scheitern lassen.
//! - **Schreiben selten.** `usage.json` wird von der Hintergrundaufgabe
//!   geschrieben (und nach jedem Versand), nicht bei jedem Aufruf.
//! - **Grob statt fein.** Gesendet werden nur **abgeschlossene** Tage, einmal
//!   am Tag, mit zufälligem Versatz. Aus dem Zeitpunkt des Berichts lässt sich
//!   deshalb kein Gerät zuordnen.
//!
//! Der Agent ist eine feste Aufzählung ([`quiver_protocol::AgentArt`]); die
//! Zuordnung aus dem `clientInfo` des MCP-Clients steht in
//! [`agent_aus_client_info`] – an genau einer Stelle, mit Tests.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use anyhow::Context;
use quiver_protocol::{
    dauer_klasse, AgentArt, NutzungBericht, NutzungZeile, NUTZUNG_DAUER_KLASSEN,
};
use serde::{Deserialize, Serialize};

/// Die Datei im Profilordner (Rechte wie `state.json`).
pub const DATEI: &str = "usage.json";
/// So viele Tage werden behalten (ältere werden verworfen).
pub const TAGE_MAX: usize = 8;
/// So lange wartet der Versand nach dem Start höchstens (zufälliger Versatz).
pub const VERSATZ_SEKUNDEN: u64 = 6 * 60 * 60;
/// So oft schreibt die Hintergrundaufgabe die Zähler und sieht nach, ob ein
/// Bericht fällig ist. Fünf Minuten: ein Absturz verliert höchstens diese
/// Spanne, und die Datei ist klein.
pub const TAKT: Duration = Duration::from_secs(5 * 60);
/// Die Fassung der Datei (für spätere Änderungen).
pub const FASSUNG: u32 = 1;

/// Was in `usage.json` steht.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Datei {
    /// Fassung des Formats; fehlt sie (alte Datei), gilt 1.
    #[serde(default = "eins")]
    pub version: u32,
    /// Je Tag die Zähler und – wenn ein Bericht unterwegs ist – seine Kennung.
    #[serde(default)]
    pub days: BTreeMap<String, TagDaten>,
}

fn eins() -> u32 {
    1
}

/// Die Zähler eines Tages und die Kennung seines Berichts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagDaten {
    /// Die Zeilen (Tag, Eintrag, Werkzeug, Agent) als Liste.
    #[serde(default)]
    pub rows: Vec<NutzungZeile>,
    /// Die Kennung des Berichts, sobald einer gebaut wurde. Ein erneuter
    /// Versand trägt **dieselbe** Kennung, damit der Server nicht doppelt
    /// zählt.
    #[serde(rename = "reportId", default, skip_serializing_if = "Option::is_none")]
    pub bericht_id: Option<String>,
}

/// Die Zähler im Arbeitsspeicher, mit der Datei dahinter.
#[derive(Debug)]
pub struct Nutzung {
    ordner: PathBuf,
    daten: Mutex<Datei>,
    /// Gibt es Änderungen, die noch nicht auf der Platte stehen?
    schmutzig: AtomicBool,
}

impl Nutzung {
    /// Die Zähler eines Profils; eine unlesbare Datei beginnt leer (und wird
    /// gemeldet) – sie hält den Start nicht auf.
    pub fn neu(profil: &Path) -> Self {
        let ordner = profil.to_path_buf();
        let daten = match std::fs::read_to_string(ordner.join(DATEI)) {
            Ok(text) => match serde_json::from_str::<Datei>(&text) {
                Ok(daten) => daten,
                Err(fehler) => {
                    tracing::warn!("{DATEI} ist nicht lesbar ({fehler}); die Zähler beginnen leer");
                    Datei::default()
                }
            },
            Err(fehler) if fehler.kind() == std::io::ErrorKind::NotFound => Datei::default(),
            Err(fehler) => {
                tracing::warn!("{DATEI} nicht lesbar: {fehler}; die Zähler beginnen leer");
                Datei::default()
            }
        };
        let nutzung = Self {
            ordner,
            daten: Mutex::new(Datei {
                version: FASSUNG,
                days: daten.days,
            }),
            schmutzig: AtomicBool::new(false),
        };
        nutzung.verwerfe_alte();
        nutzung
    }

    fn daten(&self) -> std::sync::MutexGuard<'_, Datei> {
        self.daten
            .lock()
            .unwrap_or_else(|vergiftet| vergiftet.into_inner())
    }

    /// Einen Aufruf zählen.
    ///
    /// `tag` ist der UTC-Tag des Aufrufs (`JJJJ-MM-TT`). Was nicht gezählt
    /// werden kann (kaputter Name), fällt weg – ein Fehler hier darf einen
    /// Werkzeugaufruf nie scheitern lassen.
    pub fn zaehlen(
        &self,
        tag: &str,
        eintrag: &str,
        werkzeug: &str,
        agent: AgentArt,
        dauer: Duration,
        fehler: bool,
    ) {
        let Some(werkzeug) = werkzeug_name(werkzeug) else {
            return;
        };
        let eintrag: String = eintrag
            .chars()
            .take(quiver_protocol::NUTZUNG_EINTRAG_MAX)
            .collect();
        if eintrag.trim().is_empty() {
            return;
        }
        let klasse = dauer_klasse(u64::try_from(dauer.as_millis()).unwrap_or(u64::MAX));
        {
            let mut daten = self.daten();
            let zeilen = &mut daten.days.entry(tag.to_string()).or_default().rows;
            let zeile = match zeilen.iter_mut().find(|zeile| {
                zeile.eintrag == eintrag && zeile.tool == werkzeug && zeile.agent == agent
            }) {
                Some(zeile) => zeile,
                None => {
                    zeilen.push(NutzungZeile {
                        eintrag: eintrag.clone(),
                        tool: werkzeug.clone(),
                        agent,
                        calls: 0,
                        errors: 0,
                        duration: [0; NUTZUNG_DAUER_KLASSEN],
                    });
                    zeilen.last_mut().expect("gerade angelegt")
                }
            };
            zeile.calls = zeile.calls.saturating_add(1);
            if fehler {
                zeile.errors = zeile.errors.saturating_add(1);
            }
            zeile.duration[klasse] = zeile.duration[klasse].saturating_add(1);
            // Höchstens [`TAGE_MAX`] Tage behalten: was älter ist, wird auch
            // beim Zählen schon verworfen (die Sperre ist ohnehin genommen).
            verwerfe_alte_in(&mut daten);
        }
        self.schmutzig.store(true, Ordering::Relaxed);
    }

    /// Die Zähler eines Tages (leer, wenn es keine gibt).
    pub fn tag(&self, tag: &str) -> TagDaten {
        self.daten().days.get(tag).cloned().unwrap_or_default()
    }

    /// Die Tage, die gezählt wurden (aufsteigend).
    pub fn tage(&self) -> Vec<String> {
        self.daten().days.keys().cloned().collect()
    }

    /// Die **abgeschlossenen** Tage, für die es etwas zu senden gibt –
    /// aufsteigend. `heute` ist der laufende UTC-Tag; er ist nie dabei.
    pub fn offene_tage(&self, heute: &str) -> Vec<String> {
        self.daten()
            .days
            .iter()
            .filter(|(tag, daten)| tag.as_str() < heute && !daten.rows.is_empty())
            .map(|(tag, _)| tag.clone())
            .collect()
    }

    /// Den Bericht eines Tages bauen; die Kennung entsteht beim ersten Mal und
    /// bleibt danach stehen (Wiederholung mit derselben Kennung).
    pub fn bericht(&self, tag: &str) -> Option<NutzungBericht> {
        let mut daten = self.daten();
        let eintrag = daten.days.get_mut(tag)?;
        if eintrag.rows.is_empty() {
            return None;
        }
        let kennung = match eintrag.bericht_id.clone() {
            Some(kennung) => kennung,
            None => {
                let kennung = bericht_id();
                eintrag.bericht_id = Some(kennung.clone());
                self.schmutzig.store(true, Ordering::Relaxed);
                kennung
            }
        };
        Some(NutzungBericht {
            bericht_id: kennung,
            day: tag.to_string(),
            zeilen: eintrag.rows.clone(),
        })
    }

    /// Alles vergessen (Schalter aus): die Zähler und die Datei.
    pub fn leeren(&self) {
        {
            let mut daten = self.daten();
            daten.days.clear();
        }
        self.schmutzig.store(false, Ordering::Relaxed);
        let ziel = self.pfad();
        if ziel.exists() {
            if let Err(fehler) = std::fs::remove_file(&ziel) {
                tracing::warn!("{DATEI} nicht entfernt: {fehler}");
            }
        }
    }

    /// Der Server hat den Bericht angenommen: der Tag ist erledigt.
    pub fn quittiert(&self, tag: &str) {
        let mut daten = self.daten();
        if daten.days.remove(tag).is_some() {
            self.schmutzig.store(true, Ordering::Relaxed);
        }
    }

    /// Ältere Tage verwerfen (mehr als [`TAGE_MAX`]).
    pub fn verwerfe_alte(&self) {
        let mut daten = self.daten();
        if verwerfe_alte_in(&mut daten) {
            drop(daten);
            self.schmutzig.store(true, Ordering::Relaxed);
        }
    }

    /// Stehen Änderungen aus, die noch nicht auf der Platte sind?
    pub fn schmutzig(&self) -> bool {
        self.schmutzig.load(Ordering::Relaxed)
    }

    /// Die Zähler schreiben – atomar, mit Rechten wie `state.json`. `false`
    /// heißt: es gab nichts zu schreiben.
    pub fn speichern(&self) -> anyhow::Result<bool> {
        if !self.schmutzig.swap(false, Ordering::Relaxed) {
            return Ok(false);
        }
        self.schreiben()
    }

    /// Wie [`Nutzung::speichern`], aber ohne die Frage nach Änderungen (für
    /// den Versand: nach dem Quittieren muss der Tag verschwinden).
    pub fn schreiben(&self) -> anyhow::Result<bool> {
        let text = {
            let daten = self.daten();
            serde_json::to_vec_pretty(&*daten)?
        };
        let ziel = self.ordner.join(DATEI);
        if let Some(ordner) = ziel.parent() {
            std::fs::create_dir_all(ordner)
                .with_context(|| format!("Ordner {} anlegen", ordner.display()))?;
        }
        crate::rechte::schreiben_atomar(&ziel, &text)?;
        Ok(true)
    }

    /// Der Pfad der Datei (für Meldungen und Tests).
    pub fn pfad(&self) -> PathBuf {
        self.ordner.join(DATEI)
    }
}

/// Die ältesten Tage verwerfen, bis höchstens [`TAGE_MAX`] bleiben.
/// `true` heißt: es ist etwas weggefallen.
fn verwerfe_alte_in(daten: &mut Datei) -> bool {
    if daten.days.len() <= TAGE_MAX {
        return false;
    }
    let mut tage: Vec<String> = daten.days.keys().cloned().collect();
    tage.sort();
    let weg: Vec<String> = tage.into_iter().take(daten.days.len() - TAGE_MAX).collect();
    for tag in weg {
        daten.days.remove(&tag);
    }
    true
}

/// Den Werkzeugnamen auf die Form des Vertrags bringen (`[a-z0-9_]{1,128}`).
///
/// Der Name, wie der Agent ihn aufruft, ist `${eintrag}__${werkzeug}` – und was
/// ein Programm an Werkzeugen anbietet, muss nicht klein geschrieben sein. Der
/// Server nimmt nur das Muster an; deshalb wird hier einmal umgeformt:
/// Großbuchstaben klein, alles andere als `_`. Bleibt nichts übrig, wird nicht
/// gezählt.
pub fn werkzeug_name(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let mut aus: String = name
        .chars()
        .map(|zeichen| {
            let klein = zeichen.to_ascii_lowercase();
            if klein.is_ascii_lowercase() || klein.is_ascii_digit() || klein == '_' {
                klein
            } else {
                '_'
            }
        })
        .collect();
    aus.truncate(quiver_protocol::NUTZUNG_TOOL_MAX);
    // Ein Name darf nicht mit einem `_` beginnen, das aus einem Sonderzeichen
    // entstand – das Muster verlangt ein Zeichen aus `[a-z0-9_]`, ein `_` ist
    // erlaubt; nur leer darf er nicht sein.
    (!aus.is_empty() && quiver_protocol::tool_name_gueltig(&aus)).then_some(aus)
}

/// Eintrag und Werkzeug aus dem Namen, den der Agent aufgerufen hat.
///
/// Der Name ist `${eintrag}__${werkzeug}`. Die eingebauten Werkzeuge
/// (`quiver__protokoll`) zählen unter dem Eintrag
/// [`quiver_protocol::NUTZUNG_EINGEBAUT`] mit. Passt der Name nicht zu seinem
/// Eintrag (ein Werkzeug, das es nicht mehr gibt), bleibt der Eintrag der
/// aufgerufene – der Server verwirft die Zeile dann als unbekannt.
pub fn zerlegen(werkzeug: &str, eintrag: &str) -> (String, String) {
    if let Some(rest) = werkzeug
        .strip_prefix("quiver__")
        .filter(|rest| !rest.is_empty())
    {
        return (
            String::from(quiver_protocol::NUTZUNG_EINGEBAUT),
            rest.to_string(),
        );
    }
    let praefix = format!("{eintrag}__");
    match werkzeug
        .strip_prefix(&praefix)
        .filter(|rest| !rest.is_empty())
    {
        Some(rest) => (eintrag.to_string(), rest.to_string()),
        None => (eintrag.to_string(), werkzeug.to_string()),
    }
}

/// Der Agent aus dem `clientInfo` des MCP-Clients – **die eine Stelle**, an der
/// aus einem freien Namen eine feste Art wird.
///
/// Was hier nicht erkannt wird, ist [`AgentArt::Other`]: der Bericht trägt nie
/// einen Namen, den sich jemand ausgedacht hat.
pub fn agent_aus_client_info(name: Option<&str>) -> AgentArt {
    let Some(name) = name else {
        return AgentArt::Other;
    };
    let name = name.trim().to_ascii_lowercase();
    if name.contains("claude-code") || name.contains("claude code") {
        return AgentArt::ClaudeCode;
    }
    if name.contains("claude") {
        // „Claude Desktop“, `claude-ai`, `claude-desktop`
        return AgentArt::ClaudeDesktop;
    }
    if name.contains("codex") {
        return AgentArt::Codex;
    }
    if name.contains("cursor") {
        return AgentArt::Cursor;
    }
    if name.contains("vscode") || name.contains("vs code") || name.contains("visual studio code") {
        return AgentArt::VsCode;
    }
    if name == "pi" || name.starts_with("pi-") || name.starts_with("pi_") || name.starts_with("pi ")
    {
        return AgentArt::Pi;
    }
    AgentArt::Other
}

/// Der zufällige Versatz des ersten Versands (0 … [`VERSATZ_SEKUNDEN`]).
///
/// Aus dem Zeitpunkt, zu dem ein Gerät berichtet, soll sich nichts ableiten
/// lassen; deshalb streut der Beginn über sechs Stunden. `zufall` ist eine Zahl
/// aus `0.0 … 1.0` (in der Prüfung gestellt).
pub fn versatz(zufall: f64) -> Duration {
    let anteil = zufall.clamp(0.0, 1.0);
    Duration::from_secs((anteil * VERSATZ_SEKUNDEN as f64) as u64)
}

/// Eine zufällige Kennung für einen Bericht (UUID v4, ohne eigene Kiste).
///
/// Sie dient **nur** der Idempotenz: derselbe Bericht zweimal geschickt, soll
/// der Server einmal zählen. Einen Bezug zum Gerät hat sie nicht – sie entsteht
/// je Bericht neu aus dem Zufall.
pub fn bericht_id() -> String {
    use rand::Rng as _;
    let mut bytes = [0u8; 16];
    rand::rng().fill(&mut bytes);
    // Fassung 4 und Variante nach RFC 4122.
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// Die Hintergrundaufgabe: Zähler schreiben und einmal am Tag senden.
///
/// Der erste Versand kommt nach einem **zufälligen** Versatz
/// ([`VERSATZ_SEKUNDEN`]): viele Clients sollen nicht im selben Moment
/// berichten, und aus der Uhrzeit soll sich kein Gerät ableiten lassen.
pub(crate) async fn lauf(innen: std::sync::Arc<crate::Innen>) {
    let erster = versatz(rand::random::<f64>());
    tokio::select! {
        _ = innen.ende.warten() => {
            schreiben(&innen);
            return;
        }
        _ = tokio::time::sleep(erster) => {}
    }
    let mut takt = tokio::time::interval(TAKT);
    takt.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = innen.ende.warten() => {
                schreiben(&innen);
                return;
            }
            _ = takt.tick() => {}
        }
        sende_faellige(&innen).await;
    }
}

/// Die Zähler auf die Platte bringen (Fehler nur ins Log: Zählen darf nie
/// einen Aufruf stören).
fn schreiben(innen: &crate::Innen) {
    if let Err(fehler) = innen.nutzung.speichern() {
        tracing::warn!("{DATEI} nicht geschrieben: {fehler:#}");
    }
}

/// Die abgeschlossenen Tage senden, für die es etwas gibt.
///
/// Gibt zurück, wie viele Berichte angenommen wurden. Gesendet wird nur, wenn
/// die Statistik erlaubt ist **und** der Client eingebunden ist; ein Fehler
/// lässt den Tag liegen – der nächste Versuch trägt **dieselbe** Kennung.
pub(crate) async fn sende_faellige(innen: &std::sync::Arc<crate::Innen>) -> usize {
    if !innen.nutzung_erlaubt() {
        // Aus heißt aus: es wird nichts gesendet und nichts aufbewahrt – auch
        // nicht, was ein früherer Lauf (oder ein anderes Fenster) hinterlassen
        // hat. `leeren` ist billig und ohne Datei ein Nichts.
        innen.nutzung.leeren();
        return 0;
    }
    let (server, token) = innen.zugang();
    let (Some(server), Some(token)) = (server, token) else {
        schreiben(innen);
        return 0;
    };
    let heute = quiver_protocol::tag_heute();
    let mut gesendet = 0usize;
    for tag in innen.nutzung.offene_tage(&heute) {
        let Some(bericht) = innen.nutzung.bericht(&tag) else {
            continue;
        };
        // Die Kennung muss auf der Platte stehen, **bevor** gesendet wird: ein
        // Neustart zwischen Senden und Quittieren würde die Zahlen sonst unter
        // einer neuen Kennung ein zweites Mal schicken.
        if let Err(fehler) = innen.nutzung.schreiben() {
            tracing::warn!("{DATEI} nicht geschrieben: {fehler:#}");
            break;
        }
        match senden(&innen.http, &server, &token, &bericht).await {
            Ok(()) => {
                innen.nutzung.quittiert(&tag);
                gesendet += 1;
                tracing::debug!(tag = %tag, "Nutzungsbericht angenommen");
            }
            Err(fehler) => {
                // Kein lautes Scheitern: der Client versucht es später erneut.
                tracing::info!("Nutzungsbericht für {tag} nicht zugestellt: {fehler:#}");
                break;
            }
        }
    }
    schreiben(innen);
    gesendet
}

/// Den Bericht an den Server schicken.
///
/// `Ok(true)` heißt: der Server hat ihn angenommen (204). Ein Fehler bleibt ein
/// Fehler: der Tag bleibt liegen und wird mit **derselben** Kennung erneut
/// versucht.
pub(crate) async fn senden(
    client: &reqwest::Client,
    server: &str,
    token: &str,
    bericht: &NutzungBericht,
) -> anyhow::Result<()> {
    let antwort = crate::netz::frist(
        client
            .post(format!("{server}{}", quiver_protocol::v2::DEVICE_USAGE))
            .bearer_auth(token)
            .json(bericht),
    )
    .send()
    .await
    .context("Nutzungsbericht nicht zustellbar")?;
    crate::abgleich::pruefen(antwort).await?;
    Ok(())
}

#[cfg(test)]
mod tests;
