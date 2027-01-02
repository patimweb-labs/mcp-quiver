// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Ein Server ohne API v2: kein stiller Rückfall auf v1.
//!
//! Der Client fragt nur v2-Wege. Antwortet der Server dort mit 404, ist er
//! älter als der Client. Dann bleibt alles, wie es ist – laufende Tools
//! laufen weiter, das Profil wird nicht angefasst – und der Client versucht
//! es periodisch erneut. Der Hinweis steht im Modell (und damit im Fenster).

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::http::{StatusCode, Uri};
use axum::Router;
use quiver_client::{Kern, KernKonfig, SpeicherTresor, Tresor};

const FRIST: Duration = Duration::from_secs(10);

async fn stiller_server() -> (String, Arc<Mutex<Vec<String>>>) {
    let gesehen = Arc::new(Mutex::new(Vec::new()));
    let merker = gesehen.clone();
    // Jeder Weg endet mit 404 – so, wie ein Server vor 0.8 auf `/api/v2`
    // antwortet.
    let router = Router::new().fallback(move |uri: Uri| {
        let merker = merker.clone();
        async move {
            merker
                .lock()
                .unwrap_or_else(|vergiftet| vergiftet.into_inner())
                .push(uri.path().to_string());
            StatusCode::NOT_FOUND
        }
    });
    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .expect("Port frei");
    let adresse = listener.local_addr().expect("Adresse");
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    (format!("http://{adresse}"), gesehen)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_aelterer_server_bekommt_keinen_rueckfall_auf_v1() {
    let ordner = tempfile::tempdir().expect("Ordner");
    let profil = ordner.path().join("profil");
    std::fs::create_dir_all(&profil).expect("Ordner");
    let (basis, gesehen) = stiller_server().await;

    // Ein eingebundenes Gerät: Adresse im Stand, Token im Tresor.
    let zustand = profil.join("state.json");
    std::fs::write(&zustand, format!(r#"{{"serverUrl":"{basis}"}}"#)).expect("schreibbar");
    let tresor = Arc::new(SpeicherTresor::neu());
    tresor
        .schreiben("geraet-token", "token-von-gestern")
        .expect("Tresor");

    let kern = Kern::starten(KernKonfig {
        profil: profil.clone(),
        datenorte: quiver_client::Datenorte::unter(&profil),
        mcp_adresse: SocketAddr::from(([127, 0, 0, 1], 0)),
        tresor: tresor.clone(),
        browser: Arc::new(quiver_client::SystemBrowser),
        vorgaben: quiver_client::Vorgaben::default(),
        freigabe_basis: None,
        umzug_quelle: None,
        aufstellung: quiver_client::update::Aufstellung::nicht_tauschen(),
    })
    .await
    .expect("Kern startet");

    // Der Stand, wie ihn der Kern geschrieben hat – er darf sich nicht ändern.
    let vorher = std::fs::read(&zustand).ok();

    let frist = Instant::now() + FRIST;
    while !kern.modell().borrow().server_zu_alt {
        assert!(
            Instant::now() < frist,
            "der Client merkt nicht, dass der Server zu alt ist"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // Klar gesagt, was zu tun ist – nicht nur „getrennt“.
    let modell = kern.modell().borrow().clone();
    match &modell.verbindung {
        quiver_client::Verbindung::Getrennt { fehler, .. } => {
            assert!(fehler.contains("älter als dieser Client"), "{fehler}");
            assert!(fehler.contains("0.8"), "{fehler}");
        }
        andere => panic!("erwartet: Getrennt, bekommen: {andere:?}"),
    }

    // Nur v2 (oder die offenen Anmeldeseiten) – nie `/api/v1`.
    let abgefragt = gesehen
        .lock()
        .unwrap_or_else(|vergiftet| vergiftet.into_inner())
        .clone();
    assert!(!abgefragt.is_empty(), "der Client hat nichts gefragt");
    for pfad in &abgefragt {
        assert!(
            pfad.starts_with("/api/v2/") || pfad.starts_with("/auth/"),
            "kein Rückfall auf v1: {pfad}"
        );
    }

    // Das Profil bleibt unberührt.
    let nachher = std::fs::read(&zustand).ok();
    assert_eq!(vorher, nachher, "state.json wurde angefasst");

    // Und es wird periodisch erneut versucht (Backoff 1 s, 2 s, …).
    let vorher = abgefragt.len();
    tokio::time::sleep(Duration::from_secs(3)).await;
    let nachher = gesehen
        .lock()
        .unwrap_or_else(|vergiftet| vergiftet.into_inner())
        .len();
    assert!(
        nachher > vorher,
        "kein erneuter Versuch ({vorher} → {nachher})"
    );

    kern.beenden().await;
}
