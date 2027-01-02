// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Der Umzug auf WyrmForge von der Anzeige bis zum abgelegten Programm.
//!
//! **Kein echtes Netz:** die Veröffentlichung ist eine Attrappe auf Loopback mit
//! eigenem Schlüssel, und abgelegt wird in einem Testordner.

#![cfg(unix)]

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::{routing::get, Router};
use quiver_client::update::{Angebot, Aufstellung, Installationsart};
use quiver_client::{umzug, Kern, KernKonfig, SpeicherTresor, UpdateLage};
use ring::signature::{Ed25519KeyPair, KeyPair as _};

const NEU: &str = "#!/bin/sh\nexit 0\n";
const ALT: &str = "#!/bin/sh\nexit 1\n";
const VERSION: &str = "99.0.0";

/// Ein ZIP mit einer ausführbaren Datei (gespeichert).
fn zip_mit(name: &str, inhalt: &[u8]) -> Vec<u8> {
    let mut daten = Vec::new();
    let kopf = daten.len();
    daten.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
    daten.extend_from_slice(&20u16.to_le_bytes());
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten.extend_from_slice(&0u32.to_le_bytes());
    daten.extend_from_slice(&(inhalt.len() as u32).to_le_bytes());
    daten.extend_from_slice(&(inhalt.len() as u32).to_le_bytes());
    daten.extend_from_slice(&(name.len() as u16).to_le_bytes());
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten.extend_from_slice(name.as_bytes());
    daten.extend_from_slice(inhalt);
    let verzeichnis = daten.len();
    let mut mitte = Vec::new();
    mitte.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
    mitte.extend_from_slice(&20u16.to_le_bytes());
    mitte.extend_from_slice(&20u16.to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u32.to_le_bytes());
    mitte.extend_from_slice(&(inhalt.len() as u32).to_le_bytes());
    mitte.extend_from_slice(&(inhalt.len() as u32).to_le_bytes());
    mitte.extend_from_slice(&(name.len() as u16).to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u32.to_le_bytes());
    mitte.extend_from_slice(&(kopf as u32).to_le_bytes());
    mitte.extend_from_slice(name.as_bytes());
    daten.extend_from_slice(&mitte);
    daten.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten.extend_from_slice(&1u16.to_le_bytes());
    daten.extend_from_slice(&1u16.to_le_bytes());
    daten.extend_from_slice(&(mitte.len() as u32).to_le_bytes());
    daten.extend_from_slice(&(verzeichnis as u32).to_le_bytes());
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten
}

fn rechte_setzen(pfad: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mut rechte = std::fs::metadata(pfad).expect("Rechte").permissions();
    rechte.set_mode(0o755);
    std::fs::set_permissions(pfad, rechte).expect("Rechte setzen");
}

struct Welt {
    ordner: PathBuf,
    aufstellung: Aufstellung,
    kern: Kern,
}

