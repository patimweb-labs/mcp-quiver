// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Abgleich der Bibliothekseinträge mit dem Abbild (Aufgabe 43).
//!
//! Die Einträge der eigenen Werkzeuge liegen in der Datenbank und bleiben dort
//! auf dem Stand ihres ersten Imports. Bringt ein neues Abbild eine jüngere
//! Fassung mit, erreichten deshalb weder neue Felder (etwa der Schalter
//! `execute`) noch `connectionTest` je ein Gerät – der Import lehnt einen
//! vorhandenen Eintrag ab.
//!
//! Deshalb legt das Release von quiver-tools eine **`ENTRIES.json`** neben die
//! Programme (`verteilung/programme.sh`), und der Server gleicht sie **beim
//! Start** ab:
//!
//! ```json
//! {"version":"0.9.0","entries":[ <server.json>, … ]}
//! ```
//!
//! Gehandelt wird nur, wenn **alle** drei Bedingungen gelten:
//!
//! 1. es gibt in der Datenbank einen Eintrag mit derselben Kennung,
//! 2. er ist [`Herkunft::Eigen`] (fremde Einträge gehören dem Admin),
//! 3. seine Fassung ist **kleiner** als die gelieferte ([`ist_neuer`]).
//!
//! Dann wird er ersetzt – bis auf drei Dinge: `aktiv` bleibt, wie der Admin es
//! entschieden hat (Abschalten ist eine Entscheidung, keine veraltete Angabe),
//! ein **Standardwert**, den der Admin einem Feld gegeben hat, bleibt, wenn das
//! gelieferte Feld keinen eigenen mitbringt (etwa die Adresse der eigenen
//! Firma – die steht in keinem öffentlichen Release), und die Herkunft bleibt
//! [`Herkunft::Eigen`] (was das Abbild mitbringt, ist unser eigenes Werkzeug). **Nichts** wird angelegt: ein neues Werkzeug kommt
//! über die Verwaltung, nicht über ein Abbild. Sätze und Werte bleiben
//! unangetastet; sie hängen an Feldnamen, und `schalter_normalisieren` gilt
//! weiter.
//!
//! Fehler brechen den Start **nicht** ab: eine kaputte oder fehlende Datei und
//! ein einzelner ungültiger Eintrag landen als Warnung im Log, der betroffene
//! Eintrag bleibt, wie er ist. Je Ersetzung entsteht ein Eintrag in der
//! Prüfspur (Akteur `server`), danach wird **einmal** die Änderung gemeldet,
//! damit die Geräte neu abgleichen.

use std::path::{Path, PathBuf};

use quiver_domain::{Eintrag, Feld, Herkunft};
use rusqlite::Connection;
use time::OffsetDateTime;

use crate::speicher;
use crate::zustand::Zustand;

/// So heißt die Datei, die das Abbild neben die Programme legt.
pub const DATEI: &str = "ENTRIES.json";

/// Die Herkunft der Einträge in der Datei.
pub const HERKUNFT: &str = "quiver-tools";

/// So steht der Handelnde in der Prüfspur.
pub const AKTEUR: &str = "server";

/// Die Art des Eintrags in der Prüfspur.
pub const ART: &str = "abgleich";

/// Was eine `ENTRIES.json` sagt.
///
/// Die Einträge bleiben rohe JSON-Werte: jeder ist die Ausgabe von
/// `quiver-<tool> eintrag`, also ein `Eintrag` (siehe [`eintrag_lesen`]).
#[derive(Debug, Clone, Default, serde::Deserialize)]
struct Datei {
    #[serde(default)]
    version: String,
    #[serde(default)]
    entries: Vec<serde_json::Value>,
}

/// Ein Eintrag, der ersetzt wurde (für Log und Tests).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ersetzt {
    pub id: String,
    pub alt: String,
    pub neu: String,
}

/// Wo die Datei liegt: der erste der Ordner, in der Reihenfolge, in der sie
/// gelten. `None` heißt: das Abbild bringt keine Einträge mit (ältere Fassung).
pub fn finden(wurzeln: &[PathBuf]) -> Option<PathBuf> {
    wurzeln
        .iter()
        .map(|wurzel| wurzel.join(DATEI))
        .find(|pfad| pfad.is_file())
}

