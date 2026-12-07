// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Der Vertrag zwischen Server, Client und Admin-Oberfläche (HTTP + JSON).
//!
//! Alle Pfade beginnen mit [`PRAEFIX`]. Authentifizierung über
//! `Authorization: Bearer <token>`:
//! - Gerät: das Token aus [`AnmeldenAntwort`].
//! - Admin: das Admin-Token aus der Server-Konfiguration (MVP, später Entra).
//!
//! | Methode | Pfad | Wer | Rumpf → Antwort |
//! |---|---|---|---|
//! | POST | `/anmelden` | – | [`Anmelden`] → [`AnmeldenAntwort`] |
//! | GET | `/geraet/soll` | Gerät | → [`quiver_domain::Soll`], `?system=…&arch=…` |
//! | GET | `/geraet/tools/{name}` | Gerät | Programm, `?system=…&arch=…` (Aufgabe 37) |
//! | GET | `/geraet/ereignisse` | Gerät | SSE, Ereignis `soll`, Daten = Revision |
//! | POST | `/geraet/meldung` | Gerät | [`Meldung`] → 204 |
//! | POST | `/geraet/abmelden` | Gerät | → 204, das Gerät ist am Server gelöscht |
//! | GET/PUT/DELETE | `/admin/eintraege[/{id}]` | Admin | [`quiver_domain::Eintrag`] |
//! | POST | `/admin/eintraege/import` | Admin | server.json → [`quiver_domain::Eintrag`] |
//! | GET/PUT/DELETE | `/admin/saetze[/{id}]` | Admin | [`quiver_domain::Satz`] |
//! | GET/PUT/DELETE | `/admin/gruppen[/{id}]` | Admin | [`quiver_domain::Gruppe`] |
//! | PUT | `/admin/gruppen/{id}/rolle` | Admin | [`GruppenRolleAendern`] → [`quiver_domain::Gruppe`] |
//! | GET | `/mir/profil` | Mitarbeiter | → [`MeinProfil`] |
//! | GET | `/mir/tools` | Mitarbeiter | → `Vec<`[`MeinTool`]`>` |
//! | GET | `/mir/geraete` | Mitarbeiter | → `Vec<`[`MeinGeraet`]`>` |
//! | PUT/DELETE | `/mir/geraete/{id}` | Mitarbeiter | [`MeinGeraetAendern`] → [`MeinGeraet`] |
//! | GET | `/admin/geraete` | Admin | → `Vec<`[`GeraetStand`]`>` |
//! | PUT/DELETE | `/admin/geraete/{id}` | Admin | [`GeraetAendern`] → [`GeraetStand`] |
//! | POST | `/admin/codes` | Admin | [`CodeAnlegen`] → [`Code`] |
//! | GET | `/admin/ueberblick` | Admin | → [`Ueberblick`] |
//! | GET | `/admin/programme` | Admin | → `Vec<`[`quiver_domain::Programm`]`>` |
//! | GET | `/geraet/updates` | Gerät | → [`UpdateAngebot`] (Aufgabe 34) |
//! | GET | `/admin/updates` | Admin | → [`UpdateStand`] |
//! | POST | `/geraet/nutzung` | Gerät | [`NutzungBericht`] → 204 (Aufgabe 41) |
//! | GET | `/admin/nutzung` | Admin | → [`NutzungStand`], `?from=…&to=…` |
//!
//! Ohne `/api/v1` liegen die offenen Wege der Anmeldung: `/auth/stand` →
//! [`AuthStand`] und `/auth/einrichten` → [`Ich`] (Aufgabe 25).
//!
//! Seit Aufgabe 24 hat jeder Angemeldete eine **Mitarbeiter-Sicht** auf sich
//! selbst (`/api/v1/mir/…`) mit eigenen Antworttypen ([`MeinProfil`],
//! [`MeinTool`], [`MeinGeraet`]). Sie enthalten nie Befehle, Umgebung, Werte
//! oder Vorgaben der Einträge.
//!
//! PUT legt an oder ersetzt (die Kennung steht im Pfad und im Rumpf, beide
//! müssen gleich sein). Fehler kommen als [`Fehler`] mit passendem Status.

use quiver_domain::{EintragId, Geraet, GeraetId, GruppeId};
use serde::{Deserialize, Serialize};

pub mod v2;

/// Rolle eines Benutzers (`quiver_domain::Rolle`); hier weitergereicht, damit
/// der Vertrag eine Adresse hat. Die Rechte stehen in `quiver_domain::Recht`.
pub use quiver_domain::Rolle;

pub const PRAEFIX: &str = "/api/v1";
/// Das Präfix der englischen Fassung. Beide Fassungen sind derselbe Vertrag;
/// v1 bleibt für bereits ausgerollte Clients unverändert.
pub const PRAEFIX_V2: &str = "/api/v2";
/// Name des SSE-Ereignisses, wenn sich der Soll-Zustand eines Geräts ändert.
/// v1 nennt es `soll`, v2 `desired`.
pub const EREIGNIS_SOLL: &str = "soll";
/// Name desselben Ereignisses in v2.
pub const EREIGNIS_DESIRED: &str = "desired";

/// Gerät einbinden mit einem Einmal-Code aus der Admin-Oberfläche.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anmelden {
    pub code: String,
    /// Anzeigename, z. B. der Rechnername.
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnmeldenAntwort {
    #[serde(rename = "device", alias = "geraet")]
    pub geraet: Geraet,
    /// Geheimes Geräte-Token. Der Server speichert nur seinen Hash.
    pub token: String,
    /// Anzeigename des angemeldeten Benutzers (E-Mail oder Name), nur für
    /// „Angemeldet als …“. Kein Schlüssel, kein Geheimnis; fehlt bei
    /// Altgeräten ohne Benutzer und bei älteren Servern.
    #[serde(
        rename = "user",
        alias = "benutzer",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub benutzer: Option<String>,
}

/// Einmal-Code anlegen; das Gerät landet beim Einbinden in diesen Gruppen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeAnlegen {
    #[serde(rename = "groups", alias = "gruppen", default)]
    pub gruppen: Vec<GruppeId>,
    /// Gültigkeit in Minuten (Standard 60).
    #[serde(rename = "minutes", alias = "minuten", default)]
    pub minuten: Option<u32>,
    /// Ohne Ablauf: der Code gilt, bis ein Gerät ihn einlöst (einmalig
    /// bleibt er trotzdem). `minuten` wird dann nicht beachtet.
    #[serde(rename = "unlimited", alias = "unbegrenzt", default)]
    pub unbegrenzt: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Code {
    /// Kurz und abtippbar, z. B. `K7QM-3XPA`.
    pub code: String,
    /// RFC 3339; `None` heißt: ohne Ablauf.
    #[serde(rename = "validUntil", alias = "gueltig_bis")]
    pub gueltig_bis: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeraetAendern {
    pub name: String,
    #[serde(rename = "groups", alias = "gruppen")]
    pub gruppen: Vec<GruppeId>,
    #[serde(rename = "locked", alias = "gesperrt")]
    pub gesperrt: bool,
}

/// Zustand eines Eintrags auf dem Gerät, wie der Client ihn meldet.
///
/// **Verträglichkeit (Aufgabe 19):** Beide Seiten lesen einen Zustand, den sie
/// nicht kennen, als [`EintragZustand::Unbekannt`] – einen neutralen Wert. Ein
/// älterer Server lehnt die Meldung eines neueren Clients deshalb nicht ab, und
/// ein älterer Client versteht die Meldung eines neueren Servers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum EintragZustand {
    #[serde(rename = "running", alias = "laeuft")]
    Laeuft { tools: u32 },
    /// Pflichtfelder fehlen am Gerät.
    #[serde(rename = "waiting-for-values", alias = "wartet-auf-werte")]
    WartetAufWerte {
        #[serde(rename = "fields", alias = "felder")]
        felder: Vec<String>,
    },
    #[serde(rename = "starting", alias = "startet")]
    Startet,
    /// Das Programm wird gerade vom Server geladen (Aufgabe 37).
    #[serde(rename = "downloading", alias = "wird-geladen")]
    WirdGeladen,
    /// Das Programm wird ersetzt, weil seine Prüfsumme nicht mehr stimmt
    /// (Aufgabe 37).
    #[serde(rename = "updating", alias = "aktualisiert")]
    Aktualisiert,
    /// Der User hat den Eintrag auf **diesem** Gerät abgeschaltet
    /// (Aufgabe 19). Kein Fehler: es ist seine Wahl.
    #[serde(rename = "disabled-on-device", alias = "am-geraet-aus")]
    AmGeraetAus,
    #[serde(rename = "error", alias = "fehler")]
    Fehler { text: String },
    /// Ein Zustand, den diese Fassung nicht kennt. Neutral: kein Fehler, kein
    /// Problem, nur „unbekannt“.
    #[serde(other)]
    Unbekannt,
}

