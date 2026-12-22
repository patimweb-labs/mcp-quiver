// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Tests für den Update-Hinweis und das Angebot (Aufgabe 34, 39).

use std::path::PathBuf;

use super::*;
use quiver_domain::updates::PaketArt;

/// Eine Aufstellung im Testordner: portable ZIP-Installation.
fn aufstellung(art: Installationsart) -> Aufstellung {
    Aufstellung {
        art,
        programm: PathBuf::from("/test/quiver"),
        schreibbar: true,
    }
}

fn paket(art: PaketArt, sha: &str) -> UpdatePaket {
    UpdatePaket {
        name: format!("quiver-0.3.0-linux-x86_64.{}", art.endung()),
        groesse: 1024,
        sha256: sha.to_string(),
        art: art.als_text().to_string(),
    }
}

const SHA: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn angebot(neueste: Option<&str>) -> UpdateAngebot {
    UpdateAngebot {
        aktuelle_version: String::from("0.2.0"),
        neueste_version: neueste.map(str::to_string),
        aenderungen: Some(String::from(
            "https://github.com/patimweb-labs/mcp-quiver/releases/tag/v0.3.0",
        )),
        pakete: vec![paket(PaketArt::Zip, SHA)],
    }
}

#[test]
fn eine_neuere_version_wird_angezeigt() {
    let lage = lage_aus(
        &angebot(Some("v0.3.0")),
        &Vorgaben::default(),
        "0.2.0",
        &aufstellung(Installationsart::Zip),
    );
    let UpdateLage::Verfuegbar {
        version,
        hinweis,
        aenderungen,
        angebot,
    } = lage
    else {
        panic!("erwartet: verfügbar, war {lage:?}");
    };
    assert_eq!(version, "0.3.0");
    assert_eq!(hinweis, "Version 0.3.0 ist verfügbar");
    assert!(aenderungen.is_some_and(|link| link.starts_with("https://")));
    // Ein passendes Paket: der Knopf darf erscheinen.
    assert!(matches!(angebot, Angebot::Bereit { .. }));
}

#[test]
fn ohne_neuere_version_gibt_es_nichts_zu_zeigen() {
    for neueste in [None, Some("0.2.0"), Some("0.1.0"), Some("kaputt")] {
        assert_eq!(
            lage_aus(
                &angebot(neueste),
                &Vorgaben::default(),
                "0.2.0",
                &aufstellung(Installationsart::Zip)
            ),
            UpdateLage::Keins,
            "{neueste:?}"
        );
    }
}

#[test]
fn ein_verwaltetes_geraet_mit_knopf_verweist_nicht_auf_die_verwaltung() {
    let vorgaben = Vorgaben {
        server_url: Some(String::from("https://quiver.example.test")),
        ..Vorgaben::default()
    };
    let lage = lage_aus(
        &angebot(Some("0.3.0")),
        &vorgaben,
        "0.2.0",
        &aufstellung(Installationsart::Zip),
    );
    let UpdateLage::Verfuegbar { hinweis, .. } = lage else {
        panic!("erwartet: verfügbar");
    };
    assert_eq!(hinweis, "Version 0.3.0 ist verfügbar");
}

#[test]
fn desktop_wartet_auf_klick_ausser_bei_ausdruecklicher_automatik() {
    for (wert, desktop, kopflos) in [
        (None, false, true),
        (Some(true), true, true),
        (Some(false), false, false),
    ] {
        let mut v = Vorgaben {
            update_automatisch: wert,
            ..Default::default()
        };
        assert_eq!(UpdateModus::NachKlick.automatisch(&v), desktop);
        assert_eq!(UpdateModus::Automatisch.automatisch(&v), kopflos);
        v.update_angebot = Some(false);
        assert!(!UpdateModus::NachKlick.automatisch(&v));
        assert!(!UpdateModus::Automatisch.automatisch(&v));
    }
}

#[test]
fn der_text_der_firma_geht_vor() {
    let vorgaben = Vorgaben {
        update_hinweis: Some(String::from("Bitte {version} über Intune holen")),
        ..Vorgaben::default()
    };
    let lage = lage_aus(
        &angebot(Some("0.3.0")),
        &vorgaben,
        "0.2.0",
        &aufstellung(Installationsart::Zip),
    );
    let UpdateLage::Verfuegbar { hinweis, .. } = lage else {
        panic!("erwartet: verfügbar");
    };
    assert_eq!(hinweis, "Bitte 0.3.0 über Intune holen");
}

#[test]
fn ein_link_ohne_https_wird_nicht_angeboten() {
    let mut angebot = angebot(Some("0.3.0"));
    angebot.aenderungen = Some(String::from("javascript:alert(1)"));
    let lage = lage_aus(
        &angebot,
        &Vorgaben::default(),
        "0.2.0",
        &aufstellung(Installationsart::Zip),
    );
    let UpdateLage::Verfuegbar { aenderungen, .. } = lage else {
        panic!("erwartet: verfügbar");
    };
    assert_eq!(aenderungen, None);
}

