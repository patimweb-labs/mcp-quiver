// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! **Eine** Prüfstelle je Route (Aufgabe 24).
//!
//! Bis Aufgabe 23 hing das Recht an dem Router, in dem eine Route lag
//! (`verwaltung_wache`, `angemeldet_wache`): eine neue Route in einem dieser
//! Router war automatisch für alle drin, eine Route in einem neuen Router
//! automatisch für niemanden. Jetzt steht das Recht **an der Route**:
//!
//! ```text
//! ("GET", "/api/v1/admin/benutzer", Zugriff::Recht(Recht::BenutzerVerwalten)),
//! ```
//!
//! Die Wache [`wache`] schlägt (Methode, Pfadmuster) in [`ROUTEN`] nach und
//! entscheidet. **Eine Route ohne Eintrag ist gesperrt** – nicht offen: das
//! Nachschlagen liefert `None`, und `None` heißt 403. Vergisst jemand den
//! Eintrag, fällt es sofort auf (403 statt 200), nicht still.
//!
//! Das Pfadmuster kommt aus [`MatchedPath`], also aus dem Router selbst: es ist
//! dasselbe Muster, das die Route registriert hat, nicht der rohe Pfad mit
//! Kennungen darin.
//!
//! Rollen und Rechte stehen in `quiver_domain` (`Rolle`, `Recht`); hier steht
//! nur, welche Route welches Recht verlangt.

use std::sync::Arc;

use axum::extract::{MatchedPath, Request, State};
use axum::middleware::Next;
use axum::response::Response;
use quiver_domain::Recht;
use quiver_protocol::Rolle;

use crate::db;
use crate::fehler::{Ergebnis, FehlerAntwort};
use crate::sitzung::{self, SitzungKontext};
use crate::speicher;
use crate::zustand::Zustand;

/// Was eine Route verlangt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zugriff {
    /// Ohne Anmeldung (Anmelden, Ersteinrichtung, Anmeldearten).
    Offen,
    /// Ein Geräte-Token (`Authorization: Bearer …`).
    Geraet,
    /// Irgendeine gültige Sitzung, ohne besonderes Recht (abmelden).
    Angemeldet,
    /// Eine Sitzung **und** dieses Recht.
    Recht(Recht),
}

/// Eine Zeile der Routentabelle.
#[derive(Debug, Clone, Copy)]
pub struct Route {
    /// `GET`, `POST`, `PUT` oder `DELETE`.
    pub methode: &'static str,
    /// Das Pfadmuster, wie der Router es registriert (mit `/api/v1`).
    pub pfad: &'static str,
    pub zugriff: Zugriff,
}

const fn offen(methode: &'static str, pfad: &'static str) -> Route {
    Route {
        methode,
        pfad,
        zugriff: Zugriff::Offen,
    }
}

const fn geraet(methode: &'static str, pfad: &'static str) -> Route {
    Route {
        methode,
        pfad,
        zugriff: Zugriff::Geraet,
    }
}

const fn recht(methode: &'static str, pfad: &'static str, recht: Recht) -> Route {
    Route {
        methode,
        pfad,
        zugriff: Zugriff::Recht(recht),
    }
}

