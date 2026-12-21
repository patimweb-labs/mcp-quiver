// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Server von mcp-quiver: Bibliothek, Zuweisung, Verteilung, Anmeldung.
//!
//! Der Vertrag (Pfade, Rümpfe) steht in `quiver-protocol`, die Regeln (Soll
//! berechnen, Widersprüche, Prioritäten) in `quiver-domain`. Hier steht nur,
//! wie beides über HTTP und SQLite zusammenkommt.
//!
//! Seit Aufgabe 20 gibt es zwei Wege:
//! - **Entra** (ADR 0002): der Server ist der einzige OIDC-Client, Geräte
//!   bekommen nach der Bestätigung im Browser einen Einmal-Code.
//! - **Einmal-Codes** ohne Entra (MVP): Admin erzeugt Codes in der Verwaltung.
//!
//! Die Verwaltung meldet sich mit einer Sitzung an (Root per Passwort oder ein
//! Entra-Benutzer mit Rolle `admin`). Einen Admin-Schlüssel gibt es nicht mehr.
//!
//! ```no_run
//! # async fn beispiel() -> anyhow::Result<()> {
//! use quiver_server::{app, Konfig};
//!
//! let router = app(Konfig::neu("./daten")).await?;
//! # Ok(())
//! # }
//! ```

mod abgleich;
mod admin;
mod anmeldung;
mod auth;
pub mod benutzer;
pub mod betrieb;
mod config;
mod drossel;
pub use config::datenordner;
mod einrichtung;
pub mod entra_schluessel;
mod fehler;
mod freigabe;
mod geraet;
mod graph;
mod grenzen;
mod hilfen;
mod host;
mod kopfzeilen;
mod krypto;
mod mir;
mod nutzung;
mod oidc;
pub mod pfade;
mod programme;
pub mod rechte;
mod refresh;
mod seiten;
mod sitzung;
mod speicher;
pub mod spur;
pub mod uebersetzung;
pub mod unterbefehl;
mod updates;
pub mod zugriff;
mod zuordnung;
mod zustand;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use axum::extract::DefaultBodyLimit;
use axum::middleware;
use axum::routing::{get, post, put};
use axum::Router;
use quiver_domain::{Geraet, GeraetId, Soll};
use rusqlite::Connection;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::timeout::RequestBodyTimeoutLayer;
use tower_http::trace::TraceLayer;

use zustand::Zustand;

pub use anmeldung::{OFFENE_VORGAENGE_JE_ADRESSE, OFFENE_VORGAENGE_MAX};
pub use config::{
    Ausweis, EntraKonfig, Konfig, Uhr, UpdateKonfig, GRAPH_BASIS, GRAPH_SCOPE, UPDATE_ABSTAND,
    UPDATE_QUELLE, UPDATE_STREUUNG,
};
pub use entra_schluessel::{EntraSchluessel, ZertifikatStand};
pub use fehler::{Ergebnis, FehlerAntwort};
pub use freigabe::{ANFRAGE_ABSTAND_SEKUNDEN, ANFRAGE_MAX_OFFEN, ANFRAGE_SEKUNDEN};
pub use host::GESUND;
pub use krypto::Schluessel;
pub use programme::nur_fremde;
pub use speicher::SCHEMA_VERSION;
pub use zustand::{NUTZUNG_BERICHTE_JE_TAG, STROEME_GESAMT, STROEME_JE_GERAET};

/// Rumpfgrenze für alle Wege außer Einträgen.
pub const RUMPF_STANDARD: usize = 64 * 1024;
/// Rumpfgrenze für Einträge: `server.json` ist größer als 64 KB.
pub const RUMPF_EINTRAEGE: usize = 256 * 1024;
/// So lange darf ein Client an einem Rumpf senden.
pub const RUMPF_ZEIT: Duration = Duration::from_secs(30);

/// Alles aufbauen, was der Server braucht; der Aufrufer bindet selbst.
///
/// Startet **keine** Hintergrundläufe – das macht [`app_mit_hintergrund`],
/// damit Tests nicht nebenbei Netzaufrufe auslösen.
pub async fn app(konfig: Konfig) -> anyhow::Result<Router> {
    let (router, _) = bauen(konfig).await?;
    Ok(router)
}