#[test]
fn die_abfrage_enthaelt_nur_unbedenkliche_zeichen() {
    assert_eq!(url_teil("0.3.0-rc.1 / ../x"), "0.3.0-rc.1..x");
}

// ------------------------------------------------------ Das Angebot (39)

#[test]
fn eine_vorgabe_schaltet_das_angebot_ab() {
    let vorgaben = Vorgaben {
        update_angebot: Some(false),
        ..Vorgaben::default()
    };
    let lage = lage_aus(
        &angebot(Some("0.3.0")),
        &vorgaben,
        "0.2.0",
        &aufstellung(Installationsart::Zip),
    );
    let UpdateLage::Verfuegbar { angebot, .. } = lage else {
        panic!("erwartet: verfügbar");
    };
    assert_eq!(
        angebot,
        Angebot::Keins {
            grund: AngebotGrund::Vorgabe
        },
        "der Hinweis bleibt, der Knopf nicht"
    );
}

#[test]
fn ohne_paket_fuer_diese_installation_gibt_es_keinen_knopf() {
    for art in [
        Installationsart::Msi,
        Installationsart::AppBundle,
        Installationsart::AppImage,
        Installationsart::TarGz,
    ] {
        let lage = lage_aus(
            &angebot(Some("0.3.0")),
            &Vorgaben::default(),
            "0.2.0",
            &aufstellung(art),
        );
        let UpdateLage::Verfuegbar { angebot, .. } = lage else {
            panic!("erwartet: verfügbar");
        };
        assert_eq!(
            angebot,
            Angebot::Keins {
                grund: AngebotGrund::KeinPaket
            },
            "{art:?}"
        );
    }
    // Ein Paket, das zu keiner Art passt, wird nicht angeboten.
    let mut falsch = angebot(Some("0.3.0"));
    falsch.pakete = vec![paket(PaketArt::Msi, SHA)];
    let lage = lage_aus(
        &falsch,
        &Vorgaben::default(),
        "0.2.0",
        &aufstellung(Installationsart::Zip),
    );
    let UpdateLage::Verfuegbar { angebot, .. } = lage else {
        panic!("erwartet: verfügbar");
    };
    assert!(matches!(
        angebot,
        Angebot::Keins {
            grund: AngebotGrund::KeinPaket
        }
    ));
}

#[test]
fn ohne_schreibrecht_fragt_das_system_nach_dem_passwort() {
    // Windows-ZIP im Systemordner, Bündel als root, deb und rpm: Knopf mit Rechten.
    let mut zip = aufstellung(Installationsart::Zip);
    zip.schreibbar = false;
    let mut buendel = aufstellung(Installationsart::AppBundle);
    buendel.schreibbar = false;
    let mut deb = aufstellung(Installationsart::Deb);
    deb.schreibbar = false;
    let mut rpm = aufstellung(Installationsart::Rpm);
    rpm.schreibbar = false;
    for (aufst, paketart) in [
        (zip, PaketArt::Zip),
        (buendel, PaketArt::Dmg),
        (deb, PaketArt::Deb),
        (rpm, PaketArt::Rpm),
    ] {
        let mut mit_paket = angebot(Some("0.3.0"));
        mit_paket.pakete = vec![paket(paketart, SHA)];
        let lage = lage_aus(&mit_paket, &Vorgaben::default(), "0.2.0", &aufst);
        let UpdateLage::Verfuegbar { angebot: knopf, .. } = lage else {
            panic!("erwartet: verfügbar");
        };
        assert!(
            matches!(knopf, Angebot::MitRechten { .. }),
            "{:?}: {knopf:?}",
            aufst.art
        );
        // Die Automatik fasst es nie an: sie spielt nur `Bereit` ein.
        let lage = lage_aus(&mit_paket, &Vorgaben::default(), "0.2.0", &aufst);
        assert_eq!(
            auto_schritt(&lage, &Vorgaben::default(), true, 0),
            AutoSchritt::Nichts,
            "{:?}",
            aufst.art
        );
    }
}

#[test]
fn deb_ohne_passendes_paket_und_unbekannte_installation_bleiben_ein_hinweis() {
    for (art, grund) in [
        (Installationsart::Deb, AngebotGrund::KeinPaket),
        (Installationsart::Unbekannt, AngebotGrund::Unbekannt),
    ] {
        let lage = lage_aus(
            &angebot(Some("0.3.0")),
            &Vorgaben::default(),
            "0.2.0",
            &aufstellung(art),
        );
        let UpdateLage::Verfuegbar { angebot, .. } = lage else {
            panic!("erwartet: verfügbar");
        };
        assert_eq!(angebot, Angebot::Keins { grund }, "{art:?}");
    }
}

