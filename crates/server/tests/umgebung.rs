// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Die englischen Namen der Umgebungsvariablen (0.8) und der Rückfall auf die
//! deutschen Namen aus 0.7.
//!
//! Geprüft wird die Zusage aus dem Auftrag: Eine **unveränderte** Konfiguration
//! mit den alten Namen zusammen mit den Vorgaben des neuen Dockerfiles ergibt
//! dieselbe Konfiguration wie heute – insbesondere den Datenpfad `/daten`.
//! Dafür gilt: ist der alte Name gesetzt, gewinnt er.

use std::collections::BTreeMap;

use quiver_domain::env::with_legacy_aus;

/// Die Paare (neu, Vorgabe des Abbilds, alt, Wert einer bestehenden Installation).
const PAARE: &[(&str, &str, &str, &str)] = &[
    ("QUIVER_DATA", "/data", "QUIVER_DATEN", "/daten"),
    (
        "QUIVER_ADDRESS",
        "0.0.0.0:8740",
        "QUIVER_ADRESSE",
        "127.0.0.1:8740",
    ),
    (
        "QUIVER_PUBLIC_URL",
        "https://quiver.example.test",
        "QUIVER_OEFFENTLICH",
        "https://hera.example.test",
    ),
    (
        "QUIVER_PROGRAMS",
        "/opt/quiver/tools",
        "QUIVER_PROGRAMME",
        "/programme",
    ),
    (
        "QUIVER_ENTRA_GROUP_NAMES",
        "aus",
        "QUIVER_ENTRA_GRUPPENNAMEN",
        "an",
    ),
    (
        "QUIVER_ENTRA_SECRET_FILE",
        "/data/entra-secret",
        "QUIVER_ENTRA_SECRET_DATEI",
        "/daten/entra-secret",
    ),
    (
        "QUIVER_LEGACY_DEVICES",
        "gesperrt",
        "QUIVER_ALTGERAETE",
        "erlaubt",
    ),
    (
        "QUIVER_SETUP",
        "mit-code",
        "QUIVER_EINRICHTUNG",
        "ohne-code",
    ),
];

fn quelle(werte: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let karte: BTreeMap<String, String> = werte
        .iter()
        .map(|(name, wert)| ((*name).to_string(), (*wert).to_string()))
        .collect();
    move |name| karte.get(name).cloned()
}

/// Neue Namen allein (frisches Dockerfile ohne Compose) gelten.
#[test]
fn die_neuen_namen_gelten_allein() {
    for (neu, vorgabe, alt, _) in PAARE {
        let lesen = quelle(&[(neu, vorgabe)]);
        assert_eq!(
            with_legacy_aus(lesen, neu, alt).as_deref(),
            Some(*vorgabe),
            "{neu}"
        );
    }
}

/// Die unveränderte Hera-Konfiguration (alte Namen) überstimmt die Vorgaben
/// des neuen Abbilds – der Datenpfad bleibt `/daten`.
#[test]
fn die_alte_konfiguration_bleibt_wirksam() {
    let mut werte: Vec<(&str, &str)> = PAARE
        .iter()
        .map(|(neu, vorgabe, _, _)| (*neu, *vorgabe))
        .collect();
    werte.extend(PAARE.iter().map(|(_, _, alt, alt_wert)| (*alt, *alt_wert)));
    let lesen = quelle(&werte);
    for (neu, _, alt, alt_wert) in PAARE {
        assert_eq!(
            with_legacy_aus(&lesen, neu, alt).as_deref(),
            Some(*alt_wert),
            "{alt} muss {neu} überstimmen"
        );
    }
    assert_eq!(
        with_legacy_aus(&lesen, "QUIVER_DATA", "QUIVER_DATEN").as_deref(),
        Some("/daten"),
        "der Datenordner einer vorhandenen Installation bleibt /daten"
    );
}

/// Das Dockerfile trägt die neuen Namen und den neuen Pfad – und keinen alten
/// mehr.
#[test]
fn das_dockerfile_traegt_die_neuen_namen() {
    let pfad = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Dockerfile");
    let text = std::fs::read_to_string(&pfad).expect("Dockerfile lesbar");
    for name in [
        "QUIVER_ADDRESS=",
        "QUIVER_PROGRAMS=",
        "QUIVER_DATA=",
        "QUIVER_ADMIN_DIST=",
        "QUIVER_TOOLS_BASE",
    ] {
        assert!(text.contains(name), "{name} fehlt im Dockerfile");
    }
    assert!(text.contains("QUIVER_DATA=/data"), "{text}");
    assert!(text.contains("VOLUME /data"), "{text}");
    for alt in [
        "QUIVER_ADRESSE",
        "QUIVER_PROGRAMME",
        "QUIVER_DATEN",
        "QUIVER_TOOLS_BASIS",
        "/daten",
    ] {
        assert!(!text.contains(alt), "{alt} steht noch im Dockerfile");
    }
}

/// `compose.yaml` nennt die neuen Namen und den neuen Pfad.
#[test]
fn die_compose_datei_traegt_die_neuen_namen() {
    let pfad = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../compose.yaml");
    let text = std::fs::read_to_string(&pfad).expect("compose.yaml lesbar");
    assert!(text.contains("QUIVER_DATA: /data"), "{text}");
    assert!(text.contains("quiver-daten:/data"), "{text}");
}