impl Welt {
    /// `gelistet` steht in der Liste, `geliefert` kommt beim Laden.
    async fn neu(name: &str, schluessel: u8, gelistet: &[u8], geliefert: Vec<u8>) -> Self {
        let ordner =
            std::env::temp_dir().join(format!("quiver-umzug-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        let programm = ordner.join("programm/quiver");
        std::fs::create_dir_all(programm.parent().unwrap()).unwrap();
        std::fs::write(&programm, ALT).unwrap();
        rechte_setzen(&programm);

        let system = quiver_domain::System::dieses();
        let arch = if system.arch == "x64" {
            "x86_64"
        } else {
            "arm64"
        };
        let paket = format!("wyrmforge-{VERSION}-{}-{arch}.zip", system.system);
        let inhalt = serde_json::json!({ "version": VERSION, "files": { &paket: {
            "name": paket, "size": gelistet.len(),
            "sha256": hex::encode(<sha2::Sha256 as sha2::Digest>::digest(gelistet)),
        }}})
        .to_string();
        let paar = |saat| Ed25519KeyPair::from_seed_unchecked(&[saat; 32]).unwrap();
        let liste = format!(
            "{}\n{inhalt}",
            hex::encode(paar(schluessel).sign(inhalt.as_bytes()))
        );
        let router = Router::new()
            .route(
                "/latest/download/update.txt",
                get(move || async move { liste }),
            )
            .route(
                &format!("/download/v{VERSION}/{paket}"),
                get(move || async move { geliefert }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let seite = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });

        let aufstellung = Aufstellung {
            art: Installationsart::Zip,
            programm,
            schreibbar: true,
        };
        let profil = ordner.join("profil");
        let kern = Kern::starten(KernKonfig {
            datenorte: quiver_client::Datenorte::unter(&profil),
            mcp_adresse: SocketAddr::from(([127, 0, 0, 1], 0)),
            tresor: Arc::new(SpeicherTresor::neu()),
            browser: Arc::new(quiver_client::SystemBrowser),
            vorgaben: quiver_client::Vorgaben::default(),
            aufstellung: aufstellung.clone(),
            freigabe_basis: None,
            umzug_quelle: Some(umzug::Quelle::auf_loopback(
                &seite,
                paar(7).public_key().as_ref(),
            )),
            profil,
        })
        .await
        .unwrap();
        Self {
            ordner,
            aufstellung,
            kern,
        }
    }

    fn lage(&self) -> UpdateLage {
        self.kern.modell().borrow().update.clone()
    }

    async fn angebot(&self) {
        let ende = Instant::now() + Duration::from_secs(20);
        while !matches!(
            self.lage(),
            UpdateLage::Umzug {
                angebot: Angebot::Bereit { .. },
                ..
            }
        ) {
            assert!(Instant::now() < ende, "{:?}", self.lage());
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    fn nachfolger(&self) -> Option<PathBuf> {
        umzug::nachfolger(&self.ordner.join("profil"), &self.aufstellung)
    }
}

impl Drop for Welt {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.ordner);
    }
}

#[tokio::test]
async fn ein_klick_stellt_wyrmforge_neben_quiver() {
    let paket = zip_mit("wyrmforge", NEU.as_bytes());
    let welt = Welt::neu("gut", 7, &paket, paket.clone()).await;
    welt.angebot().await;
    // Ohne Klick passiert nichts.
    assert_eq!(welt.nachfolger(), None);

    welt.kern.update_installieren().await.unwrap();
    assert_eq!(
        welt.lage(),
        UpdateLage::Umgezogen {
            version: VERSION.into()
        }
    );
    assert!(welt.lage().endet());
    let neu = welt.ordner.join("programm/wyrmforge");
    assert_eq!(welt.nachfolger(), Some(neu.clone()));
    assert_eq!(std::fs::read_to_string(neu).unwrap(), NEU);
    assert_eq!(
        std::fs::read_to_string(&welt.aufstellung.programm).unwrap(),
        ALT,
        "Quiver bleibt liegen"
    );
}

#[tokio::test]
async fn ein_veraendertes_oder_kaputtes_paket_zieht_nicht_um() {
    let gut = zip_mit("wyrmforge", NEU.as_bytes());
    let mut veraendert = gut.clone();
    let mitte = veraendert.len() / 2;
    veraendert[mitte] ^= 1;
    // Richtig unterschrieben, aber das Programm startet nicht.
    let startet_nicht = zip_mit("wyrmforge", ALT.as_bytes());
    for (name, gelistet, geliefert) in [
        ("veraendert", gut.clone(), veraendert),
        ("startet-nicht", startet_nicht.clone(), startet_nicht),
    ] {
        let welt = Welt::neu(name, 7, &gelistet, geliefert).await;
        welt.angebot().await;
        assert!(welt.kern.update_installieren().await.is_err(), "{name}");
        assert!(matches!(welt.lage(), UpdateLage::Fehler { .. }), "{name}");
        assert_eq!(welt.nachfolger(), None, "{name}");
        assert!(!welt.ordner.join("programm/wyrmforge").exists(), "{name}");
    }
}

#[tokio::test]
async fn eine_fremde_unterschrift_gibt_kein_angebot() {
    let paket = zip_mit("wyrmforge", NEU.as_bytes());
    let welt = Welt::neu("fremd", 8, &paket, paket.clone()).await;
    assert!(welt.kern.update_pruefen().await.is_err());
    assert!(!matches!(welt.lage(), UpdateLage::Umzug { .. }));
}
