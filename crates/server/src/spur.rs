// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Prüfspur der Verwaltung: **jede** ändernde Route schreibt, wer was getan hat.
//!
//! Der Eintrag entsteht in der Wache [`spur_wache`] und nicht in den Ansichten:
//! so kann keine Route ihn vergessen, auch keine, die später dazukommt. In der
//! Spur stehen Methode, Pfadmuster, Aktion **und das Ziel**: die Kennungen aus
//! dem Pfad (`{id}`, `{oid}`, `{name}`) und – wo es eine Rolle zu vergeben gab –
//! die neue Rolle, die der Handler beisteuert ([`Ziel`]). Geheimnisse stehen
//! nicht darin.
//!
//! Eine Route, die nichts geändert hat (abgelehnt, nicht gefunden, Konflikt),
//! schreibt nichts: die Spur ist ein Verzeichnis der Änderungen, kein Zugriffslog.

use std::sync::Arc;

use axum::extract::{MatchedPath, Request, State};
use axum::middleware::Next;
use axum::response::Response;

use crate::sitzung::{ist_aendernd, SitzungKontext};
use crate::speicher;
use crate::zustand::Zustand;

/// So heißt die Spur in der Datenbank.
pub const ART: &str = "verwaltung";

/// Die ändernden Routen der Verwaltung mit ihrer Aktion.
///
/// Die Reihenfolge ist die der Routen in [`crate::router`]; der Test
/// `jede_aendernde_verwaltungsroute_schreibt` geht die Tabelle durch.
pub const AENDERNDE_ROUTEN: &[(&str, &str, &str)] = &[
    (
        "POST",
        "/api/v1/admin/eintraege/import",
        "Eintrag importiert",
    ),
    ("PUT", "/api/v1/admin/eintraege/{id}", "Eintrag gespeichert"),
    ("DELETE", "/api/v1/admin/eintraege/{id}", "Eintrag gelöscht"),
    ("POST", "/api/v1/admin/saetze/{id}/vorschau", "Satz geprüft"),
    ("PUT", "/api/v1/admin/saetze/{id}", "Satz gespeichert"),
    ("DELETE", "/api/v1/admin/saetze/{id}", "Satz gelöscht"),
    ("PUT", "/api/v1/admin/gruppen/{id}", "Gruppe gespeichert"),
    ("DELETE", "/api/v1/admin/gruppen/{id}", "Gruppe gelöscht"),
    ("PUT", "/api/v1/admin/geraete/{id}", "Gerät geändert"),
    ("DELETE", "/api/v1/admin/geraete/{id}", "Gerät gelöscht"),
    ("POST", "/api/v1/admin/codes", "Einmal-Code angelegt"),
    ("PUT", "/api/v1/admin/benutzer/{oid}", "Benutzer geändert"),
    (
        "DELETE",
        "/api/v1/admin/benutzer/{oid}",
        "Benutzer gelöscht",
    ),
    (
        "POST",
        "/api/v1/admin/benutzer/{oid}/pruefen",
        "Benutzer nachgeprüft",
    ),
    (
        "PUT",
        "/api/v1/admin/benutzer/{oid}/gruppen/{gruppe}",
        "Gruppenzuordnung geändert",
    ),
    (
        "PUT",
        "/api/v1/admin/gruppen/{id}/mitglieder/{oid}",
        "Mitgliedschaft geändert",
    ),
    (
        "PUT",
        "/api/v1/admin/gruppen/{id}/rolle",
        "Gruppenrolle geändert",
    ),
    (
        "PUT",
        "/api/v1/admin/entra-gruppen/{id}",
        "Entra-Gruppe aufgenommen",
    ),
    // Aufgabe 40: Geräteanmeldungen (nur v2).
    (
        "POST",
        "/api/v2/admin/approval-requests/{id}/approve",
        "Geräteanmeldung bestätigt",
    ),
    (
        "POST",
        "/api/v2/admin/approval-requests/{id}/deny",
        "Geräteanmeldung abgelehnt",
    ),
];

/// Die Aktion zu Methode und Pfadmuster, falls die Tabelle sie kennt.
pub fn aktion(methode: &str, pfad: &str) -> Option<&'static str> {
    AENDERNDE_ROUTEN
        .iter()
        .find(|(m, p, _)| *m == methode && *p == pfad)
        .map(|(_, _, aktion)| *aktion)
}