/// Wie [`app`], plus stündliche Nachprüfung und Beobachtung der Datenbank
/// (`PRAGMA data_version`, höchstens 2 s Verzug).
pub async fn app_mit_hintergrund(konfig: Konfig) -> anyhow::Result<Router> {
    let (router, _) = app_mit_hintergrund_und_abschalter(konfig).await?;
    Ok(router)
}

/// Wie [`app_mit_hintergrund`], plus [`Abschalter`] für ein geordnetes Ende.
///
/// Der Abschalter beendet die Ereignis-Ströme sofort und schreibt beim
/// Herunterfahren das WAL in die Datenbank zurück (siehe [`Abschalter::abschluss`]).
pub async fn app_mit_hintergrund_und_abschalter(
    konfig: Konfig,
) -> anyhow::Result<(Router, Abschalter)> {
    let (router, zustand) = bauen(konfig).await?;
    let beobachter = {
        let zustand = zustand.clone();
        tokio::spawn(programme::beobachten(
            zustand.programme.clone(),
            programme::PROGRAMME_ABSTAND,
            move || zustand.melde_aenderung(),
        ))
    };
    let aufgaben = vec![
        tokio::spawn(refresh::hintergrund(zustand.clone())),
        tokio::spawn(beobachte_datenbank(zustand.clone())),
        tokio::spawn(updates::hintergrund(zustand.clone())),
        beobachter,
    ];
    Ok((router, Abschalter { zustand, aufgaben }))
}

/// Das geordnete Ende des Servers.
///
/// `ende_jetzt` beendet alle offenen Ereignis-Ströme (sie sollen nicht auf ein
/// Zeitlimit warten müssen). `abschluss` beendet die Hintergrundläufe und
/// schreibt das WAL zurück.
pub struct Abschalter {
    zustand: Arc<Zustand>,
    aufgaben: Vec<tokio::task::JoinHandle<()>>,
}

impl Abschalter {
    /// Alle Ereignis-Ströme sofort beenden (SIGTERM, Strg+C).
    pub fn ende_jetzt(&self) {
        self.zustand.beenden();
    }

    /// Nach dem letzten Aufruf: Hintergrundläufe anhalten und WAL zurückführen.
    pub async fn abschluss(mut self) {
        for aufgabe in self.aufgaben.drain(..) {
            aufgabe.abort();
        }
        // `abort` wirkt beim nächsten Haltepunkt; aufräumen dauert nicht lang.
        tokio::time::sleep(Duration::from_millis(20)).await;
        let conn = sperre(&self.zustand.db);
        match conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |zeile| {
            Ok((zeile.get::<_, i64>(0)?, zeile.get::<_, i64>(1)?))
        }) {
            Ok((0, _)) => tracing::info!("WAL in die Datenbank zurückgeschrieben"),
            Ok((_, seiten)) => {
                tracing::warn!("WAL-Checkpoint unvollständig ({seiten} Seiten offen)")
            }
            Err(fehler) => tracing::warn!("WAL-Checkpoint nicht möglich: {fehler}"),
        }
    }
}

