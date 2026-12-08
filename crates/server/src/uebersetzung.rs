// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Die Übersetzungsschicht für **v1**: englische Namen hinein, deutsche
//! Namen hinaus.
//!
//! Seit 0.8 spricht die API englisch (`/api/v2`). Bereits ausgerollte Clients
//! (0.6.x, 0.7.x) und die alte Verwaltung sprechen deutsch und dürfen sich
//! nicht ändern: ihre Antworten werden an der Grenze übersetzt, nicht in den
//! Typen. So gibt es **eine** Wahrheit über das Modell (englisch) und eine
//! einzige Stelle, an der die alte Schreibweise entsteht.
//!
//! Übersetzt werden nur **Strukturschlüssel** und **Tag-Werte**. Was der
//! Betreiber oder der Benutzer geschrieben hat – Titel, Beschreibungen,
//! Feldnamen und Feldwerte – bleibt, wie es ist. Dafür gibt es
//! [`Wertkarte`]: die Schlüssel in `values`, `environment`, `headers`, `fixed`
//! und `suggestion` sind Feldnamen des Admins, keine Struktur.
//!
//! Anfragen brauchen keine Übersetzung: die Typen lesen den alten Namen per
//! `alias` (und bei Tag-Schlüsseln über eine kleine Umschreibung, siehe
//! `Laufzeit`/`EintragZustand`).

use axum::body::Body;
use axum::extract::Request;
use axum::http::header::{CONTENT_LENGTH, CONTENT_TYPE};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde_json::{Map, Value};

use crate::fehler::FehlerAntwort;

/// Felder, die v1 nicht kennt und die deshalb aus einer v1-Antwort fallen.
///
/// Es sind Felder der obersten Ebene: die neuen Wege der Geräteanmeldung
/// (Aufgabe 40) gibt es nur in v2. v1 bleibt damit byte-gleich.
pub const NUR_V2: &[&str] = &["approval"];

/// So groß darf eine Antwort sein, die übersetzt wird. Alles, was darüber
/// liegt, ist kein Vertrag mehr, sondern ein Fehler im Server.
pub const ANTWORT_BYTES_MAX: usize = 16 * 1024 * 1024;