/// **Jede** Route der API mit ihrem Recht (Aufgabe 24).
///
/// Die Reihenfolge ist die der Router in [`crate::router`]. Der Test
/// `jede_route_hat_genau_ein_recht` geht die Tabelle durch, der Test
/// `die_matrix_gilt_fuer_jede_route` ruft jede Zeile mit jeder Rolle auf.
pub const ROUTEN: &[Route] = &[
    // Offen: Anmelden und Ersteinrichtung.
    offen("POST", "/api/v1/anmelden"),
    offen("POST", "/api/v1/auth/root"),
    offen("POST", "/api/v1/auth/geraet/tausch"),
    offen("GET", "/api/v1/anmeldearten"),
    // Gerät: das Geräte-Token ist die Anmeldung.
    geraet("GET", "/api/v1/geraet/apps"),
    geraet("GET", "/api/v1/geraet/soll"),
    geraet("GET", "/api/v1/geraet/tools/{name}"),
    geraet("GET", "/api/v1/geraet/ereignisse"),
    geraet("POST", "/api/v1/geraet/meldung"),
    geraet("POST", "/api/v1/geraet/abmelden"),
    geraet("GET", "/api/v1/geraet/updates"),
    geraet("GET", "/api/v1/geraet/updates/paket/{name}"),
    // Aufgabe 41: das Gerät schickt seine anonymen Tageszähler. Der Server
    // merkt sich nur die Summen; wer berichtet hat, steht nirgends.
    geraet("POST", "/api/v1/geraet/nutzung"),
    // Angemeldet: die eigene Sitzung beenden darf jeder.
    Route {
        methode: "POST",
        pfad: "/api/v1/auth/abmelden",
        zugriff: Zugriff::Angemeldet,
    },
    // Die eigene Identität darf jeder Angemeldete lesen – auch ohne Gruppe:
    // sonst könnte die Verwaltung nicht erklären, **warum** es keinen Zugang
    // gibt (Aufgabe 24: „verständliche Seite“).
    Route {
        methode: "GET",
        pfad: "/api/v1/auth/ich",
        zugriff: Zugriff::Angemeldet,
    },
    // Mitarbeiter-Sicht (Aufgabe 24).
    recht("GET", "/api/v1/mir/profil", Recht::EigenesSehen),
    recht("GET", "/api/v1/mir/tools", Recht::EigenesSehen),
    recht("GET", "/api/v1/mir/geraete", Recht::EigeneGeraete),
    recht("PUT", "/api/v1/mir/geraete/{id}", Recht::EigeneGeraete),
    recht("DELETE", "/api/v1/mir/geraete/{id}", Recht::EigeneGeraete),
    // Bibliothek, Sätze, Gruppen, alle Geräte.
    recht("GET", "/api/v1/admin/eintraege", Recht::Verwalten),
    recht("POST", "/api/v1/admin/eintraege/import", Recht::Verwalten),
    recht("GET", "/api/v1/admin/eintraege/{id}", Recht::Verwalten),
    recht("PUT", "/api/v1/admin/eintraege/{id}", Recht::Verwalten),
    recht("DELETE", "/api/v1/admin/eintraege/{id}", Recht::Verwalten),
    recht(
        "POST",
        "/api/v1/admin/saetze/{id}/vorschau",
        Recht::Verwalten,
    ),
    recht("GET", "/api/v1/admin/saetze", Recht::Verwalten),
    recht("GET", "/api/v1/admin/saetze/{id}", Recht::Verwalten),
    recht("PUT", "/api/v1/admin/saetze/{id}", Recht::Verwalten),
    recht("DELETE", "/api/v1/admin/saetze/{id}", Recht::Verwalten),
    recht("GET", "/api/v1/admin/gruppen", Recht::Verwalten),
    recht("GET", "/api/v1/admin/gruppen/{id}", Recht::Verwalten),
    recht("PUT", "/api/v1/admin/gruppen/{id}", Recht::Verwalten),
    recht("DELETE", "/api/v1/admin/gruppen/{id}", Recht::Verwalten),
    // Eine Rolle gilt für alle Mitglieder: eigenes Recht, eigene Route.
    recht(
        "PUT",
        "/api/v1/admin/gruppen/{id}/rolle",
        Recht::RollenVergeben,
    ),
    recht("GET", "/api/v1/admin/geraete", Recht::Verwalten),
    recht("PUT", "/api/v1/admin/geraete/{id}", Recht::Verwalten),
    recht("DELETE", "/api/v1/admin/geraete/{id}", Recht::Verwalten),
    recht("POST", "/api/v1/admin/codes", Recht::Verwalten),
    recht("GET", "/api/v1/admin/ueberblick", Recht::Verwalten),
    recht("GET", "/api/v1/admin/updates", Recht::Verwalten),
    recht("GET", "/api/v1/admin/programme", Recht::Verwalten),
    // Aufgabe 41: die Summen der Nutzungsstatistik. Nur die Verwaltung sieht
    // sie; ein Gerät kann nur seine eigenen Zähler schicken.
    recht("GET", "/api/v1/admin/nutzung", Recht::Verwalten),
    recht("GET", "/api/v1/admin/entra-schluessel", Recht::Verwalten),
    recht("GET", "/api/v1/admin/entra-gruppen", Recht::Verwalten),
    recht("PUT", "/api/v1/admin/entra-gruppen/{id}", Recht::Verwalten),
    // Benutzer und ihre Zugehörigkeiten.
    recht("GET", "/api/v1/admin/benutzer", Recht::BenutzerVerwalten),
    recht(
        "PUT",
        "/api/v1/admin/benutzer/{oid}",
        Recht::BenutzerVerwalten,
    ),
    recht(
        "DELETE",
        "/api/v1/admin/benutzer/{oid}",
        Recht::BenutzerVerwalten,
    ),
    recht(
        "POST",
        "/api/v1/admin/benutzer/{oid}/pruefen",
        Recht::BenutzerVerwalten,
    ),
    recht(
        "GET",
        "/api/v1/admin/benutzer/{oid}/gruppen",
        Recht::BenutzerVerwalten,
    ),
    recht(
        "PUT",
        "/api/v1/admin/benutzer/{oid}/gruppen/{gruppe}",
        Recht::BenutzerVerwalten,
    ),
    recht(
        "GET",
        "/api/v1/admin/gruppen/{id}/mitglieder",
        Recht::BenutzerVerwalten,
    ),
    recht(
        "PUT",
        "/api/v1/admin/gruppen/{id}/mitglieder/{oid}",
        Recht::BenutzerVerwalten,
    ),
    // Aufgabe 40: die Geräteanmeldung per Bestätigung. Diese Wege gibt es
    // **nur** in v2; deshalb stehen sie mit ihrem v2-Pfad in der Tabelle.
    offen("POST", "/api/v2/device/approval-requests"),
    offen("POST", "/api/v2/device/approval-requests/poll"),
    recht("GET", "/api/v2/admin/approval-requests", Recht::Verwalten),
    recht(
        "POST",
        "/api/v2/admin/approval-requests/{id}/approve",
        Recht::Verwalten,
    ),
    recht(
        "POST",
        "/api/v2/admin/approval-requests/{id}/deny",
        Recht::Verwalten,
    ),
    recht("GET", "/api/v1/admin/pruefspur", Recht::PruefspurSehen),
    // Ist die Kette der Prüfspur unverändert? (Härtung)
    recht(
        "GET",
        "/api/v1/admin/pruefspur/stand",
        Recht::PruefspurSehen,
    ),
];