/// Die Datei lesen: die Fassung von quiver-tools und die brauchbaren Einträge.
///
/// Ein Eintrag, der sich nicht lesen oder nicht prüfen lässt, fällt mit einer
/// Warnung heraus – die übrigen kommen weiter. `Err` heißt: die Datei selbst
/// ist nicht brauchbar (nicht lesbar, kein JSON der erwarteten Form).
pub fn lesen(pfad: &Path) -> anyhow::Result<(String, Vec<Eintrag>)> {
    use anyhow::Context;

    let bytes =
        std::fs::read(pfad).with_context(|| format!("{} ist nicht lesbar", pfad.display()))?;
    let wert: serde_json::Value = serde_json::from_slice(&bytes)
        .with_context(|| format!("{} ist kein gültiges JSON", pfad.display()))?;
    // Ein Objekt, keine Liste: sonst läse serde eine Reihe von Werten als
    // Felder der Reihe nach, und eine fremde Datei gälte als leer.
    if !wert.is_object() {
        anyhow::bail!(
            "{} ist kein JSON-Objekt der Form {{\"version\": …, \"entries\": [ … ]}}",
            pfad.display()
        );
    }
    let datei: Datei = serde_json::from_value(wert).with_context(|| {
        format!(
            "{} ist nicht die erwartete Form {{\"version\": …, \"entries\": [ … ]}}",
            pfad.display()
        )
    })?;
    let mut eintraege = Vec::new();
    for (nummer, roh) in datei.entries.iter().enumerate() {
        let eintrag = match eintrag_lesen(roh) {
            Ok(eintrag) => eintrag,
            Err(fehler) => {
                tracing::warn!(
                    "{}: Eintrag {} ist nicht lesbar ({fehler}) – er bleibt, wie er ist",
                    pfad.display(),
                    nummer + 1
                );
                continue;
            }
        };
        if let Err(fehler) = crate::grenzen::eintrag_pruefen(&eintrag) {
            tracing::warn!(
                "{}: Eintrag {:?} ist ungültig ({fehler}) – er bleibt, wie er ist",
                pfad.display(),
                eintrag.id.als_str()
            );
            continue;
        }
        eintraege.push(eintrag);
    }
    Ok((datei.version, eintraege))
}

/// Ein Element der `ENTRIES.json` lesen.
///
/// `quiver-<tool> eintrag` gibt den Eintrag selbst aus (`id`, `titel`,
/// `felder`, `mehrfach`, `connectionTest` …) – das liest `Eintrag` über seine
/// Aliase direkt. Ein `server.json` (mit `name` und `_meta`) geht ersatzweise
/// über [`quiver_bibliothek::importieren`].
fn eintrag_lesen(roh: &serde_json::Value) -> anyhow::Result<Eintrag> {
    match serde_json::from_value::<Eintrag>(roh.clone()) {
        Ok(eintrag) => Ok(eintrag),
        Err(als_eintrag) => quiver_bibliothek::importieren(roh).map_err(|als_server_json| {
            anyhow::anyhow!("weder Eintrag ({als_eintrag}) noch server.json ({als_server_json})")
        }),
    }
}

/// Die Einträge der Datenbank auf den Stand des Abbilds bringen.
///
/// Regeln siehe Modulbeschreibung. Die Arbeit läuft in einer Transaktion: ein
/// Fehler mittendrin lässt keinen halben Abgleich zurück.
pub fn abgleichen(
    conn: &mut Connection,
    fassung: &str,
    eintraege: &[Eintrag],
    jetzt: OffsetDateTime,
) -> anyhow::Result<Vec<Ersetzt>> {
    let transaktion = conn.transaction()?;
    let mut ersetzt = Vec::new();
    for geliefert in eintraege {
        let kennung = geliefert.id.als_str();
        // Kein Eintrag mit dieser Kennung: nichts tun. Ein Abbild legt keine
        // Werkzeuge an – das ist eine Entscheidung des Admins.
        let Some(alt) = speicher::hole::<Eintrag>(&transaktion, speicher::EINTRAEGE, kennung)?
        else {
            continue;
        };
        // Fremde Einträge gehören dem Admin.
        if alt.herkunft != Herkunft::Eigen {
            continue;
        }
        // Gleiche oder höhere Fassung: nichts zu tun. Ohne lesbare Fassung
        // wird nichts ersetzt (siehe [`ist_neuer`]).
        if !ist_neuer(&alt.version, &geliefert.version) {
            continue;
        }
        let mut neu = geliefert.clone();
        // Was der Admin abgeschaltet hat, bleibt abgeschaltet.
        neu.aktiv = alt.aktiv;
        // Was der Admin als Standard eingetragen hat, bleibt – sofern das
        // Abbild für dieses Feld selbst keinen Standard liefert.
        standards_uebernehmen(&alt.felder, &mut neu.felder);
        if let (Some(alt_mehrfach), Some(neu_mehrfach)) = (&alt.mehrfach, &mut neu.mehrfach) {
            standards_uebernehmen(&alt_mehrfach.felder, &mut neu_mehrfach.felder);
        }
        // Was das Abbild mitbringt, ist unser eigenes Werkzeug.
        neu.herkunft = Herkunft::Eigen;
        speicher::setze(&transaktion, speicher::EINTRAEGE, kennung, &neu)?;
        let text = format!(
            "Eintrag {kennung} aus {HERKUNFT} {fassung} abgeglichen ({} → {})",
            alt.version, neu.version
        );
        speicher::pruefspur_schreiben(&transaktion, jetzt, ART, AKTEUR, &text)?;
        tracing::info!("{text}");
        ersetzt.push(Ersetzt {
            id: kennung.to_string(),
            alt: alt.version,
            neu: neu.version,
        });
    }
    transaktion.commit()?;
    Ok(ersetzt)
}