/// Schattenform für das Lesen: alte Clients schreiben `zustand` statt `state`.
/// Serde kann den Tag-Schlüssel nicht mit `alias` lesen, deshalb wird er vor
/// dem Lesen umbenannt. Der Test in `quiver-protocol` prüft beide
/// Schreibweisen für jede Variante.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
enum EintragZustandDe {
    #[serde(rename = "running", alias = "laeuft")]
    Laeuft { tools: u32 },
    #[serde(rename = "waiting-for-values", alias = "wartet-auf-werte")]
    WartetAufWerte {
        #[serde(rename = "fields", alias = "felder")]
        felder: Vec<String>,
    },
    #[serde(rename = "starting", alias = "startet")]
    Startet,
    #[serde(rename = "downloading", alias = "wird-geladen")]
    WirdGeladen,
    #[serde(rename = "updating", alias = "aktualisiert")]
    Aktualisiert,
    #[serde(rename = "disabled-on-device", alias = "am-geraet-aus")]
    AmGeraetAus,
    #[serde(rename = "error", alias = "fehler")]
    Fehler { text: String },
    #[serde(other)]
    Unbekannt,
}

impl From<EintragZustandDe> for EintragZustand {
    fn from(wert: EintragZustandDe) -> Self {
        match wert {
            EintragZustandDe::Laeuft { tools } => EintragZustand::Laeuft { tools },
            EintragZustandDe::WartetAufWerte { felder } => {
                EintragZustand::WartetAufWerte { felder }
            }
            EintragZustandDe::Startet => EintragZustand::Startet,
            EintragZustandDe::WirdGeladen => EintragZustand::WirdGeladen,
            EintragZustandDe::Aktualisiert => EintragZustand::Aktualisiert,
            EintragZustandDe::AmGeraetAus => EintragZustand::AmGeraetAus,
            EintragZustandDe::Fehler { text } => EintragZustand::Fehler { text },
            EintragZustandDe::Unbekannt => EintragZustand::Unbekannt,
        }
    }
}

impl<'de> Deserialize<'de> for EintragZustand {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let mut wert = serde_json::Value::deserialize(deserializer)?;
        if let Some(karte) = wert.as_object_mut() {
            if !karte.contains_key("state") {
                if let Some(inhalt) = karte.remove("zustand") {
                    karte.insert("state".to_string(), inhalt);
                }
            }
        }
        use serde::de::Error as _;
        EintragZustandDe::deserialize(wert)
            .map(Into::into)
            .map_err(D::Error::custom)
    }
}

/// Was der Client nach jedem Abgleich meldet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meldung {
    pub revision: String,
    #[serde(rename = "clientVersion", alias = "client_version")]
    pub client_version: String,
    #[serde(rename = "entries", alias = "eintraege")]
    pub eintraege: Vec<(EintragId, EintragZustand)>,
    /// Die Programme, die dieses Gerät vom Server geladen hat und in welcher
    /// Fassung sie laufen (Aufgabe 37). Nur zur Anzeige in der Verwaltung;
    /// fehlt bei älteren Clients.
    #[serde(
        rename = "programs",
        alias = "programme",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub programme: Vec<quiver_domain::Programm>,
}

/// Ein Gerät, wie die Admin-Oberfläche es sieht.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeraetStand {
    #[serde(rename = "device", alias = "geraet")]
    pub geraet: Geraet,
    /// Revision, die das Gerät haben sollte.
    #[serde(rename = "desiredRevision", alias = "soll_revision")]
    pub soll_revision: String,
    /// Letzte Meldung des Geräts, falls es schon eine gab.
    #[serde(rename = "report", alias = "meldung")]
    pub meldung: Option<Meldung>,
    /// RFC 3339.
    #[serde(rename = "lastSeen", alias = "zuletzt_gesehen")]
    pub zuletzt_gesehen: Option<String>,
    #[serde(rename = "connected", alias = "verbunden")]
    pub verbunden: bool,
    /// Wem das Gerät gehört (E-Mail, sonst Name, sonst Objekt-Id). `None` bei
    /// Geräten aus der Zeit der Einmal-Codes.
    #[serde(rename = "owner", alias = "besitzer", default)]
    pub besitzer: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ueberblick {
    #[serde(rename = "entries", alias = "eintraege")]
    pub eintraege: u32,
    #[serde(rename = "sets", alias = "saetze")]
    pub saetze: u32,
    #[serde(rename = "groups", alias = "gruppen")]
    pub gruppen: u32,
    #[serde(rename = "devices", alias = "geraete")]
    pub geraete: u32,
    #[serde(rename = "devicesConnected", alias = "geraete_verbunden")]
    pub geraete_verbunden: u32,
    #[serde(rename = "serverVersion", alias = "server_version")]
    pub server_version: String,
}

/// Warum ein Gerät nicht mehr darf (Aufgabe 20).
///
/// Steht maschinenlesbar in [`Fehler::grund`], damit der Client den richtigen
/// Satz zeigen kann, statt den Text zu raten.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AnmeldeGrund {
    /// Der Benutzer oder das Gerät ist gesperrt.
    #[serde(rename = "locked", alias = "gesperrt")]
    Gesperrt,
    /// Das Refresh-Token gilt nicht mehr; neu anmelden.
    #[serde(rename = "sign-in-again", alias = "neu-anmelden")]
    NeuAnmelden,
    /// Dem Benutzer ist keine Gruppe zugeordnet.
    #[serde(rename = "no-access", alias = "kein-zugriff")]
    KeinZugriff,
}

/// Woher die Sitzung kommt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Anmeldeart {
    Root,
    Entra,
}

/// `GET /auth/ich`: wer ist angemeldet?
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ich {
    #[serde(rename = "user", alias = "benutzer")]
    pub benutzer: BenutzerSicht,
    #[serde(rename = "kind", alias = "art")]
    pub art: Anmeldeart,
}

/// Ein Benutzer, wie ihn die Verwaltung sieht.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BenutzerSicht {
    pub oid: String,
    pub email: Option<String>,
    pub name: Option<String>,
    #[serde(rename = "role", alias = "rolle")]
    pub rolle: Rolle,
    #[serde(rename = "locked", alias = "gesperrt")]
    pub gesperrt: bool,
    /// Entra-Objekt-Ids der Gruppen aus dem letzten ID-Token.
    #[serde(default)]
    pub entra: Vec<String>,
    /// RFC 3339.
    #[serde(rename = "lastActive", alias = "zuletzt")]
    pub zuletzt: Option<String>,
    /// `valid` oder `sign-in-again` (in der Datenbank weiter `gueltig` bzw.
    /// `neu_anmelden`).
    #[serde(rename = "tokenState", alias = "token_stand")]
    pub token_stand: String,
    #[serde(rename = "devices", alias = "geraete")]
    pub geraete: u32,
    /// Alle wirksamen Gruppen mit Herkunft (Aufgabe 33).
    #[serde(rename = "groups", alias = "gruppen", default)]
    pub gruppen: Vec<BenutzerGruppe>,
    /// Woher die **wirkende** Rolle kommt, wenn nicht direkt am Benutzer
    /// vergeben (Aufgabe 24): der Titel der Gruppe, z. B. `„Admin über Gruppe
    /// Betrieb“`. `None` heißt: die Rolle steht am Benutzer selbst.
    #[serde(
        rename = "roleOrigin",
        alias = "rolle_herkunft",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub rolle_herkunft: Option<String>,
}

/// Eine wirksame Gruppenzugehörigkeit eines Benutzers (Aufgabe 33).
///
/// Der Schlüssel ist `gruppe` (die Kennung); `titel` und `entra_ids` sind nur
/// Anzeige. Entra-Gruppen mit gleichem Namen bleiben so unterscheidbar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BenutzerGruppe {
    #[serde(rename = "group", alias = "gruppe")]
    pub gruppe: String,
    /// Titel der Gruppe, sonst die Kennung.
    #[serde(rename = "title", alias = "titel")]
    pub titel: String,
    /// Kommt über eine Entra-Gruppe; nicht hier entfernbar (in Entra ändern).
    #[serde(rename = "fromEntra", alias = "aus_entra")]
    pub aus_entra: bool,
    /// Von Hand vergeben; entfernbar.
    #[serde(rename = "byHand", alias = "von_hand")]
    pub von_hand: bool,
    /// Am Gerät gesetzt (Altweg, Aufgabe 20); hier nicht entfernbar.
    #[serde(rename = "fromDevice", alias = "aus_geraet", default)]
    pub aus_geraet: bool,
    /// Wer sie von Hand vergeben hat.
    #[serde(rename = "by", alias = "von", default)]
    pub von: Option<String>,
    /// Wann sie von Hand vergeben wurde (RFC 3339).
    #[serde(rename = "since", alias = "seit", default)]
    pub seit: Option<String>,
    /// Die Entra-Objekt-Ids, über die die Gruppe kommt (Anzeige).
    #[serde(rename = "entraIds", alias = "entra_ids", default)]
    pub entra_ids: Vec<String>,
}

