// Die Übersetzung an der Grenze: v2 spricht englisch (camelCase), die
// Ansichten und die Logik sprechen die gewachsene deutsche Form.
//
// Dieselbe Tabelle wie im Server (`crates/server/src/uebersetzung.rs`), nur in
// der Gegenrichtung: der Server übersetzt für v1 englisch → deutsch, die
// Verwaltung übersetzt die v2-Antwort deutsch und schickt ihre Änderungen
// englisch. Wertkarten (`values`, `environment`, `headers`, `fixed`,
// `suggestion`) sind Daten des Admins: ihre Schlüssel bleiben, nur ein
// Wahrheitswert wird zu `an`/`aus` (und zurück).

type Json = unknown;

/** Strukturschlüssel: englisch (v2) → deutsch (innere Sicht). */
const SCHLUESSEL: Record<string, string> = {
  configured: "eingerichtet",
  codeRequired: "code_noetig",
  setup: "einrichtung",
  active: "aktiv",
  adopt: "aufnehmen",
  actor: "akteur",
  changes: "aenderungen",
  at: "zeit",
  arguments: "argumente",
  command: "befehl",
  connected: "verbunden",
  count: "anzahl",
  currentVersion: "aktuelle_version",
  daysLeft: "tage_uebrig",
  deleted: "geloescht",
  desiredRevision: "soll_revision",
  description: "beschreibung",
  device: "geraet",
  devicesConnected: "geraete_verbunden",
  devices: "geraete",
  displayName: "anzeigename",
  entries: "eintraege",
  entraIds: "entra_ids",
  entraName: "name_entra",
  entraNameAt: "name_entra_am",
  entry: "eintrag",
  environment: "umgebung",
  error: "fehler",
  expiresAt: "ablauf",
  fields: "felder",
  fingerprint: "fingerabdruck",
  fixed: "fest",
  fromDevice: "aus_geraet",
  fromEntra: "aus_entra",
  headers: "kopfzeilen",
  hint: "hinweis",
  kind: "art",
  lastActive: "zuletzt",
  lastChecked: "zuletzt_geprueft",
  lastSeen: "zuletzt_gesehen",
  latestVersion: "neueste_version",
  lines: "zeilen",
  locked: "gesperrt",
  minutes: "minuten",
  multiple: "mehrfach",
  origin: "herkunft",
  outdatedClients: "veraltete_clients",
  owner: "besitzer",
  packages: "pakete",
  password: "passwort",
  polling: "abfrage_an",
  present: "vorhanden",
  previousToken: "altes_token",
  priority: "prioritaet",
  programs: "programme",
  reason: "grund",
  report: "meldung",
  required: "pflicht",
  role: "rolle",
  roleOrigin: "rolle_herkunft",
  run: "einrichten",
  runtime: "laufzeit",
  selfConfirmed: "selbst_bestaetigt",
  serverOutdated: "server_veraltet",
  serverVersion: "server_version",
  sets: "saetze",
  signIn: "anmeldung",
  singular: "einzahl",
  since: "seit",
  size: "groesse",
  source: "quelle",
  state: "zustand",
  suggestion: "vorschlag",
  title: "titel",
  tokenState: "token_stand",
  unchanged: "unveraendert",
  unlimited: "unbegrenzt",
  user: "benutzer",
  validUntil: "gueltig_bis",
  value: "wert",
  values: "werte",
  warning: "warnung",
  by: "von",
  byHand: "von_hand",
  default: "standard",
  group: "gruppe",
  groups: "gruppen",
  clientVersion: "client_version",
  userCode: "user_code",
  deviceName: "geraet_name",
  createdAt: "erstellt",
  status: "stand",
  choice: "auswahl",
  label: "anzeige",
  login: "anmelden",
  logout: "abmelden",
  options: "optionen",
  // Aufgabe 41: die Nutzungsstatistik. `from`/`to` sind Namen der Abfrage, keine
  // Antwortfelder; der Zeitraum heißt in der Antwort `start`/`end`.
  start: "anfang",
  end: "ende",
  agents: "agenten",
  unused: "ungenutzt",
  tool: "werkzeug",
  calls: "aufrufe",
  errors: "fehlerzahl",
  duration: "dauer",
  days: "tage",
  day: "tag",
};

/** Felder mit Feldnamen des Admins als Schlüssel. */
const WERTKARTEN = new Set(["values", "environment", "headers", "fixed", "suggestion"]);