async fn bauen(konfig: Konfig) -> anyhow::Result<(Router, Arc<Zustand>)> {
    rechte::ordner_anlegen(&konfig.daten)?;
    let conn = speicher::oeffnen(&konfig.daten.join("quiver.db"))?;
    // Die Prüfspur ist eine Kette: beim Start wird sie nachgerechnet, damit ein
    // Bruch nicht erst auffällt, wenn ihn jemand sucht.
    match speicher::pruefspur_pruefen(&conn) {
        Ok(stand) if stand.unveraendert => {
            tracing::info!("Prüfspur unverändert ({} Einträge)", stand.zeilen)
        }
        Ok(stand) => tracing::warn!(
            "Prüfspur wurde verändert ({} Einträge geprüft)",
            stand.zeilen
        ),
        Err(fehler) => tracing::warn!("Prüfspur nicht prüfbar: {fehler}"),
    }
    let schluessel = Schluessel::laden(&konfig.daten)?;
    // Aufgabe 41: alte Summen der Nutzung weg (beim Start und danach täglich).
    let heute = quiver_protocol::tag_aus_sekunden(hilfen::jetzt().unix_timestamp());
    match speicher::nutzung_aufraeumen(&conn, &heute) {
        Ok((0, 0)) => {}
        Ok((summen, berichte)) => tracing::info!(
            "Nutzung: {summen} alte Summen und {berichte} alte Berichtskennungen entfernt"
        ),
        Err(fehler) => tracing::warn!("Nutzung nicht aufgeräumt: {fehler}"),
    }
    let oidc = match konfig.entra.clone() {
        Some(entra) => Some(Arc::new(oidc::Oidc::neu(entra)?)),
        None => None,
    };
    // Gruppennamen gibt es nur mit Schalter (Aufgabe 30); sonst kein Client
    // und damit auch keine Anfrage.
    let graph = match konfig.entra.as_ref().filter(|entra| entra.gruppen_namen) {
        Some(entra) => Some(Arc::new(graph::Graph::neu(&entra.graph_basis)?)),
        None => None,
    };
    let ist_https = konfig.ist_https();
    let dist = konfig.admin_dist.clone().filter(|pfad| {
        let da = pfad.is_dir();
        if !da {
            tracing::warn!(
                "Admin-Oberfläche {} fehlt, es gibt nur die API",
                pfad.display()
            );
        }
        da
    });
    // Der Dummy-Hash für unbekannte E-Mails entsteht **beim Start** und auf
    // einer blockierenden Aufgabe (Aufgabe 26, Punkt 4) – nicht beim ersten
    // Rateversuch und nicht im Async-Faden.
    let dummy = tokio::task::spawn_blocking(benutzer::dummy_hash_erzeugen)
        .await
        .map_err(|fehler| anyhow::anyhow!("Dummy-Hash nicht baubar: {fehler}"))??;
    let daten = konfig.daten.clone();
    let rumpf_zeit = konfig.rumpf_zeit;
    let zustand = Arc::new(Zustand::neu(conn, konfig, schluessel, oidc, graph, dummy));
    // Aufgabe 37: was das Abbild mitbringt und was der Betreiber abgelegt hat.
    // Fehlt alles, sagt der Start das deutlich – die Geräte bekommen dann kein
    // Programm, und der Grund steht im Log.
    let stand = zustand.programme.stand();
    if stand.starts_with("keine Programme") {
        tracing::warn!(
            "Es liegen keine Programme bereit: {stand}. Geräte, deren Einträge ein \
             quiver-Programm nennen, bekommen nichts (die Konfiguration bleibt)."
        );
    } else {
        tracing::info!("Programme bereit: {stand}");
    }
    // Aufgabe 43: die Einträge der eigenen Werkzeuge auf den Stand des Abbilds
    // bringen – einmal beim Start, nicht im Betrieb. Fehlt die Datei (ältere
    // Fassung) oder stimmt etwas nicht, bleibt alles, wie es ist.
    abgleich::beim_start(&zustand).await;
    // Die Paketablage der Updates auf die Gesamtgrenze bringen, bevor der
    // Betrieb beginnt: die älteste Version weicht zuerst.
    let frei = updates::ablage_aufraeumen(
        &daten.join("updates"),
        None,
        zustand.konfig.updates.pakete_gesamt_max,
    );
    if frei > 0 {
        tracing::info!("{frei} Bytes alter Update-Pakete entfernt");
    }
    // Erst jetzt, wenn Datenbank, `-wal`, `-shm` und Schlüssel da sind: die
    // Rechte nachziehen (Symlinks werden nicht verfolgt).
    if let Err(fehler) = rechte::daten_pruefen(&daten) {
        tracing::warn!("Rechte in {} nicht prüfbar: {fehler}", daten.display());
    }
    let wache = zustand.clone();
    let router = router(zustand.clone(), dist)
        .layer(DefaultBodyLimit::max(RUMPF_STANDARD))
        .layer(RequestBodyTimeoutLayer::new(rumpf_zeit))
        .layer(middleware::from_fn_with_state(wache, host::host_wache))
        .layer(middleware::from_fn(move |req, next| {
            kopfzeilen::sicherheits_kopfzeilen(ist_https, req, next)
        }));
    Ok((router, zustand))
}