/// Ein Mitglied einer Gruppe (Aufgabe 33).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gruppenmitglied {
    pub oid: String,
    pub email: Option<String>,
    pub name: Option<String>,
    #[serde(rename = "locked", alias = "gesperrt")]
    pub gesperrt: bool,
    /// Über Entra zugeordnet; nicht hier entfernbar.
    #[serde(rename = "fromEntra", alias = "aus_entra")]
    pub aus_entra: bool,
    /// Von Hand hinzugefügt; entfernbar.
    #[serde(rename = "byHand", alias = "von_hand")]
    pub von_hand: bool,
    /// Wer hinzugefügt hat.
    #[serde(rename = "by", alias = "von", default)]
    pub von: Option<String>,
    /// Wann hinzugefügt wurde (RFC 3339).
    #[serde(rename = "since", alias = "seit", default)]
    pub seit: Option<String>,
}

/// `PUT /admin/benutzer/{oid}/gruppen/{gruppe}` und
/// `PUT /admin/gruppen/{id}/mitglieder/{oid}` (Aufgabe 33): dieselbe
/// Zugehörigkeit, von beiden Seiten bedient.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ZuordnungAendern {
    /// `true` = hinzufügen, `false` = entfernen.
    #[serde(rename = "present", alias = "vorhanden")]
    pub vorhanden: bool,
    /// Nötig, wenn sich ein Admin selbst die letzte Gruppe nimmt.
    #[serde(rename = "selfConfirmed", alias = "selbst_bestaetigt", default)]
    pub selbst_bestaetigt: bool,
}

/// `PUT /admin/benutzer/{oid}`; fehlende Felder bleiben, wie sie sind.
///
/// **Fremde Felder sind ein Fehler** (`deny_unknown_fields`): sonst sähe eine
/// Massenzuweisung (etwa ein mitgeschicktes `oid` oder eine zweite Rolle) so
/// aus, als wäre sie angenommen worden. Es gibt genau diese drei Felder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct BenutzerAendern {
    #[serde(rename = "role", alias = "rolle", default)]
    pub rolle: Option<Rolle>,
    #[serde(rename = "locked", alias = "gesperrt", default)]
    pub gesperrt: Option<bool>,
    /// Nötig, wenn ein Admin sich selbst die Rolle entzieht.
    #[serde(rename = "selfConfirmed", alias = "selbst_bestaetigt", default)]
    pub selbst_bestaetigt: bool,
}

/// `PUT /admin/gruppen/{id}/rolle` (Aufgabe 24): die Rolle, die Mitglieder
/// dieser Gruppe bekommen.
///
/// Die Rolle steht **nicht** im normalen Gruppen-PUT: eine Rolle gilt für alle
/// Mitglieder, deshalb verlangt sie eine eigene Anfrage mit Rückfrage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct GruppenRolleAendern {
    /// `None` heißt: diese Gruppe vergibt keine Rolle mehr.
    #[serde(rename = "role", alias = "rolle", default)]
    pub rolle: Option<Rolle>,
    /// Nötig: die Rückfrage nennt die Zahl der betroffenen Benutzer.
    #[serde(rename = "selfConfirmed", alias = "selbst_bestaetigt", default)]
    pub selbst_bestaetigt: bool,
}

// ------------------------------------------------- Mitarbeiter-Sicht (24)

/// `GET /api/v1/mir/profil`: das eigene Profil, eigene Gruppen, Zahl der
/// eigenen Geräte.
///
/// Ein eigener Typ und **nicht** [`BenutzerSicht`]: was hier nicht steht, kann
/// auch nicht versehentlich mitgehen (kein `token_stand`, keine fremden
/// Gruppen, keine Objekt-Ids aus Entra).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeinProfil {
    pub oid: String,
    pub email: Option<String>,
    pub name: Option<String>,
    /// Die **wirkende** Rolle (höchste aus Benutzer und Gruppen).
    #[serde(rename = "role", alias = "rolle")]
    pub rolle: Rolle,
    /// Woher die Rolle kommt, wenn über eine Gruppe („Admin über Gruppe X“).
    #[serde(
        rename = "roleOrigin",
        alias = "rolle_herkunft",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub rolle_herkunft: Option<String>,
    /// Die eigenen wirksamen Gruppen – nur Kennung und Titel.
    #[serde(rename = "groups", alias = "gruppen")]
    pub gruppen: Vec<MeineGruppe>,
    /// Zahl der eigenen Geräte.
    #[serde(rename = "devices", alias = "geraete")]
    pub geraete: u32,
    /// Zahl der eigenen zugewiesenen Tools.
    pub tools: u32,
}

/// Eine eigene Gruppe in der Mitarbeiter-Sicht (Aufgabe 24).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeineGruppe {
    #[serde(rename = "group", alias = "gruppe")]
    pub gruppe: String,
    #[serde(rename = "title", alias = "titel")]
    pub titel: String,
}

/// Ein eigenes zugewiesenes Tool in der Mitarbeiter-Sicht (Aufgabe 24).
///
/// **Nur** Titel und Beschreibung – nie Befehl, Argumente, Umgebung, Werte,
/// Vorgaben oder Felder. Was ein Mitarbeiter nicht ändern kann, muss er auch
/// nicht wissen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeinTool {
    pub id: EintragId,
    #[serde(rename = "title", alias = "titel")]
    pub titel: String,
    #[serde(rename = "description", alias = "beschreibung")]
    pub beschreibung: String,
}

/// Ein eigenes Gerät in der Mitarbeiter-Sicht (Aufgabe 24).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeinGeraet {
    pub id: GeraetId,
    pub name: String,
    #[serde(rename = "locked", alias = "gesperrt")]
    pub gesperrt: bool,
    /// Hält das Gerät gerade eine Ereignis-Verbindung?
    #[serde(rename = "connected", alias = "verbunden")]
    pub verbunden: bool,
    /// RFC 3339; `None`, wenn es sich noch nie gemeldet hat.
    #[serde(rename = "lastSeen", alias = "zuletzt_gesehen", default)]
    pub zuletzt_gesehen: Option<String>,
    /// Wie viele Tools auf dem Gerät laufen (aus der letzten Meldung).
    pub tools: u32,
}

/// `PUT /api/v1/mir/geraete/{id}` (Aufgabe 24): das eigene Gerät umbenennen.
///
/// Ein Mitarbeiter kann **nur** den Namen ändern – Gruppen, Sperre und Besitzer
/// stehen hier nicht, und ein mitgeschicktes Feld ist ein Fehler.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeinGeraetAendern {
    pub name: String,
}

/// Root-Anmeldung mit E-Mail und Passwort.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RootAnmelden {
    pub email: String,
    #[serde(rename = "password", alias = "passwort")]
    pub passwort: String,
}

/// Ist das Zeitfenster der Ersteinrichtung offen oder zu? (Aufgabe 25)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Einrichtungslage {
    /// Offen: es gibt noch keinen Root, und die 15 Minuten laufen.
    #[serde(rename = "open", alias = "offen")]
    Offen,
    /// Zu: die 15 Minuten nach dem Start sind vorbei (oder zehn Codes falsch).
    #[serde(rename = "closed", alias = "geschlossen")]
    Geschlossen,
}

/// `GET /auth/stand` (offen, Aufgabe 25): mehr sagt der Server vor der
/// Anmeldung nicht. `einrichtung` ist `None`, wenn die Frage nicht anwendbar
/// ist – es gibt bereits einen Root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthStand {
    /// Gibt es einen Root-Benutzer?
    #[serde(rename = "configured", alias = "eingerichtet")]
    pub eingerichtet: bool,
    /// Nur ohne Root gesetzt.
    #[serde(rename = "setup", alias = "einrichtung")]
    pub einrichtung: Option<Einrichtungslage>,
    /// Braucht die Einrichtung den Einmal-Code aus dem Server-Log?
    #[serde(rename = "codeRequired", alias = "code_noetig")]
    pub code_noetig: bool,
    /// Ist Entra eingerichtet („Mit Microsoft anmelden“)?
    pub entra: bool,
}

/// `POST /auth/einrichten` (Aufgabe 25): den einen Root anlegen. Der Server
/// meldet ihn danach gleich an.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Einrichten {
    pub email: String,
    #[serde(rename = "password", alias = "passwort")]
    pub passwort: String,
    /// Nur nötig, wenn [`AuthStand::code_noetig`] gilt.
    #[serde(default)]
    pub code: Option<String>,
}

/// Ein Eintrag der Prüfspur (ohne Geheimnisse).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PruefspurEintrag {
    #[serde(rename = "at", alias = "zeit")]
    pub zeit: String,
    #[serde(rename = "kind", alias = "art")]
    pub art: String,
    #[serde(rename = "actor", alias = "akteur")]
    pub akteur: String,
    pub text: String,
    /// Wie oft dasselbe geschah (Fehlversuche einer Adresse in einer Stunde
    /// stehen als **ein** Eintrag mit Zähler). Fehlt der Wert, ist es 1.
    #[serde(rename = "count", alias = "anzahl", default = "eins")]
    pub anzahl: u32,
}