/// Das Recht zu Methode und Pfadmuster. `None` heißt: **gesperrt**.
///
/// Ein v2-Weg wird auf seinen v1-Weg zurückgeführt ([`crate::pfade::als_v1`]):
/// beide Fassungen haben **ein** Recht, und eine Route kann nicht in der einen
/// Fassung ohne Eintrag dastehen.
pub fn zugriff(methode: &str, pfad: &str) -> Option<Zugriff> {
    let pfad = crate::pfade::als_v1(pfad);
    ROUTEN
        .iter()
        .find(|route| route.methode == methode && route.pfad == pfad)
        .map(|route| route.zugriff)
}

/// Die Wache über der ganzen API.
///
/// Sie läuft **einmal** je Anfrage, vor jeder Route. Sie legt bei einer Sitzung
/// den [`SitzungKontext`] in die Anfrage (die Handler und die Prüfspur lesen
/// ihn) und weist sonst ab.
pub(crate) async fn wache(
    State(zustand): State<Arc<Zustand>>,
    mut req: Request,
    next: Next,
) -> Ergebnis<Response> {
    // HEAD beantwortet axum über die GET-Route: dasselbe Recht.
    let methode = match req.method().as_str() {
        "HEAD" => "GET".to_string(),
        andere => andere.to_string(),
    };
    // Kein `MatchedPath` heißt: **keine** Route hat gepasst (unbekannter Pfad
    // oder falsche Methode). Dann läuft kein Handler; der Router antwortet mit
    // seinem 404 bzw. 405. Diese Wache hat dort nichts zu entscheiden.
    let Some(pfad) = req
        .extensions()
        .get::<MatchedPath>()
        .map(|pfad| pfad.as_str().to_string())
    else {
        return Ok(next.run(req).await);
    };
    // In der Tabelle stehen die v1-Wege; v2 wird darauf zurückgeführt.
    let kanonisch = crate::pfade::als_v1(&pfad).to_string();
    // Genau diese Methode auf genau diesem Pfad – sonst gesperrt. Eine Methode,
    // die nicht in der Tabelle steht, erbt **nie** das Recht einer anderen
    // Methode desselben Pfades (wer eine Route anhängt und die Tabelle
    // vergisst, merkt es hier mit 403 statt mit einer stillen Freigabe).
    let Some(zugriff) = zugriff(&methode, &kanonisch) else {
        // Den Pfad gibt es, nur nicht mit dieser Methode: 405 – ohne dass ein
        // Handler läuft und ohne das Recht einer anderen Methode zu leihen.
        // Erst die Anmeldung und **jedes** Recht der Routen dieses Pfades (das
        // strengste gilt), dann 405 – so verrät die Antwort Fremden nichts.
        let gleiche: Vec<Zugriff> = ROUTEN
            .iter()
            .filter(|route| route.pfad == kanonisch)
            .map(|route| route.zugriff)
            .collect();
        if !gleiche.is_empty() {
            for zugriff in gleiche {
                pruefen(&zustand, &mut req, zugriff).await?;
            }
            return Err(FehlerAntwort::neu(
                axum::http::StatusCode::METHOD_NOT_ALLOWED,
                format!("{methode} ist für {pfad} nicht erlaubt"),
            ));
        }
        tracing::warn!("kein Recht hinterlegt für {methode} {pfad}: gesperrt");
        return Err(FehlerAntwort::verboten(format!(
            "für {methode} {pfad} ist kein Recht hinterlegt; die Route ist gesperrt"
        )));
    };
    pruefen(&zustand, &mut req, zugriff).await?;
    Ok(next.run(req).await)
}