/// Welche Fassung der API gebaut wird: **v1** (deutsch, unverändert) oder
/// **v2** (englisch). Beide rufen dieselben Handler auf; nur der Weg ist ein
/// anderer. Die Antworten von v1 übersetzt [`uebersetzung::v1_schicht`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fassung {
    V1,
    V2,
}

impl Fassung {
    /// Der eine oder der andere Weg.
    fn weg(self, v1: &'static str, v2: &'static str) -> &'static str {
        match self {
            Fassung::V1 => v1,
            Fassung::V2 => v2,
        }
    }

    fn praefix(self) -> &'static str {
        match self {
            Fassung::V1 => "/v1",
            Fassung::V2 => "/v2",
        }
    }
}

fn router(zustand: Arc<Zustand>, dist: Option<PathBuf>) -> Router {
    // Der Browser-Weg der Anmeldung (kein /api: der Browser folgt den
    // Weiterleitungen von Entra). Jede Seite gibt es unter dem alten und dem
    // englischen Namen; `/auth/callback` bleibt allein, weil die Adresse in
    // Entra registriert ist.
    let browser = Router::new()
        // Offen und ohne /api/v1, genau wie die Verwaltung sie aufruft
        // (Aufgabe 25/26): Stand der Einrichtung und das Einrichten selbst.
        .route("/auth/stand", get(einrichtung::stand))
        .route("/auth/status", get(einrichtung::stand))
        .route("/auth/einrichten", post(einrichtung::einrichten))
        .route("/auth/setup", post(einrichtung::einrichten))
        // Stylesheet und Zeichen der Seiten (Aufgabe 26, Punkt 5).
        .route("/auth/stil.css", get(seiten::stil))
        .route("/auth/style.css", get(seiten::stil))
        .route("/auth/marke-dunkel.png", get(seiten::marke_dunkel))
        .route("/auth/logo-dark.png", get(seiten::marke_dunkel))
        .route("/auth/marke-hell.png", get(seiten::marke_hell))
        .route("/auth/logo-light.png", get(seiten::marke_hell))
        .route("/auth/geraet/start", get(anmeldung::geraet_start))
        .route("/auth/device/start", get(anmeldung::geraet_start))
        .route("/auth/admin/start", get(anmeldung::admin_start))
        .route("/auth/callback", get(anmeldung::callback))
        .route(
            "/auth/geraet/bestaetigen",
            post(anmeldung::geraet_bestaetigen),
        )
        .route("/auth/device/confirm", post(anmeldung::geraet_bestaetigen))
        .route("/auth/geraet/abbrechen", post(anmeldung::geraet_abbrechen))
        .route("/auth/device/cancel", post(anmeldung::geraet_abbrechen))
        .method_not_allowed_fallback(methode_falsch);

    let api = Router::new()
        .nest(
            Fassung::V1.praefix(),
            api_fassung(Fassung::V1, zustand.clone()),
        )
        .nest(
            Fassung::V2.praefix(),
            api_fassung(Fassung::V2, zustand.clone()),
        )
        .fallback(api_unbekannt)
        .method_not_allowed_fallback(methode_falsch)
        // Aufgabe 24: **eine** Prüfstelle für die ganze API. Jede Route steht
        // mit ihrem Recht in `zugriff::ROUTEN`; ohne Eintrag ist sie gesperrt.
        // `pfade::als_v1` führt v2 auf denselben Eintrag zurück.
        .layer(middleware::from_fn_with_state(
            zustand.clone(),
            zugriff::wache,
        ))
        // Nur die API wird protokolliert: der Browser-Weg trägt Einmal-Codes
        // und `state` in der Abfrage, die gehören nicht ins Log.
        .layer(TraceLayer::new_for_http());

    let app = Router::new()
        .merge(browser)
        .nest("/api", api)
        // Der Weg für den Container selbst; nur über Loopback (siehe `host`).
        .route(host::GESUND, get(host::gesund))
        .with_state(zustand);

    let app = match dist {
        // Alles, was nicht zur API gehört, ist die Admin-Oberfläche (SPA):
        // unbekannte Pfade liefern `index.html` mit 200, die App routet selbst.
        Some(pfad) => app.fallback_service(
            ServeDir::new(pfad.clone()).fallback(ServeFile::new(pfad.join("index.html"))),
        ),
        None => app.fallback(api_unbekannt),
    };
    // Die Übersetzungsschicht liegt **außen**: sie sieht jede Antwort unter
    // `/api/v1`, auch die der Wachen und die 404 der API.
    app.layer(middleware::from_fn(uebersetzung::v1_schicht))
}

