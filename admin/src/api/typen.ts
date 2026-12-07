// Der Vertrag zwischen Server und Verwaltung, eins zu eins aus
// `crates/domain/src/lib.rs` und `crates/protocol/src/lib.rs`.
//
// Seit 0.8 spricht die API v2 englisch und camelCase. Die Namen folgen serde:
// `kebab-case` für Aufzählungen, `kind` als Tag der Laufzeit, `state` als Tag
// des Eintrag-Zustands. Ein Feld, das hier anders heißt, ist ein Fehler –
// nicht eine andere Schreibweise.

/** Kennung eines Eintrags, z. B. `microsoft-mail`. */
export type EntryId = string;
/** Kennung eines Satzes. */
export type SetId = string;
/** Kennung einer Gruppe. */
export type GroupId = string;
/** Kennung eines Geräts (vom Server vergeben). */
export type DeviceId = string;

/** Ein Wert eines Felds: Text oder Wahrheitswert. */
export type Value = string | boolean;

/** Name eines Felds → Wert. */
export type Values = Record<string, Value>;

/** Woher ein Eintrag kommt (SPEC.md §4). */
export type Origin = "own" | "external";

/** Wie ein Eintrag läuft. Werte dürfen Platzhalter `${feld}` enthalten. */
export type Runtime =
  | {
      kind: "stdio";
      command: string;
      arguments: string[];
      environment: Values;
    }
  | {
      kind: "remote";
      url: string;
      headers: Values;
    };

/** Wer ein Feld füllt (SPEC.md §6). */
export type Source = "server" | "client" | "secret";

/**
 * Ein Hilfe-Link neben einem Feld (Aufgabe 13; in Rust `FeldLink`,
 * `crates/domain`). `url` darf Platzhalter `${feld}` anderer Felder enthalten;
 * der Client zeigt den Knopf erst, wenn alle verwendeten Felder einen Wert
 * haben.
 */
export interface FieldLink {
  /** Beschriftung des Knopfs, z. B. „Token in Outline erstellen“. */
  text: string;
  /** Adresse im Standardbrowser; Platzhalter `${feld}` sind erlaubt. */
  url: string;
}

/** Eine Option einer Auswahl (Aufgabe 16; in Rust `FeldOption`). */
export interface FieldOption {
  /** Der gespeicherte Wert. */
  value: string;
  /** Was der User in der Liste sieht. */
  label: string;
}

/**
 * Wie ein Feld dargestellt wird (Aufgabe 16; in Rust `FeldArt`).
 *
 * Die Form folgt serde: die einfachen Arten sind Zeichenketten, die Auswahl
 * ist extern getaggt (`{ choice: { options: [...] } }`). Daten ohne `kind`
 * gelten als `"text"`.
 */
export type FieldKind =
  | "text"
  | "password"
  | "number"
  | "switch"
  | "url"
  | "folder"
  | { choice: { options: FieldOption[] } };

/** Ein Konfigurationsfeld eines Eintrags. */
export interface Field {
  name: string;
  description: string;
  source: Source;
  required: boolean;
  default: Value | null;
  /** Hilfe-Link neben dem Feld; `null` heißt: keiner. */
  link: FieldLink | null;
  /** Wie das Feld dargestellt wird; fehlt der Wert, gilt `"text"`. */
  kind?: FieldKind;
  /** Anzeige statt des Feldnamens, z. B. „SAP-Benutzer“. */
  title?: string | null;
}

/**
 * Wie der Client die Anmeldung eines `Stdio`-Tools steuert (SPEC.md §7).
 * Jeder Befehl ist eine Argumentliste für **dasselbe** Programm mit
 * **derselben** Umgebung wie die Laufzeit des Eintrags.
 */
export interface SignIn {
  /** Öffnet den Browser; Exit 0 = angemeldet. */
  login: string[];
  /** Exit 0 = angemeldet, Exit 1 = nicht angemeldet, sonst Fehler. */
  status: string[];
  /** Exit 0 = abgemeldet. */
  logout: string[];
}

