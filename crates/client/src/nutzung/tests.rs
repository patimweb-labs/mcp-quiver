// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Prüfungen der anonymen Nutzungsstatistik (Aufgabe 41).
//!
//! Alles hier bleibt lokal: gezählt wird im Arbeitsspeicher, geschrieben wird
//! in einen Ordner unter `temp_dir`. Kein Server, kein echtes Profil, kein
//! Schlüsselbund.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use quiver_protocol::AgentArt;

use super::*;

fn ordner() -> PathBuf {
    static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
    let nummer = ZAEHLER.fetch_add(1, Ordering::SeqCst);
    let pfad = std::env::temp_dir().join(format!(
        "quiver-nutzung-client-{}-{nummer}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&pfad);
    std::fs::create_dir_all(&pfad).expect("Ordner");
    pfad
}

/// Ein Aufruf zählt mit Dauer, Agent und Ergebnis.
#[test]
fn ein_aufruf_wird_gezaehlt() {
    let ordner = ordner();
    let nutzung = Nutzung::neu(&ordner);
    nutzung.zaehlen(
        "2026-12-05",
        "abap",
        "abap_read",
        AgentArt::ClaudeCode,
        Duration::from_millis(40),
        false,
    );
    nutzung.zaehlen(
        "2026-12-05",
        "abap",
        "abap_read",
        AgentArt::ClaudeCode,
        Duration::from_millis(1_500),
        true,
    );
    let tag = nutzung.tag("2026-12-05");
    assert_eq!(
        tag.rows.len(),
        1,
        "eine Zeile je Eintrag, Werkzeug und Agent"
    );
    let zeile = &tag.rows[0];
    assert_eq!(zeile.calls, 2);
    assert_eq!(zeile.errors, 1);
    assert_eq!(zeile.duration, [1, 0, 1, 0, 0], "< 100 ms und < 5 s");
    // Ein anderer Agent ist eine eigene Zeile.
    nutzung.zaehlen(
        "2026-12-05",
        "abap",
        "abap_read",
        AgentArt::Pi,
        Duration::from_secs(31),
        false,
    );
    assert_eq!(nutzung.tag("2026-12-05").rows.len(), 2);
    assert_eq!(nutzung.tag("2026-12-05").rows[1].duration, [0, 0, 0, 0, 1]);
    let _ = std::fs::remove_dir_all(&ordner);
}

/// Die Dauerklassen sind die des Vertrags.
#[test]
fn die_dauer_kommt_in_klassen() {
    let ordner = ordner();
    let nutzung = Nutzung::neu(&ordner);
    for (millisekunden, klasse) in [
        (0u64, 0usize),
        (99, 0),
        (100, 1),
        (4_999, 2),
        (5_000, 3),
        (29_999, 3),
        (30_000, 4),
    ] {
        nutzung.zaehlen(
            "2026-12-05",
            "abap",
            "read",
            AgentArt::Other,
            Duration::from_millis(millisekunden),
            false,
        );
        let mut erwartet = [0u64; NUTZUNG_DAUER_KLASSEN];
        erwartet[klasse] = 1;
        let zeile = &nutzung.tag("2026-12-05").rows[0];
        assert_eq!(
            zeile.duration, erwartet,
            "{millisekunden} ms gehört in Klasse {klasse}"
        );
        nutzung.quittiert("2026-12-05");
    }
    let _ = std::fs::remove_dir_all(&ordner);
}

/// Die Zuordnung aus `clientInfo` ist eine feste Aufzählung – nie freier Text.
#[test]
fn der_agent_wird_aus_dem_client_info_zugeordnet() {
    for (name, erwartet) in [
        (Some("claude-code"), AgentArt::ClaudeCode),
        (Some("Claude Code"), AgentArt::ClaudeCode),
        (Some("claude-ai"), AgentArt::ClaudeDesktop),
        (Some("Claude Desktop"), AgentArt::ClaudeDesktop),
        (Some("codex-mcp-client"), AgentArt::Codex),
        (Some("pi"), AgentArt::Pi),
        (Some("pi-coding-agent"), AgentArt::Pi),
        (Some("cursor-vscode"), AgentArt::Cursor),
        (Some("vscode-mcp"), AgentArt::VsCode),
        (Some("Visual Studio Code"), AgentArt::VsCode),
        (Some("mein-agent"), AgentArt::Other),
        (Some(""), AgentArt::Other),
        (Some("pickle"), AgentArt::Other),
        (None, AgentArt::Other),
    ] {
        assert_eq!(
            agent_aus_client_info(name),
            erwartet,
            "{name:?} → {:?}",
            agent_aus_client_info(name)
        );
    }
}

/// Der Name des Werkzeugs wird auf die Form des Vertrags gebracht.
#[test]
fn der_werkzeugname_passt_zum_muster() {
    assert_eq!(werkzeug_name("abap_read").as_deref(), Some("abap_read"));
    assert_eq!(werkzeug_name("Read-File").as_deref(), Some("read_file"));
    assert_eq!(werkzeug_name("  Groß  ").as_deref(), Some("gro_"));
    assert_eq!(werkzeug_name(""), None);
    assert_eq!(werkzeug_name("   "), None);
    let lang = "a".repeat(quiver_protocol::NUTZUNG_TOOL_MAX + 20);
    let gekuerzt = werkzeug_name(&lang).expect("gekürzt");
    assert_eq!(gekuerzt.chars().count(), quiver_protocol::NUTZUNG_TOOL_MAX);
    for probe in ["abap_read", "a", "_x"] {
        assert!(werkzeug_name(probe).is_some(), "{probe}");
    }
    // Was nicht durchkommt, wird nicht gezählt (kein Fehler beim Aufruf).
    assert_eq!(werkzeug_name("\u{0}\u{1}").as_deref(), Some("__"));
}

/// Eintrag und Werkzeug werden aus dem Namen gelesen; die eingebauten
/// Werkzeuge zählen unter `quiver`.
#[test]
fn eintrag_und_werkzeug_werden_getrennt() {
    assert_eq!(
        zerlegen("abap__abap_read", "abap"),
        (String::from("abap"), String::from("abap_read"))
    );
    assert_eq!(
        zerlegen("quiver__protokoll", "quiver"),
        (
            String::from(quiver_protocol::NUTZUNG_EINGEBAUT),
            String::from("protokoll")
        )
    );
    // Ein Name, der nicht zum Eintrag passt: der Eintrag bleibt der aufgerufene.
    assert_eq!(
        zerlegen("anderes__tool", "abap"),
        (String::from("abap"), String::from("anderes__tool"))
    );
}

/// Die Zähler überleben einen Neustart (`usage.json`).
#[test]
fn die_zaehler_ueberleben_einen_neustart() {
    let ordner = ordner();
    {
        let nutzung = Nutzung::neu(&ordner);
        nutzung.zaehlen(
            "2026-12-05",
            "abap",
            "abap_read",
            AgentArt::Cursor,
            Duration::from_millis(200),
            true,
        );
        assert!(nutzung.speichern().expect("geschrieben"), "es gab etwas");
        assert!(nutzung.pfad().exists(), "die Datei liegt da");
        // Ein zweites Speichern ohne Änderung schreibt nicht.
        assert!(!nutzung.speichern().expect("nichts zu tun"));
    }
    let nutzung = Nutzung::neu(&ordner);
    let tag = nutzung.tag("2026-12-05");
    assert_eq!(tag.rows.len(), 1);
    assert_eq!(tag.rows[0].calls, 1);
    assert_eq!(tag.rows[0].agent, AgentArt::Cursor);
    assert!(tag.bericht_id.is_none(), "noch kein Bericht gebaut");
    let _ = std::fs::remove_dir_all(&ordner);
}

/// Eine kaputte Datei hält den Start nicht auf: die Zähler beginnen leer.
#[test]
fn eine_kaputte_datei_beginnt_leer() {
    let ordner = ordner();
    std::fs::write(ordner.join(DATEI), "kein json").expect("schreibbar");
    let nutzung = Nutzung::neu(&ordner);
    assert!(nutzung.tage().is_empty());
    nutzung.zaehlen(
        "2026-12-05",
        "abap",
        "read",
        AgentArt::Other,
        Duration::from_millis(1),
        false,
    );
    assert!(nutzung.speichern().expect("schreibbar"));
    let zurueck = Nutzung::neu(&ordner);
    assert_eq!(zurueck.tag("2026-12-05").rows.len(), 1);
    let _ = std::fs::remove_dir_all(&ordner);
}

/// Gesendet wird nur, was **abgeschlossen** ist: der laufende Tag bleibt.
#[test]
fn nur_abgeschlossene_tage_werden_gesendet() {
    let ordner = ordner();
    let nutzung = Nutzung::neu(&ordner);
    for tag in ["2026-12-04", "2026-12-05", "2026-12-06"] {
        nutzung.zaehlen(
            tag,
            "abap",
            "read",
            AgentArt::Other,
            Duration::from_millis(1),
            false,
        );
    }
    let offen = nutzung.offene_tage("2026-12-06");
    assert_eq!(
        offen,
        vec![String::from("2026-12-04"), String::from("2026-12-05")]
    );
    // Nach dem Quittieren ist der Tag weg, der laufende bleibt.
    nutzung.quittiert("2026-12-04");
    assert_eq!(
        nutzung.offene_tage("2026-12-06"),
        vec![String::from("2026-12-05")]
    );
    assert_eq!(
        nutzung.tage(),
        vec![String::from("2026-12-05"), String::from("2026-12-06")]
    );
    let _ = std::fs::remove_dir_all(&ordner);
}

/// Ein erneuter Versand trägt **dieselbe** Kennung, auch nach einem Neustart.
#[test]
fn die_kennung_bleibt_bei_einem_erneuten_versand() {
    let ordner = ordner();
    let kennung;
    {
        let nutzung = Nutzung::neu(&ordner);
        nutzung.zaehlen(
            "2026-12-05",
            "abap",
            "read",
            AgentArt::Other,
            Duration::from_millis(1),
            false,
        );
        let bericht = nutzung.bericht("2026-12-05").expect("Bericht");
        kennung = bericht.bericht_id.clone();
        assert_eq!(bericht.day, "2026-12-05");
        assert_eq!(bericht.zeilen.len(), 1);
        // Zweiter Aufruf: gleiche Kennung.
        assert_eq!(
            nutzung.bericht("2026-12-05").expect("Bericht").bericht_id,
            kennung
        );
        nutzung.speichern().expect("geschrieben");
    }
    // Nach dem Neustart ist es dieselbe Kennung – sonst zählte der Server
    // dieselben Zahlen ein zweites Mal.
    let nutzung = Nutzung::neu(&ordner);
    assert_eq!(
        nutzung.bericht("2026-12-05").expect("Bericht").bericht_id,
        kennung
    );
    // Und die Kennung ist eine UUID v4 (Fassung 4, Variante nach RFC 4122).
    assert_eq!(kennung.len(), 36, "{kennung}");
    assert_eq!(&kennung[14..15], "4", "{kennung}");
    assert!("89ab".contains(&kennung[19..20]), "{kennung}");
    let _ = std::fs::remove_dir_all(&ordner);
}

/// Zwei Berichte bekommen zwei Kennungen (Zufall, kein Zähler).
#[test]
fn jede_kennung_ist_eine_andere() {
    let eine = bericht_id();
    for _ in 0..50 {
        assert_ne!(bericht_id(), eine);
    }
    let mut gesehen = std::collections::BTreeSet::new();
    for _ in 0..200 {
        assert!(gesehen.insert(bericht_id()), "doppelte Kennung");
    }
}

/// Höchstens acht Tage: ältere fallen weg.
#[test]
fn hoechstens_acht_tage_bleiben() {
    let ordner = ordner();
    let nutzung = Nutzung::neu(&ordner);
    for tag in 1..=12 {
        nutzung.zaehlen(
            &format!("2026-12-{tag:02}"),
            "abap",
            "read",
            AgentArt::Other,
            Duration::from_millis(1),
            false,
        );
    }
    let tage = nutzung.tage();
    assert_eq!(tage.len(), TAGE_MAX);
    assert_eq!(tage.first().map(String::as_str), Some("2026-12-05"));
    assert_eq!(tage.last().map(String::as_str), Some("2026-12-12"));
    let _ = std::fs::remove_dir_all(&ordner);
}

/// Der Schalter aus räumt die Datei weg – es bleibt nichts liegen.
#[test]
fn ausschalten_vergisst_die_zaehler() {
    let ordner = ordner();
    let nutzung = Nutzung::neu(&ordner);
    nutzung.zaehlen(
        "2026-12-05",
        "abap",
        "read",
        AgentArt::Other,
        Duration::from_millis(1),
        false,
    );
    nutzung.speichern().expect("geschrieben");
    assert!(nutzung.pfad().exists());
    nutzung.leeren();
    assert!(!nutzung.pfad().exists(), "die Datei ist weg");
    assert!(nutzung.tage().is_empty(), "die Zähler sind weg");
    let _ = std::fs::remove_dir_all(&ordner);
}

/// Der Versatz streut über sechs Stunden und bleibt in seinen Grenzen.
#[test]
fn der_versatz_streut_ueber_sechs_stunden() {
    assert_eq!(versatz(0.0), Duration::ZERO);
    assert_eq!(versatz(0.5), Duration::from_secs(VERSATZ_SEKUNDEN / 2));
    assert_eq!(versatz(1.0), Duration::from_secs(VERSATZ_SEKUNDEN));
    // Ein Wert außerhalb 0…1 wird begrenzt, nicht zu etwas Absurdem.
    assert_eq!(versatz(-3.0), Duration::ZERO);
    assert_eq!(versatz(9.0), Duration::from_secs(VERSATZ_SEKUNDEN));
    assert_eq!(VERSATZ_SEKUNDEN, 6 * 60 * 60);
}

/// In der Datei steht kein Name und keine Kennung des Geräts – nur Zähler.
#[test]
fn die_datei_traegt_nur_zaehler() {
    let ordner = ordner();
    let nutzung = Nutzung::neu(&ordner);
    nutzung.zaehlen(
        "2026-12-05",
        "abap",
        "abap_read",
        AgentArt::ClaudeCode,
        Duration::from_millis(120),
        false,
    );
    nutzung.bericht("2026-12-05").expect("Bericht");
    nutzung.speichern().expect("geschrieben");
    let text = std::fs::read_to_string(nutzung.pfad()).expect("lesbar");
    for erwartet in [
        r#""2026-12-05""#,
        r#""entry": "abap""#,
        r#""tool": "abap_read""#,
        r#""agent": "claude-code""#,
        r#""reportId""#,
    ] {
        assert!(text.contains(erwartet), "{erwartet} fehlt in {text}");
    }
    for verboten in ["hostname", "device", "user", "token", "server"] {
        assert!(
            !text.to_lowercase().contains(verboten),
            "{verboten} steht in {text}"
        );
    }
    let _ = std::fs::remove_dir_all(&ordner);
}