/// Die API in einer Fassung. Dieselben Handler, andere Wege – die Paare stehen
/// in [`pfade::PFADE`].
fn api_fassung(fassung: Fassung, zustand: Arc<Zustand>) -> Router<Arc<Zustand>> {
    let geraete = Router::new()
        .route("/apps", get(geraet::apps))
        .route(fassung.weg("/soll", "/desired"), get(geraet::soll))
        .route("/tools/{name}", get(geraet::tools))
        .route(
            fassung.weg("/ereignisse", "/events"),
            get(geraet::ereignisse),
        )
        .route(fassung.weg("/meldung", "/report"), post(geraet::meldung))
        .route(
            fassung.weg("/abmelden", "/sign-out"),
            post(geraet::abmelden),
        )
        // Aufgabe 34: was der Server über die Veröffentlichung weiß.
        .route("/updates", get(updates::angebot))
        .route(
            fassung.weg("/updates/paket/{name}", "/updates/package/{name}"),
            get(updates::paket),
        )
        // Aufgabe 41: die anonymen Tageszähler des Geräts. Der Rumpf darf
        // größer sein als üblich (viele Werkzeuge), bleibt aber begrenzt.
        .route(
            fassung.weg("/nutzung", "/usage"),
            post(nutzung::melden)
                .layer(DefaultBodyLimit::max(quiver_protocol::NUTZUNG_RUMPF_BYTES)),
        );
    // Aufgabe 40: der umgekehrte Weg zum Einmal-Code gibt es **nur** in v2 –
    // und nur ohne Entra (die Handler antworten sonst mit 404).
    let geraete = if fassung == Fassung::V2 {
        geraete
            .route("/approval-requests", post(freigabe::anfragen))
            .route("/approval-requests/poll", post(freigabe::abfragen))
    } else {
        geraete
    };
    let geraete = geraete.method_not_allowed_fallback(methode_falsch);

    let angemeldet = Router::new()
        .route(fassung.weg("/auth/ich", "/auth/me"), get(benutzer::ich))
        .route(
            fassung.weg("/auth/abmelden", "/auth/sign-out"),
            post(benutzer::abmelden),
        )
        .method_not_allowed_fallback(methode_falsch);

    // Aufgabe 24: die Mitarbeiter-Sicht auf sich selbst.
    let mir = Router::new()
        .route(fassung.weg("/profil", "/profile"), get(mir::profil))
        .route("/tools", get(mir::tools))
        .route(fassung.weg("/geraete", "/devices"), get(mir::geraete))
        .route(
            fassung.weg("/geraete/{id}", "/devices/{id}"),
            put(mir::geraet_setzen).delete(mir::geraet_abmelden),
        )
        .method_not_allowed_fallback(methode_falsch);

    let verwaltung = Router::new()
        .route(
            fassung.weg("/eintraege", "/entries"),
            get(admin::eintraege_liste),
        )
        // Einträge dürfen größer sein als alles andere (server.json).
        .route(
            fassung.weg("/eintraege/import", "/entries/import"),
            post(admin::eintrag_importieren).layer(DefaultBodyLimit::max(RUMPF_EINTRAEGE)),
        )
        .route(
            fassung.weg("/eintraege/{id}", "/entries/{id}"),
            get(admin::eintrag_holen)
                .put(admin::eintrag_setzen)
                .delete(admin::eintrag_loeschen)
                .layer(DefaultBodyLimit::max(RUMPF_EINTRAEGE)),
        )
        .route(
            fassung.weg("/saetze/{id}/vorschau", "/sets/{id}/preview"),
            post(admin::satz_vorschau),
        )
        .route(fassung.weg("/saetze", "/sets"), get(admin::saetze_liste))
        .route(
            fassung.weg("/saetze/{id}", "/sets/{id}"),
            get(admin::satz_holen)
                .put(admin::satz_setzen)
                .delete(admin::satz_loeschen),
        )
        .route(
            fassung.weg("/gruppen", "/groups"),
            get(admin::gruppen_liste),
        )
        .route(
            fassung.weg("/gruppen/{id}", "/groups/{id}"),
            get(admin::gruppe_holen)
                .put(admin::gruppe_setzen)
                .delete(admin::gruppe_loeschen),
        )
        .route(
            fassung.weg("/geraete", "/devices"),
            get(admin::geraete_liste),
        )
        .route(
            fassung.weg("/geraete/{id}", "/devices/{id}"),
            put(admin::geraet_setzen).delete(admin::geraet_loeschen),
        )
        .route(fassung.weg("/codes", "/codes"), post(admin::code_anlegen))
        .route(
            fassung.weg("/ueberblick", "/overview"),
            get(admin::ueberblick),
        )
        .route(fassung.weg("/updates", "/updates"), get(updates::stand))
        .route(
            fassung.weg("/programme", "/programs"),
            get(admin::programme),
        )
        .route(
            fassung.weg("/benutzer", "/users"),
            get(benutzer::benutzer_liste),
        )
        .route(
            fassung.weg("/benutzer/{oid}", "/users/{oid}"),
            put(benutzer::benutzer_setzen).delete(benutzer::benutzer_loeschen),
        )
        .route(
            fassung.weg("/benutzer/{oid}/pruefen", "/users/{oid}/check"),
            post(benutzer::benutzer_pruefen),
        )
        .route(
            fassung.weg("/benutzer/{oid}/gruppen", "/users/{oid}/groups"),
            get(zuordnung::benutzer_gruppen),
        )
        .route(
            fassung.weg(
                "/benutzer/{oid}/gruppen/{gruppe}",
                "/users/{oid}/groups/{group}",
            ),
            put(zuordnung::benutzer_gruppe_setzen),
        )
        // Aufgabe 24: die Rolle gilt für alle Mitglieder – eigene Route mit
        // Rückfrage, nicht Teil des Gruppen-PUT.
        .route(
            fassung.weg("/gruppen/{id}/rolle", "/groups/{id}/role"),
            put(admin::gruppe_rolle_setzen),
        )
        .route(
            fassung.weg("/gruppen/{id}/mitglieder", "/groups/{id}/members"),
            get(zuordnung::gruppe_mitglieder),
        )
        .route(
            fassung.weg(
                "/gruppen/{id}/mitglieder/{oid}",
                "/groups/{id}/members/{oid}",
            ),
            put(zuordnung::mitglied_setzen),
        )
        .route(
            fassung.weg("/entra-schluessel", "/entra-certificate"),
            get(benutzer::entra_ausweis),
        )
        .route(
            fassung.weg("/entra-gruppen", "/entra-groups"),
            get(benutzer::entra_gruppen),
        )
        .route(
            fassung.weg("/entra-gruppen/{id}", "/entra-groups/{id}"),
            put(benutzer::entra_gruppe_setzen),
        )
        .route(
            fassung.weg("/pruefspur", "/audit"),
            get(benutzer::pruefspur),
        )
        .route(
            fassung.weg("/pruefspur/stand", "/audit/status"),
            get(benutzer::pruefspur_stand),
        )
        // Aufgabe 41: was die Geräte an Werkzeugen benutzt haben – Summen,
        // nie ein einzelner Bericht.
        .route(fassung.weg("/nutzung", "/usage"), get(nutzung::stand));
    // Aufgabe 40: Geräteanmeldungen bestätigen oder ablehnen – nur v2, nur
    // ohne Entra.
    let verwaltung = if fassung == Fassung::V2 {
        verwaltung
            .route("/approval-requests", get(freigabe::liste))
            .route(
                "/approval-requests/{id}/approve",
                post(freigabe::bestaetigen),
            )
            .route("/approval-requests/{id}/deny", post(freigabe::ablehnen))
    } else {
        verwaltung
    };
    let verwaltung = verwaltung
        .method_not_allowed_fallback(methode_falsch)
        // Die Spur liest den Benutzer, den die eine Wache (unten, über der
        // ganzen API) in die Anfrage gelegt hat.
        .route_layer(middleware::from_fn_with_state(
            zustand.clone(),
            spur::spur_wache,
        ));

    let offen = Router::new()
        .route(fassung.weg("/anmelden", "/sign-in"), post(geraet::anmelden))
        .route("/auth/root", post(benutzer::root_anmelden))
        .route(
            fassung.weg("/auth/geraet/tausch", "/auth/device/exchange"),
            post(anmeldung::geraet_tausch),
        )
        .route(
            fassung.weg("/anmeldearten", "/sign-in-methods"),
            get(benutzer::anmeldearten),
        );

    Router::new()
        .merge(offen)
        .merge(angemeldet)
        .nest(fassung.weg("/mir", "/me"), mir)
        .nest(fassung.weg("/geraet", "/device"), geraete)
        .nest(fassung.weg("/admin", "/admin"), verwaltung)
}

