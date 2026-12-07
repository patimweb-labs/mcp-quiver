// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Abnahmetests für Aufgabe 24: Rollen (Root, Admin, Mitarbeiter), Rechte,
//! Rolle je Entra-Gruppe und die Mitarbeiter-Sicht.
//!
//! Gegen [`quiver_server::app`] mit `tower::ServiceExt::oneshot` und einem
//! temporären Datenordner – nie gegen einen laufenden Server, nie gegen Entra.
//!
//! Sitzungen für Entra-Benutzer entstehen hier **direkt in der Datenbank**
//! (Hash des Tokens), weil der Entra-Weg einen Identitätsanbieter bräuchte. Das
//! ist genau der Zustand, den der Server nach einer Anmeldung vorfindet.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::response::Response;
use axum::Router;
use http_body_util::BodyExt;
use quiver_domain::{
    Eintrag, EintragId, Feld, FeldArt, Gruppe, GruppeId, Herkunft, Laufzeit, Quelle, Satz,
    SatzEintrag, SatzId, Werte,
};
use quiver_protocol::{Ich, MeinGeraet, MeinProfil, MeinTool, Rolle};
use quiver_server::{app, benutzer, zugriff, Konfig};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tower::ServiceExt;

const ROOT_EMAIL: &str = "root@example.test";
const ROOT_PASSWORT: &str = "ein-sehr-langes-testpasswort";
const OEFFENTLICH: &str = "http://127.0.0.1:8742";
const HOST: &str = "127.0.0.1:8742";
/// Entra-Objekt-Id der Gruppe, über die Mitarbeiter hereinkommen.
const ENTRA_TEAM: &str = "11111111-1111-1111-1111-111111111111";
const ENTRA_ANDERE: &str = "22222222-2222-2222-2222-222222222222";
const MITARBEITER: &str = "aaaaaaaa-0000-0000-0000-000000000001";
const ANDERER: &str = "aaaaaaaa-0000-0000-0000-000000000002";
const ADMIN: &str = "aaaaaaaa-0000-0000-0000-000000000003";
const GESPERRT: &str = "aaaaaaaa-0000-0000-0000-000000000004";
const OHNE_GRUPPE: &str = "aaaaaaaa-0000-0000-0000-000000000005";
/// Eine Kennung, die es nicht gibt: die Matrix ruft jede Route wirklich auf,
/// und ein echter Benutzer würde dabei gelöscht, gesperrt oder umbenannt.
const UNBEKANNT: &str = "aaaaaaaa-0000-0000-0000-00000000ffff";
/// Steht in Befehl, Argumenten, Umgebung, Vorgabe und Werten eines Eintrags –
/// und darf in **keiner** Mitarbeiter-Antwort auftauchen.
const MARKE: &str = "GEHEIM-MARKE-24";
/// Ein Name, den nur ein fremder Benutzer trägt.
const FREMDER_NAME: &str = "Fremde Person";

static ROOT_SPERRE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

// ---------------------------------------------------------------- Gerüst

struct Pruefung {
    ordner: PathBuf,
    router: Router,
    root_cookie: String,
}

impl Pruefung {
    async fn neu() -> Self {
        static ZAEHLER: AtomicUsize = AtomicUsize::new(0);
        let nummer = ZAEHLER.fetch_add(1, Ordering::Relaxed);
        let stempel = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("Systemzeit nach 1970")
            .as_nanos();
        let ordner = std::env::temp_dir().join(format!(
            "quiver-rollen-test-{}-{nummer}-{stempel}",
            std::process::id()
        ));
        benutzer::root_setzen_auf_platte(&ordner, ROOT_EMAIL, ROOT_PASSWORT).expect("Root setzen");
        let mut konfig = Konfig::neu(&ordner);
        konfig.oeffentlich = OEFFENTLICH.to_string();
        let router = app(konfig).await.expect("App baut");
        let mut p = Self {
            ordner,
            router,
            root_cookie: String::new(),
        };
        p.root_cookie = p.root_anmelden().await;
        p
    }