/// Strukturschlüssel: englisch (neu) → deutsch (v1).
///
/// Die Tabelle ist eine Funktion: kein englischer Schlüssel zeigt auf zwei
/// deutsche Namen (Test `die_schluesseltabelle_ist_eindeutig`). Wer einen
/// Schlüssel braucht, der auf zwei deutsche Namen zeigen müsste, gibt den
/// beiden Typen verschiedene englische Namen – so wie `lastSeen`
/// (Gerät) und `lastActive` (Benutzer).
pub const SCHLUESSEL: &[(&str, &str)] = &[
    ("configured", "eingerichtet"),
    // Der Befehl „Verbindung testen“ eines Eintrags (Aufgabe 42). Ein älterer
    // v1-Client kennt weder den englischen noch den deutschen Namen; er
    // übergeht das Feld (kein `deny_unknown_fields`).
    ("connectionTest", "verbindungstest"),
    ("codeRequired", "code_noetig"),
    ("setup", "einrichtung"),
    ("active", "aktiv"),
    ("adopt", "aufnehmen"),
    ("actor", "akteur"),
    ("changes", "aenderungen"),
    ("at", "zeit"),
    ("arguments", "argumente"),
    ("command", "befehl"),
    ("connected", "verbunden"),
    ("count", "anzahl"),
    ("currentVersion", "aktuelle_version"),
    ("daysLeft", "tage_uebrig"),
    ("deleted", "geloescht"),
    ("desiredRevision", "soll_revision"),
    ("description", "beschreibung"),
    ("device", "geraet"),
    ("devicesConnected", "geraete_verbunden"),
    ("devices", "geraete"),
    ("displayName", "anzeigename"),
    ("entries", "eintraege"),
    ("entraIds", "entra_ids"),
    ("entraName", "name_entra"),
    ("entraNameAt", "name_entra_am"),
    ("entry", "eintrag"),
    ("environment", "umgebung"),
    ("error", "fehler"),
    ("expiresAt", "ablauf"),
    ("fields", "felder"),
    ("fingerprint", "fingerabdruck"),
    ("fixed", "fest"),
    ("fromDevice", "aus_geraet"),
    ("fromEntra", "aus_entra"),
    ("headers", "kopfzeilen"),
    ("hint", "hinweis"),
    ("kind", "art"),
    ("lastActive", "zuletzt"),
    ("lastChecked", "zuletzt_geprueft"),
    ("lastSeen", "zuletzt_gesehen"),
    ("latestVersion", "neueste_version"),
    ("lines", "zeilen"),
    ("locked", "gesperrt"),
    ("minutes", "minuten"),
    ("multiple", "mehrfach"),
    ("origin", "herkunft"),
    ("outdatedClients", "veraltete_clients"),
    ("owner", "besitzer"),
    ("packages", "pakete"),
    ("password", "passwort"),
    ("polling", "abfrage_an"),
    ("present", "vorhanden"),
    ("previousToken", "altes_token"),
    ("priority", "prioritaet"),
    ("programs", "programme"),
    ("reason", "grund"),
    ("report", "meldung"),
    ("required", "pflicht"),
    ("role", "rolle"),
    ("roleOrigin", "rolle_herkunft"),
    ("run", "einrichten"),
    ("runtime", "laufzeit"),
    ("selfConfirmed", "selbst_bestaetigt"),
    ("serverOutdated", "server_veraltet"),
    ("serverVersion", "server_version"),
    ("sets", "saetze"),
    ("signIn", "anmeldung"),
    ("singular", "einzahl"),
    ("since", "seit"),
    ("size", "groesse"),
    ("source", "quelle"),
    ("state", "zustand"),
    ("suggestion", "vorschlag"),
    ("title", "titel"),
    ("tokenState", "token_stand"),
    ("unchanged", "unveraendert"),
    ("unlimited", "unbegrenzt"),
    ("user", "benutzer"),
    ("validUntil", "gueltig_bis"),
    ("value", "wert"),
    ("values", "werte"),
    ("warning", "warnung"),
    ("by", "von"),
    ("byHand", "von_hand"),
    ("default", "standard"),
    ("group", "gruppe"),
    ("groups", "gruppen"),
    ("clientVersion", "client_version"),
    ("choice", "auswahl"),
    ("label", "anzeige"),
    ("login", "anmelden"),
    ("logout", "abmelden"),
    ("options", "optionen"),
    // Aufgabe 41: die Nutzungsstatistik. `from`/`to` bleiben englisch – `von`
    // gehört schon zu `by`, und die Namen der Abfrage sind keine Antwort.
    ("start", "anfang"),
    ("end", "ende"),
    ("agents", "agenten"),
    ("unused", "ungenutzt"),
    ("tool", "werkzeug"),
    ("calls", "aufrufe"),
    ("errors", "fehlerzahl"),
    ("duration", "dauer"),
    ("days", "tage"),
    ("day", "tag"),
];

/// Schlüssel, deren Objekt die Feldnamen des Admins als Schlüssel trägt.
///
/// In so einem Objekt wird **nichts** übersetzt: ein Feld darf `password`
/// heißen, ohne dass daraus `passwort` wird.
const WERTKARTEN: &[&str] = &["values", "environment", "headers", "fixed", "suggestion"];