fn eins() -> u32 {
    1
}

/// Ist die Prüfspur unverändert? (Härtung: die Zeilen hängen als Kette
/// aneinander.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PruefspurStand {
    /// Hängen alle Zeilen aneinander, wie sie sollen?
    #[serde(rename = "unchanged", alias = "unveraendert")]
    pub unveraendert: bool,
    /// Wie viele Zeilen geprüft wurden.
    #[serde(rename = "lines", alias = "zeilen")]
    pub zeilen: u32,
}

/// Eine in Anmeldungen gesehene Entra-Gruppe (Aufgabe 23).
///
/// Der Server legt für jede Id **einmal** eine quiver-Gruppe an; Titel und
/// Sätze gehören danach dem Admin. `gruppe` fehlt, wenn der Admin sie gelöscht
/// hat; `aufnehmen` legt sie wieder an.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntraGruppe {
    pub id: String,
    /// Titel der quiver-Gruppe, die diese Id trägt (sonst `null`).
    #[serde(rename = "displayName", alias = "anzeigename")]
    pub anzeigename: Option<String>,
    #[serde(rename = "lastActive", alias = "zuletzt")]
    pub zuletzt: String,
    /// Kennung der quiver-Gruppe, falls es sie gibt.
    #[serde(rename = "group", alias = "gruppe", default)]
    pub gruppe: Option<String>,
    /// Vom Admin gelöscht: bleibt gelöscht, bis er sie wieder aufnimmt.
    #[serde(rename = "deleted", alias = "geloescht", default)]
    pub geloescht: bool,
    /// Anzeigename aus Entra (Aufgabe 30); nur Anzeige, nie der Schlüssel.
    #[serde(rename = "entraName", alias = "name_entra", default)]
    pub name_entra: Option<String>,
    /// Wann der Name aus Entra geholt wurde (RFC 3339).
    #[serde(rename = "entraNameAt", alias = "name_entra_am", default)]
    pub name_entra_am: Option<String>,
}

/// Rumpf für `PUT /admin/entra-gruppen/{id}` (Aufgabe 23).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct EntraGruppeAendern {
    /// Neuer Titel der quiver-Gruppe (nur wenn es sie gibt).
    #[serde(rename = "displayName", alias = "anzeigename", default)]
    pub anzeigename: Option<String>,
    /// Eine gelöschte Gruppe wieder aufnehmen (neu anlegen, ohne Sätze).
    #[serde(rename = "adopt", alias = "aufnehmen", default)]
    pub aufnehmen: bool,
}

/// Stand des Entra-Ausweises (Aufgabe 23): Geheimnis, Zertifikat oder keins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntraAusweis {
    /// `none`, `secret` oder `certificate`.
    #[serde(rename = "kind", alias = "art")]
    pub art: String,
    /// RFC 3339; nur bei einem Zertifikat.
    #[serde(
        rename = "expiresAt",
        alias = "ablauf",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub ablauf: Option<String>,
    /// Negative Zahl, wenn das Zertifikat schon abgelaufen ist.
    #[serde(
        rename = "daysLeft",
        alias = "tage_uebrig",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub tage_uebrig: Option<i64>,
    /// Ab 30 Tagen vor dem Ablauf `true`.
    #[serde(rename = "warning", alias = "warnung")]
    pub warnung: bool,
    #[serde(
        rename = "fingerprint",
        alias = "fingerabdruck",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub fingerabdruck: Option<String>,
    /// Fertiger Warntext für die Verwaltung.
    #[serde(
        rename = "hint",
        alias = "hinweis",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub hinweis: Option<String>,
}

/// `POST /auth/geraet/tausch`: Code plus PKCE-Verifier gegen ein Geräte-Token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeraeteTausch {
    pub code: String,
    pub verifier: String,
    /// Dasselbe Gerät weiterführen, wenn es keinem oder demselben Benutzer gehört.
    #[serde(rename = "previousToken", alias = "altes_token", default)]
    pub altes_token: Option<String>,
}

/// `GET /anmeldearten`: welche Wege bietet dieser Server?
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anmeldearten {
    /// Entra ist eingerichtet (Browser-Anmeldung).
    pub entra: bool,
    /// Ein Root-Benutzer ist gesetzt (E-Mail und Passwort).
    pub root: bool,
    /// Das Gerät kann eine Anmeldung anfragen, die ein Admin bestätigt
    /// (Aufgabe 40). Nur ohne Entra; ein älterer Server kennt das Feld nicht
    /// und meldet damit `false`.
    #[serde(default)]
    pub approval: bool,
}

// ------------------------------------------------- Geräteanmeldung (Aufgabe 40)
//
// Der umgekehrte Weg zum Einmal-Code, ähnlich RFC 8628: das Gerät fragt eine
// Anmeldung an, zeigt einen kurzen Code an, ein Admin bestätigt sie mit den
// Gruppen. Es gibt diesen Weg **nur ohne Entra** – mit Entra antworten die
// Wege 404.

/// `POST /api/v2/device/approval-requests`: was das Gerät über sich sagt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRequest {
    /// Anzeigename des Geräts (Rechnername).
    #[serde(rename = "deviceName")]
    pub device_name: String,
    /// `windows`, `macos` oder `linux`.
    pub system: String,
    /// `x64` oder `arm64`.
    pub arch: String,
    /// Die Fassung des Clients, nur zur Anzeige in der Verwaltung.
    #[serde(rename = "clientVersion")]
    pub client_version: String,
}

/// Antwort auf die Anfrage: der kurze Code zum Vorlesen und das geheime
/// Token zum Abfragen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRequestCreated {
    /// Kurz und abtippbar, z. B. `K7QM-3XPA`. Kein Geheimnis.
    #[serde(rename = "userCode")]
    pub user_code: String,
    /// Geheim; der Server speichert nur seinen Hash.
    #[serde(rename = "pollToken")]
    pub poll_token: String,
    /// So lange gilt die Anfrage (Sekunden).
    #[serde(rename = "expiresIn")]
    pub expires_in: u64,
    /// Mindestabstand zwischen zwei Abfragen (Sekunden).
    pub interval: u64,
}

/// `POST /api/v2/device/approval-requests/poll`: das Geheimnis aus der Anfrage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalPoll {
    #[serde(rename = "pollToken")]
    pub poll_token: String,
}

/// Der Stand einer Anfrage. Getaggt über `status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum ApprovalPollAnswer {
    /// Der Admin hat noch nicht entschieden.
    Pending,
    /// Zu schnell gefragt; `retryAfter` Sekunden warten.
    SlowDown {
        #[serde(rename = "retryAfter")]
        retry_after: u64,
    },
    /// Bestätigt: das Geräte-Token, genau einmal.
    Approved {
        #[serde(flatten)]
        anmeldung: AnmeldenAntwort,
    },
    /// Der Admin hat abgelehnt.
    Denied,
    /// Abgelaufen, unbekannt oder schon verbraucht.
    Expired,
}

/// Eine offene Geräteanmeldung, wie sie die Verwaltung sieht.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalRequestInfo {
    /// Kennung der Anfrage (für Bestätigen und Ablehnen).
    pub id: String,
    /// Der kurze Code zum Vergleichen; kein Geheimnis.
    #[serde(rename = "userCode")]
    pub user_code: String,
    #[serde(rename = "deviceName")]
    pub device_name: String,
    pub system: String,
    pub arch: String,
    #[serde(rename = "clientVersion")]
    pub client_version: String,
    /// Die Adresse des Aufrufers (`X-Forwarded-For` nur von vertrauten Proxies).
    pub ip: String,
    /// RFC 3339.
    #[serde(rename = "createdAt")]
    pub created_at: String,
    /// RFC 3339.
    #[serde(rename = "expiresAt")]
    pub expires_at: String,
    /// `pending`, `approved`, `denied` oder `delivered`.
    pub status: String,
}

/// `POST …/approve`: die Gruppen, in die das Gerät kommt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalDecision {
    #[serde(rename = "groups", default)]
    pub groups: Vec<GruppeId>,
}

// ---------------------------------------------------------------- Updates

/// `GET /api/v1/geraet/updates`: was der Server über die Veröffentlichung
/// weiß. **Kein Paket, keine Adresse zum Laden** – der Client lädt nichts; er
/// zeigt nur an (Aufgabe 34).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateAngebot {
    /// Die Version, die das Gerät gemeldet hat (oder aus der Abfrage).
    #[serde(rename = "currentVersion", alias = "aktuelle_version")]
    pub aktuelle_version: String,
    /// Die neueste veröffentlichte Version; `None`, solange der Server nichts
    /// erfahren hat.
    #[serde(rename = "latestVersion", alias = "neueste_version", default)]
    pub neueste_version: Option<String>,
    /// Die Seite mit den Änderungen, falls die Veröffentlichung eine nennt.
    #[serde(
        rename = "changes",
        alias = "aenderungen",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub aenderungen: Option<String>,
    /// Die Pakete, die es für das gemeldete System gibt (Aufgabe 39). Leer
    /// heißt: nichts zum Tauschen (älterer Server, keine Prüfsumme, anderes
    /// System) – dann bleibt es beim Hinweis.
    #[serde(rename = "packages", alias = "pakete", default)]
    pub pakete: Vec<UpdatePaket>,
}