async fn api_unbekannt() -> FehlerAntwort {
    FehlerAntwort::nicht_gefunden("diesen Pfad gibt es nicht")
}

/// Auch eine falsche Methode antwortet im Vertrag, nicht mit leerem Rumpf.
async fn methode_falsch() -> FehlerAntwort {
    FehlerAntwort::neu(
        axum::http::StatusCode::METHOD_NOT_ALLOWED,
        "diese Methode ist an diesem Pfad nicht vorgesehen",
    )
}

/// Datenbankarbeit aus dem async-Code: auf einer blockierenden Aufgabe, damit
/// die Verbindung nie über ein `.await` gehalten wird.
pub(crate) async fn db<T, F>(zustand: &Arc<Zustand>, arbeit: F) -> Ergebnis<T>
where
    F: FnOnce(&mut Connection) -> anyhow::Result<T> + Send + 'static,
    T: Send + 'static,
{
    let zustand = zustand.clone();
    tokio::task::spawn_blocking(move || {
        let mut conn = sperre(&zustand.db);
        arbeit(&mut conn).map_err(|fehler| FehlerAntwort::aus_fehler(&fehler))
    })
    .await
    .map_err(|fehler| FehlerAntwort::intern_mit_kennung(&fehler))?
}

/// Sperre holen, auch wenn ein anderer Aufruf panisch war.
pub(crate) fn sperre<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|vergiftet| vergiftet.into_inner())
}