/// Was in der Spur steht: Methode, Pfadmuster und – wenn bekannt – die Aktion.
pub fn eintrag(methode: &str, pfad: &str) -> String {
    match aktion(methode, pfad) {
        Some(aktion) => format!("{methode} {pfad} – {aktion}"),
        // Auch eine Route ohne Tabelleneintrag wird vermerkt; sie soll nur
        // nicht lange fehlen.
        None => format!("{methode} {pfad}"),
    }
}

/// Was der Handler zum Ziel beiträgt, das nur er kennt (etwa die neue Rolle).
///
/// Die Wache hängt den Text an den Eintrag: `… (id=team, Rolle=admin)`. So
/// bleibt das Ziel dort, wo die Werte entstehen, und die Spur bleibt trotzdem
/// eine Sache der Wache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ziel(pub String);

/// Zu einer Antwort ein Ziel beitragen (mehrfach möglich; wird aneinandergehängt).
pub fn ziel_setzen(antwort: &mut Response, text: impl Into<String>) {
    antwort.extensions_mut().insert(Ziel(text.into()));
}

/// Die Kennungen aus dem Pfad: Muster und tatsächlicher Pfad Abschnitt für
/// Abschnitt verglichen.
///
/// `("/api/v1/admin/gruppen/{id}", "/api/v1/admin/gruppen/team")` ergibt
/// `[("id", "team")]`. Die Werte stehen so da, wie sie im Pfad stehen.
pub fn pfadwerte(muster: &str, pfad: &str) -> Vec<(String, String)> {
    let mut werte = Vec::new();
    let abschnitte: Vec<&str> = pfad.split('/').collect();
    for (i, teil) in muster.split('/').enumerate() {
        let Some(name) = teil
            .strip_prefix('{')
            .and_then(|rest| rest.strip_suffix('}'))
        else {
            continue;
        };
        let Some(wert) = abschnitte.get(i).filter(|wert| !wert.is_empty()) else {
            continue;
        };
        // Ein Ziel ist eine Kennung, kein Text: lange Werte werden gekürzt.
        let wert: String = wert.chars().take(ZIEL_MAX).collect();
        werte.push((name.to_string(), wert));
    }
    werte
}

/// So lang darf ein Zielwert in der Spur sein.
pub const ZIEL_MAX: usize = 80;

/// Wessen Name in der Spur steht: E-Mail, sonst Name, sonst Objekt-Id.
fn akteur(kontext: &SitzungKontext) -> String {
    kontext
        .benutzer
        .email
        .clone()
        .or_else(|| kontext.benutzer.name.clone())
        .unwrap_or_else(|| kontext.benutzer.oid.clone())
}

/// Nach einer erfolgreichen Änderung in die Prüfspur schreiben.
pub(crate) async fn spur_wache(
    State(zustand): State<Arc<Zustand>>,
    req: Request,
    next: Next,
) -> Response {
    let aendernd = ist_aendernd(req.method());
    let methode = req.method().as_str().to_string();
    // In der Tabelle und in der Spur stehen die v1-Wege; ein Aufruf über v2
    // wird darauf zurückgeführt (gleiche Gestalt, gleiche Kennungen).
    let pfad = crate::pfade::als_v1(
        &req.extensions()
            .get::<MatchedPath>()
            .map(|pfad| pfad.as_str().to_string())
            .unwrap_or_else(|| req.uri().path().to_string()),
    )
    .to_string();
    // Der tatsächliche Pfad trägt die Kennungen, das Muster nur die Namen.
    // In einem verschachtelten Router ist `req.uri()` schon gekürzt; der
    // ursprüngliche Pfad steht in `OriginalUri`.
    let original = req
        .extensions()
        .get::<axum::extract::OriginalUri>()
        .map(|uri| uri.0.path().to_string())
        .unwrap_or_else(|| req.uri().path().to_string());
    let pfadwerte = pfadwerte(&pfad, &original);
    let kontext = req.extensions().get::<SitzungKontext>().cloned();
    let antwort = next.run(req).await;

    let (true, Some(kontext)) = (aendernd, kontext) else {
        return antwort;
    };
    if !antwort.status().is_success() {
        return antwort;
    }
    let ziel = antwort
        .extensions()
        .get::<Ziel>()
        .map(|ziel| ziel.0.clone());
    let texte = eintrag_mit_ziel(&methode, &pfad, &pfadwerte, ziel.as_deref());
    let akteur = akteur(&kontext);
    let jetzt = zustand.uhr.jetzt();
    let spur = crate::db(&zustand, move |conn| {
        speicher::pruefspur_schreiben(conn, jetzt, ART, &akteur, &texte)
    })
    .await;
    if let Err(fehler) = spur {
        // Die Änderung ist passiert; ein Fehler in der Spur darf sie nicht
        // ungeschehen machen – er gehört nur ins Log.
        tracing::warn!("Prüfspur nicht geschrieben: {}", fehler.text);
    }
    antwort
}