/// Sitzung prüfen: Cookie, Absolute-/Leerlaufgrenze, Sperre, `Origin`.
///
/// Die Rolle im [`SitzungKontext`] ist die **wirkende** (höchste aus Benutzer
/// und Gruppen), frisch aus der Datenbank (Aufgabe 24).
/// Anmeldung und Recht für einen Zugriff prüfen; der Kontext landet in der
/// Anfrage.
async fn pruefen(zustand: &Arc<Zustand>, req: &mut Request, zugriff: Zugriff) -> Ergebnis<()> {
    match zugriff {
        Zugriff::Offen => {}
        Zugriff::Geraet => crate::auth::geraet_aus_token(zustand, req).await?,
        Zugriff::Angemeldet => {
            let kontext = sitzung_pruefen(zustand, req).await?;
            req.extensions_mut().insert(kontext);
        }
        Zugriff::Recht(recht) => {
            let kontext = sitzung_pruefen(zustand, req).await?;
            if !kontext.benutzer.rolle.darf(recht) {
                return Err(FehlerAntwort::verboten(format!(
                    "diese Rolle darf nicht: {}",
                    recht.beschreibung()
                )));
            }
            // Ohne Gruppe gibt es keinen Zugang (Aufgabe 24): die Rolle wäre
            // Mitarbeiter, und Mitarbeiter ohne Gruppe sieht nichts.
            if !kontext.zugang {
                return Err(FehlerAntwort::verboten(
                    "kein Zugang: diesem Benutzer ist keine Gruppe zugeordnet. \
                     Bitte die Verwaltung um Aufnahme in eine Gruppe bitten.",
                ));
            }
            req.extensions_mut().insert(kontext);
        }
    }
    Ok(())
}