    fn db(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.ordner.join("quiver.db")).expect("Datenbank")
    }

    async fn root_anmelden(&self) -> String {
        let _wache = ROOT_SPERRE.lock().await;
        let antwort = self
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/root")
                    .header("host", HOST)
                    .header("content-type", "application/json")
                    .header("origin", OEFFENTLICH)
                    .header("x-quiver", "1")
                    .body(Body::from(
                        serde_json::to_vec(&json!({
                            "email": ROOT_EMAIL,
                            "passwort": ROOT_PASSWORT
                        }))
                        .expect("JSON"),
                    ))
                    .expect("Anfrage"),
            )
            .await
            .expect("Antwort");
        let status = antwort.status();
        let cookie = antwort
            .headers()
            .get(header::SET_COOKIE)
            .expect("Sitzungscookie")
            .to_str()
            .expect("Cookie ist Text")
            .split(';')
            .next()
            .expect("Name=Wert")
            .to_string();
        assert_eq!(status, StatusCode::OK, "Root-Anmeldung");
        cookie
    }

    /// Einen Benutzer anlegen, wie ihn eine Entra-Anmeldung hinterlässt.
    fn benutzer(&self, oid: &str, rolle: Rolle, gesperrt: bool, entra: &[&str]) {
        let conn = self.db();
        conn.execute(
            "INSERT OR REPLACE INTO benutzer \
             (oid, tid, email, name, rolle, gesperrt, entra_json, token_stand, erstellt) \
             VALUES (?1, 'tenant', ?2, ?3, ?4, ?5, ?6, 'gueltig', '2026-01-01T00:00:00Z')",
            rusqlite::params![
                oid,
                format!("{oid}@example.test"),
                format!("Person {oid}"),
                rolle.als_str(),
                i64::from(gesperrt),
                serde_json::to_string(entra).expect("JSON"),
            ],
        )
        .expect("Benutzer angelegt");
    }

    /// Eine gültige Sitzung für diesen Benutzer – wie nach einer Anmeldung.
    fn sitzung(&self, oid: &str) -> String {
        let token = format!("token-{oid}");
        let hash = hex::encode(Sha256::digest(token.as_bytes()));
        let jetzt = time::OffsetDateTime::now_utc();
        let bis = jetzt + time::Duration::hours(12);
        let text = |zeit: time::OffsetDateTime| {
            zeit.format(&time::format_description::well_known::Rfc3339)
                .expect("RFC 3339")
        };
        self.db()
            .execute(
                "INSERT OR REPLACE INTO sitzungen (hash, oid, erstellt, zuletzt, absolut_bis) \
                 VALUES (?1, ?2, ?3, ?3, ?4)",
                rusqlite::params![hash, oid, text(jetzt), text(bis)],
            )
            .expect("Sitzung angelegt");
        format!("quiver_sitzung={token}")
    }

    async fn anfrage(
        &self,
        cookie: Option<&str>,
        methode: &str,
        pfad: &str,
        rumpf: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut bauer = Request::builder()
            .method(methode)
            .uri(pfad)
            .header("host", HOST)
            .header("content-type", "application/json")
            .header("origin", OEFFENTLICH)
            .header("x-quiver", "1");
        if let Some(cookie) = cookie {
            bauer = bauer.header("cookie", cookie);
        }
        let koerper = match rumpf {
            Some(wert) => Body::from(serde_json::to_vec(&wert).expect("JSON")),
            None => Body::empty(),
        };
        let antwort = self
            .router
            .clone()
            .oneshot(bauer.body(koerper).expect("Anfrage"))
            .await
            .expect("Antwort");
        auspacken(antwort).await
    }

    /// Der rohe Text einer Antwort (für den Suchtest).
    async fn roh(&self, cookie: &str, pfad: &str) -> String {
        let antwort = self
            .router
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri(pfad)
                    .header("host", HOST)
                    .header("cookie", cookie)
                    .body(Body::empty())
                    .expect("Anfrage"),
            )
            .await
            .expect("Antwort");
        let status = antwort.status();
        let bytes = antwort
            .into_body()
            .collect()
            .await
            .expect("Rumpf")
            .to_bytes();
        assert_eq!(
            status,
            StatusCode::OK,
            "{}",
            String::from_utf8_lossy(&bytes)
        );
        String::from_utf8_lossy(&bytes).to_string()
    }

    fn geraet_anlegen(&self, id: &str, name: &str, oid: &str) {
        let geraet = quiver_domain::Geraet {
            id: quiver_domain::GeraetId::neu(id),
            name: name.to_string(),
            gruppen: Vec::new(),
            gesperrt: false,
        };
        self.db()
            .execute(
                "INSERT OR REPLACE INTO geraete (id, json, token_hash, oid, tid, manuell_json) \
                 VALUES (?1, ?2, ?3, ?4, 'tenant', '[]')",
                rusqlite::params![
                    id,
                    serde_json::to_string(&geraet).expect("JSON"),
                    hex::encode(Sha256::digest(format!("device-{id}").as_bytes())),
                    oid,
                ],
            )
            .expect("Gerät angelegt");
    }

    fn gruppe_ablegen(&self, gruppe: &Gruppe) {
        self.db()
            .execute(
                "INSERT OR REPLACE INTO gruppen (id, json) VALUES (?1, ?2)",
                rusqlite::params![
                    gruppe.id.als_str(),
                    serde_json::to_string(gruppe).expect("JSON")
                ],
            )
            .expect("Gruppe angelegt");
    }

    /// Ein Eintrag, dessen Inhalt nirgends bei einem Mitarbeiter auftauchen darf.
    fn eintrag_mit_marke(&self) {
        let mut umgebung = Werte::new();
        umgebung.insert("TOKEN".into(), MARKE.into());
        let eintrag = Eintrag {
            id: EintragId::neu("geheim-tool"),
            version: "1.0.0".into(),
            titel: "Harmloses Tool".into(),
            beschreibung: "Tut harmlose Dinge".into(),
            herkunft: Herkunft::Eigen,
            laufzeit: Laufzeit::Stdio {
                befehl: format!("/pfad/{MARKE}"),
                argumente: vec![MARKE.into()],
                umgebung,
            },
            felder: vec![Feld {
                name: "zugang".into(),
                beschreibung: String::new(),
                quelle: Quelle::Geheim,
                pflicht: true,
                standard: Some(MARKE.into()),
                link: None,
                art: FeldArt::Text,
                titel: None,
            }],
            aktiv: true,
            anmeldung: None,
            einrichtung: None,
            mehrfach: None,
            verbindungstest: Vec::new(),
        };
        let satz = Satz {
            id: SatzId::neu("basis"),
            titel: "Basis".into(),
            prioritaet: 0,
            eintraege: vec![SatzEintrag {
                eintrag: EintragId::neu("geheim-tool"),
                werte: Werte::new(),
                fest: Default::default(),
            }],
        };
        let conn = self.db();
        conn.execute(
            "INSERT OR REPLACE INTO eintraege (id, json) VALUES ('geheim-tool', ?1)",
            rusqlite::params![serde_json::to_string(&eintrag).expect("JSON")],
        )
        .expect("Eintrag");
        conn.execute(
            "INSERT OR REPLACE INTO saetze (id, json) VALUES ('basis', ?1)",
            rusqlite::params![serde_json::to_string(&satz).expect("JSON")],
        )
        .expect("Satz");
    }
}

impl Drop for Pruefung {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.ordner);
    }
}

async fn auspacken(antwort: Response) -> (StatusCode, Value) {
    let status = antwort.status();
    let bytes = antwort
        .into_body()
        .collect()
        .await
        .expect("Rumpf")
        .to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn mit_zeitlimit<T>(was: impl std::future::Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(120), was)
        .await
        .expect("Test hängt: Zeitlimit überschritten")
}