/// Standardwerte der alten Felder in gleichnamige neue Felder ohne eigenen
/// Standard übernehmen. Felder, die es nicht mehr gibt, fallen weg.
fn standards_uebernehmen(alt: &[Feld], neu: &mut [Feld]) {
    for feld in neu.iter_mut().filter(|feld| feld.standard.is_none()) {
        if let Some(standard) = alt
            .iter()
            .find(|alt| alt.name == feld.name)
            .and_then(|alt| alt.standard.clone())
        {
            feld.standard = Some(standard);
        }
    }
}

/// Der Abgleich beim Start – **einmal**, nicht im Betrieb.
///
/// Fehlt die Datei, ist das kein Fehler: ältere Abbilder bringen sie nicht mit.
/// Geht etwas schief, steht es als Warnung im Log; der Start läuft weiter.
pub(crate) async fn beim_start(zustand: &std::sync::Arc<Zustand>) {
    let Some(pfad) = finden(&zustand.konfig.programme) else {
        tracing::debug!("keine {DATEI} im Abbild – die Einträge bleiben, wie sie sind");
        return;
    };
    let jetzt = zustand.uhr.jetzt();
    let ort = pfad.clone();
    let ergebnis = crate::db(zustand, move |conn| {
        let (fassung, eintraege) = lesen(&ort)?;
        let ersetzt = abgleichen(conn, &fassung, &eintraege, jetzt)?;
        Ok((fassung, ersetzt))
    })
    .await;
    match ergebnis {
        Ok((_, ersetzt)) if ersetzt.is_empty() => {}
        Ok((fassung, ersetzt)) => {
            tracing::info!(
                "{} Einträge aus {HERKUNFT} {fassung} abgeglichen – Geräte werden angestoßen",
                ersetzt.len()
            );
            // Einmal, nicht je Eintrag: die Geräte rechnen ohnehin alles neu.
            zustand.melde_aenderung();
        }
        Err(fehler) => tracing::warn!(
            "{} nicht abgeglichen: {} – die Einträge bleiben, wie sie sind",
            pfad.display(),
            fehler.text
        ),
    }
}

/// Ist `neu` eine höhere Fassung als `alt`?
///
/// Verglichen wird nach Semver (`MAJOR.MINOR.PATCH`, optional eine
/// Vorabkennung wie `-rc.1`). Was sich **nicht** als Fassung lesen lässt
/// (`unbekannt`, leer), gilt als nicht höher: ohne lesbare Fassung wird nichts
/// ersetzt – lieber ein alter Eintrag als ein geratener.
pub fn ist_neuer(alt: &str, neu: &str) -> bool {
    match (zerlegen(alt), zerlegen(neu)) {
        (Some(alt), Some(neu)) => neu > alt,
        _ => false,
    }
}

/// Eine gelesene Fassung: drei Zahlen und eine Vorabkennung.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Fassung {
    kern: [u64; 3],
    vorab: Vec<Vorab>,
}

/// Ein Teil der Vorabkennung (`-rc.1` → `rc`, `1`).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Vorab {
    Zahl(u64),
    Text(String),
}

impl Ord for Vorab {
    /// Eine Zahl ist kleiner als ein Text – so will es Semver (`1.0.0-1` <
    /// `1.0.0-alpha`).
    fn cmp(&self, andere: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        use Vorab::{Text, Zahl};
        match (self, andere) {
            (Zahl(a), Zahl(b)) => a.cmp(b),
            (Text(a), Text(b)) => a.cmp(b),
            (Zahl(_), Text(_)) => Ordering::Less,
            (Text(_), Zahl(_)) => Ordering::Greater,
        }
    }
}

