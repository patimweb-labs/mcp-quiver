-- Schema von quiver-server 0.5.0 (user_version 6), für den Migrationstest.
CREATE TABLE IF NOT EXISTS eintraege (id TEXT PRIMARY KEY, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS saetze    (id TEXT PRIMARY KEY, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS gruppen   (id TEXT PRIMARY KEY, json TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS geraete (
    id              TEXT PRIMARY KEY,
    json            TEXT NOT NULL,
    token_hash      TEXT NOT NULL UNIQUE,
    zuletzt_gesehen TEXT,
    meldung_json    TEXT,
    oid             TEXT,
    tid             TEXT,
    manuell_json    TEXT NOT NULL DEFAULT '[]',
    token_erstellt  TEXT,
    token_zuletzt   TEXT
);
CREATE TABLE IF NOT EXISTS codes (
    code        TEXT PRIMARY KEY,
    gruppen_json TEXT NOT NULL,
    gueltig_bis TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS benutzer (
    oid           TEXT PRIMARY KEY,
    tid           TEXT NOT NULL,
    email         TEXT,
    name          TEXT,
    rolle         TEXT NOT NULL DEFAULT 'benutzer',
    gesperrt      INTEGER NOT NULL DEFAULT 0,
    entra_json    TEXT NOT NULL DEFAULT '[]',
    token         TEXT,
    passwort      TEXT,
    token_erneuert TEXT,
    token_stand   TEXT NOT NULL DEFAULT 'neu_anmelden',
    erstellt      TEXT NOT NULL,
    zuletzt       TEXT
);
CREATE TABLE IF NOT EXISTS sitzungen (
    hash          TEXT PRIMARY KEY,
    oid           TEXT NOT NULL,
    erstellt      TEXT NOT NULL,
    zuletzt       TEXT NOT NULL,
    absolut_bis   TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS pruefspur (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    zeit          TEXT NOT NULL,
    art           TEXT NOT NULL,
    akteur        TEXT NOT NULL,
    text          TEXT NOT NULL,
    anzahl        INTEGER NOT NULL DEFAULT 1
);
CREATE INDEX IF NOT EXISTS pruefspur_zeit ON pruefspur (zeit);
CREATE INDEX IF NOT EXISTS pruefspur_art_akteur ON pruefspur (art, akteur, zeit);
CREATE TABLE IF NOT EXISTS root_ips (
    ip            TEXT PRIMARY KEY,
    zuletzt       TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS oidc_zustand (
    state_hash    TEXT PRIMARY KEY,
    cookie_hash   TEXT NOT NULL,
    verifier      TEXT NOT NULL,
    nonce         TEXT NOT NULL,
    challenge     TEXT NOT NULL,
    modus         TEXT NOT NULL DEFAULT 'geraet',
    port          INTEGER NOT NULL,
    geraetezustand TEXT NOT NULL,
    name          TEXT NOT NULL,
    gueltig_bis   TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS oidc_zustand_gueltig ON oidc_zustand (gueltig_bis);
CREATE TABLE IF NOT EXISTS bestaetigungen (
    token_hash    TEXT PRIMARY KEY,
    cookie_hash   TEXT NOT NULL,
    csrf          TEXT NOT NULL,
    oid           TEXT NOT NULL,
    tid           TEXT NOT NULL,
    email         TEXT,
    name          TEXT,
    entra_json    TEXT NOT NULL,
    challenge     TEXT NOT NULL,
    geraete_name  TEXT NOT NULL,
    port          INTEGER NOT NULL,
    geraetezustand TEXT NOT NULL,
    gueltig_bis   TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS bestaetigungen_gueltig ON bestaetigungen (gueltig_bis);
CREATE TABLE IF NOT EXISTS geraete_codes (
    code_hash     TEXT PRIMARY KEY,
    oid           TEXT NOT NULL,
    tid           TEXT NOT NULL,
    entra_json    TEXT NOT NULL,
    challenge     TEXT NOT NULL,
    name          TEXT NOT NULL,
    gueltig_bis   TEXT NOT NULL
);
-- Der zuletzt gelesene Stand der Veröffentlichung (Aufgabe 34): eine Zeile,
-- damit der Server nach einem Neustart nicht sofort wieder fragt und die
-- Verwaltung etwas zu zeigen hat.
CREATE TABLE IF NOT EXISTS update_stand (
    id   INTEGER PRIMARY KEY CHECK (id = 1),
    json TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS entra_gruppen (
    id            TEXT PRIMARY KEY,
    anzeigename   TEXT,
    zuletzt       TEXT NOT NULL,
    geloescht_am  TEXT,
    name_entra    TEXT,
    name_entra_am TEXT
);
-- Von Hand vergebene Zugehörigkeit (Aufgabe 33). Sie gehört dem **Benutzer**
-- und überlebt Auffrischung, Neuanmeldung und neue Geräte. `von` ist, wer sie
-- vergeben hat; `seit` wann. Die Entra-Ids stehen weiter in `benutzer`. 
CREATE TABLE IF NOT EXISTS benutzer_gruppen (
    oid    TEXT NOT NULL,
    tid    TEXT NOT NULL,
    gruppe TEXT NOT NULL,
    von    TEXT NOT NULL,
    seit   TEXT NOT NULL,
    PRIMARY KEY (oid, gruppe)
);
CREATE INDEX IF NOT EXISTS benutzer_gruppen_gruppe ON benutzer_gruppen (gruppe);
PRAGMA user_version = 6;