/// Ein Pfadmuster aus der Routentabelle mit einer Beispielkennung füllen.
fn konkreter_pfad(muster: &str) -> String {
    let mut pfad = muster.to_string();
    for (platzhalter, wert) in [
        ("{oid}", UNBEKANNT),
        ("{gruppe}", "team"),
        ("{id}", "geraet-gibt-es-nicht"),
        ("{name}", "programm-gibt-es-nicht"),
    ] {
        pfad = pfad.replace(platzhalter, wert);
    }
    pfad
}

// ---------------------------------------------------------------- Die Matrix

/// Aufgabe 24: **jede** Route × Root / Admin / Mitarbeiter / gesperrt /
/// abgemeldet. Die Erwartung kommt aus derselben Tabelle, die der Server
/// benutzt; geprüft wird, was über HTTP wirklich passiert.
#[tokio::test]
async fn die_matrix_gilt_fuer_jede_route() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        // Die Gruppe, über die Mitarbeiter hereinkommen (ohne Rolle).
        p.gruppe_ablegen(&Gruppe {
            id: GruppeId::neu("team"),
            titel: "Team".into(),
            saetze: Vec::new(),
            entra: vec![ENTRA_TEAM.to_string()],
            rolle: None,
        });
        p.benutzer(MITARBEITER, Rolle::Benutzer, false, &[ENTRA_TEAM]);
        p.benutzer(ADMIN, Rolle::Admin, false, &[ENTRA_TEAM]);
        p.benutzer(GESPERRT, Rolle::Admin, true, &[ENTRA_TEAM]);
        let root = p.root_cookie.clone();
        let admin = p.sitzung(ADMIN);
        let mitarbeiter = p.sitzung(MITARBEITER);
        let gesperrt = p.sitzung(GESPERRT);

        // `POST /auth/abmelden` wird hier ausgelassen: es **beendet** die
        // Sitzung, und alle folgenden Zeilen der Matrix liefen dann ins Leere.
        // Der Weg steht in `abmelden_beendet_die_sitzung`.
        for route in zugriff::ROUTEN
            .iter()
            .filter(|route| !route.pfad.ends_with("/auth/abmelden"))
        {
            let pfad = konkreter_pfad(route.pfad);
            let rumpf = if route.methode == "GET" {
                None
            } else {
                Some(json!({}))
            };
            // Abgemeldet: jede Route, die eine Anmeldung braucht, ist 401.
            let (status, _) = p.anfrage(None, route.methode, &pfad, rumpf.clone()).await;
            match route.zugriff {
                zugriff::Zugriff::Offen => assert_ne!(
                    status,
                    StatusCode::UNAUTHORIZED,
                    "{} {} ist offen, verlangt aber ein Token",
                    route.methode,
                    route.pfad
                ),
                _ => assert_eq!(
                    status,
                    StatusCode::UNAUTHORIZED,
                    "{} {} ohne Anmeldung",
                    route.methode,
                    route.pfad
                ),
            }

            // Gesperrt: kein Recht, auch nicht als Admin.
            let (status, _) = p
                .anfrage(Some(&gesperrt), route.methode, &pfad, rumpf.clone())
                .await;
            match route.zugriff {
                zugriff::Zugriff::Offen => assert_ne!(status, StatusCode::FORBIDDEN),
                zugriff::Zugriff::Geraet => assert_eq!(
                    status,
                    StatusCode::UNAUTHORIZED,
                    "{} {} braucht ein Geräte-Token",
                    route.methode,
                    route.pfad
                ),
                // Ein gesperrter Benutzer hat kein Recht: seine Sitzung ist
                // beendet (401) oder die Wache weist sie ab (403) – in keinem
                // Fall kommt er an einen Handler.
                _ => assert!(
                    matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN),
                    "{} {}: ein gesperrter Benutzer bekommt {status}",
                    route.methode,
                    route.pfad
                ),
            }

            for (name, cookie, rolle) in [
                ("root", &root, Rolle::Root),
                ("admin", &admin, Rolle::Admin),
                ("mitarbeiter", &mitarbeiter, Rolle::Benutzer),
            ] {
                let (status, _) = p
                    .anfrage(Some(cookie), route.methode, &pfad, rumpf.clone())
                    .await;
                match route.zugriff {
                    zugriff::Zugriff::Offen => {
                        assert_ne!(status, StatusCode::UNAUTHORIZED, "{name} {}", route.pfad)
                    }
                    zugriff::Zugriff::Geraet => assert_eq!(
                        status,
                        StatusCode::UNAUTHORIZED,
                        "{name} {}: eine Sitzung ist kein Geräte-Token",
                        route.pfad
                    ),
                    _ => {
                        if zugriff::erlaubt(rolle, route.zugriff) {
                            assert_ne!(
                                status,
                                StatusCode::FORBIDDEN,
                                "{name} darf {} {}, bekommt aber 403",
                                route.methode,
                                route.pfad
                            );
                        } else {
                            assert_eq!(
                                status,
                                StatusCode::FORBIDDEN,
                                "{name} darf {} {} nicht, bekommt aber {}",
                                route.methode,
                                route.pfad,
                                status
                            );
                        }
                    }
                }
            }
        }
    })
    .await;
}

/// „Sonst kein Zugang“: ein Mitarbeiter ohne jede Gruppe bekommt 403 mit einem
/// verständlichen Text – abmelden darf er sich trotzdem.
#[tokio::test]
async fn ohne_gruppe_kein_zugang() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        p.benutzer(OHNE_GRUPPE, Rolle::Benutzer, false, &[]);
        let cookie = p.sitzung(OHNE_GRUPPE);
        let (status, rumpf) = p
            .anfrage(Some(&cookie), "GET", "/api/v1/mir/profil", None)
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert!(
            rumpf["fehler"]
                .as_str()
                .unwrap_or_default()
                .contains("keine Gruppe"),
            "{rumpf}"
        );
        // Die eigene Identität bleibt lesbar – sonst könnte die Verwaltung
        // nicht erklären, warum es keinen Zugang gibt.
        let (status, rumpf) = p
            .anfrage(Some(&cookie), "GET", "/api/v1/auth/ich", None)
            .await;
        assert_eq!(status, StatusCode::OK, "{rumpf}");
        let (status, _) = p
            .anfrage(Some(&cookie), "POST", "/api/v1/auth/abmelden", None)
            .await;
        assert_ne!(status, StatusCode::FORBIDDEN, "abmelden geht immer");
    })
    .await;
}

