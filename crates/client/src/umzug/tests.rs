// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

use super::*;

struct Ordner(PathBuf);

impl Ordner {
    fn neu(name: &str) -> Self {
        let pfad =
            std::env::temp_dir().join(format!("quiver-umzug-{name}-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&pfad).unwrap();
        Self(pfad)
    }

    fn datei(&self, name: &str, inhalt: &str) -> PathBuf {
        let pfad = self.0.join(name);
        std::fs::create_dir_all(pfad.parent().unwrap()).unwrap();
        std::fs::write(&pfad, inhalt).unwrap();
        pfad
    }
}

impl Drop for Ordner {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn quiver(art: Installationsart, programm: impl Into<PathBuf>) -> Aufstellung {
    Aufstellung {
        art,
        programm: programm.into(),
        schreibbar: true,
    }
}

#[test]
fn jede_installationsart_hat_ihren_ort() {
    let heim = Path::new("/heim");
    let orte = |art, programm: &str| ablagen(&quiver(art, programm), Some(heim));
    assert_eq!(
        orte(Installationsart::AppBundle, "/Applications/quiver.app"),
        [
            PathBuf::from("/Applications/wyrmforge.app"),
            PathBuf::from("/heim/Applications/wyrmforge.app")
        ]
    );
    assert_eq!(
        orte(Installationsart::AppImage, "/a/mcp-quiver.AppImage")[0],
        PathBuf::from("/a/wyrmforge.AppImage")
    );
    assert_eq!(
        orte(Installationsart::Deb, "/usr/bin/quiver"),
        [PathBuf::from("/usr/bin/wyrmforge")]
    );
    assert!(orte(Installationsart::Unbekannt, "/a/quiver").is_empty());
    assert_eq!(
        programm_in(Path::new("/Applications/wyrmforge.app")),
        PathBuf::from("/Applications/wyrmforge.app/Contents/MacOS/wyrmforge")
    );
    #[cfg(windows)]
    assert_eq!(
        orte(Installationsart::Msi, "C:\\x\\Programs\\quiver\\quiver.exe"),
        [heim.join("Programs/wyrmforge").join("wyrmforge.exe")]
    );
}

#[test]
fn die_verwaltung_behaelt_ihre_geraete() {
    let fest = Aufstellung {
        schreibbar: false,
        ..quiver(Installationsart::AppBundle, "/Applications/quiver.app")
    };
    assert!(aufstellung(&fest, false).schreibbar);
    assert!(!aufstellung(&fest, true).schreibbar);
}

#[test]
fn wyrmforge_kommt_neben_quiver_und_quiver_bleibt() {
    let ordner = Ordner::neu("daneben");
    let alt = ordner.datei("programme/quiver", "quiver");
    let neu = ordner.datei("neu/wyrmforge", "wyrmforge");
    let auf = quiver(Installationsart::TarGz, &alt);
    let profil = ordner.0.join("profil");
    std::fs::create_dir_all(&profil).unwrap();

    let ablage = danebenstellen(&neu, &auf, Some(&ordner.0)).unwrap();
    assert_eq!(ablage.parent(), alt.parent());
    assert_eq!(std::fs::read_to_string(&ablage).unwrap(), "wyrmforge");
    assert_eq!(std::fs::read_to_string(&alt).unwrap(), "quiver");

    // Ohne Marke bleibt Quiver Quiver, auch wenn WyrmForge daneben liegt.
    assert_eq!(nachfolger_in(&profil, &auf, None), None);
    std::fs::write(profil.join(MARKE), b"").unwrap();
    assert_eq!(nachfolger_in(&profil, &auf, None), Some(ablage.clone()));
    // WyrmForge wieder entfernt: Quiver startet wie früher.
    std::fs::remove_file(&ablage).unwrap();
    assert_eq!(nachfolger_in(&profil, &auf, None), None);
}

#[cfg(unix)]
#[test]
fn ohne_schreibrecht_neben_quiver_kommt_es_zum_benutzer() {
    let ordner = Ordner::neu("benutzer");
    let neu = ordner.datei("neu/wyrmforge", "wyrmforge");
    let auf = quiver(Installationsart::TarGz, "/proc/quiver");
    let ablage = danebenstellen(&neu, &auf, Some(&ordner.0)).unwrap();
    assert_eq!(ablage, ordner.0.join(".local/lib/wyrmforge/wyrmforge"));
}

#[test]
fn das_startmenue_zeigt_auf_das_neue_programm() {
    let ordner = Ordner::neu("menue");
    let arbeit = ordner.0.join("entpackt");
    ordner.datei(
        "entpackt/neu/wyrmforge-1/share/applications/de.weppelmann.wyrmforge.desktop",
        "[Desktop Entry]\nName=WyrmForge\nExec=wyrmforge\n",
    );
    ordner.datei(
        "entpackt/neu/wyrmforge-1/share/icons/hicolor/64x64/apps/de.weppelmann.wyrmforge.png",
        "bild",
    );
    let daten = ordner.0.join("daten");
    startmenue_in(&arbeit, Path::new("/mein ort/wyrmforge"), &daten).unwrap();
    assert_eq!(
        std::fs::read_to_string(daten.join("applications/de.weppelmann.wyrmforge.desktop"))
            .unwrap(),
        "[Desktop Entry]\nName=WyrmForge\nExec=\"/mein ort/wyrmforge\"\n"
    );
    assert!(daten
        .join("icons/hicolor/64x64/apps/de.weppelmann.wyrmforge.png")
        .is_file());
}

/// Nur ein Server, der sich WyrmForge nennt, löst den Umzug aus.
#[tokio::test]
async fn nur_ein_wyrmforge_server_loest_den_umzug_aus() {
    use axum::{routing::get, Router};
    for (antwort, erwartet) in [
        (Some(r#"{"entra":false,"root":true}"#), false),
        (Some(r#"{"root":true,"product":"anderes"}"#), false),
        (Some(r#"{"root":true,"product":"wyrmforge"}"#), true),
        // Ein Server aus der Zeit vor diesem Weg.
        (None, false),
    ] {
        let router = match antwort {
            Some(text) => {
                Router::new().route(v2::SIGN_IN_METHODS, get(move || async move { text }))
            }
            None => Router::new(),
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let basis = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        let http = reqwest::Client::new();
        assert_eq!(ist_wyrmforge(&http, &basis).await.unwrap(), erwartet);
    }
}
