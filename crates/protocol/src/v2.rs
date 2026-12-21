// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Die Wege der API v2 an **einer** Stelle.
//!
//! Seit 0.8 spricht die API englisch (`/api/v2`, camelCase). Die Paare aus v1
//! und v2 stehen im Server (`crates/server/src/pfade.rs`); hier stehen die
//! englischen Wege, damit Client, Verwaltung und Server dieselbe Schreibweise
//! benutzen und ein Tippfehler nicht zu einem stillen Rückfall auf v1 wird.
//!
//! Ein Klient dieser Fassung spricht **nur** v2. Antwortet der Server auf
//! einen v2-Weg mit 404, ist er älter als dieser Client (siehe
//! [`SERVER_ZU_ALT`]) – es wird nicht heimlich v1 versucht.

/// Das Präfix aller API-Wege dieser Fassung.
pub const PRAEFIX: &str = "/api/v2";

/// Anmelden mit einem Einmal-Code.
pub const SIGN_IN: &str = "/api/v2/sign-in";
/// Welche Anmeldewege der Server bietet.
pub const SIGN_IN_METHODS: &str = "/api/v2/sign-in-methods";
/// Anmeldung mit E-Mail und Passwort (Root).
pub const AUTH_ROOT: &str = "/api/v2/auth/root";
/// Geräte-Code gegen Geräte-Token tauschen (PKCE).
pub const AUTH_DEVICE_EXCHANGE: &str = "/api/v2/auth/device/exchange";
/// Wer ist angemeldet?
pub const AUTH_ME: &str = "/api/v2/auth/me";
/// Sitzung beenden.
pub const AUTH_SIGN_OUT: &str = "/api/v2/auth/sign-out";

/// Eine Geräteanmeldung zur Bestätigung durch den Admin anfragen.
pub const DEVICE_APPROVAL_REQUEST: &str = "/api/v2/device/approval-requests";
/// Den Stand einer Anfrage abfragen.
pub const DEVICE_APPROVAL_POLL: &str = "/api/v2/device/approval-requests/poll";
/// Der Soll-Zustand des Geräts.
pub const DEVICE_DESIRED: &str = "/api/v2/device/desired";
/// App-Pakete als unveränderte JSON-Texte für die Gruppen des Geräts.
pub const DEVICE_APPS: &str = "/api/v2/device/apps";
/// Obergrenze für den gesamten Katalog einschließlich JSON-Escaping.
pub const APP_CATALOG_BYTES: usize = 8 * 1024 * 1024;
/// Ein Programm für das Gerät.
pub const DEVICE_TOOLS: &str = "/api/v2/device/tools/{name}";
/// Ereignis-Strom des Geräts (SSE, Ereignis [`crate::EREIGNIS_DESIRED`]).
pub const DEVICE_EVENTS: &str = "/api/v2/device/events";
/// Meldung des Geräts nach dem Abgleich.
pub const DEVICE_REPORT: &str = "/api/v2/device/report";
/// Das Gerät am Server abmelden.
pub const DEVICE_SIGN_OUT: &str = "/api/v2/device/sign-out";
/// Was der Server über die Veröffentlichung weiß.
pub const DEVICE_UPDATES: &str = "/api/v2/device/updates";
/// Ein Update-Paket laden.
pub const DEVICE_UPDATE_PACKAGE: &str = "/api/v2/device/updates/package/{name}";
/// Die anonymen Tageszähler des Geräts (Aufgabe 41).
pub const DEVICE_USAGE: &str = "/api/v2/device/usage";

/// Eigenes Profil (Mitarbeiter-Sicht).
pub const ME_PROFILE: &str = "/api/v2/me/profile";
/// Eigene Werkzeuge.
pub const ME_TOOLS: &str = "/api/v2/me/tools";
/// Eigene Geräte.
pub const ME_DEVICES: &str = "/api/v2/me/devices";
/// Ein eigenes Gerät ändern.
pub const ME_DEVICE: &str = "/api/v2/me/devices/{id}";