// -------------------------------------------------------------- Rollenherkunft

/// Die höchste Rolle gilt, frisch aus der Datenbank – auch mitten in einer
/// laufenden Sitzung.
#[tokio::test]
async fn die_hoechste_rolle_gilt_und_wirkt_sofort() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        p.gruppe_ablegen(&Gruppe {
            id: GruppeId::neu("betrieb"),
            titel: "Betrieb".into(),
            saetze: Vec::new(),
            entra: vec![ENTRA_TEAM.to_string()],
            rolle: Some(Rolle::Admin),
        });
        p.benutzer(MITARBEITER, Rolle::Benutzer, false, &[ENTRA_TEAM]);
        let cookie = p.sitzung(MITARBEITER);

        let (status, rumpf) = p
            .anfrage(Some(&cookie), "GET", "/api/v1/auth/ich", None)
            .await;
        assert_eq!(status, StatusCode::OK, "{rumpf}");
        let ich: Ich = serde_json::from_value(rumpf).expect("Ich");
        assert_eq!(ich.benutzer.rolle, Rolle::Admin, "die Gruppenrolle gilt");
        assert_eq!(
            ich.benutzer.rolle_herkunft.as_deref(),
            Some("Betrieb"),
            "die Herkunft steht dabei"
        );
        let (status, _) = p
            .anfrage(Some(&cookie), "GET", "/api/v1/admin/ueberblick", None)
            .await;
        assert_eq!(status, StatusCode::OK, "Admin über die Gruppe");

        // Rolle an der Gruppe entfernt: die nächste Anfrage ist 403, ohne neue
        // Anmeldung.
        let (status, _) = p
            .anfrage(
                Some(&p.root_cookie),
                "PUT",
                "/api/v1/admin/gruppen/betrieb/rolle",
                Some(json!({ "rolle": null, "selbst_bestaetigt": true })),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        let (status, _) = p
            .anfrage(Some(&cookie), "GET", "/api/v1/admin/ueberblick", None)
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "Entzug wirkt sofort");
        let (status, rumpf) = p
            .anfrage(Some(&cookie), "GET", "/api/v1/auth/ich", None)
            .await;
        assert_eq!(status, StatusCode::OK);
        let ich: Ich = serde_json::from_value(rumpf).expect("Ich");
        assert_eq!(ich.benutzer.rolle, Rolle::Benutzer);
        assert!(ich.benutzer.rolle_herkunft.is_none());
    })
    .await;
}

/// Der Root ist nicht löschbar, nicht herabstufbar, nicht sperrbar – und Root
/// kommt nie über eine Gruppe.
#[tokio::test]
async fn der_root_ist_unantastbar() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        let root = p.root_cookie.clone();
        for rumpf in [
            json!({ "rolle": "benutzer" }),
            json!({ "rolle": "admin" }),
            json!({ "gesperrt": true }),
        ] {
            let (status, _) = p
                .anfrage(
                    Some(&root),
                    "PUT",
                    "/api/v1/admin/benutzer/root",
                    Some(rumpf),
                )
                .await;
            assert_eq!(status, StatusCode::CONFLICT, "Root bleibt Root");
        }
        let (status, _) = p
            .anfrage(Some(&root), "DELETE", "/api/v1/admin/benutzer/root", None)
            .await;
        assert_eq!(status, StatusCode::CONFLICT, "Root ist nicht löschbar");

        // Eine Gruppe kann Root nicht tragen – weder beim Anlegen noch über
        // die Rollenroute.
        let (status, _) = p
            .anfrage(
                Some(&root),
                "PUT",
                "/api/v1/admin/gruppen/neu",
                Some(json!({
                    "id": "neu", "titel": "Neu", "saetze": [], "entra": [], "rolle": "root"
                })),
            )
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        p.gruppe_ablegen(&Gruppe {
            id: GruppeId::neu("team"),
            titel: "Team".into(),
            saetze: Vec::new(),
            entra: vec![ENTRA_TEAM.to_string()],
            rolle: None,
        });
        let (status, _) = p
            .anfrage(
                Some(&root),
                "PUT",
                "/api/v1/admin/gruppen/team/rolle",
                Some(json!({ "rolle": "root", "selbst_bestaetigt": true })),
            )
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        let gruppen: Vec<Gruppe> = {
            let conn = p.db();
            let mut stmt = conn.prepare("SELECT json FROM gruppen").expect("Abfrage");
            stmt.query_map([], |zeile| zeile.get::<_, String>(0))
                .expect("Zeilen")
                .map(|json| serde_json::from_str(&json.expect("JSON")).expect("Gruppe"))
                .collect()
        };
        assert!(
            gruppen
                .iter()
                .all(|gruppe| gruppe.rolle != Some(Rolle::Root)),
            "keine Gruppe trägt Root"
        );
    })
    .await;
}

