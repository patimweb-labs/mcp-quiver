// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Tests für die Vorgaben der Firma (Aufgabe 34): Lesen, Prüfen, Verwerfen.
//!
//! Der Ort ist immer eine Datei im temporären Ordner – nie `/etc`,
//! `/Library` oder die Registry des Rechners.

use std::path::PathBuf;

use super::*;

fn ordner(tag: &str) -> PathBuf {
    // Zähler statt Uhr: unter macOS zählt sie nur in Mikrosekunden.
    static ZAEHLER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let nummer = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let pfad = std::env::temp_dir().join(format!(
        "quiver-vorgaben-{}-{tag}-{nummer}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&pfad).ok();
    std::fs::create_dir_all(&pfad).unwrap();
    pfad
}

#[test]
fn json_wird_gelesen_und_bereinigt() {
    let vorgaben = aus_json(
        r#"{"ServerUrl":"https://quiver.example.test/","Autostart":true,"UpdateHinweis":"Neue Version {version}"}"#,
    )
    .bereinigen();
    assert_eq!(
        vorgaben.server_url.as_deref(),
        Some("https://quiver.example.test")
    );
    assert_eq!(vorgaben.autostart, Some(true));
    assert_eq!(
        vorgaben.update_hinweis.as_deref(),
        Some("Neue Version {version}")
    );
    assert!(vorgaben.verwaltet());
    assert!(Vorgaben::default().ist_leer());
    assert!(!Vorgaben::default().verwaltet());
}

#[test]
fn eine_ungueltige_adresse_wird_ignoriert_und_der_rest_bleibt() {
    let vorgaben = aus_json(r#"{"ServerUrl":"ftp://example.test","Autostart":false}"#).bereinigen();
    assert_eq!(vorgaben.server_url, None);
    assert_eq!(vorgaben.autostart, Some(false));
    // http nur auf der eigenen Maschine.
    let loopback = aus_json(r#"{"ServerUrl":"http://127.0.0.1:8080"}"#).bereinigen();
    assert_eq!(
        loopback.server_url.as_deref(),
        Some("http://127.0.0.1:8080")
    );
    let fremd = aus_json(r#"{"ServerUrl":"http://example.test"}"#).bereinigen();
    assert_eq!(fremd.server_url, None);
}

#[test]
fn ein_mehrzeiliger_hinweis_wird_eine_zeile() {
    let vorgaben =
        aus_json(r#"{"UpdateHinweis":"Bitte\nüber\tIntune  installieren"}"#).bereinigen();
    assert_eq!(
        vorgaben.update_hinweis.as_deref(),
        Some("Bitte über Intune installieren")
    );
    let leer = aus_json(r#"{"UpdateHinweis":"   "}"#).bereinigen();
    assert_eq!(leer.update_hinweis, None);
}

#[test]
fn schalter_werden_verstanden() {
    for (text, erwartet) in [
        ("1", Some(true)),
        ("0", Some(false)),
        ("true", Some(true)),
        ("an", Some(true)),
        ("aus", Some(false)),
        ("vielleicht", None),
    ] {
        assert_eq!(bool_lesen(text), erwartet, "{text}");
    }
}

#[test]
fn eine_datei_wird_gelesen() {
    let ordner = ordner("datei");
    let pfad = ordner.join("vorgaben.json");
    std::fs::write(
        &pfad,
        r#"{"ServerUrl":"https://quiver.example.test","Autostart":true}"#,
    )
    .unwrap();
    let vorgaben = lesen(&Ort::Datei(pfad));
    assert_eq!(
        vorgaben.server_url.as_deref(),
        Some("https://quiver.example.test")
    );
    assert_eq!(vorgaben.autostart, Some(true));
    // Eine fehlende Datei heißt: keine Vorgaben.
    assert!(lesen(&Ort::Datei(ordner.join("fehlt.json"))).ist_leer());
    let _ = std::fs::remove_dir_all(&ordner);
}

#[test]
fn eine_plist_wird_gelesen() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>ServerUrl</key>
	<string>https://quiver.example.test</string>
	<key>Autostart</key>
	<true/>
	<key>UpdateHinweis</key>
	<string>Neue Version {version} über Intune</string>
	<key>Etwas</key>
	<integer>3</integer>
</dict>
</plist>
"#;
    let vorgaben = aus_plist(text).bereinigen();
    assert_eq!(
        vorgaben.server_url.as_deref(),
        Some("https://quiver.example.test")
    );
    assert_eq!(vorgaben.autostart, Some(true));
    assert_eq!(
        vorgaben.update_hinweis.as_deref(),
        Some("Neue Version {version} über Intune")
    );
    // Werte mit XML-Ersetzungen kommen heil an.
    let werte = plist_werte("<key>UpdateHinweis</key><string>a &amp; b</string>");
    assert_eq!(
        werte.get("UpdateHinweis").map(String::as_str),
        Some("a & b")
    );
}

/// Das Angebot (Aufgabe 39) ist ein eigener Schalter – in allen drei Formen.
#[test]
fn das_update_angebot_wird_gelesen() {
    let json = aus_json(r#"{"UpdateAngebot":false}"#).bereinigen();
    assert_eq!(json.update_angebot, Some(false));
    assert!(json.verwaltet(), "ein Schalter ist eine Vorgabe");
    // In JSON und plist ist es ein echter Schalter (true/false); Text wie
    // „aus“ gilt nur in der Registry.
    assert_eq!(aus_json(r#"{"UpdateAngebot":"aus"}"#).update_angebot, None);
    // Unsinn wird verworfen und ändert nichts.
    assert_eq!(
        aus_json(r#"{"UpdateAngebot":"vielleicht"}"#).update_angebot,
        None
    );

    let plist = aus_plist("<key>UpdateAngebot</key><false/><key>Autostart</key><true/>");
    assert_eq!(plist.update_angebot, Some(false));
    assert_eq!(plist.autostart, Some(true));

    let mut werte = BTreeMap::new();
    werte.insert(String::from("UpdateAngebot"), String::from("0"));
    let registry = aus_werten(&werte);
    assert_eq!(registry.update_angebot, Some(false));
    assert_eq!(registry.autostart, None);

    // Ohne Angabe gilt: das Angebot ist an (Vorgabe des Clients).
    assert_eq!(Vorgaben::default().update_angebot, None);
}

/// Die Automatik (Aufgabe 44) ist ein eigener Schalter – in allen drei
/// Formen, Standard an, und ohne Angebot ist sie aus.
#[test]
fn die_update_automatik_wird_gelesen() {
    assert!(Vorgaben::default().update_automatisch(), "Standard: an");
    let json = aus_json(r#"{"UpdateAutomatic":false}"#).bereinigen();
    assert_eq!(json.update_automatisch, Some(false));
    assert!(!json.update_automatisch());
    assert!(json.verwaltet(), "ein Schalter ist eine Vorgabe");
    assert_eq!(
        aus_json(r#"{"UpdateAutomatisch":false}"#).update_automatisch,
        Some(false),
        "der deutsche Name gilt auch"
    );
    let plist = aus_plist("<key>UpdateAutomatic</key><false/>");
    assert_eq!(plist.update_automatisch, Some(false));
    let mut werte = BTreeMap::new();
    werte.insert(String::from("UpdateAutomatic"), String::from("0"));
    assert_eq!(aus_werten(&werte).update_automatisch, Some(false));

    // Ohne Angebot kein Einspielen, auch wenn die Automatik an ist.
    let ohne_angebot = aus_json(r#"{"UpdateOffer":false,"UpdateAutomatic":true}"#);
    assert!(!ohne_angebot.update_automatisch());
}

#[test]
fn registry_werte_werden_gelesen() {
    let mut werte = BTreeMap::new();
    werte.insert(String::from("ServerUrl"), String::from("https://a.test"));
    werte.insert(String::from("Autostart"), String::from("1"));
    let vorgaben = aus_werten(&werte).bereinigen();
    assert_eq!(vorgaben.server_url.as_deref(), Some("https://a.test"));
    assert_eq!(vorgaben.autostart, Some(true));
    assert_eq!(vorgaben.update_hinweis, None);
}

/// Die anonyme Nutzungsstatistik (Aufgabe 41) ist eine Vorgabe wie die
/// anderen – und sie geht dem Schalter im Fenster vor.
#[test]
fn die_nutzungsstatistik_wird_vorgelesen() {
    // Ohne Vorgabe entscheidet der Schalter im Fenster (Standard: an).
    assert_eq!(Vorgaben::default().usage_report, None);
    assert!(Vorgaben::default().nutzung_erlaubt(true));
    assert!(!Vorgaben::default().nutzung_erlaubt(false));

    // Vorgabe „aus“ schlägt den Schalter – in beide Richtungen lesbar.
    let json = aus_json(r#"{"UsageReport":false}"#).bereinigen();
    assert_eq!(json.usage_report, Some(false));
    assert!(!json.nutzung_erlaubt(true), "die Vorgabe geht vor");
    assert!(Vorgaben {
        usage_report: Some(true),
        ..Vorgaben::default()
    }
    .nutzung_erlaubt(false));

    // plist (macOS) und Registry (Windows) nennen sie genauso.
    let plist = aus_plist("<key>UsageReport</key><false/>");
    assert_eq!(plist.usage_report, Some(false));
    let mut werte = BTreeMap::new();
    werte.insert(String::from("UsageReport"), String::from("0"));
    assert_eq!(aus_werten(&werte).usage_report, Some(false));

    // In JSON ist es ein echter Schalter; Text gilt nur in der Registry.
    assert_eq!(aus_json(r#"{"UsageReport":"aus"}"#).usage_report, None);
}

/// Die ausgelieferten Vorlagen in `verteilung/vorgaben/` werden wirklich
/// gelesen – eine Datei, die niemand lesen kann, ist keine Vorlage.
#[test]
fn die_vorlagen_im_repo_werden_gelesen() {
    let wurzel = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let json = std::fs::read_to_string(wurzel.join("verteilung/vorgaben/policy.json"))
        .expect("policy.json");
    let vorgaben = aus_json(&json).bereinigen();
    assert_eq!(
        vorgaben.server_url.as_deref(),
        Some("https://quiver.example.test")
    );
    assert_eq!(vorgaben.autostart, Some(true));
    assert_eq!(vorgaben.update_angebot, Some(false));
    // Aufgabe 41: die Nutzungsstatistik steht in der Vorlage.
    assert_eq!(vorgaben.usage_report, Some(true));

    let plist = std::fs::read_to_string(
        wurzel.join("verteilung/vorgaben/de.weppelmann.mcp-quiver.mobileconfig"),
    )
    .expect("mobileconfig");
    let vorgaben = aus_plist(&plist).bereinigen();
    assert_eq!(
        vorgaben.server_url.as_deref(),
        Some("https://quiver.example.test")
    );
    assert_eq!(vorgaben.autostart, Some(true));
    assert_eq!(vorgaben.update_angebot, Some(false));
    assert_eq!(vorgaben.usage_report, Some(true));

    // Die ADMX-Vorlage nennt jede Richtlinie, die der Client liest.
    let admx = std::fs::read_to_string(wurzel.join("verteilung/vorgaben/quiver.admx"))
        .expect("quiver.admx");
    for name in [
        "ServerUrl",
        "Autostart",
        "UpdateHinweis",
        "UpdateAngebot",
        "UpdateAutomatisch",
        "UsageReport",
    ] {
        assert!(
            admx.contains(&format!("valueName=\"{name}\"")),
            "{name} fehlt"
        );
    }
}