/// Tag-Werte, je Tag-Schlüssel: englisch (neu) → deutsch (v1).
///
/// Nur Werte, die sich wirklich unterscheiden; `stdio`, `url`, `zip` und
/// dergleichen stehen nicht darin und bleiben.
pub const TAGS: &[(&str, &[(&str, &str)])] = &[
    (
        "kind",
        &[
            ("password", "passwort"),
            ("number", "zahl"),
            ("switch", "schalter"),
            ("folder", "ordner"),
            ("choice", "auswahl"),
            ("none", "keine"),
            ("secret", "geheimnis"),
            ("certificate", "schluessel"),
            ("start", "starten"),
            ("restart", "neustarten"),
            ("stop", "stoppen"),
            // Die Art eines Prüfspur-Eintrags. In der Datenbank steht weiter
            // das deutsche Wort (die Kette hängt daran); die API ist englisch.
            ("admin", "verwaltung"),
            ("device", "geraet"),
            ("group", "gruppe"),
            ("role", "rolle"),
            ("sign-in", "anmeldung"),
            ("notice", "hinweis"),
            ("command-line", "kommandozeile"),
            // Aufgabe 43: was der Server beim Start aus dem Abbild übernommen
            // hat.
            ("sync", "abgleich"),
        ],
    ),
    ("source", &[("secret", "geheim")]),
    ("origin", &[("own", "eigen"), ("external", "fremd")]),
    (
        "state",
        &[
            ("running", "laeuft"),
            ("waiting-for-values", "wartet-auf-werte"),
            ("starting", "startet"),
            ("downloading", "wird-geladen"),
            ("updating", "aktualisiert"),
            ("disabled-on-device", "am-geraet-aus"),
            ("error", "fehler"),
        ],
    ),
    ("role", &[("user", "benutzer")]),
    (
        "reason",
        &[
            ("locked", "gesperrt"),
            ("sign-in-again", "neu-anmelden"),
            ("no-access", "kein-zugriff"),
        ],
    ),
    (
        "tokenState",
        &[("valid", "gueltig"), ("sign-in-again", "neu_anmelden")],
    ),
    ("setup", &[("open", "offen"), ("closed", "geschlossen")]),
];

/// Der deutsche Name eines Strukturschlüssels (unbekannt bleibt).
pub fn als_deutsch(name: &str) -> &str {
    SCHLUESSEL
        .iter()
        .find(|(englisch, _)| *englisch == name)
        .map(|(_, deutsch)| *deutsch)
        .unwrap_or(name)
}

/// Der deutsche Name eines Tag-Werts (unbekannt bleibt).
pub fn tag_als_deutsch<'a>(schluessel: &str, wert: &'a str) -> &'a str {
    TAGS.iter()
        .find(|(name, _)| *name == schluessel)
        .and_then(|(_, tabelle)| tabelle.iter().find(|(englisch, _)| *englisch == wert))
        .map(|(_, deutsch)| *deutsch)
        .unwrap_or(wert)
}

/// Ist das ein Objekt mit Feldnamen des Admins als Schlüssel?
pub fn ist_wertkarte(name: &str) -> bool {
    WERTKARTEN.contains(&name)
}

/// Einen JSON-Wert für v1 nach deutsch übersetzen.
///
/// Die Eingabe ist die englische Form (was die Typen ausgeben), die Ausgabe
/// die alte deutsche Form. Benutzerdaten bleiben unangetastet.
pub fn nach_deutsch(wert: Value) -> Value {
    match wert {
        Value::Object(karte) => {
            let mut neu = Map::with_capacity(karte.len());
            for (name, inhalt) in karte {
                let deutsch = als_deutsch(&name).to_string();
                let inhalt = match &inhalt {
                    Value::String(text) => match tag_als_deutsch(&name, text) {
                        gleiche if gleiche == text => inhalt,
                        anders => Value::String(anders.to_string()),
                    },
                    // Der Standard eines Schalters ist in v1 wieder `an`/`aus`.
                    Value::Bool(wahr) if name == "default" => {
                        Value::String(if *wahr { "an" } else { "aus" }.to_string())
                    }
                    _ => inhalt,
                };
                let inhalt = if ist_wertkarte(&name) {
                    wertkarte(inhalt)
                } else {
                    nach_deutsch(inhalt)
                };
                neu.insert(deutsch, inhalt);
            }
            Value::Object(neu)
        }
        Value::Array(liste) => Value::Array(liste.into_iter().map(nach_deutsch).collect()),
        anderes => anderes,
    }
}