/// Ein Paket dieser Veröffentlichung für das System des Geräts (Aufgabe 39).
///
/// Der Client wählt die Art, die zu seiner Installation passt, lädt sie über
/// [`crate::PRAEFIX`]`/geraet/updates/paket/{name}` und prüft Größe und
/// SHA-256 **vor** jedem Schritt. Ohne Prüfsumme gibt es kein Paket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdatePaket {
    /// Der Dateiname im Release (`quiver-0.5.0-linux-x86_64.tar.gz`).
    pub name: String,
    /// Größe in Bytes.
    #[serde(rename = "size", alias = "groesse")]
    pub groesse: u64,
    /// SHA-256 über die Datei, klein und hexadezimal.
    pub sha256: String,
    /// `zip`, `msi`, `dmg`, `pkg`, `appimage`, `tar.gz`, `deb`, `rpm`.
    #[serde(rename = "kind", alias = "art")]
    pub art: String,
}

/// Ein Gerät, dessen Client älter ist als die neueste Veröffentlichung.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VeralteterClient {
    #[serde(rename = "device", alias = "geraet")]
    pub geraet: GeraetId,
    /// Der Anzeigename des Geräts (aus seiner Meldung).
    pub name: String,
    /// Die Version, die es zuletzt gemeldet hat.
    pub version: String,
}

/// `GET /api/v1/admin/updates`: Stand der Abfrage und was daraus folgt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateStand {
    /// Die laufende Server-Version.
    #[serde(rename = "serverVersion", alias = "server_version")]
    pub server_version: String,
    /// Ist die Abfrage der Veröffentlichungen eingeschaltet (`QUIVER_UPDATES`)?
    #[serde(rename = "polling", alias = "abfrage_an")]
    pub abfrage_an: bool,
    /// RFC 3339; `None`, wenn noch nie gefragt wurde.
    #[serde(rename = "lastChecked", alias = "zuletzt_geprueft", default)]
    pub zuletzt_geprueft: Option<String>,
    /// Die neueste veröffentlichte Version; `None`, solange nichts vorliegt.
    #[serde(rename = "latestVersion", alias = "neueste_version", default)]
    pub neueste_version: Option<String>,
    #[serde(
        rename = "changes",
        alias = "aenderungen",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub aenderungen: Option<String>,
    /// Ist der **Server** älter als die neueste Veröffentlichung? Er tauscht
    /// sich nicht selbst aus; der Hinweis sagt, dass er neu aufgesetzt wird.
    #[serde(rename = "serverOutdated", alias = "server_veraltet")]
    pub server_veraltet: bool,
    /// Geräte, deren Client älter ist (höchstens [`VERALTETE_MAX`] Stück).
    #[serde(rename = "outdatedClients", alias = "veraltete_clients", default)]
    pub veraltete_clients: Vec<VeralteterClient>,
    #[serde(
        rename = "error",
        alias = "fehler",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub fehler: Option<String>,
}

/// So viele veraltete Geräte nennt die Verwaltung höchstens.
pub const VERALTETE_MAX: usize = 50;

// ----------------------------------- Anonyme Nutzungsstatistik (Aufgabe 41)
//
// Der Client zählt je Tag, Eintrag, Werkzeug und Agent und schickt dem Server
// **Summen**; der Server addiert sie und wirft den einzelnen Bericht weg. Was
// hier steht, ist alles, was übertragen wird – es gibt keine Geräte-, Benutzer-,
// Host- oder Sitzungskennung, keine Argumente, keine Antworten und keine
// Fehlertexte.
//
// Die Dauer ist in **Klassen** eingeteilt: ein Median oder ein Perzentil lässt
// sich nicht addieren, eine Klassenzahl schon.

/// Die Dauerklassen in Millisekunden: `< 100 ms`, `< 1 s`, `< 5 s`, `< 30 s`,
/// `≥ 30 s`. Der Index einer Messung ist ihr Platz in [`NutzungZeile::duration`].
pub const NUTZUNG_DAUER_GRENZEN: [u64; 4] = [100, 1_000, 5_000, 30_000];
/// So viele Dauerklassen gibt es (eine mehr als Grenzen).
pub const NUTZUNG_DAUER_KLASSEN: usize = NUTZUNG_DAUER_GRENZEN.len() + 1;
/// So viele Zeilen nimmt ein Bericht höchstens.
pub const NUTZUNG_ZEILEN_MAX: usize = 2_000;
/// So groß darf der Rumpf eines Berichts höchstens sein.
pub const NUTZUNG_RUMPF_BYTES: usize = 256 * 1024;
/// So alt darf der Tag eines Berichts höchstens sein (abgeschlossene Tage).
pub const NUTZUNG_TAGE_MAX: i64 = 7;
/// So lang darf ein Werkzeugname sein.
pub const NUTZUNG_TOOL_MAX: usize = 128;
/// So lang darf eine Eintragskennung sein (wie [`quiver_domain::EintragId`]).
pub const NUTZUNG_EINTRAG_MAX: usize = 80;
/// Unter diesem Eintrag zählen die eingebauten Werkzeuge (`quiver__…`) mit.
/// Er steht nicht in der Bibliothek; der Server nimmt ihn trotzdem an.
pub const NUTZUNG_EINGEBAUT: &str = "quiver";

/// In welche Dauerklasse eine Messung fällt (0 … [`NUTZUNG_DAUER_KLASSEN`]−1).
pub fn dauer_klasse(millisekunden: u64) -> usize {
    NUTZUNG_DAUER_GRENZEN
        .iter()
        .filter(|grenze| millisekunden >= **grenze)
        .count()
}

/// Der Agent hinter einem Aufruf – eine **feste Aufzählung**, nie freier Text.
///
/// Die Zuordnung aus `clientInfo` des MCP-Clients steht im Client an einer
/// Stelle; alles, was dort nicht erkannt wird, ist [`AgentArt::Other`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AgentArt {
    #[serde(rename = "claude-code")]
    ClaudeCode,
    #[serde(rename = "claude-desktop")]
    ClaudeDesktop,
    #[serde(rename = "codex")]
    Codex,
    #[serde(rename = "pi")]
    Pi,
    #[serde(rename = "cursor")]
    Cursor,
    #[serde(rename = "vscode")]
    VsCode,
    #[serde(rename = "other")]
    Other,
}

impl AgentArt {
    /// Alle Arten in der Reihenfolge der Aufzählung.
    pub const ALLE: [AgentArt; 7] = [
        AgentArt::ClaudeCode,
        AgentArt::ClaudeDesktop,
        AgentArt::Codex,
        AgentArt::Pi,
        AgentArt::Cursor,
        AgentArt::VsCode,
        AgentArt::Other,
    ];

    /// Der Name im Vertrag (und in der Datenbank).
    pub fn als_str(self) -> &'static str {
        match self {
            AgentArt::ClaudeCode => "claude-code",
            AgentArt::ClaudeDesktop => "claude-desktop",
            AgentArt::Codex => "codex",
            AgentArt::Pi => "pi",
            AgentArt::Cursor => "cursor",
            AgentArt::VsCode => "vscode",
            AgentArt::Other => "other",
        }
    }

    /// Der Name zurück in die Aufzählung; was hier nicht steht, ist `other`.
    /// So bleibt ein alter oder fremder Wert lesbar, statt zu scheitern.
    pub fn aus_str(text: &str) -> AgentArt {
        AgentArt::ALLE
            .into_iter()
            .find(|art| art.als_str() == text)
            .unwrap_or(AgentArt::Other)
    }
}

/// Eine Zeile eines Berichts: ein Werkzeug eines Eintrags an einem Tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NutzungZeile {
    /// Kennung des Eintrags (`abap`) oder `quiver` für die eingebauten Tools.
    #[serde(rename = "entry", alias = "eintrag")]
    pub eintrag: String,
    /// Der Werkzeugname ohne das Präfix des Eintrags (`[a-z0-9_]{1,128}`).
    pub tool: String,
    pub agent: AgentArt,
    /// Wie oft aufgerufen.
    pub calls: u64,
    /// Wie oft dabei ein Fehler herauskam.
    pub errors: u64,
    /// Anzahl je Dauerklasse (siehe [`NUTZUNG_DAUER_GRENZEN`]); die Summe ist
    /// `calls`.
    pub duration: [u64; NUTZUNG_DAUER_KLASSEN],
}