/// Die Rolle je Gruppe verlangt eine Rückfrage **mit der Zahl der Betroffenen**;
/// erst die Bestätigung setzt sie; die Prüfspur nennt Weg und Zahl.
#[tokio::test]
async fn die_gruppenrolle_braucht_eine_rueckfrage_mit_der_zahl() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        p.gruppe_ablegen(&Gruppe {
            id: GruppeId::neu("betrieb"),
            titel: "Betrieb".into(),
            saetze: Vec::new(),
            entra: vec![ENTRA_TEAM.to_string()],
            rolle: None,
        });
        p.benutzer(MITARBEITER, Rolle::Benutzer, false, &[ENTRA_TEAM]);
        p.benutzer(ANDERER, Rolle::Benutzer, false, &[ENTRA_TEAM]);
        let root = p.root_cookie.clone();

        let (status, rumpf) = p
            .anfrage(
                Some(&root),
                "PUT",
                "/api/v1/admin/gruppen/betrieb/rolle",
                Some(json!({ "rolle": "admin" })),
            )
            .await;
        assert_eq!(status, StatusCode::CONFLICT, "{rumpf}");
        let text = rumpf["fehler"].as_str().unwrap_or_default();
        assert!(text.contains('2'), "die Zahl der Betroffenen fehlt: {text}");

        // Ohne Änderung braucht es keine Rückfrage.
        let (status, _) = p
            .anfrage(
                Some(&root),
                "PUT",
                "/api/v1/admin/gruppen/betrieb/rolle",
                Some(json!({ "rolle": null })),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "keine Änderung, keine Rückfrage");

        let (status, rumpf) = p
            .anfrage(
                Some(&root),
                "PUT",
                "/api/v1/admin/gruppen/betrieb/rolle",
                Some(json!({ "rolle": "admin", "selbst_bestaetigt": true })),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{rumpf}");
        assert_eq!(rumpf["rolle"], "admin");

        // Die Prüfspur sagt, wer, was und über welchen Weg.
        let (status, rumpf) = p
            .anfrage(Some(&root), "GET", "/api/v1/admin/pruefspur", None)
            .await;
        assert_eq!(status, StatusCode::OK);
        let texte = rumpf.to_string();
        assert!(texte.contains("Gruppe betrieb"), "{texte}");
        assert!(texte.contains("admin"), "{texte}");
        assert!(texte.contains("2 Benutzer"), "{texte}");
    })
    .await;
}

/// Die Prüfspur nennt das **Ziel**: beim Anlegen die Kennung aus dem Pfad, beim
/// Rollenwechsel zusätzlich die neue Rolle.
#[tokio::test]
async fn die_pruefspur_nennt_das_ziel() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        let root = p.root_cookie.clone();
        let neu = json!({
            "id": "neu",
            "titel": "Neue Gruppe",
            "saetze": [],
            "entra": [],
        });
        let (status, rumpf) = p
            .anfrage(Some(&root), "PUT", "/api/v1/admin/gruppen/neu", Some(neu))
            .await;
        assert_eq!(status, StatusCode::OK, "{rumpf}");

        let (status, rumpf) = p
            .anfrage(
                Some(&root),
                "PUT",
                "/api/v1/admin/gruppen/neu/rolle",
                Some(json!({ "rolle": "admin", "selbst_bestaetigt": true })),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{rumpf}");

        let (status, rumpf) = p
            .anfrage(Some(&root), "GET", "/api/v1/admin/pruefspur", None)
            .await;
        assert_eq!(status, StatusCode::OK);
        let texte = rumpf.to_string();
        assert!(texte.contains("id=neu"), "die Kennung fehlt: {texte}");
        assert!(texte.contains("Rolle=admin"), "die Rolle fehlt: {texte}");
    })
    .await;
}

/// Die Verwaltung fragt, ob die Kette der Prüfspur unverändert ist.
#[tokio::test]
async fn die_verwaltung_sieht_den_stand_der_pruefspur() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        let root = p.root_cookie.clone();
        // Etwas ändern, damit die Spur Zeilen hat.
        let (status, rumpf) = p
            .anfrage(
                Some(&root),
                "PUT",
                "/api/v1/admin/gruppen/neu",
                Some(json!({
                    "id": "neu",
                    "titel": "Neue Gruppe",
                    "saetze": [],
                    "entra": [],
                })),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{rumpf}");

        let (status, rumpf) = p
            .anfrage(Some(&root), "GET", "/api/v1/admin/pruefspur/stand", None)
            .await;
        assert_eq!(status, StatusCode::OK, "{rumpf}");
        assert_eq!(rumpf["unveraendert"], json!(true), "{rumpf}");
        assert!(
            rumpf["zeilen"].as_u64().unwrap_or(0) >= 1,
            "die Spur hat Zeilen: {rumpf}"
        );

        // Ein Mitarbeiter kommt nicht an den Stand (dasselbe Recht wie die Spur).
        p.benutzer(MITARBEITER, Rolle::Benutzer, false, &[ENTRA_TEAM]);
        let mitarbeiter = p.sitzung(MITARBEITER);
        let (status, _) = p
            .anfrage(
                Some(&mitarbeiter),
                "GET",
                "/api/v1/admin/pruefspur/stand",
                None,
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    })
    .await;
}

/// Die Rolle am Benutzer schreibt in die Prüfspur; der Weg steht dabei.
#[tokio::test]
async fn die_pruefspur_nennt_rolle_und_weg() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        p.benutzer(ANDERER, Rolle::Benutzer, false, &[]);
        let root = p.root_cookie.clone();
        let (status, _) = p
            .anfrage(
                Some(&root),
                "PUT",
                &format!("/api/v1/admin/benutzer/{ANDERER}"),
                Some(json!({ "rolle": "admin" })),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        let (_, rumpf) = p
            .anfrage(Some(&root), "GET", "/api/v1/admin/pruefspur", None)
            .await;
        let texte = rumpf.to_string();
        assert!(texte.contains("Rolle benutzer → admin"), "{texte}");
    })
    .await;
}

// ------------------------------------------------- Rolle nur über /rolle

