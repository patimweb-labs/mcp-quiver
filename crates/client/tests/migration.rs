// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Der Umzug der Namen im Profil (0.7 → 0.8).
//!
//! Ein Profil, wie es 0.7 hinterlassen hat (deutsche Datei- und Schlüsselnamen,
//! Tresor unter `tresor/`, Protokoll unter `protokoll/`), wird beim ersten
//! Start umgezogen:
//!
//! - die neuen Dateien und Ordner sind da, die alten nicht mehr,
//! - die Inhalte sind dieselben (gelesen über die Aliasnamen),
//! - der alte Tresor ist am neuen Ort lesbar,
//! - liegen alter und neuer Name beide da, gewinnt der neue (sofern er nicht
//!   leer ist); der alte bleibt liegen und wird **nicht** beiseitegelegt,
//! - ein misslungener Umzug kostet nichts: dann gelten eben die alten Namen,
//! - ein zweiter Start ändert nichts mehr.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use quiver_client::migration;
use quiver_client::{DateiTresor, Kern, KernKonfig};

fn neuer_ordner(tag: &str) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
    let nummer = ZAEHLER.fetch_add(1, Ordering::SeqCst);
    let stempel = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|dauer| dauer.as_nanos())
        .unwrap_or_default();
    let pfad = std::env::temp_dir().join(format!(
        "quiver-umzug-{}-{tag}-{nummer}-{stempel}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&pfad).ok();
    std::fs::create_dir_all(&pfad).expect("Ordner");
    pfad
}

fn konfig(profil: &Path) -> KernKonfig {
    KernKonfig {
        profil: profil.to_path_buf(),
        datenorte: quiver_client::Datenorte::unter(profil),
        mcp_adresse: SocketAddr::from(([127, 0, 0, 1], 0)),
        tresor: Arc::new(DateiTresor::im_ordner(profil.join("vault"))),
        browser: Arc::new(quiver_client::SystemBrowser),
        vorgaben: quiver_client::Vorgaben::default(),
        freigabe_basis: None,
        umzug_quelle: None,
        aufstellung: quiver_client::update::Aufstellung::nicht_tauschen(),
    }
}

/// Ein Profil im Stand von 0.7 anlegen.
fn altes_profil(profil: &Path) {
    std::fs::create_dir_all(profil).expect("Profil");
    std::fs::write(
        profil.join("zustand.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "server_url": "http://127.0.0.1:8080",
            "benutzer": "test@example.test",
            "lokale_werte": { "echo": { "PFAD": "/tmp" } },
            "zugaenge": { "ssh": { "web-01": { "host": "web-01.example.test" } } },
            "agenten": [{ "id": "a1", "name": "pi", "token_hash": "00" }],
            "protokoll_fuer_agenten": true,
            "am_geraet_aus": ["graph"],
            "aufruf_fristen": { "echo": 300 }
        }))
        .expect("JSON"),
    )
    .expect("schreibbar");
    std::fs::write(
        profil.join("oberflaeche.json"),
        r#"{"thema":"light","sprache":"en"}"#,
    )
    .expect("schreibbar");

    // Der Tresor von 0.7: Ordner `tresor`, Datei `tresor.json`, Schlüssel
    // `tresor.schluessel`.
    let tresor = DateiTresor::im_ordner(profil.join("tresor"));
    tresor
        .schreiben("geraet-token", "geheim-4711")
        .expect("Tresor");
    for (alt, neu) in [
        ("vault.json", "tresor.json"),
        ("vault.key", "tresor.schluessel"),
    ] {
        std::fs::rename(
            profil.join("tresor").join(alt),
            profil.join("tresor").join(neu),
        )
        .expect("alter Name");
    }

    std::fs::create_dir_all(profil.join("protokoll")).expect("Ordner");
    let heute = heute();
    std::fs::write(
        profil.join(format!("protokoll/aufrufe-{heute}.jsonl")),
        "{}\n",
    )
    .expect("Datei");
    std::fs::create_dir_all(profil.join("freigabe")).expect("Ordner");
    std::fs::write(profil.join("freigabe/0.4.2.json"), "{}").expect("Datei");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_profil_von_0_7_zieht_beim_start_um() {
    let ordner = neuer_ordner("start");
    let profil = ordner.join("profil");
    altes_profil(&profil);

    let kern = Kern::starten(konfig(&profil)).await.expect("Start");
    let modell = kern.modell().borrow().clone();
    assert_eq!(modell.server_url.as_deref(), Some("http://127.0.0.1:8080"));

    // Die neuen Namen sind da, die alten nicht mehr.
    for name in ["state.json", "ui.json"] {
        assert!(profil.join(name).is_file(), "{name} fehlt");
    }
    assert!(!profil.join("zustand.json").exists());
    assert!(!profil.join("oberflaeche.json").exists());
    assert!(
        profil
            .join(format!("logs/calls-{}.jsonl", heute()))
            .is_file(),
        "die Protokolldatei wurde umbenannt"
    );
    assert!(!profil.join("protokoll").exists());
    assert!(profil.join("releases/0.4.2.json").is_file());
    assert!(!profil.join("freigabe").exists());
    assert!(profil.join("vault/vault.json").is_file());
    assert!(profil.join("vault/vault.key").is_file());
    assert!(!profil.join("tresor").exists());

    // Die alten Schlüssel werden gelesen (Alias). Die Datei behält sie, bis
    // der Client das nächste Mal schreibt; geschrieben wird dann englisch.
    let stand: serde_json::Value =
        serde_json::from_slice(&std::fs::read(profil.join("state.json")).expect("lesbar"))
            .expect("JSON");
    assert_eq!(stand["server_url"], "http://127.0.0.1:8080");
    assert_eq!(modell.benutzer.as_deref(), Some("test@example.test"));

    // … und der alte Tresor ist am neuen Ort lesbar.
    let tresor = DateiTresor::im_ordner(profil.join("vault"));
    assert_eq!(
        tresor.lesen("geraet-token").expect("lesbar").as_deref(),
        Some("geheim-4711")
    );

    kern.beenden().await;

    // Ein zweiter Start ändert nichts mehr.
    let vorher = dateiliste(&profil);
    let kern = Kern::starten(konfig(&profil)).await.expect("zweiter Start");
    kern.beenden().await;
    let nachher = dateiliste(&profil);
    assert_eq!(vorher, nachher, "der zweite Start legt nichts Neues an");
    assert!(
        !nachher.iter().any(|name| name.contains(".old-")),
        "nichts wurde beiseitegelegt: {nachher:?}"
    );

    let _ = std::fs::remove_dir_all(&ordner);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn liegen_beide_namen_da_gewinnt_der_neue() {
    let ordner = neuer_ordner("beides");
    let profil = ordner.join("profil");
    std::fs::create_dir_all(&profil).expect("Profil");
    std::fs::write(profil.join("zustand.json"), r#"{"benutzer":"alt"}"#).expect("Datei");
    std::fs::write(profil.join("state.json"), r#"{"user":"neu"}"#).expect("Datei");

    let kern = Kern::starten(konfig(&profil)).await.expect("Start");
    assert_eq!(
        kern.modell().borrow().benutzer.as_deref(),
        Some("neu"),
        "der neue Stand gilt"
    );
    kern.beenden().await;

    // Der alte Stand liegt vollständig daneben – an seinem alten Namen. Es
    // wird nichts verschoben und nichts gelöscht: der neue Name ist lesbar,
    // also bleibt der alte als Sicherheit liegen.
    assert_eq!(
        std::fs::read_to_string(profil.join("zustand.json")).expect("lesbar"),
        r#"{"benutzer":"alt"}"#
    );
    let verschoben: Vec<String> = std::fs::read_dir(&profil)
        .expect("Ordner")
        .flatten()
        .map(|eintrag| eintrag.file_name().to_string_lossy().to_string())
        .filter(|name| name.contains(".old-"))
        .collect();
    assert!(verschoben.is_empty(), "{verschoben:?}");

    let _ = std::fs::remove_dir_all(&ordner);
}

/// Ein leerer neuer Stand (etwa von einer Fassung, die den alten nicht
/// gefunden hat) verdrängt den alten mit Inhalt nicht.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_leerer_neuer_zustand_verliert_den_alten_nicht() {
    let ordner = neuer_ordner("leer-neu");
    let profil = ordner.join("profil");
    std::fs::create_dir_all(&profil).expect("Profil");
    std::fs::write(
        profil.join("zustand.json"),
        r#"{"server_url":"http://127.0.0.1:8080","benutzer":"alt"}"#,
    )
    .expect("Datei");
    std::fs::write(profil.join("state.json"), "").expect("Datei");

    let kern = Kern::starten(konfig(&profil)).await.expect("Start");
    assert_eq!(
        kern.modell().borrow().benutzer.as_deref(),
        Some("alt"),
        "der alte Stand gilt weiter"
    );
    kern.beenden().await;

    // Der Umzug legt bei „beide da“ nichts beiseite.
    assert!(profil.join("zustand.json").is_file());
    let verschoben: Vec<String> = std::fs::read_dir(&profil)
        .expect("Ordner")
        .flatten()
        .map(|eintrag| eintrag.file_name().to_string_lossy().to_string())
        .filter(|name| name.contains(".old-"))
        .collect();
    assert!(verschoben.is_empty(), "{verschoben:?}");

    let _ = std::fs::remove_dir_all(&ordner);
}

/// Ein Tresor im alten Stand bleibt über den Auflöser lesbar und
/// beschreibbar – auch wenn ein leerer neuer Ordner daneben liegt.
#[test]
fn ein_alter_tresor_bleibt_erreichbar() {
    let ordner = neuer_ordner("alter-tresor");
    let profil = ordner.join("profil");
    altes_profil(&profil);
    std::fs::create_dir_all(profil.join("vault")).expect("Ordner");
    std::fs::write(profil.join("vault/vault.json"), "").expect("Datei");

    let ordner_tresor = migration::tresor(&profil);
    assert_eq!(ordner_tresor, profil.join("tresor"), "der alte gilt");
    let tresor = DateiTresor::im_ordner(&ordner_tresor);
    assert_eq!(
        tresor.lesen("geraet-token").expect("lesbar").as_deref(),
        Some("geheim-4711")
    );
    tresor.schreiben("neu", "wert").expect("schreibbar");
    assert!(profil.join("tresor/tresor.json").is_file());
    assert_eq!(
        std::fs::metadata(profil.join("vault/vault.json"))
            .expect("Datei")
            .len(),
        0,
        "der leere neue Tresor bleibt unberührt"
    );

    let _ = std::fs::remove_dir_all(&ordner);
}

#[test]
fn der_umzug_ist_wiederholbar() {
    let ordner = neuer_ordner("wiederholt");
    let profil = ordner.join("profil");
    altes_profil(&profil);
    let erst = migration::profil_migrieren(&profil);
    assert!(erst.hat_geaendert());
    let zweit = migration::profil_migrieren(&profil);
    assert!(!zweit.hat_geaendert(), "{zweit:?}");
    assert_eq!(zweit.hinweis(), None);
    let _ = std::fs::remove_dir_all(&ordner);
}

/// Das heutige Datum in UTC als `YYYY-MM-DD` (wie die Protokolldatei).
fn heute() -> String {
    let sekunden = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|dauer| dauer.as_secs())
        .unwrap_or_default();
    let tage = i64::try_from(sekunden / 86_400).unwrap_or_default();
    // Howard Hinnant, `civil_from_days`.
    let z = tage + 719_468;
    let aera = z.div_euclid(146_097);
    let jahreszeit = z.rem_euclid(146_097);
    let jahr_des_zeitalters =
        (jahreszeit - jahreszeit / 1_460 + jahreszeit / 36_524 - jahreszeit / 146_096) / 365;
    let jahr = jahr_des_zeitalters + aera * 400;
    let tag_des_jahres = jahreszeit
        - (365 * jahr_des_zeitalters + jahr_des_zeitalters / 4 - jahr_des_zeitalters / 100);
    let monatsteil = (5 * tag_des_jahres + 2) / 153;
    let tag = tag_des_jahres - (153 * monatsteil + 2) / 5 + 1;
    let monat = if monatsteil < 10 {
        monatsteil + 3
    } else {
        monatsteil - 9
    };
    let jahr = jahr + i64::from(monat <= 2);
    format!("{jahr:04}-{monat:02}-{tag:02}")
}

/// Alle Namen im Profil, sortiert (ohne Sperrdateien des laufenden Kerns).
fn dateiliste(profil: &Path) -> Vec<String> {
    fn sammeln(wurzel: &Path, ordner: &Path, out: &mut Vec<String>) {
        let Ok(eintraege) = std::fs::read_dir(ordner) else {
            return;
        };
        for eintrag in eintraege.flatten() {
            let pfad = eintrag.path();
            let name = pfad
                .strip_prefix(wurzel)
                .unwrap_or(&pfad)
                .to_string_lossy()
                .to_string();
            if name == "core.lock" || name.starts_with("data") || name.starts_with("tools") {
                continue;
            }
            if pfad.is_dir() {
                out.push(format!("{name}/"));
                sammeln(wurzel, &pfad, out);
            } else {
                out.push(name);
            }
        }
    }
    let mut out = Vec::new();
    sammeln(profil, profil, &mut out);
    out.sort();
    out
}