/// `POST /geraet/nutzung`: die anonymen Tageszähler eines abgeschlossenen Tages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NutzungBericht {
    /// Zufällige Kennung des Berichts – **nur** für die Idempotenz, ohne Bezug
    /// zum Gerät. Ein erneuter Versand trägt dieselbe Kennung.
    #[serde(rename = "reportId", alias = "bericht_id")]
    pub bericht_id: String,
    /// Der Tag in UTC (`2026-12-06`), abgeschlossen und höchstens
    /// [`NUTZUNG_TAGE_MAX`] Tage alt.
    pub day: String,
    #[serde(rename = "rows", alias = "zeilen", default)]
    pub zeilen: Vec<NutzungZeile>,
}

impl NutzungBericht {
    /// Prüfen, ob der Bericht dem Vertrag entspricht. `heute` ist der UTC-Tag
    /// des Servers; `Err` trägt den Text für die Antwort (400).
    ///
    /// Geprüft wird jede Grenze **einzeln** und mit einem eigenen Text: der
    /// Client soll aus der Antwort sehen, was nicht passt.
    pub fn pruefen(&self, heute: &str) -> Result<(), String> {
        if !bericht_id_gueltig(&self.bericht_id) {
            return Err(String::from(
                "reportId muss eine zufällige Kennung aus Ziffern, a–f und Minuszeichen sein \
                 (8 bis 64 Zeichen, z. B. eine UUID v4)",
            ));
        }
        let Some(tag) = tag_als_zahl(&self.day) else {
            return Err(format!(
                "day ist kein Datum der Form JJJJ-MM-TT: {:?}",
                self.day
            ));
        };
        let Some(heute) = tag_als_zahl(heute) else {
            // Kein Fehler des Clients: der Server kennt seinen eigenen Tag nicht.
            return Err(String::from("der Server kann den Tag nicht bestimmen"));
        };
        if tag > heute {
            return Err(String::from("day liegt in der Zukunft"));
        }
        if heute - tag > NUTZUNG_TAGE_MAX {
            return Err(format!(
                "day ist älter als {NUTZUNG_TAGE_MAX} Tage; ältere Tage werden nicht mehr \
                 angenommen"
            ));
        }
        if self.zeilen.len() > NUTZUNG_ZEILEN_MAX {
            return Err(format!(
                "zu viele Zeilen ({} , höchstens {NUTZUNG_ZEILEN_MAX})",
                self.zeilen.len()
            ));
        }
        for zeile in &self.zeilen {
            zeile.pruefen()?;
        }
        Ok(())
    }
}

impl NutzungZeile {
    /// Prüfen, ob die Zeile dem Vertrag entspricht (Text für die Antwort).
    pub fn pruefen(&self) -> Result<(), String> {
        if self.eintrag.trim().is_empty() || self.eintrag.chars().count() > NUTZUNG_EINTRAG_MAX {
            return Err(format!(
                "entry muss 1 bis {NUTZUNG_EINTRAG_MAX} Zeichen haben"
            ));
        }
        if self.eintrag.chars().any(char::is_control) {
            return Err(String::from("entry enthält Steuerzeichen"));
        }
        if !tool_name_gueltig(&self.tool) {
            return Err(format!(
                "tool {:?} passt nicht zum Muster [a-z0-9_]{{1,{NUTZUNG_TOOL_MAX}}}",
                self.tool
            ));
        }
        if self.errors > self.calls {
            return Err(format!(
                "errors ({}) ist größer als calls ({}) bei {}/{}",
                self.errors, self.calls, self.eintrag, self.tool
            ));
        }
        let summe: u64 = self.duration.iter().sum();
        if summe != self.calls {
            return Err(format!(
                "die Summe der Dauerklassen ({summe}) ist nicht calls ({}) bei {}/{}",
                self.calls, self.eintrag, self.tool
            ));
        }
        Ok(())
    }
}

/// Ist das ein Werkzeugname nach dem Vertrag (`[a-z0-9_]{1,128}`)?
pub fn tool_name_gueltig(name: &str) -> bool {
    let mut zeichen = name.chars();
    let erstes = zeichen.next();
    let laenge = name.chars().count();
    (1..=NUTZUNG_TOOL_MAX).contains(&laenge)
        && erstes.is_some_and(|erstes| {
            erstes.is_ascii_lowercase() || erstes.is_ascii_digit() || erstes == '_'
        })
        && name.chars().all(|zeichen| {
            zeichen.is_ascii_lowercase() || zeichen.is_ascii_digit() || zeichen == '_'
        })
}

/// Sieht die Kennung eines Berichts nach einer zufälligen Kennung aus?
///
/// Geprüft wird nur die Form (klein, hexadezimal, Minuszeichen), nicht die
/// Fassung der UUID: was der Client erzeugt, ist seine Sache – der Server
/// braucht die Kennung nur, um denselben Bericht nicht zweimal zu zählen.
fn bericht_id_gueltig(text: &str) -> bool {
    (8..=64).contains(&text.chars().count())
        && text.chars().all(|zeichen| {
            zeichen.is_ascii_digit() || ('a'..='f').contains(&zeichen) || zeichen == '-'
        })
}

/// `GET /admin/nutzung?from=…&to=…`: was die Verwaltung sieht – Summen über
/// einen Zeitraum, nie ein einzelner Bericht.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NutzungStand {
    /// Erster Tag des Zeitraums (`JJJJ-MM-TT`), wie gefragt.
    #[serde(alias = "anfang")]
    pub start: String,
    /// Letzter Tag des Zeitraums, wie gefragt.
    #[serde(alias = "ende")]
    pub end: String,
    /// Je Eintrag und Werkzeug eine Zeile (Aufrufe absteigend).
    #[serde(alias = "eintraege")]
    pub entries: Vec<NutzungEintragStand>,
    /// Aufrufe je Agent.
    #[serde(alias = "agenten")]
    pub agents: Vec<NutzungAgentStand>,
    /// Einträge der Bibliothek ohne einen Aufruf im Zeitraum.
    #[serde(alias = "ungenutzt")]
    pub unused: Vec<String>,
}

/// Ein Eintrag-Werkzeug-Paar über den ganzen Zeitraum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NutzungEintragStand {
    #[serde(alias = "eintrag")]
    pub entry: String,
    pub tool: String,
    pub calls: u64,
    pub errors: u64,
    pub duration: [u64; NUTZUNG_DAUER_KLASSEN],
    /// Der Verlauf je Tag (nur Tage mit Aufrufen).
    #[serde(alias = "tage")]
    pub days: Vec<NutzungTag>,
}

/// Ein Tag im Verlauf einer Zeile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NutzungTag {
    pub day: String,
    pub calls: u64,
    pub errors: u64,
}

/// Aufrufe eines Agenten im Zeitraum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NutzungAgentStand {
    pub agent: AgentArt,
    pub calls: u64,
}

// ------------------------------------------------------------ Tag und Datum
//
// Ein Datum in UTC, ohne zusätzliche Kiste: der Vertrag braucht „welcher Tag
// ist das“ und „wie alt ist dieser Tag“. Beides rechnet nach Howard Hinnant.

/// Der Tag zu einem Zeitpunkt (Sekunden seit 1970) als `JJJJ-MM-TT`.
pub fn tag_aus_sekunden(sekunden: i64) -> String {
    tag_aus_tagen(sekunden.div_euclid(86_400))
}

/// Der heutige Tag in UTC.
pub fn tag_heute() -> String {
    let sekunden = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|dauer| i64::try_from(dauer.as_secs()).unwrap_or(i64::MAX))
        .unwrap_or(0);
    tag_aus_sekunden(sekunden)
}

/// Tage seit dem 1. Januar 1970 zu einem Datum `JJJJ-MM-TT`; `None`, wenn der
/// Text kein gültiges Datum ist (auch `2026-02-31`).
pub fn tag_als_zahl(tag: &str) -> Option<i64> {
    let mut teile = tag.split('-');
    let jahr: i64 = teile.next()?.parse().ok()?;
    let monat: u32 = teile.next()?.parse().ok()?;
    let tag_im_monat: u32 = teile.next()?.parse().ok()?;
    if teile.next().is_some() || !(1..=12).contains(&monat) || !(1..=31).contains(&tag_im_monat) {
        return None;
    }
    let tage = tage_aus_zivil(jahr, monat, tag_im_monat);
    // Der Rückweg ist die Prüfung: den 31. Februar gibt es nicht.
    (tag_aus_tagen(tage) == tag).then_some(tage)
}

/// Das Datum zu Tagen seit 1970 als `JJJJ-MM-TT`.
pub fn tag_aus_tagen(tage: i64) -> String {
    let tage = tage + 719_468;
    let ara = tage.div_euclid(146_097);
    let jahr_des_ara = tage - ara * 146_097;
    let jahr = (jahr_des_ara - jahr_des_ara / 1_460 + jahr_des_ara / 36_524
        - jahr_des_ara / 146_096)
        / 365;
    let jahr_des_ara = jahr_des_ara - (365 * jahr + jahr / 4 - jahr / 100);
    let monat_im_jahr = (5 * jahr_des_ara + 2) / 153;
    let tag = jahr_des_ara - (153 * monat_im_jahr + 2) / 5 + 1;
    let monat = if monat_im_jahr < 10 {
        monat_im_jahr + 3
    } else {
        monat_im_jahr - 9
    };
    let jahr = jahr + ara * 400 + i64::from(monat <= 2);
    format!("{jahr:04}-{monat:02}-{tag:02}")
}