/// Eine **neue** Gruppe bringt ihre Rolle nicht im gewöhnlichen PUT mit: das
/// wäre eine Rolle ohne Rückfrage und ohne die Zahl der Betroffenen.
#[tokio::test]
async fn eine_neue_gruppe_bringt_keine_rolle_mit() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        let root = p.root_cookie.clone();
        let (status, rumpf) = p
            .anfrage(
                Some(&root),
                "PUT",
                "/api/v1/admin/gruppen/neu",
                Some(json!({
                    "id": "neu",
                    "titel": "Neue Gruppe",
                    "saetze": [],
                    "entra": [],
                    "rolle": "admin",
                })),
            )
            .await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "die Rolle gehört nicht in den normalen PUT: {rumpf}"
        );
        // Und die Gruppe ist nicht entstanden.
        let (status, _) = p
            .anfrage(Some(&root), "GET", "/api/v1/admin/gruppen/neu", None)
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        // Ohne Rolle geht derselbe Aufruf durch; die Rolle kommt danach über
        // ihren eigenen Weg.
        let (status, rumpf) = p
            .anfrage(
                Some(&root),
                "PUT",
                "/api/v1/admin/gruppen/neu",
                Some(json!({
                    "id": "neu",
                    "titel": "Neue Gruppe",
                    "saetze": [],
                    "entra": [],
                })),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{rumpf}");
        let (status, rumpf) = p
            .anfrage(
                Some(&root),
                "PUT",
                "/api/v1/admin/gruppen/neu/rolle",
                Some(json!({ "rolle": "admin", "selbst_bestaetigt": true })),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{rumpf}");
        assert_eq!(rumpf["rolle"], "admin");
    })
    .await;
}

/// Eine bestehende Gruppe ändert ihre Rolle ebenfalls nicht im normalen PUT.
#[tokio::test]
async fn eine_bestehende_gruppe_aendert_ihre_rolle_nicht_im_put() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        p.gruppe_ablegen(&Gruppe {
            id: GruppeId::neu("betrieb"),
            titel: "Betrieb".into(),
            saetze: Vec::new(),
            entra: Vec::new(),
            rolle: None,
        });
        let root = p.root_cookie.clone();
        let (status, rumpf) = p
            .anfrage(
                Some(&root),
                "PUT",
                "/api/v1/admin/gruppen/betrieb",
                Some(json!({
                    "id": "betrieb",
                    "titel": "Betrieb",
                    "saetze": [],
                    "entra": [],
                    "rolle": "admin",
                })),
            )
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{rumpf}");
    })
    .await;
}

// ------------------------------------------------------- Mitarbeiter-Sicht

/// Eigene Antworttypen: Profil, Gruppen, Tools, Geräte – und fremde Kennungen
/// antworten wie unbekannte (404), ohne Wirkung.
#[tokio::test]
async fn mitarbeiter_sieht_nur_sein_eigenes_und_fremde_ids_sind_404() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        p.eintrag_mit_marke();
        p.gruppe_ablegen(&Gruppe {
            id: GruppeId::neu("meins"),
            titel: "Meine Gruppe".into(),
            saetze: vec![SatzId::neu("basis")],
            entra: vec![ENTRA_TEAM.to_string()],
            rolle: None,
        });
        p.gruppe_ablegen(&Gruppe {
            id: GruppeId::neu("fremd"),
            titel: "Fremde Gruppe".into(),
            saetze: vec![SatzId::neu("basis")],
            entra: vec![ENTRA_ANDERE.to_string()],
            rolle: None,
        });
        p.benutzer(MITARBEITER, Rolle::Benutzer, false, &[ENTRA_TEAM]);
        p.benutzer(ANDERER, Rolle::Benutzer, false, &[ENTRA_ANDERE]);
        p.geraet_anlegen("mein-geraet", "Mein Rechner", MITARBEITER);
        p.geraet_anlegen("fremdes-geraet", "Fremder Rechner", ANDERER);
        let cookie = p.sitzung(MITARBEITER);

        // Profil: eigene Gruppen, eigene Zähler.
        let (status, rumpf) = p
            .anfrage(Some(&cookie), "GET", "/api/v1/mir/profil", None)
            .await;
        assert_eq!(status, StatusCode::OK, "{rumpf}");
        let profil: MeinProfil = serde_json::from_value(rumpf).expect("MeinProfil");
        assert_eq!(profil.gruppen.len(), 1);
        assert_eq!(profil.gruppen[0].titel, "Meine Gruppe");
        assert_eq!(profil.geraete, 1, "nur das eigene Gerät zählt");
        assert_eq!(profil.tools, 1);

        // Tools: nur Titel und Beschreibung.
        let (status, rumpf) = p
            .anfrage(Some(&cookie), "GET", "/api/v1/mir/tools", None)
            .await;
        assert_eq!(status, StatusCode::OK);
        let tools: Vec<MeinTool> = serde_json::from_value(rumpf).expect("MeinTool");
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].titel, "Harmloses Tool");

        // Geräte: nur das eigene.
        let (status, rumpf) = p
            .anfrage(Some(&cookie), "GET", "/api/v1/mir/geraete", None)
            .await;
        assert_eq!(status, StatusCode::OK);
        let geraete: Vec<MeinGeraet> = serde_json::from_value(rumpf).expect("MeinGeraet");
        assert_eq!(geraete.len(), 1);
        assert_eq!(geraete[0].name, "Mein Rechner");

        // Fremdes Gerät: lesen (umbenennen) und löschen → 404, ohne Wirkung.
        let (status, _) = p
            .anfrage(
                Some(&cookie),
                "PUT",
                "/api/v1/mir/geraete/fremdes-geraet",
                Some(json!({ "name": "Gekapert" })),
            )
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let (status, _) = p
            .anfrage(
                Some(&cookie),
                "DELETE",
                "/api/v1/mir/geraete/fremdes-geraet",
                None,
            )
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        let fremd = {
            let conn = p.db();
            conn.query_row(
                "SELECT json FROM geraete WHERE id = 'fremdes-geraet'",
                [],
                |zeile| zeile.get::<_, String>(0),
            )
            .expect("Gerät steht noch")
        };
        assert!(fremd.contains("Fremder Rechner"), "{fremd}");

        // Das eigene Gerät lässt sich umbenennen und abmelden.
        let (status, rumpf) = p
            .anfrage(
                Some(&cookie),
                "PUT",
                "/api/v1/mir/geraete/mein-geraet",
                Some(json!({ "name": "Arbeitsrechner" })),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{rumpf}");
        assert_eq!(rumpf["name"], "Arbeitsrechner");
        let (status, _) = p
            .anfrage(
                Some(&cookie),
                "DELETE",
                "/api/v1/mir/geraete/mein-geraet",
                None,
            )
            .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
    })
    .await;
}