/// Der Soll-Zustand eines Geräts aus dem aktuellen Stand (Regeln in `domain`).
pub(crate) fn soll_aus(bestand: &speicher::Bestand, geraet: &Geraet) -> anyhow::Result<Soll> {
    quiver_domain::soll_berechnen(
        geraet,
        &bestand.gruppen,
        &bestand.saetze,
        &bestand.eintraege,
    )
    .map_err(|fehler| anyhow::anyhow!(fehler))
}

/// Die Programme, die zu diesem Soll gehören (Aufgabe 37).
///
/// Nur die, die ein Eintrag wirklich braucht, und nur für das System, das das
/// Gerät gemeldet hat. Nennt das Gerät keins (älterer Client), bleibt die Liste
/// leer – es bekommt dann keine Programme, sondern sucht sie wie bisher.
fn mit_programmen(
    soll: Soll,
    system: Option<&quiver_domain::System>,
    ablage: &crate::programme::Ablage,
) -> Soll {
    let Some(system) = system else {
        return soll.mit_programmen(Vec::new());
    };
    let gebraucht: std::collections::BTreeSet<String> = soll
        .eintraege
        .iter()
        .filter_map(|eintrag| match &eintrag.eintrag.laufzeit {
            // Der Name zählt, nicht der Pfad: ein Altbestand mit festem Pfad
            // (`/pfad/quiver-devops`, `C:\…\quiver-devops.exe`) bekommt sein
            // Programm genauso wie ein bloßer Name (Aufgabe 37).
            quiver_domain::Laufzeit::Stdio { befehl, .. } => {
                quiver_domain::verteiltes_programm(befehl)
            }
            _ => None,
        })
        .collect();
    let programme = ablage
        .fuer(system)
        .into_iter()
        .filter(|programm| gebraucht.contains(&programm.name))
        .collect();
    soll.mit_programmen(programme)
}