/// Der englische Name eines deutschen Strukturschlüssels (unbekannt bleibt).
///
/// Die Gegenrichtung von [`als_deutsch`]; sie wird für Prüfungen gebraucht
/// (etwa um zu zeigen, dass die Tabelle eine Umkehrung hat).
pub fn als_englisch(deutsch: &str) -> &str {
    SCHLUESSEL
        .iter()
        .find(|(_, alt)| *alt == deutsch)
        .map(|(englisch, _)| *englisch)
        .unwrap_or(deutsch)
}

/// Die Art eines Prüfspur-Eintrags auf Englisch (unbekannt bleibt).
pub fn spur_art_als_englisch(art: &str) -> String {
    tag_als_englisch("kind", art).to_string()
}

/// Der englische Name eines deutschen Tag-Werts (unbekannt bleibt).
pub fn tag_als_englisch<'a>(schluessel: &str, wert: &'a str) -> &'a str {
    TAGS.iter()
        .find(|(name, _)| *name == schluessel)
        .and_then(|(_, tabelle)| tabelle.iter().find(|(_, alt)| *alt == wert))
        .map(|(englisch, _)| *englisch)
        .unwrap_or(wert)
}

/// Die Umkehrung von [`nach_deutsch`]: deutsche Namen hinein, englische
/// Namen hinaus. Benutzerdaten bleiben unangetastet.
///
/// Gebraucht für Prüfungen (dieselben Szenarien einmal deutsch, einmal
/// englisch) und für Werkzeuge, die alte Daten in das neue Format heben.
pub fn nach_englisch(wert: Value) -> Value {
    match wert {
        Value::Object(karte) => {
            let mut neu = Map::with_capacity(karte.len());
            for (name, inhalt) in karte {
                let englisch = als_englisch(&name).to_string();
                let inhalt = if let Value::String(text) = &inhalt {
                    match tag_als_englisch(&englisch, text) {
                        gleiche if gleiche == text => inhalt,
                        anders => Value::String(anders.to_string()),
                    }
                } else {
                    inhalt
                };
                let inhalt = if ist_deutsche_wertkarte(&name) {
                    // Schlüssel und Werte sind Feldnamen des Admins.
                    wertkarte_englisch(inhalt)
                } else {
                    nach_englisch(inhalt)
                };
                neu.insert(englisch, inhalt);
            }
            Value::Object(neu)
        }
        Value::Array(liste) => Value::Array(liste.into_iter().map(nach_englisch).collect()),
        anderes => anderes,
    }
}

/// Die deutschen Namen der Wertkarten.
fn ist_deutsche_wertkarte(name: &str) -> bool {
    name == "werte"
        || name == "umgebung"
        || name == "kopfzeilen"
        || name == "fest"
        || name == "vorschlag"
}

/// Eine Wertkarte in der Gegenrichtung: nichts wird übersetzt.
fn wertkarte_englisch(wert: Value) -> Value {
    match wert {
        Value::Object(karte) => Value::Object(
            karte
                .into_iter()
                .map(|(name, inhalt)| (name, wertkarte_englisch(inhalt)))
                .collect(),
        ),
        Value::Array(liste) => Value::Array(liste.into_iter().map(wertkarte_englisch).collect()),
        anderes => anderes,
    }
}

/// Sammelt deutsche Wörter, die in einem englischen JSON **nicht** stehen
/// dürfen: Strukturschlüssel aus [`SCHLUESSEL`] und Tag-Werte aus [`TAGS`].
///
/// Wertkarten (`values`, `environment`, …) sind Daten des Admins und werden
/// nicht geprüft. Ein leeres Ergebnis heißt: der Abzug ist englisch.
pub fn deutsche_woerter(wert: &Value) -> Vec<String> {
    let mut gefunden = Vec::new();
    sammle(wert, &mut gefunden);
    gefunden
}

fn sammle(wert: &Value, gefunden: &mut Vec<String>) {
    match wert {
        Value::Object(karte) => {
            for (name, inhalt) in karte {
                if ist_wertkarte(name) {
                    continue;
                }
                if let Some((_, deutsch)) = SCHLUESSEL.iter().find(|(_, alt)| alt == name) {
                    gefunden.push(format!("Schlüssel {deutsch}"));
                }
                if let Value::String(text) = inhalt {
                    if let Some((_, tabelle)) = TAGS.iter().find(|(tag, _)| tag == name) {
                        if let Some((_, deutsch)) = tabelle.iter().find(|(_, alt)| alt == text) {
                            gefunden.push(format!("Wert {name}={deutsch}"));
                        }
                    }
                }
                sammle(inhalt, gefunden);
            }
        }
        Value::Array(liste) => {
            for eintrag in liste {
                sammle(eintrag, gefunden);
            }
        }
        _ => {}
    }
}