/// Suchtest: in **keiner** Mitarbeiter-Antwort steht ein Befehl, eine Umgebung,
/// ein Wert, eine Vorgabe – und nichts von anderen Benutzern, Geräten oder
/// Gruppen.
#[tokio::test]
async fn keine_geheimnisse_in_mitarbeiter_antworten() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        p.eintrag_mit_marke();
        p.gruppe_ablegen(&Gruppe {
            id: GruppeId::neu("meins"),
            titel: "Meine Gruppe".into(),
            saetze: vec![SatzId::neu("basis")],
            entra: vec![ENTRA_TEAM.to_string()],
            rolle: None,
        });
        p.gruppe_ablegen(&Gruppe {
            id: GruppeId::neu("fremd"),
            titel: "Fremde Gruppe".into(),
            saetze: vec![SatzId::neu("basis")],
            entra: vec![ENTRA_ANDERE.to_string()],
            rolle: None,
        });
        p.benutzer(MITARBEITER, Rolle::Benutzer, false, &[ENTRA_TEAM]);
        p.benutzer(ANDERER, Rolle::Benutzer, false, &[ENTRA_ANDERE]);
        p.benutzer(GESPERRT, Rolle::Benutzer, true, &[]);
        p.geraet_anlegen("mein-geraet", "Mein Rechner", MITARBEITER);
        p.geraet_anlegen("fremdes-geraet", "Fremder Rechner", ANDERER);
        let cookie = p.sitzung(MITARBEITER);

        let verboten: Vec<String> = vec![
            MARKE.to_string(),
            "/pfad/".to_string(),
            "TOKEN".to_string(),
            "zugang".to_string(),
            ENTRA_TEAM.to_string(),
            ENTRA_ANDERE.to_string(),
            "fremd".to_string(),
            "Fremder Rechner".to_string(),
            FREMDER_NAME.to_string(),
            ANDERER.to_string(),
            format!("{ANDERER}@example.test"),
        ];
        for pfad in [
            "/api/v1/mir/profil",
            "/api/v1/mir/tools",
            "/api/v1/mir/geraete",
        ] {
            let text = p.roh(&cookie, pfad).await;
            for wort in &verboten {
                assert!(
                    !text.contains(wort.as_str()),
                    "{pfad} enthält „{wort}“: {text}"
                );
            }
        }
    })
    .await;
}

/// Selbsterhöhung ist unmöglich: ein Mitarbeiter kommt an keine
/// Rollenroute – weder an seine eigene Rolle noch an die seiner Gruppe.
#[tokio::test]
async fn selbsterhoehung_ist_unmoeglich() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        p.gruppe_ablegen(&Gruppe {
            id: GruppeId::neu("meins"),
            titel: "Meine Gruppe".into(),
            saetze: Vec::new(),
            entra: vec![ENTRA_TEAM.to_string()],
            rolle: None,
        });
        p.benutzer(MITARBEITER, Rolle::Benutzer, false, &[ENTRA_TEAM]);
        let cookie = p.sitzung(MITARBEITER);

        for (methode, pfad, rumpf) in [
            (
                "PUT",
                format!("/api/v1/admin/benutzer/{MITARBEITER}"),
                json!({ "rolle": "admin" }),
            ),
            (
                "PUT",
                String::from("/api/v1/admin/gruppen/meins/rolle"),
                json!({ "rolle": "admin", "selbst_bestaetigt": true }),
            ),
            (
                "PUT",
                String::from("/api/v1/admin/gruppen/meins/mitglieder"),
                json!({ "vorhanden": true }),
            ),
        ] {
            let (status, _) = p.anfrage(Some(&cookie), methode, &pfad, Some(rumpf)).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{pfad}");
        }
        // Und die Rolle ist unverändert.
        let (_, rumpf) = p
            .anfrage(Some(&cookie), "GET", "/api/v1/auth/ich", None)
            .await;
        let ich: Ich = serde_json::from_value(rumpf).expect("Ich");
        assert_eq!(ich.benutzer.rolle, Rolle::Benutzer);
    })
    .await;
}

/// Ein Admin, der sich selbst die Rolle nimmt, muss bestätigen; danach ist die
/// laufende Sitzung sofort ohne Verwaltungsrecht.
#[tokio::test]
async fn selbstentzug_nur_mit_rueckfrage() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        p.gruppe_ablegen(&Gruppe {
            id: GruppeId::neu("team"),
            titel: "Team".into(),
            saetze: Vec::new(),
            entra: vec![ENTRA_TEAM.to_string()],
            rolle: None,
        });
        p.benutzer(ADMIN, Rolle::Admin, false, &[ENTRA_TEAM]);
        let cookie = p.sitzung(ADMIN);
        let (status, _) = p
            .anfrage(
                Some(&cookie),
                "PUT",
                &format!("/api/v1/admin/benutzer/{ADMIN}"),
                Some(json!({ "rolle": "benutzer" })),
            )
            .await;
        assert_eq!(status, StatusCode::CONFLICT, "ohne Rückfrage nicht");
        let (status, _) = p
            .anfrage(
                Some(&cookie),
                "PUT",
                &format!("/api/v1/admin/benutzer/{ADMIN}"),
                Some(json!({ "rolle": "benutzer", "selbst_bestaetigt": true })),
            )
            .await;
        assert_eq!(status, StatusCode::OK);
        let (status, _) = p
            .anfrage(Some(&cookie), "GET", "/api/v1/admin/ueberblick", None)
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "sofort ohne Recht");
    })
    .await;
}