impl PartialOrd for Vorab {
    fn partial_cmp(&self, andere: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(andere))
    }
}

impl Ord for Fassung {
    fn cmp(&self, andere: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        self.kern.cmp(&andere.kern).then_with(|| {
            // Ohne Vorabkennung ist die Fassung die fertige: `1.0.0` >
            // `1.0.0-rc.1`.
            match (self.vorab.is_empty(), andere.vorab.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => {
                    for (a, b) in self.vorab.iter().zip(andere.vorab.iter()) {
                        let ordnung = a.cmp(b);
                        if ordnung != Ordering::Equal {
                            return ordnung;
                        }
                    }
                    self.vorab.len().cmp(&andere.vorab.len())
                }
            }
        })
    }
}

impl PartialOrd for Fassung {
    fn partial_cmp(&self, andere: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(andere))
    }
}

/// `"v1.2.3-rc.1+build"` → [`Fassung`]; `None`, wenn das keine Fassung ist.
///
/// Ein führendes `v` und alles ab `+` (Bausatz) werden übergangen; fehlende
/// Stellen gelten als 0, damit `1.2` und `1.2.0` dasselbe meinen.
fn zerlegen(text: &str) -> Option<Fassung> {
    let text = text.trim();
    let text = text
        .strip_prefix('v')
        .or_else(|| text.strip_prefix('V'))
        .unwrap_or(text);
    let text = text.split('+').next().unwrap_or(text);
    let (kern, vorab) = match text.split_once('-') {
        Some((kern, vorab)) => (kern, Some(vorab)),
        None => (text, None),
    };
    let mut kern_werte = [0u64; 3];
    let mut anzahl = 0;
    for (stelle, teil) in kern.split('.').enumerate() {
        if stelle >= 3 {
            return None;
        }
        kern_werte[stelle] = teil.parse().ok()?;
        anzahl += 1;
    }
    if anzahl == 0 {
        return None;
    }
    let mut vorab_werte = Vec::new();
    if let Some(vorab) = vorab {
        for teil in vorab.split('.') {
            if teil.is_empty() {
                return None;
            }
            match teil.parse::<u64>() {
                Ok(zahl) => vorab_werte.push(Vorab::Zahl(zahl)),
                Err(_) => {
                    if !teil
                        .chars()
                        .all(|zeichen| zeichen.is_ascii_alphanumeric() || zeichen == '-')
                    {
                        return None;
                    }
                    vorab_werte.push(Vorab::Text(teil.to_string()));
                }
            }
        }
    }
    Some(Fassung {
        kern: kern_werte,
        vorab: vorab_werte,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use quiver_domain::{EintragId, Laufzeit, Wert, Werte};

    fn eintrag(id: &str, version: &str, herkunft: Herkunft, aktiv: bool) -> Eintrag {
        Eintrag {
            id: EintragId::neu(id),
            version: version.to_string(),
            titel: format!("Titel {id}"),
            beschreibung: String::new(),
            herkunft,
            laufzeit: Laufzeit::Stdio {
                befehl: "quiver-abap".to_string(),
                argumente: vec!["mcp".to_string()],
                umgebung: Werte::new(),
            },
            felder: Vec::new(),
            aktiv,
            anmeldung: None,
            einrichtung: None,
            mehrfach: None,
            verbindungstest: Vec::new(),
        }
    }

    fn datenbank() -> Connection {
        speicher::oeffnen(Path::new(":memory:")).expect("Datenbank im Speicher")
    }

    fn jetzt() -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(1_800_000_000).expect("Zeit")
    }

    /// Ein Ordner im Temp-Verzeichnis, der beim Fallenlassen verschwindet.
    struct Ordner(PathBuf);

    impl Ordner {
        fn neu(name: &str) -> Self {
            static ZAEHLER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let nummer = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let pfad = std::env::temp_dir().join(format!(
                "quiver-abgleich-{}-{nummer}-{name}",
                std::process::id()
            ));
            std::fs::create_dir_all(&pfad).expect("Testordner");
            Self(pfad)
        }

        fn schreiben(&self, name: &str, inhalt: &str) -> PathBuf {
            let pfad = self.0.join(name);
            std::fs::write(&pfad, inhalt).expect("Datei");
            pfad
        }
    }

    impl Drop for Ordner {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Ein Eintrag als `server.json` – so, wie `quiver-<tool> eintrag` ihn
    /// ausgibt und wie er in der `ENTRIES.json` steht.
    fn server_json(eintrag: &Eintrag) -> serde_json::Value {
        quiver_bibliothek::exportieren(eintrag)
    }

    fn spur(conn: &Connection) -> Vec<(String, String, String)> {
        let mut stmt = conn
            .prepare("SELECT art, akteur, text FROM pruefspur ORDER BY id")
            .expect("Abfrage");
        stmt.query_map([], |zeile| {
            Ok((
                zeile.get::<_, String>(0)?,
                zeile.get::<_, String>(1)?,
                zeile.get::<_, String>(2)?,
            ))
        })
        .expect("Zeilen")
        .map(|zeile| zeile.expect("Zeile"))
        .collect()
    }

    /// Die Form, die `quiver-<tool> eintrag` wirklich ausgibt (deutsche
    /// Schlüssel, kein `name`) – so steht sie in der `ENTRIES.json` des
    /// Releases. Ein Server, der nur `server.json` liest, verwarf sie alle.
    #[test]
    fn die_ausgabe_von_quiver_tool_eintrag_ist_lesbar() {
        let ordner = Ordner::neu("ausgabe-der-tools");
        let pfad = ordner.0.join(DATEI);
        let datei = serde_json::json!({
            "version": "0.10.1",
            "entries": [{
                "id": "abap",
                "version": "0.10.1",
                "titel": "ABAP",
                "beschreibung": "ABAP über SAP ADT.",
                "herkunft": "eigen",
                "laufzeit": { "art": "stdio", "befehl": "quiver-abap" },
                "felder": [],
                "mehrfach": {
                    "titel": "Systeme",
                    "einzahl": "System",
                    "felder": [
                        { "name": "url", "titel": "URL", "art": "url", "quelle": "client", "pflicht": true },
                        { "name": "execute", "titel": "Ausführen erlauben", "art": "schalter", "quelle": "client", "pflicht": false, "standard": "aus" }
                    ]
                },
                "connectionTest": ["testen"]
            }]
        });
        std::fs::write(&pfad, serde_json::to_vec(&datei).expect("JSON")).expect("Datei");

        let (fassung, eintraege) = lesen(&pfad).expect("lesbar");
        assert_eq!(fassung, "0.10.1");
        assert_eq!(
            eintraege.len(),
            1,
            "der Eintrag darf nicht verworfen werden"
        );
        let abap = &eintraege[0];
        assert_eq!(abap.id.als_str(), "abap");
        assert_eq!(abap.version, "0.10.1");
        assert_eq!(abap.verbindungstest, vec!["testen".to_string()]);
        let felder = &abap.mehrfach.as_ref().expect("mehrfach").felder;
        assert!(
            felder.iter().any(|feld| feld.name == "execute"),
            "{felder:?}"
        );
    }

    /// Der Kern der Aufgabe: der alte Eintrag (0.1.0) wird durch den des
    /// Abbilds (0.9.0) ersetzt, `aktiv = false` bleibt, und neue Felder
    /// (`connectionTest`, Schalter in `mehrfach`) kommen an.
    #[test]
    fn eine_aeltere_fassung_wird_ersetzt_und_abgeschaltet_bleibt_abgeschaltet() {
        let mut conn = datenbank();
        let alt = eintrag("abap", "0.1.0", Herkunft::Eigen, false);
        speicher::setze(&conn, speicher::EINTRAEGE, "abap", &alt).expect("alter Eintrag");

        let mut neu = eintrag("abap", "0.9.0", Herkunft::Eigen, true);
        neu.verbindungstest = vec!["testen".to_string()];
        neu.mehrfach = Some(quiver_domain::Mehrfach {
            titel: "Systeme".to_string(),
            einzahl: "System".to_string(),
            felder: vec![quiver_domain::Feld {
                name: "execute".to_string(),
                art: quiver_domain::FeldArt::Schalter,
                standard: Some(Wert::Bool(false)),
                ..Default::default()
            }],
        });

        let ersetzt = abgleichen(&mut conn, "0.9.0", &[neu.clone()], jetzt()).expect("Abgleich");
        assert_eq!(
            ersetzt,
            vec![Ersetzt {
                id: "abap".to_string(),
                alt: "0.1.0".to_string(),
                neu: "0.9.0".to_string(),
            }]
        );

        let gespeichert: Eintrag = speicher::hole(&conn, speicher::EINTRAEGE, "abap")
            .expect("lesbar")
            .expect("da");
        assert_eq!(gespeichert.version, "0.9.0");
        assert_eq!(gespeichert.verbindungstest, vec!["testen".to_string()]);
        assert_eq!(gespeichert.mehrfach, neu.mehrfach);
        // Der Admin hat abgeschaltet – das bleibt.
        assert!(
            !gespeichert.aktiv,
            "aktiv bleibt die Entscheidung des Admins"
        );
        assert_eq!(gespeichert.herkunft, Herkunft::Eigen);

        // Ein Eintrag in der Prüfspur, mit Akteur „server“.
        let spur = spur(&conn);
        assert_eq!(spur.len(), 1, "{spur:?}");
        assert_eq!(spur[0].0, ART);
        assert_eq!(spur[0].1, AKTEUR);
        assert!(spur[0].2.contains("abap"), "{spur:?}");
        assert!(spur[0].2.contains("0.1.0 → 0.9.0"), "{spur:?}");
        assert!(spur[0].2.contains("quiver-tools 0.9.0"), "{spur:?}");
    }

    /// Ein Standardwert, den der Admin gesetzt hat (etwa die Adresse der
    /// eigenen Firma), überlebt den Abgleich – oben wie in `mehrfach`. Bringt
    /// das Abbild selbst einen Standard mit, gilt der des Abbilds.
    #[test]
    fn standardwerte_des_admins_bleiben() {
        let feld = |name: &str, standard: Option<&str>| quiver_domain::Feld {
            name: name.to_string(),
            standard: standard.map(|text| Wert::Text(text.to_string())),
            ..Default::default()
        };
        let mut conn = datenbank();
        let mut alt = eintrag("zep", "0.7.0", Herkunft::Eigen, true);
        alt.felder = vec![
            feld("url", Some("https://firma.example.test/mcp")),
            feld("sprache", Some("de")),
            feld("weg", Some("alt")),
        ];
        alt.mehrfach = Some(quiver_domain::Mehrfach {
            titel: "Systeme".to_string(),
            einzahl: "System".to_string(),
            felder: vec![feld("mandant", Some("100"))],
        });
        speicher::setze(&conn, speicher::EINTRAEGE, "zep", &alt).expect("alter Eintrag");

        let mut neu = eintrag("zep", "0.11.0", Herkunft::Eigen, true);
        neu.felder = vec![
            feld("url", None),
            feld("sprache", Some("en")),
            feld("neu", None),
        ];
        neu.mehrfach = Some(quiver_domain::Mehrfach {
            titel: "Systeme".to_string(),
            einzahl: "System".to_string(),
            felder: vec![feld("mandant", None), feld("execute", None)],
        });
        abgleichen(&mut conn, "0.11.0", &[neu], jetzt()).expect("Abgleich");

        let gespeichert: Eintrag = speicher::hole(&conn, speicher::EINTRAEGE, "zep")
            .expect("lesbar")
            .expect("da");
        let standard = |felder: &[quiver_domain::Feld], name: &str| {
            felder
                .iter()
                .find(|feld| feld.name == name)
                .map(|feld| feld.standard.clone())
        };
        assert_eq!(
            standard(&gespeichert.felder, "url"),
            Some(Some(Wert::Text(
                "https://firma.example.test/mcp".to_string()
            )))
        );
        assert_eq!(
            standard(&gespeichert.felder, "sprache"),
            Some(Some(Wert::Text("en".to_string()))),
            "der Standard des Abbilds gilt"
        );
        assert_eq!(standard(&gespeichert.felder, "neu"), Some(None));
        assert_eq!(
            standard(&gespeichert.felder, "weg"),
            None,
            "entfallene Felder bleiben weg"
        );
        let mehrfach = gespeichert.mehrfach.expect("mehrfach");
        assert_eq!(
            standard(&mehrfach.felder, "mandant"),
            Some(Some(Wert::Text("100".to_string())))
        );
        assert_eq!(standard(&mehrfach.felder, "execute"), Some(None));
    }

    /// Gleiche oder höhere Fassung: der Admin hat womöglich selbst
    /// nachgebessert – das Abbild überschreibt ihn nicht.
    #[test]
    fn gleiche_oder_hoehere_fassung_bleibt() {
        let mut conn = datenbank();
        for (id, version) in [("gleich", "0.9.0"), ("hoeher", "1.0.0")] {
            speicher::setze(
                &conn,
                speicher::EINTRAEGE,
                id,
                &eintrag(id, version, Herkunft::Eigen, true),
            )
            .expect("Eintrag");
        }
        let geliefert = vec![
            eintrag("gleich", "0.9.0", Herkunft::Eigen, true),
            eintrag("hoeher", "0.9.0", Herkunft::Eigen, true),
        ];
        let ersetzt = abgleichen(&mut conn, "0.9.0", &geliefert, jetzt()).expect("Abgleich");
        assert!(ersetzt.is_empty(), "{ersetzt:?}");
        assert!(spur(&conn).is_empty());
        for (id, version) in [("gleich", "0.9.0"), ("hoeher", "1.0.0")] {
            let eintrag: Eintrag = speicher::hole(&conn, speicher::EINTRAEGE, id)
                .expect("lesbar")
                .expect("da");
            assert_eq!(eintrag.version, version);
        }
    }

    /// Ein übernommener Eintrag gehört dem Admin, nicht dem Abbild.
    #[test]
    fn ein_fremder_eintrag_bleibt() {
        let mut conn = datenbank();
        speicher::setze(
            &conn,
            speicher::EINTRAEGE,
            "fremd",
            &eintrag("fremd", "0.1.0", Herkunft::Fremd, true),
        )
        .expect("Eintrag");
        let ersetzt = abgleichen(
            &mut conn,
            "0.9.0",
            &[eintrag("fremd", "0.9.0", Herkunft::Eigen, true)],
            jetzt(),
        )
        .expect("Abgleich");
        assert!(ersetzt.is_empty(), "{ersetzt:?}");
        let gespeichert: Eintrag = speicher::hole(&conn, speicher::EINTRAEGE, "fremd")
            .expect("lesbar")
            .expect("da");
        assert_eq!(gespeichert.version, "0.1.0");
        assert_eq!(gespeichert.herkunft, Herkunft::Fremd);
    }

    /// Ein Werkzeug, das die Datenbank nicht kennt, wird **nicht** angelegt:
    /// was ein Gerät bekommt, entscheidet der Admin.
    #[test]
    fn eine_unbekannte_kennung_wird_nicht_angelegt() {
        let mut conn = datenbank();
        let ersetzt = abgleichen(
            &mut conn,
            "0.9.0",
            &[eintrag("neu", "0.9.0", Herkunft::Eigen, true)],
            jetzt(),
        )
        .expect("Abgleich");
        assert!(ersetzt.is_empty(), "{ersetzt:?}");
        assert!(speicher::hole::<Eintrag>(&conn, speicher::EINTRAEGE, "neu")
            .expect("lesbar")
            .is_none());
        assert!(spur(&conn).is_empty());
    }

    /// Eine Datei mit einem kaputten und einem ungültigen Eintrag: die beiden
    /// fallen mit einer Warnung heraus, der brauchbare wird abgeglichen.
    #[test]
    fn ein_ungueltiger_eintrag_laesst_den_rest_weiterlaufen() {
        let mut conn = datenbank();
        speicher::setze(
            &conn,
            speicher::EINTRAEGE,
            "abap",
            &eintrag("abap", "0.1.0", Herkunft::Eigen, true),
        )
        .expect("Eintrag");
        speicher::setze(
            &conn,
            speicher::EINTRAEGE,
            "leer",
            &eintrag("leer", "0.1.0", Herkunft::Eigen, true),
        )
        .expect("Eintrag");

        // Ein Eintrag ohne Laufzeit (nicht lesbar) und einer ohne Titel
        // (ungültig), dazu der brauchbare.
        let ohne_laufzeit = serde_json::json!({"name": "quiver-kaputt", "version": "0.9.0"});
        let mut ohne_titel = server_json(&eintrag("leer", "0.9.0", Herkunft::Eigen, true));
        ohne_titel["_meta"][quiver_bibliothek::META_SCHLUESSEL]["title"] =
            serde_json::Value::String(String::new());
        let datei = serde_json::json!({
            "version": "0.9.0",
            "entries": [
                ohne_laufzeit,
                ohne_titel,
                server_json(&eintrag("abap", "0.9.0", Herkunft::Eigen, true)),
            ],
        });
        let ordner = Ordner::neu("ungueltig");
        let pfad = ordner.schreiben(DATEI, &datei.to_string());

        let (fassung, eintraege) = lesen(&pfad).expect("Datei lesbar");
        assert_eq!(fassung, "0.9.0");
        assert_eq!(eintraege.len(), 1, "nur der brauchbare Eintrag bleibt");
        assert_eq!(eintraege[0].id.als_str(), "abap");

        let ersetzt = abgleichen(&mut conn, &fassung, &eintraege, jetzt()).expect("Abgleich");
        assert_eq!(ersetzt.len(), 1, "{ersetzt:?}");
        let unberuehrt: Eintrag = speicher::hole(&conn, speicher::EINTRAEGE, "leer")
            .expect("lesbar")
            .expect("da");
        assert_eq!(unberuehrt.version, "0.1.0");
    }

    /// Ein Abbild ohne `ENTRIES.json` (ältere Fassung) ist kein Fehler.
    #[test]
    fn eine_fehlende_datei_ist_kein_fehler() {
        let ordner = Ordner::neu("fehlt");
        assert_eq!(finden(std::slice::from_ref(&ordner.0)), None);
        // Ein späterer Ordner darf sie haben: die Reihenfolge ist die Geltung.
        let zweiter = Ordner::neu("da");
        let pfad = zweiter.schreiben(DATEI, r#"{"version":"0.9.0","entries":[]}"#);
        assert_eq!(
            finden(&[ordner.0.clone(), zweiter.0.clone()]),
            Some(pfad.clone())
        );
        let (fassung, eintraege) = lesen(&pfad).expect("lesbar");
        assert_eq!(fassung, "0.9.0");
        assert!(eintraege.is_empty());
    }

    /// Eine kaputte Datei ist ein Fehler – der Aufrufer warnt und macht weiter.
    #[test]
    fn eine_kaputte_datei_ist_ein_fehler() {
        let ordner = Ordner::neu("kaputt");
        let pfad = ordner.schreiben(DATEI, "das ist kein JSON");
        assert!(lesen(&pfad).is_err());
        // Auch eine fremde Form (etwa eine Liste) zählt nicht.
        let pfad = ordner.schreiben("liste.json", "[]");
        assert!(lesen(&pfad).is_err());
    }

    #[test]
    fn fassungen_werden_verglichen() {
        // Der Fall der Aufgabe.
        assert!(ist_neuer("0.1.0", "0.9.0"));
        // Gleiche und ältere Fassungen ersetzen nichts.
        assert!(!ist_neuer("0.9.0", "0.9.0"));
        assert!(!ist_neuer("0.9.0", "0.1.0"));
        // Zahlen sind Zahlen, nicht Text.
        assert!(ist_neuer("0.9.9", "0.9.10"));
        assert!(ist_neuer("0.9.0", "0.10.0"));
        assert!(ist_neuer("0.9.0", "1.0.0"));
        // Ein führendes `v` und ein Bausatz stören nicht.
        assert!(ist_neuer("v0.1.0", "v0.9.0+build.7"));
        // Fehlende Stellen gelten als 0.
        assert!(ist_neuer("0.9", "0.9.1"));
        assert!(!ist_neuer("0.9", "0.9.0"));
        // Eine Vorabkennung ist kleiner als die fertige Fassung.
        assert!(ist_neuer("0.9.0-rc.1", "0.9.0"));
        assert!(ist_neuer("0.9.0-rc.1", "0.9.0-rc.2"));
        assert!(ist_neuer("0.9.0-alpha", "0.9.0-beta"));
        // Was keine Fassung ist, ersetzt nichts – in beide Richtungen.
        assert!(!ist_neuer("unbekannt", "0.9.0"));
        assert!(!ist_neuer("0.1.0", "unbekannt"));
        assert!(!ist_neuer("0.1.0", ""));
        assert!(!ist_neuer("", "0.9.0"));
        assert!(!ist_neuer("0.1.0", "0.9.0.1"));
        assert!(!ist_neuer("0.1.0", "neun"));
    }

    /// Die Kennungen der Datei, die `quiver-bibliothek` liest, tragen die
    /// Herkunft des Werkzeugs: was nicht `eigen` ist, wäre nach einem Abgleich
    /// für immer ausgenommen. Deshalb setzt der Abgleich sie ausdrücklich.
    #[test]
    fn die_herkunft_des_abbilds_ist_eigen() {
        let mut conn = datenbank();
        speicher::setze(
            &conn,
            speicher::EINTRAEGE,
            "abap",
            &eintrag("abap", "0.1.0", Herkunft::Eigen, true),
        )
        .expect("Eintrag");
        let mut geliefert = eintrag("abap", "0.9.0", Herkunft::Fremd, true);
        geliefert.id = EintragId::neu("abap");
        let ersetzt = abgleichen(&mut conn, "0.9.0", &[geliefert], jetzt()).expect("Abgleich");
        assert_eq!(ersetzt.len(), 1);
        let gespeichert: Eintrag = speicher::hole(&conn, speicher::EINTRAEGE, "abap")
            .expect("lesbar")
            .expect("da");
        assert_eq!(gespeichert.herkunft, Herkunft::Eigen);
    }
}