/// Tage seit 1970 zu einem Datum (Gegenrichtung von [`tag_aus_tagen`]).
fn tage_aus_zivil(jahr: i64, monat: u32, tag: u32) -> i64 {
    let jahr = jahr - i64::from(monat <= 2);
    let ara = jahr.div_euclid(400);
    let jahr_des_ara = jahr - ara * 400;
    let monat_im_jahr = (i64::from(monat) + 9) % 12;
    let tag_im_jahr = (153 * monat_im_jahr + 2) / 5 + i64::from(tag) - 1;
    let tag_des_ara = jahr_des_ara * 365 + jahr_des_ara / 4 - jahr_des_ara / 100 + tag_im_jahr;
    ara * 146_097 + tag_des_ara - 719_468
}

/// Fehlerantwort.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fehler {
    #[serde(rename = "error", alias = "fehler")]
    pub fehler: String,
    /// Nur bei Geräte-Antworten gesetzt; ältere Clients ignorieren das Feld.
    #[serde(
        rename = "reason",
        alias = "grund",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub grund: Option<AnmeldeGrund>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zustand_json_form() {
        let z = EintragZustand::Laeuft { tools: 3 };
        assert_eq!(
            serde_json::to_string(&z).unwrap(),
            r#"{"state":"running","tools":3}"#
        );
        assert_eq!(
            serde_json::to_string(&EintragZustand::AmGeraetAus).unwrap(),
            r#"{"state":"disabled-on-device"}"#
        );
        let z: EintragZustand =
            serde_json::from_str(r#"{"state":"waiting-for-values","fields":["pfad"]}"#).unwrap();
        assert_eq!(
            z,
            EintragZustand::WartetAufWerte {
                felder: vec!["pfad".into()]
            }
        );
    }

    /// Jede Variante wird in beiden Schreibweisen gelesen: englisch (neu) und
    /// deutsch (alte Clients, alte Datenbanken).
    #[test]
    fn jeder_zustand_liest_beide_schreibweisen() {
        let alle = [
            (
                EintragZustand::Laeuft { tools: 3 },
                r#"{"state":"running","tools":3}"#,
                r#"{"zustand":"laeuft","tools":3}"#,
            ),
            (
                EintragZustand::WartetAufWerte {
                    felder: vec!["pfad".into()],
                },
                r#"{"state":"waiting-for-values","fields":["pfad"]}"#,
                r#"{"zustand":"wartet-auf-werte","felder":["pfad"]}"#,
            ),
            (
                EintragZustand::Startet,
                r#"{"state":"starting"}"#,
                r#"{"zustand":"startet"}"#,
            ),
            (
                EintragZustand::WirdGeladen,
                r#"{"state":"downloading"}"#,
                r#"{"zustand":"wird-geladen"}"#,
            ),
            (
                EintragZustand::Aktualisiert,
                r#"{"state":"updating"}"#,
                r#"{"zustand":"aktualisiert"}"#,
            ),
            (
                EintragZustand::AmGeraetAus,
                r#"{"state":"disabled-on-device"}"#,
                r#"{"zustand":"am-geraet-aus"}"#,
            ),
            (
                EintragZustand::Fehler {
                    text: "kaputt".into(),
                },
                r#"{"state":"error","text":"kaputt"}"#,
                r#"{"zustand":"fehler","text":"kaputt"}"#,
            ),
        ];
        for (erwartet, englisch, deutsch) in alle {
            assert_eq!(
                serde_json::from_str::<EintragZustand>(englisch).unwrap(),
                erwartet,
                "{englisch}"
            );
            assert_eq!(
                serde_json::from_str::<EintragZustand>(deutsch).unwrap(),
                erwartet,
                "{deutsch}"
            );
        }
    }

    /// Aufgabe 23: Ein alter `EntraGruppe`-Eintrag ohne die neuen Felder wird
    /// weiter gelesen (beide Seiten sind verträglich).
    #[test]
    fn entra_gruppe_ohne_neue_felder_wird_gelesen() {
        let alt: EntraGruppe = serde_json::from_str(
            r#"{"id":"id-1","displayName":null,"lastActive":"2026-11-24T00:00:00Z"}"#,
        )
        .expect("alter Eintrag");
        assert_eq!(alt.id, "id-1");
        assert!(alt.gruppe.is_none());
        assert!(!alt.geloescht);
        assert!(alt.name_entra.is_none());
        assert!(alt.name_entra_am.is_none());

        // Die alte deutsche Schreibweise wird ebenso gelesen.
        let alt: EntraGruppe = serde_json::from_str(
            r#"{"id":"id-1","anzeigename":null,"zuletzt":"2026-11-24T00:00:00Z"}"#,
        )
        .expect("alter Eintrag, deutsche Namen");
        assert_eq!(alt.id, "id-1");

        let stand = EntraAusweis {
            art: String::from("certificate"),
            ablauf: Some(String::from("2026-12-24T00:00:00Z")),
            tage_uebrig: Some(30),
            warnung: true,
            fingerabdruck: Some(String::from("AA:BB")),
            hinweis: Some(String::from("Bitte erneuern")),
        };
        let json = serde_json::to_string(&stand).expect("JSON");
        assert!(json.contains(r#""kind":"certificate""#), "{json}");
        assert!(json.contains(r#""daysLeft":30"#), "{json}");
    }

    /// Ein Wert, den diese Fassung nicht kennt, wird **nicht** abgelehnt: die
    /// andere Seite ist neuer und darf melden, was sie will (Aufgabe 19).
    #[test]
    fn ein_fremder_zustand_ist_neutral() {
        for fremd in [
            r#"{"state":"disabled-on-device"}"#,
            r#"{"state":"erfunden","was":1}"#,
            r#"{"zustand":"am-geraet-aus"}"#,
            r#"{"zustand":"ausser-betrieb"}"#,
        ] {
            let z: EintragZustand = serde_json::from_str(fremd).expect("wird gelesen");
            assert!(
                matches!(z, EintragZustand::AmGeraetAus | EintragZustand::Unbekannt),
                "{fremd} → {z:?}"
            );
        }
        // Eine Meldung mit fremdem Zustand lässt sich lesen (der Vertrag).
        let meldung: Meldung = serde_json::from_str(
            r#"{"revision":"r1","clientVersion":"0.1.0","entries":[["echo",{"state":"von-morgen"}]]}"#,
        )
        .expect("Meldung wird gelesen");
        assert_eq!(meldung.eintraege[0].1, EintragZustand::Unbekannt);
        // Und die alte deutsche Form derselben Meldung.
        let meldung: Meldung = serde_json::from_str(
            r#"{"revision":"r1","client_version":"0.1.0","eintraege":[["echo",{"zustand":"von-morgen"}]]}"#,
        )
        .expect("alte Meldung wird gelesen");
        assert_eq!(meldung.eintraege[0].1, EintragZustand::Unbekannt);
    }

    // ------------------------------------------- Nutzungsstatistik (41)

    /// Ein Bericht, wie ihn der Client schickt.
    fn bericht() -> NutzungBericht {
        NutzungBericht {
            bericht_id: String::from("9f8c1b2e-4a5d-4c3b-8e7f-0a1b2c3d4e5f"),
            day: String::from("2026-12-06"),
            zeilen: vec![
                NutzungZeile {
                    eintrag: String::from("abap"),
                    tool: String::from("abap_read"),
                    agent: AgentArt::ClaudeCode,
                    calls: 12,
                    errors: 1,
                    duration: [3, 6, 2, 1, 0],
                },
                NutzungZeile {
                    eintrag: String::from("quiver"),
                    tool: String::from("protokoll"),
                    agent: AgentArt::Pi,
                    calls: 2,
                    errors: 0,
                    duration: [2, 0, 0, 0, 0],
                },
            ],
        }
    }

    /// Serde hin und zurück: englische Schlüssel, echte Wahrheitswerte, die
    /// Dauer als Liste von Zahlen.
    #[test]
    fn nutzungsbericht_geht_rund() {
        let text = serde_json::to_string(&bericht()).expect("JSON");
        assert!(text.contains(r#""reportId":"9f8c1b2e"#), "{text}");
        assert!(text.contains(r#""day":"2026-12-06""#), "{text}");
        assert!(text.contains(r#""rows":["#), "{text}");
        assert!(text.contains(r#""agent":"claude-code""#), "{text}");
        assert!(text.contains(r#""duration":[3,6,2,1,0]"#), "{text}");
        let zurueck: NutzungBericht = serde_json::from_str(&text).expect("gelesen");
        assert_eq!(zurueck, bericht());

        // Die deutsche Schreibweise wird ebenso gelesen.
        let alt: NutzungBericht = serde_json::from_str(
            r#"{"bericht_id":"9f8c1b2e-4a5d","day":"2026-12-06","zeilen":[{
                "eintrag":"abap","tool":"abap_read","agent":"codex",
                "calls":1,"errors":0,"duration":[1,0,0,0,0]}]}"#,
        )
        .expect("alte Namen");
        assert_eq!(alt.zeilen[0].eintrag, "abap");
        assert_eq!(alt.zeilen[0].agent, AgentArt::Codex);
    }

    /// Die Aufzählung der Agenten ist fest und in beiden Richtungen gleich.
    #[test]
    fn die_agenten_sind_eine_feste_aufzaehlung() {
        for art in AgentArt::ALLE {
            assert_eq!(AgentArt::aus_str(art.als_str()), art);
            let json = serde_json::to_string(&art).expect("JSON");
            assert_eq!(json, format!("\"{}\"", art.als_str()));
        }
        // Freier Text kommt nicht durch: der Rumpf ist dann kein Vertrag.
        assert!(serde_json::from_str::<AgentArt>(r#""mein-agent""#).is_err());
        // Ein alter Wert in der Datenbank wird zu `other`, nicht zum Fehler.
        assert_eq!(AgentArt::aus_str("erfunden"), AgentArt::Other);
    }

    /// Die Dauerklassen sind additiv und decken jede Dauer ab.
    #[test]
    fn dauerklassen_sind_additiv() {
        assert_eq!(dauer_klasse(0), 0);
        assert_eq!(dauer_klasse(99), 0);
        assert_eq!(dauer_klasse(100), 1);
        assert_eq!(dauer_klasse(999), 1);
        assert_eq!(dauer_klasse(1_000), 2);
        assert_eq!(dauer_klasse(4_999), 2);
        assert_eq!(dauer_klasse(5_000), 3);
        assert_eq!(dauer_klasse(29_999), 3);
        assert_eq!(dauer_klasse(30_000), 4);
        assert_eq!(dauer_klasse(u64::MAX), NUTZUNG_DAUER_KLASSEN - 1);
    }

    /// Ein guter Bericht wird angenommen – und ein Tag in der Zukunft nicht.
    #[test]
    fn ein_bericht_fuer_heute_und_gestern_ist_gueltig() {
        assert_eq!(bericht().pruefen("2026-12-06"), Ok(()));
        assert_eq!(bericht().pruefen("2026-12-07"), Ok(()));
        let fehler = bericht().pruefen("2026-12-05").expect_err("Zukunft");
        assert!(fehler.contains("Zukunft"), "{fehler}");
    }

    /// Jede Ablehnung einzeln: Tag zu alt, zu viele Zeilen, Werkzeugname,
    /// Fehler über Aufrufen, Dauer passt nicht zu den Aufrufen.
    #[test]
    fn jede_ablehnung_hat_ihren_grund() {
        // Tag älter als sieben Tage.
        let fehler = bericht()
            .pruefen(&tag_aus_tagen(tag_als_zahl("2026-12-06").unwrap() + 8))
            .expect_err("zu alt");
        assert!(fehler.contains("älter als"), "{fehler}");
        // Genau sieben Tage ist noch erlaubt.
        assert!(bericht()
            .pruefen(&tag_aus_tagen(tag_als_zahl("2026-12-06").unwrap() + 7))
            .is_ok());

        // Kein Datum.
        let mut kaputt = bericht();
        kaputt.day = String::from("06.12.2026");
        assert!(kaputt
            .pruefen("2026-12-06")
            .expect_err("kein Datum")
            .contains("day"));
        let mut kaputt = bericht();
        kaputt.day = String::from("2026-02-31");
        assert!(
            kaputt.pruefen("2026-03-01").is_err(),
            "den 31.2. gibt es nicht"
        );

        // Zu viele Zeilen.
        let mut zu_viele = bericht();
        zu_viele.zeilen = vec![zu_viele.zeilen[0].clone(); NUTZUNG_ZEILEN_MAX + 1];
        let fehler = zu_viele.pruefen("2026-12-06").expect_err("zu viele");
        assert!(fehler.contains("zu viele Zeilen"), "{fehler}");

        // Werkzeugname außerhalb des Musters.
        for falsch in ["Abap_Read", "abap-read", "mit leer", ""] {
            let mut kaputt = bericht();
            kaputt.zeilen[0].tool = String::from(falsch);
            let fehler = kaputt.pruefen("2026-12-06").expect_err("Muster");
            assert!(fehler.contains("tool"), "{falsch} → {fehler}");
        }
        let mut zu_lang = bericht();
        zu_lang.zeilen[0].tool = "a".repeat(NUTZUNG_TOOL_MAX + 1);
        assert!(zu_lang.pruefen("2026-12-06").is_err());

        // Mehr Fehler als Aufrufe.
        let mut kaputt = bericht();
        kaputt.zeilen[0].errors = kaputt.zeilen[0].calls + 1;
        let fehler = kaputt.pruefen("2026-12-06").expect_err("errors");
        assert!(fehler.contains("errors"), "{fehler}");

        // Die Dauerklassen ergeben nicht die Aufrufe.
        let mut kaputt = bericht();
        kaputt.zeilen[0].duration = [1, 1, 1, 1, 1];
        let fehler = kaputt.pruefen("2026-12-06").expect_err("Dauer");
        assert!(fehler.contains("Dauerklassen"), "{fehler}");

        // Eine leere Eintragskennung.
        let mut kaputt = bericht();
        kaputt.zeilen[0].eintrag = String::new();
        assert!(kaputt.pruefen("2026-12-06").is_err());

        // Eine Kennung, die keine ist.
        for falsch in [
            "",
            "kurz",
            "GROSSBUCHSTABEN",
            "9f8c1b2e-4a5d-4c3b-8e7f-0a1b2c3d4e5f-x",
        ] {
            let mut kaputt = bericht();
            kaputt.bericht_id = String::from(falsch);
            let fehler = kaputt.pruefen("2026-12-06").expect_err("Kennung");
            assert!(fehler.contains("reportId"), "{falsch} → {fehler}");
        }
    }

    /// Der Tag wird aus Sekunden gerechnet – mit Schaltjahr und Monatswechsel.
    #[test]
    fn tag_und_datum_rechnen_richtig() {
        assert_eq!(tag_aus_sekunden(0), "1970-01-01");
        assert_eq!(tag_aus_sekunden(86_400 - 1), "1970-01-01");
        assert_eq!(tag_aus_sekunden(86_400), "1970-01-02");
        // 2026-12-06 00:00 UTC
        let tag = tag_als_zahl("2026-12-06").expect("Datum");
        assert_eq!(tag_aus_tagen(tag), "2026-12-06");
        assert_eq!(tag_aus_sekunden(tag * 86_400), "2026-12-06");
        // Schaltjahr.
        assert_eq!(
            tag_als_zahl("2024-02-29").map(tag_aus_tagen).as_deref(),
            Some("2024-02-29")
        );
        assert!(tag_als_zahl("2023-02-29").is_none());
        assert!(tag_als_zahl("2026-13-01").is_none());
        assert!(tag_als_zahl("2026-12").is_none());
        assert!(tag_als_zahl("2026-12-06-01").is_none());
        // Ein Tag später ist einer mehr.
        assert_eq!(tag_als_zahl("2026-12-07").unwrap() - tag, 1);
        assert_eq!(tag_als_zahl("2027-01-01").unwrap() - tag, 26);
    }

    /// Der Stand für die Verwaltung geht rund und ist englisch.
    #[test]
    fn nutzungsstand_geht_rund() {
        let stand = NutzungStand {
            start: String::from("2026-11-07"),
            end: String::from("2026-12-06"),
            entries: vec![NutzungEintragStand {
                entry: String::from("abap"),
                tool: String::from("abap_read"),
                calls: 12,
                errors: 1,
                duration: [3, 6, 2, 1, 0],
                days: vec![NutzungTag {
                    day: String::from("2026-12-06"),
                    calls: 12,
                    errors: 1,
                }],
            }],
            agents: vec![NutzungAgentStand {
                agent: AgentArt::ClaudeCode,
                calls: 12,
            }],
            unused: vec![String::from("devops")],
        };
        let text = serde_json::to_string(&stand).expect("JSON");
        for schluessel in [
            r#""start":"#,
            r#""end":"#,
            r#""entries":"#,
            r#""agents":"#,
            r#""unused":"#,
            r#""days":"#,
            r#""entry":"#,
            r#""calls":"#,
        ] {
            assert!(text.contains(schluessel), "{schluessel} fehlt in {text}");
        }
        let zurueck: NutzungStand = serde_json::from_str(&text).expect("gelesen");
        assert_eq!(zurueck, stand);
        // Die deutsche Schreibweise wird gelesen (v1 und alte Werkzeuge).
        let alt: NutzungStand = serde_json::from_str(
            r#"{"anfang":"2026-11-07","ende":"2026-12-06","eintraege":[],"agenten":[],
                "ungenutzt":["devops"]}"#,
        )
        .expect("deutsche Namen");
        assert_eq!(alt.unused, vec![String::from("devops")]);
    }
}