#[test]
fn ein_paket_ohne_brauchbare_pruefsumme_wird_nicht_angeboten() {
    for (sha, groesse) in [
        (String::from("kurz"), 1024),
        (String::new(), 1024),
        (
            String::from("ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789"),
            1024,
        ),
        (SHA.to_string(), 0),
    ] {
        let mut falsch = angebot(Some("0.3.0"));
        falsch.pakete = vec![UpdatePaket {
            name: String::from("quiver-0.3.0-linux-x86_64.zip"),
            groesse,
            sha256: sha.clone(),
            art: String::from("zip"),
        }];
        let lage = lage_aus(
            &falsch,
            &Vorgaben::default(),
            "0.2.0",
            &aufstellung(Installationsart::Zip),
        );
        let UpdateLage::Verfuegbar { angebot, .. } = lage else {
            panic!("erwartet: verfügbar");
        };
        assert!(
            matches!(
                angebot,
                Angebot::Keins {
                    grund: AngebotGrund::KeinPaket
                }
            ),
            "{sha:?} / {groesse}"
        );
    }
}

#[test]
fn ein_paketname_mit_pfad_wird_nicht_genommen() {
    let mut falsch = angebot(Some("0.3.0"));
    falsch.pakete[0].name = String::from("../../quiver.zip");
    let lage = lage_aus(
        &falsch,
        &Vorgaben::default(),
        "0.2.0",
        &aufstellung(Installationsart::Zip),
    );
    let UpdateLage::Verfuegbar { angebot, .. } = lage else {
        panic!("erwartet: verfügbar");
    };
    assert!(matches!(
        angebot,
        Angebot::Keins {
            grund: AngebotGrund::KeinPaket
        }
    ));
}

// ------------------------------------------------------ Die Automatik (44)

/// Eine Lage mit einem Paket, das der Knopf tauschen würde.
fn bereit() -> UpdateLage {
    lage_aus(
        &angebot(Some("0.3.0")),
        &Vorgaben::default(),
        "0.2.0",
        &aufstellung(Installationsart::Zip),
    )
}

#[test]
fn die_automatik_spielt_ein_bereitstehendes_paket_ein() {
    assert!(matches!(
        bereit(),
        UpdateLage::Verfuegbar {
            angebot: Angebot::Bereit { .. },
            ..
        }
    ));
    assert_eq!(
        auto_schritt(&bereit(), &Vorgaben::default(), true, 0),
        AutoSchritt::Einspielen
    );
}

#[test]
fn die_automatik_wartet_solange_ein_agent_arbeitet() {
    assert_eq!(
        auto_schritt(&bereit(), &Vorgaben::default(), false, 0),
        AutoSchritt::Spaeter
    );
}

#[test]
fn die_automatik_gibt_nach_zwei_versuchen_auf() {
    assert_eq!(
        auto_schritt(&bereit(), &Vorgaben::default(), true, 1),
        AutoSchritt::Einspielen
    );
    assert_eq!(
        auto_schritt(&bereit(), &Vorgaben::default(), true, AUTO_VERSUCHE_MAX),
        AutoSchritt::Nichts,
        "sonst spielt die zurückgeholte Fassung die kaputte sofort wieder ein"
    );
}

#[test]
fn vorgaben_schalten_die_automatik_ab() {
    for vorgaben in [
        Vorgaben {
            update_automatisch: Some(false),
            ..Vorgaben::default()
        },
        Vorgaben {
            update_angebot: Some(false),
            ..Vorgaben::default()
        },
    ] {
        assert_eq!(
            auto_schritt(&bereit(), &vorgaben, true, 0),
            AutoSchritt::Nichts,
            "{vorgaben:?}"
        );
    }
}

#[test]
fn ohne_paket_gibt_es_nichts_einzuspielen() {
    let ohne = lage_aus(
        &angebot(Some("0.3.0")),
        &Vorgaben::default(),
        "0.2.0",
        &aufstellung(Installationsart::Deb),
    );
    for lage in [ohne, UpdateLage::Keins, UpdateLage::Unbekannt] {
        assert_eq!(
            auto_schritt(&lage, &Vorgaben::default(), true, 0),
            AutoSchritt::Nichts,
            "{lage:?}"
        );
    }
}

#[test]
fn die_versuche_zaehlen_je_version() {
    let profil = std::env::temp_dir().join(format!(
        "quiver-auto-versuche-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|dauer| dauer.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&profil).expect("Profil");
    assert_eq!(auto_versuche(&profil, "0.3.0"), 0);
    auto_versuch_zaehlen(&profil, "0.3.0").expect("gezählt");
    auto_versuch_zaehlen(&profil, "0.3.0").expect("gezählt");
    assert_eq!(auto_versuche(&profil, "0.3.0"), 2);
    // Eine neuere Version beginnt von vorn.
    assert_eq!(auto_versuche(&profil, "0.4.0"), 0);
    auto_versuch_zaehlen(&profil, "0.4.0").expect("gezählt");
    assert_eq!(auto_versuche(&profil, "0.4.0"), 1);
    let _ = std::fs::remove_dir_all(&profil);
}