/**
 * Wie der Client die Einrichtung eines `Stdio`-Tools startet (Aufgabe 11).
 *
 * `run` ist eine Argumentliste für **dasselbe** Programm mit **derselben**
 * Umgebung wie die Laufzeit des Eintrags. Der Befehl öffnet selbst eine Seite
 * im Browser und endet, wenn der User sie abschließt.
 */
export interface Setup {
  /** Argumente für das Programm; Exit 0 = eingerichtet, Exit 1 = abgebrochen. */
  run: string[];
}

/**
 * Mehrere gleichartige Zugänge, die der User im Client-Fenster anlegt
 * (Aufgabe 14; in Rust `Mehrfach`, `crates/domain`). Der Client speichert je
 * Zugang einen Namen und die Werte, Geheimes in der Tresor-Datei, und übergibt
 * beim Start alle Zugänge als JSON in `QUIVER_ZUGAENGE`.
 */
export interface Multiple {
  /** Überschrift der Liste, z. B. „Verbindungen“. */
  title: string;
  /** Bezeichnung eines Elements, z. B. „Verbindung“. */
  singular: string;
  /** Die Felder eines Zugangs; `source: "server"` ist hier nicht erlaubt. */
  fields: Field[];
}

/** Ein MCP-Tool in der Bibliothek. */
export interface Entry {
  id: EntryId;
  version: string;
  title: string;
  description: string;
  origin: Origin;
  runtime: Runtime;
  fields: Field[];
  /**
   * Abgeschaltet: bleibt in Bibliothek und Sätzen, wird aber auf keinem Gerät
   * ausgeführt. Fehlt das Feld (ältere Daten), gilt der Eintrag als aktiv.
   */
  active: boolean;
  /**
   * Braucht das Tool eine Anmeldung des Users? Dann bietet das Client-Fenster
   * „Anmelden“ an; ein Agent löst sie nie aus. Fehlt das Feld, braucht der
   * Eintrag keine Anmeldung (Serde lässt `None` weg).
   */
  signIn?: SignIn | null;
  /**
   * Hat das Tool eine eigene Einrichtungsseite (Profile, Zugänge)? Dann bietet
   * das Client-Fenster „Einrichten“ an; Zugangsdaten gehen so nie durch einen
   * Agenten. Fehlt das Feld, gibt es keine Einrichtung (Serde lässt `None` weg).
   */
  setup?: Setup | null;
  /**
   * Führt der Eintrag eine Liste von Zugängen, die der User am Gerät pflegt?
   * Fehlt das Feld, gibt es keine Zugangsliste (Serde lässt `None` weg).
   */
  multiple?: Multiple | null;
}

/**
 * Wie ein vorbelegter Wert gilt (Aufgabe 36): als Vorschlag, den der User am
 * Gerät ändern darf, oder fest („von deiner Firma vorgegeben“).
 */
export type Preset = "suggestion" | "fixed";

/**
 * Ein Eintrag in einem Satz, mit den Werten, die der Admin vorbelegt
 * (Aufgabe 36). Geheime Felder gehören nicht hierher – der Server lehnt sie ab.
 */
export interface SetEntry {
  entry: EntryId;
  values: Values;
  /**
   * Felder aus `values`, die **fest** gelten: im Client sichtbar, aber nicht
   * änderbar („von deiner Firma vorgegeben“). Alle übrigen Werte sind
   * Vorschläge. Fehlt die Liste (ältere Daten), ist alles ein Vorschlag.
   */
  fixed?: string[];
}

/** Eine benannte Sammlung von Einträgen. */
export interface Set {
  id: SetId;
  title: string;
  priority: number;
  entries: SetEntry[];
}

/**
 * Eine Gruppe bekommt Sätze. Trägt sie `entra`-Ids, stammt sie aus Entra ID
 * (Aufgabe 23): Titel und Sätze gehören dem Admin, die Mitglieder kommen aus
 * dem ID-Token. Die Kennung ist dann die Objekt-Id der Entra-Gruppe.
 */