/** Tag-Werte je Tag-Schlüssel: englisch (v2) → deutsch (innen). */
const TAGS: Record<string, Record<string, string>> = {
  kind: { password: "passwort", number: "zahl", switch: "schalter", folder: "ordner", choice: "auswahl", none: "keine", secret: "geheimnis", certificate: "schluessel", start: "starten", restart: "neustarten", stop: "stoppen", admin: "verwaltung", device: "geraet", group: "gruppe", role: "rolle", "sign-in": "anmeldung", notice: "hinweis", "command-line": "kommandozeile", sync: "abgleich" },
  source: { secret: "geheim" },
  origin: { own: "eigen", external: "fremd" },
  state: { running: "laeuft", "waiting-for-values": "wartet-auf-werte", starting: "startet", downloading: "wird-geladen", updating: "aktualisiert", "disabled-on-device": "am-geraet-aus", error: "fehler" },
  role: { user: "benutzer" },
  reason: { locked: "gesperrt", "sign-in-again": "neu-anmelden", "no-access": "kein-zugriff" },
  tokenState: { valid: "gueltig", "sign-in-again": "neu_anmelden" },
  setup: { open: "offen", closed: "geschlossen" },
  status: { pending: "offen", approved: "bestaetigt", denied: "abgelehnt", delivered: "ausgeliefert" },
};

/** Der deutsche Name eines Strukturschlüssels (unbekannt bleibt). */
export function alsDeutsch(name: string): string {
  return SCHLUESSEL[name] ?? name;
}

/** Der englische Name eines Strukturschlüssels (unbekannt bleibt). */
export function alsEnglisch(name: string): string {
  for (const [englisch, deutsch] of Object.entries(SCHLUESSEL)) {
    if (deutsch === name) return englisch;
  }
  return name;
}

function tag(name: string, wert: string, richtung: "de" | "en"): string {
  const tabelle = TAGS[name];
  if (!tabelle) return wert;
  if (richtung === "de") return tabelle[wert] ?? wert;
  for (const [englisch, deutsch] of Object.entries(tabelle)) {
    if (deutsch === wert) return englisch;
  }
  return wert;
}

/** Eine Antwort der API v2 in die innere deutsche Form bringen. */
export function nachDeutsch(wert: Json): Json {
  if (Array.isArray(wert)) return wert.map(nachDeutsch);
  if (wert === null || typeof wert !== "object") return wert;
  const karte = wert as Record<string, Json>;
  const aus: Record<string, Json> = {};
  for (const [name, inhalt] of Object.entries(karte)) {
    const ziel = alsDeutsch(name);
    if (WERTKARTEN.has(name)) {
      aus[ziel] = wertkarteDeutsch(inhalt);
    } else if (typeof inhalt === "string" && TAGS[name]) {
      aus[ziel] = tag(name, inhalt, "de");
    } else if (name === "default" && typeof inhalt === "boolean") {
      aus[ziel] = inhalt ? "an" : "aus";
    } else {
      aus[ziel] = nachDeutsch(inhalt);
    }
  }
  return aus;
}

/** Eine Änderung aus der inneren Sicht in die englische v2-Form bringen. */
export function nachEnglisch(wert: Json): Json {
  if (Array.isArray(wert)) return wert.map(nachEnglisch);
  if (wert === null || typeof wert !== "object") return wert;
  const karte = wert as Record<string, Json>;
  const aus: Record<string, Json> = {};
  for (const [name, inhalt] of Object.entries(karte)) {
    const ziel = alsEnglisch(name);
    if (WERTKARTEN.has(ziel)) {
      aus[ziel] = wertkarteEnglisch(inhalt);
    } else if (typeof inhalt === "string" && TAGS[ziel]) {
      aus[ziel] = tag(ziel, inhalt, "en");
    } else if (ziel === "default" && (inhalt === "an" || inhalt === "aus")) {
      aus[ziel] = inhalt === "an";
    } else {
      aus[ziel] = nachEnglisch(inhalt);
    }
  }
  return aus;
}

function wertkarteDeutsch(wert: Json): Json {
  if (Array.isArray(wert)) return wert.map(wertkarteDeutsch);
  if (wert === null || typeof wert !== "object") {
    if (wert === true) return "an";
    if (wert === false) return "aus";
    return wert;
  }
  const aus: Record<string, Json> = {};
  for (const [name, inhalt] of Object.entries(wert as Record<string, Json>)) {
    aus[name] = wertkarteDeutsch(inhalt);
  }
  return aus;
}

function wertkarteEnglisch(wert: Json): Json {
  if (Array.isArray(wert)) return wert.map(wertkarteEnglisch);
  if (wert === null || typeof wert !== "object") {
    if (wert === "an") return true;
    if (wert === "aus") return false;
    return wert;
  }
  const aus: Record<string, Json> = {};
  for (const [name, inhalt] of Object.entries(wert as Record<string, Json>)) {
    aus[name] = wertkarteEnglisch(inhalt);
  }
  return aus;
}