/// Der Eintrag samt Ziel: `… (id=team, Rolle=admin)`.
pub fn eintrag_mit_ziel(
    methode: &str,
    pfad: &str,
    werte: &[(String, String)],
    ziel: Option<&str>,
) -> String {
    let mut texte = eintrag(methode, pfad);
    let mut teile: Vec<String> = werte
        .iter()
        .map(|(name, wert)| format!("{name}={wert}"))
        .collect();
    if let Some(ziel) = ziel.filter(|ziel| !ziel.trim().is_empty()) {
        teile.push(ziel.trim().to_string());
    }
    if !teile.is_empty() {
        texte.push_str(" (");
        texte.push_str(&teile.join(", "));
        texte.push(')');
    }
    texte
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jede_aendernde_route_hat_eine_aktion() {
        for (methode, pfad, text) in AENDERNDE_ROUTEN {
            assert!(!text.is_empty(), "{methode} {pfad}");
            assert_eq!(aktion(methode, pfad), Some(*text));
            let spur = eintrag(methode, pfad);
            assert!(spur.contains(methode) && spur.contains(pfad) && spur.contains(text));
        }
        // Keine Doppelten: eine Route, zwei Einträge wären zwei Wahrheiten.
        let mut gesehen = std::collections::HashSet::new();
        for (methode, pfad, _) in AENDERNDE_ROUTEN {
            assert!(gesehen.insert((methode, pfad)), "{methode} {pfad} doppelt");
        }
    }

    #[test]
    fn unbekannte_route_wird_trotzdem_vermerkt() {
        assert_eq!(aktion("PUT", "/api/v1/admin/neu"), None);
        assert_eq!(eintrag("PUT", "/api/v1/admin/neu"), "PUT /api/v1/admin/neu");
    }

    /// Das Ziel steht im Eintrag: die Kennung aus dem Pfad und die Rolle, die
    /// der Handler beisteuert.
    #[test]
    fn der_eintrag_nennt_das_ziel() {
        let werte = pfadwerte(
            "/api/v1/admin/gruppen/{id}/rolle",
            "/api/v1/admin/gruppen/team/rolle",
        );
        assert_eq!(werte, vec![(String::from("id"), String::from("team"))]);
        let text = eintrag_mit_ziel(
            "PUT",
            "/api/v1/admin/gruppen/{id}/rolle",
            &werte,
            Some("Rolle=admin"),
        );
        assert!(text.contains("Gruppenrolle geändert"), "{text}");
        assert!(text.contains("id=team"), "{text}");
        assert!(text.contains("Rolle=admin"), "{text}");

        // Mehrere Kennungen und ohne Ziel.
        let werte = pfadwerte(
            "/api/v1/admin/benutzer/{oid}/gruppen/{gruppe}",
            "/api/v1/admin/benutzer/abc/gruppen/team",
        );
        let text = eintrag_mit_ziel(
            "PUT",
            "/api/v1/admin/benutzer/{oid}/gruppen/{gruppe}",
            &werte,
            None,
        );
        assert!(text.contains("oid=abc"), "{text}");
        assert!(text.contains("gruppe=team"), "{text}");

        // Ohne Kennung bleibt der Eintrag wie bisher.
        assert_eq!(
            eintrag_mit_ziel("PUT", "/api/v1/admin/eintraege/{id}", &[], None),
            eintrag("PUT", "/api/v1/admin/eintraege/{id}")
        );
    }

    /// Ein Pfadwert ist eine Kennung, kein Aufsatz: zu lange Werte werden
    /// gekürzt.
    #[test]
    fn zielwerte_werden_gekuerzt() {
        let lang = "x".repeat(ZIEL_MAX + 20);
        let werte = pfadwerte(
            "/api/v1/admin/eintraege/{id}",
            &format!("/api/v1/admin/eintraege/{lang}"),
        );
        assert_eq!(werte[0].1.chars().count(), ZIEL_MAX);
    }
}