export interface Group {
  id: GroupId;
  title: string;
  sets: SetId[];
  /** Entra-Objekt-Ids, die auf diese Gruppe abgebildet werden. */
  entra: string[];
  /**
   * Rolle, die Mitglieder dieser Gruppe bekommen (Aufgabe 24). Höchste gilt;
   * `null`/fehlend heißt: diese Gruppe vergibt keine Rolle. Eine Gruppe trägt
   * nie `root`.
   */
  role?: Role | null;
}

/**
 * `GET /api/v2/admin/entra-certificate`: womit weist sich der Server bei Entra
 * aus, und läuft das Zertifikat bald ab? (Aufgabe 23)
 */
export interface EntraCertificate {
  /** `none`, `secret` oder `certificate`. */
  kind: "none" | "secret" | "certificate";
  /** RFC 3339; nur bei einem Zertifikat. */
  expiresAt?: string | null;
  /** Negative Zahl, wenn das Zertifikat schon abgelaufen ist. */
  daysLeft?: number | null;
  /** Ab 30 Tagen vor dem Ablauf `true`. */
  warning: boolean;
  fingerprint?: string | null;
  /** Fertiger Warntext des Servers. */
  hint?: string | null;
}

/**
 * Eine in Anmeldungen gesehene Entra-Gruppe (Aufgabe 23). Der Server legt
 * für jede Id einmal eine quiver-Gruppe an; gelöschte bleiben gemerkt und
 * lassen sich wieder aufnehmen.
 *
 * `entraName` ist der Anzeigename aus Entra (Aufgabe 30) – nur Anzeige, nie
 * der Schlüssel; Rechte laufen weiter über `id`.
 */
export interface EntraGroup {
  id: string;
  displayName: string | null;
  lastActive: string;
  /** Kennung der quiver-Gruppe, falls es sie gibt. */
  group: GroupId | null;
  deleted: boolean;
  /** Anzeigename aus Entra, sofern geholt (Aufgabe 30). */
  entraName: string | null;
  /** Wann er geholt wurde (RFC 3339). */
  entraNameAt: string | null;
}

/** Der Besitzer eines Geräts, wie ihn der Server nennt (Aufgabe 21). */
export interface DeviceOwner {
  oid: string;
  email?: string | null;
  name?: string | null;
}

/** Ein eingebundenes Gerät. */
export interface Device {
  id: DeviceId;
  name: string;
  groups: GroupId[];
  locked: boolean;
}

/** Zustand eines Eintrags auf dem Gerät, wie der Client ihn meldet. */
export type EntryState =
  | { state: "running"; tools: number }
  | { state: "waiting-for-values"; fields: string[] }
  | { state: "starting" }
  | { state: "disabled-on-device" }
  /** Das Programm wird gerade vom Server geladen (Aufgabe 37). */
  | { state: "downloading" }
  /** Das Programm wird ersetzt, weil seine Prüfsumme nicht mehr stimmt (Aufgabe 37). */
  | { state: "updating" }
  | { state: "error"; text: string }
  | { state: "unknown" };

/** Was der Client nach jedem Abgleich meldet. */
export interface Report {
  revision: string;
  clientVersion: string;
  /** Serde schreibt `Vec<(EntryId, EntryState)>` als Paare. */
  entries: [EntryId, EntryState][];
  /**
   * Die Programme, die auf dem Gerät laufen, mit ihrer Fassung (Aufgabe 37).
   * Ältere Clients lassen das Feld weg.
   */
  programs?: Program[];
}

/** Ein Programm, das der Server an die Geräte verteilt (Aufgabe 37). */
export interface Program {
  /** Der Programmname, z. B. `quiver-devops`. */
  name: string;
  /** Die Fassung aus dem Release; `unbekannt`, wenn der Betreiber sie selbst ablegt. */
  version: string;
  size: number;
  sha256: string;
  /** `windows`, `macos`, `linux`. */
  system: string;
  /** `x64`, `arm64`. */
  arch: string;
}