/// Eine Wertkarte: Schlüssel und Werte sind Daten des Admins. Nur Wahrheits-
/// werte werden für v1 wieder zu `an`/`aus` – ältere Clients lesen eine
/// Zeichenkette.
fn wertkarte(wert: Value) -> Value {
    match wert {
        Value::Object(karte) => Value::Object(
            karte
                .into_iter()
                .map(|(name, inhalt)| (name, wertkarte(inhalt)))
                .collect(),
        ),
        Value::Array(liste) => Value::Array(liste.into_iter().map(wertkarte).collect()),
        Value::Bool(wahr) => Value::String(if wahr { "an" } else { "aus" }.to_string()),
        anderes => anderes,
    }
}

/// Die Wege der Anmeldung liegen **nicht** unter `/api/v1` – der Browser folgt
/// den Weiterleitungen von Entra. Ihre v1-Antworten werden genauso übersetzt;
/// die englischen Wege daneben (ab v2) bleiben englisch.
const V1_BROWSER: &[&str] = &["/auth/stand", "/auth/einrichten"];

/// Gehört dieser Pfad zu v1?
pub fn ist_v1(pfad: &str) -> bool {
    unter_praefix(pfad, quiver_protocol::PRAEFIX) || V1_BROWSER.contains(&pfad)
}