/// Einträge der Bibliothek.
pub const ADMIN_ENTRIES: &str = "/api/v2/admin/entries";
/// Eintrag anlegen oder ersetzen.
pub const ADMIN_ENTRY: &str = "/api/v2/admin/entries/{id}";
/// Eintrag aus einer server.json importieren.
pub const ADMIN_ENTRIES_IMPORT: &str = "/api/v2/admin/entries/import";
/// Sätze.
pub const ADMIN_SETS: &str = "/api/v2/admin/sets";
/// Änderungen eines Satzes simulieren.
pub const ADMIN_SET_PREVIEW: &str = "/api/v2/admin/sets/{id}/preview";
/// Satz anlegen oder ersetzen.
pub const ADMIN_SET: &str = "/api/v2/admin/sets/{id}";
/// Gruppen.
pub const ADMIN_GROUPS: &str = "/api/v2/admin/groups";
/// Gruppe anlegen oder ersetzen.
pub const ADMIN_GROUP: &str = "/api/v2/admin/groups/{id}";
/// Rolle einer Gruppe.
pub const ADMIN_GROUP_ROLE: &str = "/api/v2/admin/groups/{id}/role";
/// Mitglieder einer Gruppe.
pub const ADMIN_GROUP_MEMBERS: &str = "/api/v2/admin/groups/{id}/members";
/// Ein Mitglied einer Gruppe.
pub const ADMIN_GROUP_MEMBER: &str = "/api/v2/admin/groups/{id}/members/{oid}";
/// Geräte.
pub const ADMIN_DEVICES: &str = "/api/v2/admin/devices";
/// Ein Gerät.
pub const ADMIN_DEVICE: &str = "/api/v2/admin/devices/{id}";
/// Einmal-Codes.
pub const ADMIN_CODES: &str = "/api/v2/admin/codes";
/// Offene Geräteanmeldungen (nur ohne Entra).
pub const ADMIN_APPROVAL_REQUESTS: &str = "/api/v2/admin/approval-requests";
/// Eine Geräteanmeldung bestätigen.
pub const ADMIN_APPROVAL_APPROVE: &str = "/api/v2/admin/approval-requests/{id}/approve";
/// Eine Geräteanmeldung ablehnen.
pub const ADMIN_APPROVAL_DENY: &str = "/api/v2/admin/approval-requests/{id}/deny";
/// Überblick.
pub const ADMIN_OVERVIEW: &str = "/api/v2/admin/overview";
/// Stand der Update-Prüfung.
pub const ADMIN_UPDATES: &str = "/api/v2/admin/updates";
/// Programme, die der Server verteilt.
pub const ADMIN_PROGRAMS: &str = "/api/v2/admin/programs";
/// Summen der Nutzungsstatistik (Aufgabe 41).
pub const ADMIN_USAGE: &str = "/api/v2/admin/usage";
/// Stand des Entra-Ausweises.
pub const ADMIN_ENTRA_CERTIFICATE: &str = "/api/v2/admin/entra-certificate";
/// In Anmeldungen gesehene Entra-Gruppen.
pub const ADMIN_ENTRA_GROUPS: &str = "/api/v2/admin/entra-groups";
/// Eine Entra-Gruppe ändern.
pub const ADMIN_ENTRA_GROUP: &str = "/api/v2/admin/entra-groups/{id}";
/// Benutzer.
pub const ADMIN_USERS: &str = "/api/v2/admin/users";
/// Ein Benutzer.
pub const ADMIN_USER: &str = "/api/v2/admin/users/{oid}";
/// Benutzer jetzt prüfen.
pub const ADMIN_USER_CHECK: &str = "/api/v2/admin/users/{oid}/check";
/// Gruppen eines Benutzers.
pub const ADMIN_USER_GROUPS: &str = "/api/v2/admin/users/{oid}/groups";
/// Eine Gruppe eines Benutzers.
pub const ADMIN_USER_GROUP: &str = "/api/v2/admin/users/{oid}/groups/{group}";
/// Prüfspur.
pub const ADMIN_AUDIT: &str = "/api/v2/admin/audit";
/// Stand der Prüfspur.
pub const ADMIN_AUDIT_STATUS: &str = "/api/v2/admin/audit/status";

// ------------------------------------------------------- Browser-Seiten
//
// Sie liegen nicht unter `/api`; der Browser folgt den Weiterleitungen von
// Entra dorthin. `/auth/callback` fehlt mit Absicht: die Adresse ist in Entra
// registriert und wird nie geändert.

/// Stand der Ersteinrichtung.
pub const AUTH_STATUS: &str = "/auth/status";
/// Ersteinrichtung ausführen.
pub const AUTH_SETUP: &str = "/auth/setup";
/// Stylesheet der Anmeldeseiten.
pub const AUTH_STYLE: &str = "/auth/style.css";
/// Logo für das dunkle Theme.
pub const AUTH_LOGO_DARK: &str = "/auth/logo-dark.png";
/// Logo für das helle Theme.
pub const AUTH_LOGO_LIGHT: &str = "/auth/logo-light.png";
/// Beginn der Geräteanmeldung im Browser.
pub const AUTH_DEVICE_START: &str = "/auth/device/start";
/// Bestätigung der Geräteanmeldung.
pub const AUTH_DEVICE_CONFIRM: &str = "/auth/device/confirm";
/// Abbruch der Geräteanmeldung.
pub const AUTH_DEVICE_CANCEL: &str = "/auth/device/cancel";

/// Der Satz, den der Client zeigt, wenn der Server älter ist als er.
///
/// Er steht hier und nicht im Fenster: dieselbe Erklärung gilt für jede
/// Oberfläche dieses Clients.
pub const SERVER_ZU_ALT: &str = "Der Server ist älter als dieser Client – bitte zuerst den Server aktualisieren (mindestens 0.8)";