/** Ein Gerät, wie die Verwaltung es sieht. */
export interface DeviceStatus {
  device: Device;
  desiredRevision: string;
  report: Report | null;
  lastSeen: string | null;
  connected: boolean;
  /**
   * Wem das Gerät gehört, sofern der Server es nennt: als Objekt oder als
   * Anzeigename. Ältere Server lassen das Feld weg (Altgeräte mit Einmal-Code
   * haben keinen Besitzer).
   */
  owner?: DeviceOwner | string | null;
}

/** Zähler für die Überblicksseite. */
export interface Overview {
  entries: number;
  sets: number;
  groups: number;
  devices: number;
  devicesConnected: number;
  serverVersion: string;
}

/** Rumpf für `PUT /api/v2/admin/devices/{id}`. */
export interface DeviceChange {
  name: string;
  groups: GroupId[];
  locked: boolean;
}

/** Rumpf für `POST /api/v2/admin/codes`. */
export interface CodeCreate {
  groups: GroupId[];
  minutes: number | null;
  /** Ohne Ablauf: gilt, bis ein Gerät ihn einlöst (einmalig bleibt er). */
  unlimited?: boolean;
}

/** Antwort auf `POST /api/v2/admin/codes`. */
export interface CodeAnswer {
  code: string;
  /** RFC 3339; `null` heißt: ohne Ablauf. */
  validUntil: string | null;
}

/**
 * Eine offene Geräteanmeldung (Aufgabe 40; in Rust `ApprovalRequestInfo`).
 *
 * Gibt es nur ohne Entra: mit Entra antworten die Wege mit 404.
 */
export interface ApprovalRequestInfo {
  id: string;
  /** Der kurze Code zum Vergleichen; kein Geheimnis. */
  userCode: string;
  deviceName: string;
  system: string;
  arch: string;
  clientVersion: string;
  ip: string;
  /** RFC 3339. */
  createdAt: string;
  /** RFC 3339. */
  expiresAt: string;
  /** `pending`, `approved`, `denied` oder `delivered`. */
  status: string;
}

/** Rumpf für `POST /api/v2/admin/approval-requests/{id}/approve`. */
export interface ApprovalDecision {
  groups: GroupId[];
}

/** Fehlerantwort des Servers. */
export interface ErrorResponse {
  error: string;
}

// ------------------------------------------------------------ Anmeldung
//
// Ohne Admin-Token (ADR 0002): Die Sitzung liegt in einem HttpOnly-Cookie,
// Namen und Rolle kommen aus `/api/v2/auth/me`. Die Formen stehen in
// `crates/protocol/src/lib.rs` (`Rolle`, `Anmeldeart`, `Ich`, `BenutzerSicht`,
// `Anmeldearten`, `RootAnmelden`) und in Aufgabe 25 (`AuthStand`, `Einrichten`).

/** Rolle eines Benutzers; `root` ist der Notzugang, genau einer. */
export type Role = "root" | "admin" | "user";

/**
 * Was jemand darf (Aufgabe 24; in Rust `quiver_domain::Recht`).
 *
 * Eine Rolle ist eine **Menge** dieser Rechte (`logik/rollen.ts`); die
 * Prüfung am Server steht an genau einer Stelle je Route.
 */
export type Permission =
  | "own-read"
  | "own-devices"
  | "manage"
  | "manage-users"
  | "assign-roles"
  | "view-audit";

/** Woher die Sitzung kommt. */
export type SignInKind = "root" | "entra";

/** Ein Benutzer, wie ihn die Verwaltung sieht (`BenutzerSicht`). */
export interface UserView {
  oid: string;
  email: string | null;
  name: string | null;
  role: Role;
  locked: boolean;
  /** Entra-Objekt-Ids der Gruppen aus dem letzten ID-Token. */
  entra: string[];
  /** RFC 3339, zuletzt gesehen. */
  lastActive: string | null;
  /** `valid` oder `sign-in-again`. */
  tokenState: string;
  devices: number;
  /** Alle wirksamen Gruppen mit Herkunft (Aufgabe 33). */
  groups: UserGroup[];
  /**
   * Woher die wirkende Rolle kommt, wenn über eine Gruppe (Aufgabe 24):
   * der Titel der Gruppe, z. B. „Admin über Gruppe Betrieb“.
   */
  roleOrigin?: string | null;
}