/// Liegt der Pfad unter diesem Präfix? (`/api/v1` ja, `/api/v10` nicht.)
fn unter_praefix(pfad: &str, praefix: &str) -> bool {
    pfad == praefix
        || pfad
            .strip_prefix(praefix)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Die Schicht über der ganzen API: sie übersetzt die Antworten unter
/// `/api/v1` und lässt alles andere durch.
pub(crate) async fn v1_schicht(req: Request, next: Next) -> Response {
    let betroffen = ist_v1(req.uri().path());
    let antwort = next.run(req).await;
    if !betroffen {
        return antwort;
    }
    let ist_json = antwort
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|wert| wert.to_str().ok())
        .is_some_and(|wert| wert.starts_with("application/json"));
    if !ist_json {
        return antwort;
    }
    let (mut kopf, rumpf) = antwort.into_parts();
    let bytes = match axum::body::to_bytes(rumpf, ANTWORT_BYTES_MAX).await {
        Ok(bytes) => bytes,
        Err(fehler) => return FehlerAntwort::intern_mit_kennung(&fehler).into_response(),
    };
    let Ok(mut wert) = serde_json::from_slice::<Value>(&bytes) else {
        return Response::from_parts(kopf, Body::from(bytes));
    };
    // Felder, die es **nur** in v2 gibt, kennt ein ausgerollter v1-Client
    // nicht: sie fallen hier heraus, damit die alten Abzüge byte-gleich
    // bleiben (`offen_anmeldearten` in `tests/daten/v1`).
    if let Some(karte) = wert.as_object_mut() {
        for name in NUR_V2 {
            karte.remove(*name);
        }
    }
    let uebersetzt = match serde_json::to_vec(&nach_deutsch(wert)) {
        Ok(uebersetzt) => uebersetzt,
        Err(fehler) => return FehlerAntwort::intern_mit_kennung(&fehler).into_response(),
    };
    // Die Länge ändert sich mit der Übersetzung.
    kopf.headers.remove(CONTENT_LENGTH);
    Response::from_parts(kopf, Body::from(uebersetzt))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kein englischer Schlüssel zeigt auf zwei deutsche Namen.
    #[test]
    fn die_schluesseltabelle_ist_eindeutig() {
        for (i, (englisch, deutsch)) in SCHLUESSEL.iter().enumerate() {
            for (anderer, andere) in SCHLUESSEL.iter().skip(i + 1) {
                assert_ne!(englisch, anderer, "Schlüssel {englisch} doppelt");
                assert_ne!(deutsch, andere, "deutsch {deutsch} doppelt");
            }
        }
    }

    /// Jeder Tag-Wert zeigt auf genau einen deutschen Namen.
    #[test]
    fn die_tagtabellen_sind_eindeutig() {
        for (name, tabelle) in TAGS {
            for (i, (englisch, deutsch)) in tabelle.iter().enumerate() {
                for (anderer, andere) in tabelle.iter().skip(i + 1) {
                    assert_ne!(englisch, anderer, "{name}: {englisch} doppelt");
                    assert_ne!(deutsch, andere, "{name}: {deutsch} doppelt");
                }
            }
        }
    }

    /// Ein Schlüssel ist entweder Struktur oder Wertkarte, nie beides.
    #[test]
    fn wertkarten_sind_keine_tag_schluessel() {
        for name in WERTKARTEN {
            assert!(
                !TAGS.iter().any(|(tag, _)| tag == name),
                "{name} ist beides"
            );
        }
    }

    #[test]
    fn strukturschluessel_werden_uebersetzt() {
        let englisch = serde_json::json!({
            "title": "Wetter",
            "fields": [{ "name": "PFAD", "required": true, "kind": "switch" }],
            "entries": [{ "entry": "wetter", "values": { "PFAD": "/tmp" } }],
        });
        let deutsch = nach_deutsch(englisch);
        assert_eq!(
            deutsch,
            serde_json::json!({
                "titel": "Wetter",
                "felder": [{ "name": "PFAD", "pflicht": true, "art": "schalter" }],
                "eintraege": [{ "eintrag": "wetter", "werte": { "PFAD": "/tmp" } }],
            })
        );
    }

    /// Titel, Feldnamen und Werte sind Daten des Admins und bleiben gleich,
    /// auch wenn sie zufällig wie ein Schlüssel oder ein Tag heißen.
    #[test]
    fn benutzerdaten_werden_nicht_uebersetzt() {
        let englisch = serde_json::json!({
            "title": "laeuft",
            "description": "fehler",
            "fields": [
                { "name": "title", "description": "soll", "default": "running" },
                { "name": "password", "default": "switch" },
            ],
            "values": {
                "title": "laeuft",
                "password": "fehler",
                "state": "soll",
                "kind": "running",
            },
        });
        let deutsch = nach_deutsch(englisch);
        let felder = deutsch["felder"].as_array().expect("felder");
        assert_eq!(felder[0]["name"], "title");
        assert_eq!(felder[0]["beschreibung"], "soll");
        assert_eq!(felder[0]["standard"], "running");
        assert_eq!(felder[1]["name"], "password");
        assert_eq!(deutsch["titel"], "laeuft");
        assert_eq!(deutsch["beschreibung"], "fehler");
        assert_eq!(
            deutsch["werte"],
            serde_json::json!({
                "title": "laeuft",
                "password": "fehler",
                "state": "soll",
                "kind": "running",
            })
        );
    }

    /// Ein Tag-Wert wird nur am Tag-Schlüssel übersetzt, nicht an einem
    /// beliebigen Textfeld.
    #[test]
    fn das_praefix_ist_ein_abschnitt() {
        assert!(unter_praefix("/api/v1", "/api/v1"));
        assert!(unter_praefix("/api/v1/admin/eintraege", "/api/v1"));
        assert!(!unter_praefix("/api/v10/admin", "/api/v1"));
        assert!(!unter_praefix("/api/v2/admin/entries", "/api/v1"));
    }

    #[test]
    fn tag_werte_nur_am_tag_schluessel() {
        let deutsch = nach_deutsch(serde_json::json!({
            "state": "running",
            "text": "running",
            "kind": "stdio",
        }));
        assert_eq!(deutsch["zustand"], "laeuft");
        assert_eq!(deutsch["text"], "running");
        assert_eq!(deutsch["art"], "stdio");
    }
}