/// Das System, für das ein Gerät sein Soll bekommt – abgelesen an seiner
/// letzten Meldung: Ein Client, der dem Server sein System nennt, meldet die
/// Programme zurück, die er dafür geladen hat. Ohne Programme (älterer Client
/// oder keiner seiner Einträge braucht eins) ist die Programmliste des Solls
/// ohnehin leer, mit oder ohne System.
pub(crate) fn system_aus_meldung(
    meldung: Option<&quiver_protocol::Meldung>,
) -> Option<quiver_domain::System> {
    let programm = meldung?.programme.first()?;
    Some(quiver_domain::System {
        system: programm.system.clone(),
        arch: programm.arch.clone(),
    })
}

/// Die Revision, die ein Gerät haben sollte, so wie das Gerät selbst sie vom
/// Server bekommt: mit den Programmen für sein System. Ohne diesen Schritt
/// vergleicht die Verwaltung eine Revision ohne Programme mit der gemeldeten
/// mit Programmen und zeigt jedes Gerät dauerhaft als „wird aktualisiert“.
pub(crate) fn soll_revision_fuer_geraet(
    soll: Soll,
    meldung: Option<&quiver_protocol::Meldung>,
    ablage: &crate::programme::Ablage,
) -> String {
    let system = system_aus_meldung(meldung);
    mit_programmen(soll, system.as_ref(), ablage).revision
}

/// Soll eines Geräts aus der Datenbank; Fehler daraus werden zu 500 mit Text.
///
/// Mit dem System des Geräts nennt das Soll auch die Programme, die der Server
/// dafür hat (Aufgabe 37). Ohne System (`None`, ein älterer Client) bleibt die
/// Programmliste leer.
pub(crate) async fn soll_fuer_system(
    zustand: &Arc<Zustand>,
    id: &GeraetId,
    system: Option<quiver_domain::System>,
) -> Ergebnis<Soll> {
    let kennung = id.clone();
    let soll = db(zustand, move |conn| {
        let zeile = speicher::hole_geraet(conn, kennung.als_str())?
            .ok_or_else(|| anyhow::anyhow!("Gerät {kennung} gibt es nicht"))?;
        let bestand = speicher::bestand(conn)?;
        soll_aus(&bestand, &zeile.geraet)
    })
    .await?;
    // Beim ersten Mal und nach jeder Änderung werden Prüfsummen über viele
    // Megabyte gerechnet: das gehört auf eine blockierende Aufgabe.
    let ablage = zustand.programme.clone();
    tokio::task::spawn_blocking(move || mit_programmen(soll, system.as_ref(), &ablage))
        .await
        .map_err(|fehler| FehlerAntwort::intern_mit_kennung(&fehler))
}

/// Läuft, wenn Unterbefehle die Datenbank geändert haben: `PRAGMA data_version`
/// ändert sich bei Schreibzugriffen anderer Verbindungen. Abfrage alle 500 ms,
/// damit die Geräte in höchstens zwei Sekunden angestoßen werden.
async fn beobachte_datenbank(zustand: Arc<Zustand>) {
    let pfad = zustand.konfig.daten.join("quiver.db");
    let conn = match Connection::open(&pfad) {
        Ok(conn) => conn,
        Err(fehler) => {
            tracing::warn!("Datenbank {} nicht beobachtbar: {fehler}", pfad.display());
            return;
        }
    };
    let mut letzte = speicher::data_version(&conn).unwrap_or(0);
    let mut takt = tokio::time::interval(std::time::Duration::from_millis(500));
    takt.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        takt.tick().await;
        match speicher::data_version(&conn) {
            Ok(neu) if neu != letzte => {
                letzte = neu;
                zustand.melde_aenderung();
            }
            Ok(_) => {}
            Err(fehler) => tracing::warn!("data_version nicht lesbar: {fehler}"),
        }
    }
}