/**
 * `GET /api/v2/me/profile` (Aufgabe 24): das eigene Profil.
 *
 * Eigener, kleinerer Typ als `UserView`: kein `tokenState`, keine
 * Entra-Ids, keine fremden Gruppen.
 */
export interface MyProfile {
  oid: string;
  email: string | null;
  name: string | null;
  /** Die wirkende Rolle (höchste aus Benutzer und Gruppen). */
  role: Role;
  /** „Admin über Gruppe X“, wenn die Rolle über eine Gruppe kommt. */
  roleOrigin?: string | null;
  /** Die eigenen wirksamen Gruppen – nur Kennung und Titel. */
  groups: MyGroup[];
  devices: number;
  tools: number;
}

/** Eine eigene Gruppe in der Mitarbeiter-Sicht. */
export interface MyGroup {
  group: GroupId;
  title: string;
}

/**
 * Ein eigenes zugewiesenes Tool – **nur** Kennung, Titel und Beschreibung.
 * Nie Befehl, Umgebung, Werte oder Vorgaben.
 */
export interface MyTool {
  id: EntryId;
  title: string;
  description: string;
}

/** Ein eigenes Gerät (`MeinGeraet`). */
export interface MyDevice {
  id: DeviceId;
  name: string;
  locked: boolean;
  connected: boolean;
  /** RFC 3339; `null`, wenn es sich noch nie gemeldet hat. */
  lastSeen: string | null;
  /** Wie viele Tools auf dem Gerät laufen (aus der letzten Meldung). */
  tools: number;
}

/** `PUT /api/v2/me/devices/{id}`: das eigene Gerät umbenennen. */
export interface MyDeviceChange {
  name: string;
}

/**
 * `PUT /api/v2/admin/groups/{id}/role` (Aufgabe 24): die Rolle, die
 * Mitglieder dieser Gruppe bekommen. `role: null` heißt: keine Rolle.
 */
export interface GroupRoleChange {
  role: Role | null;
  /** Nötig: die Rückfrage nennt die Zahl der betroffenen Benutzer. */
  selfConfirmed?: boolean;
}

/**
 * Eine wirksame Gruppenzugehörigkeit eines Benutzers (Aufgabe 33). Der
 * Schlüssel ist `group`; `title` und `entraIds` sind nur Anzeige.
 */
export interface UserGroup {
  group: GroupId;
  title: string;
  /** Über eine Entra-Gruppe; nicht in der Verwaltung entfernbar. */
  fromEntra: boolean;
  /** Von Hand vergeben; entfernbar. */
  byHand: boolean;
  /** Am Gerät gesetzt (Altweg); hier nicht entfernbar. */
  fromDevice: boolean;
  /** Wer sie von Hand vergeben hat. */
  by: string | null;
  /** Wann (RFC 3339). */
  since: string | null;
  /** Die Entra-Objekt-Ids, über die die Gruppe kommt. */
  entraIds: string[];
}

/** Ein Mitglied einer Gruppe (Aufgabe 33). */
export interface GroupMember {
  oid: string;
  email: string | null;
  name: string | null;
  locked: boolean;
  /** Über Entra zugeordnet; nicht in der Verwaltung entfernbar. */
  fromEntra: boolean;
  /** Von Hand hinzugefügt; entfernbar. */
  byHand: boolean;
  by: string | null;
  since: string | null;
}

/**
 * `PUT /api/v2/admin/users/{oid}/groups/{group}` und
 * `PUT /api/v2/admin/groups/{id}/members/{oid}` (Aufgabe 33).
 */
export interface MembershipChange {
  /** `true` = hinzufügen, `false` = entfernen. */
  present: boolean;
  /** Nötig, wenn sich ein Admin selbst die letzte Gruppe nimmt. */
  selfConfirmed?: boolean;
}

/** `GET /api/v2/auth/me`: wer ist angemeldet? */
export interface Me {
  user: UserView;
  kind: SignInKind;
}