async fn sitzung_pruefen(zustand: &Arc<Zustand>, req: &mut Request) -> Ergebnis<SitzungKontext> {
    // Vor der Ersteinrichtung ist die Verwaltung ganz gesperrt (Aufgabe 25);
    // Geräte laufen weiter.
    if !db(zustand, |conn| speicher::root_ist_gesetzt(conn)).await? {
        return Err(FehlerAntwort::verboten(
            "dieser Server ist noch nicht eingerichtet; bitte die Ersteinrichtung im Browser ausfüllen",
        ));
    }
    let token = sitzung::sitzungstoken(req, zustand.konfig.ist_https())
        .ok_or_else(|| FehlerAntwort::nicht_angemeldet("Sitzung fehlt"))?;
    let Some(kontext) = sitzung::sitzung_aus_cookie(zustand, &token).await? else {
        return Err(FehlerAntwort::nicht_angemeldet(
            "Sitzung abgelaufen oder beendet",
        ));
    };
    // Gesperrte haben kein Recht, auch nicht als Admin (Aufgabe 24).
    if kontext.benutzer.gesperrt {
        return Err(FehlerAntwort::verboten("Benutzer ist gesperrt"));
    }
    if sitzung::ist_aendernd(req.method()) {
        sitzung::aenderung_pruefen(req.headers(), &zustand.konfig.oeffentlich)?;
    }
    Ok(kontext)
}

/// Darf diese Rolle diese Route? Für Tests und für die Anzeige in der
/// Verwaltung – die Prüfung selbst steht in [`wache`].
pub fn erlaubt(rolle: Rolle, zugriff: Zugriff) -> bool {
    match zugriff {
        Zugriff::Offen | Zugriff::Geraet | Zugriff::Angemeldet => true,
        Zugriff::Recht(recht) => rolle.darf(recht),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn jede_route_hat_genau_ein_recht() {
        let mut gesehen = HashSet::new();
        for route in ROUTEN {
            assert!(
                gesehen.insert((route.methode, route.pfad)),
                "{} {} steht doppelt in der Tabelle",
                route.methode,
                route.pfad
            );
            assert!(
                route.pfad.starts_with("/api/v1/") || route.pfad.starts_with("/api/v2/"),
                "{} {}: Pfad ohne /api/v1 oder /api/v2",
                route.methode,
                route.pfad
            );
            assert_eq!(
                zugriff(route.methode, route.pfad),
                Some(route.zugriff),
                "{} {}",
                route.methode,
                route.pfad
            );
        }
    }

    /// Eine Route ohne Eintrag ist gesperrt, nicht offen.
    #[test]
    fn ohne_eintrag_gesperrt() {
        assert_eq!(zugriff("GET", "/api/v1/admin/erfunden"), None);
        assert_eq!(zugriff("PATCH", "/api/v1/admin/benutzer"), None);
    }

    /// Die Matrix aus Aufgabe 24, Zeile für Zeile, direkt aus der Tabelle.
    #[test]
    fn die_matrix_gilt_fuer_jede_rolle() {
        for route in ROUTEN {
            for rolle in Rolle::ALLE {
                let darf = erlaubt(rolle, route.zugriff);
                let erwartet = match route.zugriff {
                    Zugriff::Recht(recht) => rolle.darf(recht),
                    _ => true,
                };
                assert_eq!(
                    darf, erwartet,
                    "{} {} × {:?}",
                    route.methode, route.pfad, rolle
                );
            }
            // Ein Mitarbeiter kommt an keine Verwaltungsroute.
            if route.pfad.starts_with("/api/v1/admin/") || route.pfad.starts_with("/api/v2/admin/")
            {
                assert!(
                    !erlaubt(Rolle::Benutzer, route.zugriff),
                    "{} {} ist für Mitarbeiter offen",
                    route.methode,
                    route.pfad
                );
            }
        }
    }

    /// Jede ändernde Verwaltungsroute aus der Prüfspur steht auch hier – sonst
    /// wäre sie gesperrt, und die Spur hätte einen Eintrag, den es nicht gibt.
    #[test]
    fn die_pruefspur_tabelle_ist_in_der_routentabelle() {
        for (methode, pfad, _) in crate::spur::AENDERNDE_ROUTEN {
            assert!(
                zugriff(methode, pfad).is_some(),
                "{methode} {pfad} schreibt in die Spur, hat aber kein Recht"
            );
        }
    }
}