/// Die Werte aus dem Vertrag: `MeinProfil` hat kein Feld der
/// Verwaltungs-Sicht, und die Antwort ist genau das, was `typen.ts` liest.
#[tokio::test]
async fn die_mitarbeiter_typen_sind_kleiner_als_die_verwaltung() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        p.gruppe_ablegen(&Gruppe {
            id: GruppeId::neu("team"),
            titel: "Team".into(),
            saetze: Vec::new(),
            entra: vec![ENTRA_TEAM.to_string()],
            rolle: None,
        });
        p.benutzer(MITARBEITER, Rolle::Benutzer, false, &[ENTRA_TEAM]);
        let cookie = p.sitzung(MITARBEITER);
        let text = p.roh(&cookie, "/api/v1/mir/profil").await;
        for feld in ["token_stand", "entra", "gesperrt", "zuletzt"] {
            assert!(!text.contains(feld), "MeinProfil enthält {feld}: {text}");
        }
        assert_eq!(
            text.trim(),
            format!(
                "{{\"oid\":\"{MITARBEITER}\",\"email\":\"{MITARBEITER}@example.test\",\
                 \"name\":\"Person {MITARBEITER}\",\"rolle\":\"benutzer\",\
                 \"gruppen\":[{{\"gruppe\":\"team\",\"titel\":\"Team\"}}],\
                 \"geraete\":0,\"tools\":0}}"
            )
        );
    })
    .await;
}

/// Abmelden beendet die Sitzung am Server: derselbe Cookie gilt danach nicht
/// mehr. Das ist die eine Route, die die Matrix oben auslässt.
#[tokio::test]
async fn abmelden_beendet_die_sitzung() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        p.gruppe_ablegen(&Gruppe {
            id: GruppeId::neu("team"),
            titel: "Team".into(),
            saetze: Vec::new(),
            entra: vec![ENTRA_TEAM.to_string()],
            rolle: None,
        });
        p.benutzer(MITARBEITER, Rolle::Benutzer, false, &[ENTRA_TEAM]);
        let cookie = p.sitzung(MITARBEITER);
        let (status, _) = p
            .anfrage(Some(&cookie), "GET", "/api/v1/mir/profil", None)
            .await;
        assert_eq!(status, StatusCode::OK);
        let (status, _) = p
            .anfrage(Some(&cookie), "POST", "/api/v1/auth/abmelden", None)
            .await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        let (status, _) = p
            .anfrage(Some(&cookie), "GET", "/api/v1/mir/profil", None)
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "die Sitzung ist weg");
    })
    .await;
}

/// Massenzuweisung über fremde Felder ist ein **Fehler**, nicht ein stilles
/// Übernehmen: die Rümpfe haben genau ihre Felder (`deny_unknown_fields`).
#[tokio::test]
async fn fremde_felder_im_rumpf_werden_abgelehnt() {
    mit_zeitlimit(async {
        let p = Pruefung::neu().await;
        p.gruppe_ablegen(&Gruppe {
            id: GruppeId::neu("team"),
            titel: "Team".into(),
            saetze: Vec::new(),
            entra: vec![ENTRA_TEAM.to_string()],
            rolle: None,
        });
        p.benutzer(MITARBEITER, Rolle::Benutzer, false, &[ENTRA_TEAM]);
        p.benutzer(ANDERER, Rolle::Benutzer, false, &[]);
        p.geraet_anlegen("mein-geraet", "Mein Rechner", MITARBEITER);
        let root = p.root_cookie.clone();

        // Ein `oid` im Rumpf darf den Pfad nicht überschreiben.
        let (status, _) = p
            .anfrage(
                Some(&root),
                "PUT",
                &format!("/api/v1/admin/benutzer/{ANDERER}"),
                Some(json!({ "rolle": "admin", "oid": MITARBEITER })),
            )
            .await;
        assert_eq!(
            status,
            StatusCode::BAD_REQUEST,
            "fremdes Feld ist ein Fehler"
        );
        let rollen: Vec<String> = {
            let conn = p.db();
            let mut stmt = conn
                .prepare("SELECT oid || ':' || rolle FROM benutzer ORDER BY oid")
                .expect("Abfrage");
            stmt.query_map([], |zeile| zeile.get::<_, String>(0))
                .expect("Zeilen")
                .map(|wert| wert.expect("Wert"))
                .collect()
        };
        assert!(
            !rollen.iter().any(|wert| wert.contains("admin"))
                || rollen.contains(&format!("{ANDERER}:benutzer")),
            "{rollen:?}"
        );
        assert!(
            rollen.contains(&format!("{ANDERER}:benutzer")),
            "die fremde Rolle bleibt: {rollen:?}"
        );

        // Dasselbe an der Gruppenrolle.
        let (status, _) = p
            .anfrage(
                Some(&root),
                "PUT",
                "/api/v1/admin/gruppen/team/rolle",
                Some(json!({ "rolle": "admin", "selbst_bestaetigt": true, "oid": ANDERER })),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);

        // Und am eigenen Gerät: nur der Name ist vorgesehen.
        let cookie = p.sitzung(MITARBEITER);
        let (status, _) = p
            .anfrage(
                Some(&cookie),
                "PUT",
                "/api/v1/mir/geraete/mein-geraet",
                Some(json!({ "name": "Neu", "gesperrt": false, "oid": ANDERER })),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        let json: String = p
            .db()
            .query_row(
                "SELECT json FROM geraete WHERE id = 'mein-geraet'",
                [],
                |zeile| zeile.get(0),
            )
            .expect("Gerät");
        assert!(json.contains("Mein Rechner"), "der Name bleibt: {json}");
    })
    .await;
}