/** `GET /api/v2/sign-in-methods`: welche Wege bietet dieser Server? */
export interface SignInMethods {
  entra: boolean;
  root: boolean;
}

/** `PUT /api/v2/admin/users/{oid}`; fehlende Felder bleiben, wie sie sind. */
export interface UserChange {
  role?: Role;
  locked?: boolean;
  /** Nötig, wenn sich ein Admin selbst die Rolle entzieht oder sich sperrt. */
  selfConfirmed?: boolean;
}

/** Ist die Prüfspur unverändert? (`PruefspurStand`) */
export interface AuditStatus {
  /** Hängen alle Zeilen aneinander, wie sie sollen? */
  unchanged: boolean;
  /** Wie viele Zeilen geprüft wurden. */
  lines: number;
}

/** Ein Eintrag der Prüfspur (`PruefspurEintrag`); ohne Geheimnisse. */
export interface AuditEntry {
  /** RFC 3339. */
  at: string;
  /** `anmeldung`, `fehlschlag`, `rolle`, `aenderung`, `geraet`, … */
  kind: string;
  actor: string;
  text: string;
  /** Wie oft dasselbe geschah (Fehlversuche einer Adresse in einer Stunde). */
  count: number;
}

/** `POST /api/v2/auth/root`: Root-Anmeldung mit E-Mail und Passwort. */
export interface RootSignIn {
  email: string;
  password: string;
}

/**
 * `GET /auth/status` (Aufgabe 25, offen): Gibt es einen Root, und ist die
 * Ersteinrichtung offen? `setup` ist `null`, wenn die Frage nicht anwendbar
 * ist; die Verwaltung zeigt dann dieselbe Seite wie `closed`.
 */
export type SetupState = "open" | "closed" | null;

export interface AuthStatus {
  configured: boolean;
  setup: SetupState;
  codeRequired: boolean;
  entra: boolean;
}

/** `POST /auth/setup` (Aufgabe 25): den einen Root anlegen. */
export interface SetupRequest {
  email: string;
  password: string;
  /** Nur nötig, wenn `AuthStatus.codeRequired` gilt. */
  code?: string;
}

// ---------------------------------------------------------------- Updates
// (Aufgabe 34)

/** Ein Gerät, dessen Client älter ist als die neueste Veröffentlichung. */
export interface OutdatedClient {
  device: string;
  /** Der Anzeigename des Geräts (aus seiner Meldung). */
  name: string;
  /** Die Version, die es zuletzt gemeldet hat. */
  version: string;
}

/** `GET /api/v2/admin/updates`: Stand der Abfrage und was daraus folgt. */
export interface UpdateStatus {
  /** Die laufende Server-Version. */
  serverVersion: string;
  /** Ist die Abfrage der Veröffentlichungen an (`QUIVER_UPDATES`)? */
  polling: boolean;
  /** RFC 3339; `null`, wenn noch nie gefragt wurde. */
  lastChecked?: string | null;
  /** Die neueste veröffentlichte Version; `null`, solange nichts vorliegt. */
  latestVersion?: string | null;
  /** Die Seite mit den Änderungen, falls die Veröffentlichung eine nennt. */
  changes?: string | null;
  /** Ist der Server selbst älter als die neueste Veröffentlichung? */
  serverOutdated: boolean;
  /** Geräte, deren Client älter ist (der Server nennt höchstens 50). */
  outdatedClients: OutdatedClient[];
  error?: string | null;
}

/** Die Seiten der Verwaltung. */
export type Page =
  | "overview"
  | "library"
  | "sets"
  | "groups"
  | "users"
  | "devices"
  | "usage"
  | "my-devices"
  | "audit";

/** Die drei Themes, sonst nichts (AGENTS.md §2.7). */
export type Theme = "dark" | "light" | "mono";

// ------------------------------------------------------- Innere Sicht
//
// Die Ansichten und die Logik sprechen die gewachsene deutsche Form. Sie wird
// an der Grenze (`api/client.ts`) aus der englischen v2-Antwort erzeugt; damit
// bleibt die Anzeige deutsch und der Vertrag englisch.
export * from "./intern";
