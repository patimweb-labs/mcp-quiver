import { ue } from "../sprache";
// Der eine Weg zum Server: JSON rein, JSON raus, Fehler im Vertrag
// (`{ fehler: "…" }`).
//
// Seit ADR 0002 gibt es keinen Admin-Token mehr. Die Anmeldung liegt in einem
// HttpOnly-Cookie (`quiver_sitzung`), das der Browser selbst mitschickt –
// deshalb `credentials: "same-origin"` und nirgends ein `Authorization`-Kopf.
// Nichts wird im Browser gespeichert (kein `localStorage`, kein
// `sessionStorage`). Ändernde Anfragen tragen zusätzlich `X-Quiver: 1`; der
// Server verlangt das zusammen mit einem passenden `Origin` (CSRF, Aufgabe 20).
//
// Ein 401 ist kein gewöhnlicher Fehler: die Verwaltung wirft die Sitzung weg
// und zeigt wieder die Anmeldung. Dafür meldet sich dieses Modul bei einem
// Beobachter an – die Ansichten müssen 401 nicht selbst behandeln.

import { etag } from "../logik/etag";
import { nachDeutsch, nachEnglisch } from "./uebersetzung";

import type {
  Anmeldearten,
  AuthStand,
  BenutzerAendern,
  BenutzerGruppe,
  BenutzerSicht,
  Code,
  CodeAnlegen,
  Eintrag,
  EintragId,
  Einrichten,
  EntraAusweis,
  EntraGruppe,
  FreigabeAnfrage,
  GeraetAendern,
  GeraetStand,
  Programm,
  Gruppe,
  GruppeId,
  Gruppenmitglied,
  GruppenRolleAendern,
  Ich,
  MeinGeraet,
  MeinGeraetAendern,
  MeinProfil,
  MeinTool,
  NutzungStand,
  PruefspurEintrag,
  PruefspurStand,
  Rolle,
  Satz,
  SatzId,
  Ueberblick,
  UpdateStand,
  ZuordnungAendern,
} from "./typen";

export const API_BASIS = "/api/v2";
/** Der Browser-Weg der Anmeldung; liegt auf derselben Wurzel wie die Seite. */
export const AUTH_BASIS = "/auth";

export class ApiFehler extends Error {
  readonly status: number;

  constructor(status: number, text: string) {
    super(text);
    this.name = "ApiFehler";
    this.status = status;
  }
}

/** Text für die Ansicht: die Meldung des Servers, sonst etwas Lesbares. */
export function fehlertext(fehler: unknown): string {
  if (fehler instanceof ApiFehler) return fehler.message;
  if (fehler instanceof Error) return fehler.message;
  return String(fehler);
}

let beiNichtAngemeldet: (() => void) | null = null;

/** Wird beim 401 gerufen (einmal je Antwort). */
export function aufNichtAngemeldet(beobachter: (() => void) | null): void {
  beiNichtAngemeldet = beobachter;
}

type Methode = "GET" | "POST" | "PUT" | "PATCH" | "DELETE";

/** Ändernde Methoden brauchen `Origin` und `X-Quiver: 1` (Rust: `ist_aendernd`). */
export function ist_aendernd(methode: Methode): boolean {
  return methode !== "GET";
}

/**
 * Die Köpfe einer Anfrage. Kein `Authorization`, kein Token: die Sitzung ist
 * ein Cookie. `X-Quiver: 1` steht nur an ändernden Anfragen, weil GET ihn nicht
 * braucht – und ein Kopf, den niemand prüft, ist eine Lüge.
 */
export function kopfzeilen(
  methode: Methode,
  mitRumpf: boolean,
): Record<string, string> {
  const aus: Record<string, string> = { Accept: "application/json" };
  if (mitRumpf) aus["Content-Type"] = "application/json";
  if (ist_aendernd(methode)) aus["X-Quiver"] = "1";
  return aus;
}

interface Anfrage {
  methode?: Methode;
  rumpf?: unknown;
  /** Zusätzliche Köpfe, etwa `If-Match` beim Speichern. */
  koepfe?: Record<string, string>;
  /**
   * `true` für Wege, bei denen ein 401 ein gewöhnlicher Fehler ist (Anmelden,
   * Einrichten, Abmelden): dort gibt es keine Sitzung, die ablaufen könnte.
   */
  ohneRueckfall?: boolean;
}

/** Die Meldung des Servers aus einer Fehlerantwort, sonst `null`. */
async function server_text(antwort: Response): Promise<string | null> {
  try {
    const rumpf = (await antwort.json()) as { error?: unknown; fehler?: unknown };
    if (typeof rumpf.error === "string" && rumpf.error.length > 0) {
      return rumpf.error;
    }
    if (typeof rumpf.fehler === "string" && rumpf.fehler.length > 0) {
      return rumpf.fehler;
    }
  } catch {
    // Kein JSON im Fehlerfall: der Status reicht als Meldung.
  }
  return null;
}

async function anfrage<T>(pfad: string, optionen: Anfrage = {}): Promise<T> {
  const methode = optionen.methode ?? "GET";
  const rumpf =
    optionen.rumpf === undefined
      ? undefined
      : JSON.stringify(nachEnglisch(optionen.rumpf));

  let antwort: Response;
  try {
    antwort = await fetch(pfad, {
      method: methode,
      headers: { ...kopfzeilen(methode, rumpf !== undefined), ...optionen.koepfe },
      body: rumpf,
      // Nur die eigene Herkunft bekommt das Sitzungscookie; kein CORS.
      credentials: "same-origin",
      // Ein Zwischenspeicher dürfte keine Antwort mit Sitzung zeigen.
      cache: "no-store",
    });
  } catch {
    throw new ApiFehler(0, ue("Server nicht erreichbar."));
  }

  if (antwort.status === 401) {
    const text = await server_text(antwort);
    if (!optionen.ohneRueckfall) beiNichtAngemeldet?.();
    throw new ApiFehler(
      401,
      text ?? ue("Die Anmeldung ist abgelaufen. Bitte erneut anmelden."),
    );
  }

  if (!antwort.ok) {
    const text =
      (await server_text(antwort)) ??
      ue("Der Server antwortet mit {0}.", antwort.status);
    throw new ApiFehler(antwort.status, text);
  }

  if (antwort.status === 204) return undefined as T;
  return nachDeutsch(await antwort.json()) as T;
}

const pfad = (teil: string): string => encodeURIComponent(teil);

// --------------------------------------------------------------- Anmeldung

/**
 * `GET /auth/stand` (Aufgabe 25, offen). Antwort:
 * `{ eingerichtet, einrichtung: "offen"|"geschlossen"|null, code_noetig, entra }`.
 *
 * Ein älterer Server kennt den Weg nicht und antwortet 404: dann gibt es
 * `null`, und die Verwaltung bleibt bei der Anmeldung.
 */
export async function stand(): Promise<AuthStand | null> {
  try {
    return await anfrage<AuthStand>(`${AUTH_BASIS}/status`, {
      ohneRueckfall: true,
    });
  } catch (fehler) {
    if (fehler instanceof ApiFehler && fehler.status === 404) return null;
    throw fehler;
  }
}

/** `GET /api/v1/sign-in-methods` → `{ entra, root }` (Aufgabe 20). */
export function anmeldearten(): Promise<Anmeldearten> {
  return anfrage<Anmeldearten>(`${API_BASIS}/sign-in-methods`, {
    ohneRueckfall: true,
  });
}

/** `POST /auth/einrichten {email, passwort, code?}` → `Ich` und Cookie. */
export function einrichten(daten: Einrichten): Promise<Ich> {
  return anfrage<Ich>(`${AUTH_BASIS}/setup`, {
    methode: "POST",
    rumpf: daten,
    ohneRueckfall: true,
  });
}

/** `POST /api/v1/auth/root {email, passwort}` → `Ich` und Cookie. */
export function anmelden(email: string, passwort: string): Promise<Ich> {
  return anfrage<Ich>(`${API_BASIS}/auth/root`, {
    methode: "POST",
    rumpf: { email, passwort },
    ohneRueckfall: true,
  });
}

/** `GET /api/v1/auth/me` → wer ist angemeldet? `null` heißt: niemand. */
export async function ich(): Promise<Ich | null> {
  try {
    return await anfrage<Ich>(`${API_BASIS}/auth/me`, { ohneRueckfall: true });
  } catch (fehler) {
    if (fehler instanceof ApiFehler && fehler.status === 401) return null;
    throw fehler;
  }
}

/** `POST /api/v1/auth/sign-out` → 204; die Sitzung ist auch am Server weg. */
export async function abmelden(): Promise<void> {
  try {
    await anfrage<void>(`${API_BASIS}/auth/sign-out`, {
      methode: "POST",
      ohneRueckfall: true,
    });
  } catch (fehler) {
    // Ohne Sitzung gibt es nichts zu löschen; alles andere ist ein Fehler.
    if (fehler instanceof ApiFehler && fehler.status === 401) return;
    throw fehler;
  }
}

/**
 * Die Adresse für „Mit Microsoft anmelden“. Der Browser folgt ihr selbst
 * (Weiterleitung zu Entra und zurück), deshalb ein Link und kein `fetch`.
 */
export const MICROSOFT_ANMELDUNG = `${AUTH_BASIS}/admin/start`;

// ------------------------------------------------------------- Verwaltung

/**
 * Die ETags der geladenen Stände, je Art und Kennung.
 *
 * Sie entstehen beim Laden aus dem Inhalt (dieselbe Rechnung wie im Server,
 * `logik/etag.ts`) und gehen beim Speichern als `If-Match` mit. Weicht der
 * Stand inzwischen ab, antwortet der Server mit 409 und die Ansicht lädt neu.
 */
class Staende {
  private karte = new Map<string, string>();

  merken(art: string, id: string, wert: unknown): void {
    // Der Server rechnet das ETag über die englische v2-Form; die innere
    // deutsche Sicht wird dafür zurückübersetzt.
    this.karte.set(`${art}:${id}`, etag(nachEnglisch(wert)));
  }

  /** Kopf für eine Änderung; leer, wenn der Stand unbekannt ist (neu). */
  kopf(art: string, id: string): Record<string, string> {
    const wert = this.karte.get(`${art}:${id}`);
    return wert ? { "If-Match": wert } : {};
  }
}

/** Der Client der Verwaltung; die Sitzung steckt im Cookie. */
export class Client {
  private staende = new Staende();
  // ------------------------------------------------------------ Überblick

  ueberblick(): Promise<Ueberblick> {
    return anfrage<Ueberblick>(`${API_BASIS}/admin/overview`);
  }

  // ------------------------------------------------------------ Einträge

  async eintraege(): Promise<Eintrag[]> {
    const liste = await anfrage<Eintrag[]>(`${API_BASIS}/admin/entries`);
    for (const eintrag of liste) {
      this.staende.merken("eintrag", eintrag.id, eintrag);
    }
    return liste;
  }

  async eintragSetzen(eintrag: Eintrag): Promise<Eintrag> {
    const gespeichert = await anfrage<Eintrag>(
      `${API_BASIS}/admin/entries/${pfad(eintrag.id)}`,
      {
        methode: "PUT",
        rumpf: eintrag,
        koepfe: this.staende.kopf("eintrag", eintrag.id),
      },
    );
    this.staende.merken("eintrag", gespeichert.id, gespeichert);
    return gespeichert;
  }

  eintragLoeschen(id: EintragId): Promise<void> {
    return anfrage<void>(`${API_BASIS}/admin/entries/${pfad(id)}`, {
      methode: "DELETE",
    });
  }

  /** server.json als geprüftes JSON-Objekt (der Server liest es aus). */
  eintragImportieren(serverJson: unknown): Promise<Eintrag> {
    return anfrage<Eintrag>(`${API_BASIS}/admin/entries/import`, {
      methode: "POST",
      rumpf: serverJson,
    });
  }

  // --------------------------------------------------------------- Sätze

  async saetze(): Promise<Satz[]> {
    const liste = await anfrage<Satz[]>(`${API_BASIS}/admin/sets`);
    for (const satz of liste) {
      this.staende.merken("satz", satz.id, satz);
    }
    return liste;
  }

  satzVorschau(satz: Satz): Promise<{
    changed: number; gained: number; lost: number; conflicts: number;
  }> {
    return anfrage(`${API_BASIS}/admin/sets/${pfad(satz.id)}/preview`, {
      methode: "POST",
      rumpf: satz,
    });
  }

  async satzSetzen(satz: Satz): Promise<Satz> {
    const gespeichert = await anfrage<Satz>(
      `${API_BASIS}/admin/sets/${pfad(satz.id)}`,
      {
        methode: "PUT",
        rumpf: satz,
        koepfe: this.staende.kopf("satz", satz.id),
      },
    );
    this.staende.merken("satz", gespeichert.id, gespeichert);
    return gespeichert;
  }

  satzLoeschen(id: SatzId): Promise<void> {
    return anfrage<void>(`${API_BASIS}/admin/sets/${pfad(id)}`, {
      methode: "DELETE",
    });
  }

  // ------------------------------------------------- Entra-Ausweis

  /**
   * `GET /admin/entra-certificate`: Geheimnis, Zertifikat oder keins, mit
   * Ablauf und Warnung (Aufgabe 23). Ältere Server kennen den Weg nicht
   * (404); dann gibt es `null`.
   */
  async entraAusweis(): Promise<EntraAusweis | null> {
    try {
      return await anfrage<EntraAusweis>(`${API_BASIS}/admin/entra-certificate`);
    } catch (fehler) {
      if (fehler instanceof ApiFehler && fehler.status === 404) return null;
      throw fehler;
    }
  }

  // ------------------------------------------------------------- Gruppen

  async gruppen(): Promise<Gruppe[]> {
    const liste = await anfrage<Gruppe[]>(`${API_BASIS}/admin/groups`);
    for (const gruppe of liste) {
      this.staende.merken("gruppe", gruppe.id, gruppe);
    }
    return liste;
  }

  async gruppeSetzen(gruppe: Gruppe): Promise<Gruppe> {
    const gespeichert = await anfrage<Gruppe>(
      `${API_BASIS}/admin/groups/${pfad(gruppe.id)}`,
      {
        methode: "PUT",
        rumpf: gruppe,
        koepfe: this.staende.kopf("gruppe", gruppe.id),
      },
    );
    this.staende.merken("gruppe", gespeichert.id, gespeichert);
    return gespeichert;
  }

  gruppeLoeschen(id: GruppeId): Promise<void> {
    return anfrage<void>(`${API_BASIS}/admin/groups/${pfad(id)}`, {
      methode: "DELETE",
    });
  }

  /** Gesehene und gelöschte Entra-Gruppen (Aufgabe 23). */
  entraGruppen(): Promise<EntraGruppe[]> {
    return anfrage<EntraGruppe[]>(`${API_BASIS}/admin/entra-groups`);
  }

  /** Eine gelöschte Entra-Gruppe wieder aufnehmen (ohne Sätze). */
  entraGruppeAufnehmen(id: string): Promise<EntraGruppe> {
    return anfrage<EntraGruppe>(
      `${API_BASIS}/admin/entra-groups/${pfad(id)}`,
      { methode: "PUT", rumpf: { aufnehmen: true } },
    );
  }

  // -------------------------------------------------------------- Updates

  /** Stand der Update-Prüfung (Aufgabe 34). */
  updates(): Promise<UpdateStand> {
    return anfrage<UpdateStand>(`${API_BASIS}/admin/updates`);
  }

  // -------------------------------------------------------------- Geräte

  /**
   * Welche Programme der Server für welche Systeme bereithält (Aufgabe 37).
   *
   * Geändert wird hier nichts: was gilt, entscheiden die Dateien im Ordner
   * (nur root am Server).
   */
  async programme(): Promise<Programm[]> {
    return anfrage<Programm[]>(`${API_BASIS}/admin/programs`);
  }

  async geraete(): Promise<GeraetStand[]> {
    const liste = await anfrage<GeraetStand[]>(`${API_BASIS}/admin/devices`);
    // Der Vergleichswert ist der Gerätestand (Name, Gruppen, Sperre), nicht die
    // Anzeige drumherum (Revision, Verbindung ändern sich laufend).
    for (const stand of liste) {
      this.staende.merken("geraet", stand.geraet.id, stand.geraet);
    }
    return liste;
  }

  async geraetSetzen(
    id: string,
    aenderung: GeraetAendern,
  ): Promise<GeraetStand> {
    const stand = await anfrage<GeraetStand>(
      `${API_BASIS}/admin/devices/${pfad(id)}`,
      {
        methode: "PUT",
        rumpf: aenderung,
        koepfe: this.staende.kopf("geraet", id),
      },
    );
    this.staende.merken("geraet", stand.geraet.id, stand.geraet);
    return stand;
  }

  geraetLoeschen(id: string): Promise<void> {
    return anfrage<void>(`${API_BASIS}/admin/devices/${pfad(id)}`, {
      methode: "DELETE",
    });
  }

  /** Einmal-Code zum Einbinden eines Geräts. */
  codeAnlegen(daten: CodeAnlegen): Promise<Code> {
    return anfrage<Code>(`${API_BASIS}/admin/codes`, {
      methode: "POST",
      rumpf: daten,
    });
  }

  // ------------------------- Geräteanmeldung per Bestätigung (Aufgabe 40)

  /** `GET /admin/approval-requests` – die offenen Anfragen. */
  async freigabeAnfragen(): Promise<FreigabeAnfrage[]> {
    return anfrage<FreigabeAnfrage[]>(`${API_BASIS}/admin/approval-requests`);
  }

  /** `POST …/{id}/approve` mit den Gruppen, in die das Gerät kommt. */
  freigabeBestaetigen(
    id: string,
    gruppen: GruppeId[],
  ): Promise<FreigabeAnfrage> {
    return anfrage<FreigabeAnfrage>(
      `${API_BASIS}/admin/approval-requests/${pfad(id)}/approve`,
      { methode: "POST", rumpf: { groups: gruppen } },
    );
  }

  /** `POST …/{id}/deny` – ablehnen. */
  freigabeAblehnen(id: string): Promise<FreigabeAnfrage> {
    return anfrage<FreigabeAnfrage>(
      `${API_BASIS}/admin/approval-requests/${pfad(id)}/deny`,
      { methode: "POST" },
    );
  }

  // -------------------------------------------------------------- Benutzer

  benutzer(): Promise<BenutzerSicht[]> {
    return anfrage<BenutzerSicht[]>(`${API_BASIS}/admin/users`);
  }

  /** Rolle ändern, sperren oder entsperren; nur die gesetzten Felder wirken. */
  benutzerSetzen(
    oid: string,
    aenderung: BenutzerAendern,
  ): Promise<BenutzerSicht> {
    return anfrage<BenutzerSicht>(`${API_BASIS}/admin/users/${pfad(oid)}`, {
      methode: "PUT",
      rumpf: aenderung,
    });
  }

  benutzerLoeschen(oid: string): Promise<void> {
    return anfrage<void>(`${API_BASIS}/admin/users/${pfad(oid)}`, {
      methode: "DELETE",
    });
  }

  /** Refresh-Token sofort einlösen und die Gruppen neu bestimmen. */
  benutzerPruefen(oid: string): Promise<BenutzerSicht> {
    return anfrage<BenutzerSicht>(
      `${API_BASIS}/admin/users/${pfad(oid)}/check`,
      { methode: "POST" },
    );
  }

  // ------------------------------------------- Gruppen von Hand (Aufgabe 33)

  /** `GET /admin/users/{oid}/gruppen` – mit Herkunft. */
  benutzerGruppen(oid: string): Promise<BenutzerGruppe[]> {
    return anfrage<BenutzerGruppe[]>(
      `${API_BASIS}/admin/users/${pfad(oid)}/groups`,
    );
  }

  /**
   * Eine Zugehörigkeit von Hand setzen oder entfernen; antwortet mit dem neuen
   * Stand. `selbstBestaetigt` ist nötig, wenn sich ein Admin selbst die letzte
   * Gruppe nimmt.
   */
  benutzerGruppeSetzen(
    oid: string,
    gruppe: GruppeId,
    vorhanden: boolean,
    selbstBestaetigt = false,
  ): Promise<BenutzerGruppe[]> {
    const rumpf: ZuordnungAendern = { vorhanden };
    if (selbstBestaetigt) rumpf.selbst_bestaetigt = true;
    return anfrage<BenutzerGruppe[]>(
      `${API_BASIS}/admin/users/${pfad(oid)}/groups/${pfad(gruppe)}`,
      { methode: "PUT", rumpf },
    );
  }

  /** `GET /admin/groups/{id}/members` – mit Herkunft. */
  gruppeMitglieder(gruppe: GruppeId): Promise<Gruppenmitglied[]> {
    return anfrage<Gruppenmitglied[]>(
      `${API_BASIS}/admin/groups/${pfad(gruppe)}/members`,
    );
  }

  /** Ein Mitglied von Hand hinzufügen oder entfernen (dieselbe Zeile). */
  gruppeMitgliedSetzen(
    gruppe: GruppeId,
    oid: string,
    vorhanden: boolean,
    selbstBestaetigt = false,
  ): Promise<Gruppenmitglied[]> {
    const rumpf: ZuordnungAendern = { vorhanden };
    if (selbstBestaetigt) rumpf.selbst_bestaetigt = true;
    return anfrage<Gruppenmitglied[]>(
      `${API_BASIS}/admin/groups/${pfad(gruppe)}/members/${pfad(oid)}`,
      { methode: "PUT", rumpf },
    );
  }

  // --------------------------------------------------------- Entra-Gruppen

  /** Anzeigename einer gesehenen Entra-Gruppe (die Id bleibt der Schlüssel). */
  entraGruppeSetzen(id: string, anzeigename: string | null): Promise<EntraGruppe> {
    return anfrage<EntraGruppe>(
      `${API_BASIS}/admin/entra-groups/${pfad(id)}`,
      { methode: "PUT", rumpf: { anzeigename } },
    );
  }

  // -------------------------------------------- Die eigene Sicht (Aufgabe 24)

  /** `GET /me/profile`: eigenes Profil, eigene Gruppen, Zähler. */
  meinProfil(): Promise<MeinProfil> {
    return anfrage<MeinProfil>(`${API_BASIS}/me/profile`);
  }

  /** `GET /me/tools`: die eigenen Tools – nur Titel und Beschreibung. */
  meineTools(): Promise<MeinTool[]> {
    return anfrage<MeinTool[]>(`${API_BASIS}/me/tools`);
  }

  /** `GET /me/devices`: die eigenen Geräte. */
  meineGeraete(): Promise<MeinGeraet[]> {
    return anfrage<MeinGeraet[]>(`${API_BASIS}/me/devices`);
  }

  /** `PUT /me/devices/{id}`: das eigene Gerät umbenennen. */
  meinGeraetSetzen(id: string, name: string): Promise<MeinGeraet> {
    const rumpf: MeinGeraetAendern = { name };
    return anfrage<MeinGeraet>(`${API_BASIS}/me/devices/${pfad(id)}`, {
      methode: "PUT",
      rumpf,
    });
  }

  /** `DELETE /me/devices/{id}`: das eigene Gerät abmelden. */
  meinGeraetAbmelden(id: string): Promise<void> {
    return anfrage<void>(`${API_BASIS}/me/devices/${pfad(id)}`, {
      methode: "DELETE",
    });
  }

  /**
   * `PUT /admin/groups/{id}/role` (Aufgabe 24): die Rolle für alle
   * Mitglieder. Ohne `selbstBestaetigt` antwortet der Server mit 409 und der
   * Zahl der Betroffenen in der Meldung.
   */
  gruppeRolleSetzen(
    gruppe: GruppeId,
    rolle: Rolle | null,
    selbstBestaetigt = false,
  ): Promise<Gruppe> {
    const rumpf: GruppenRolleAendern = { rolle };
    if (selbstBestaetigt) rumpf.selbst_bestaetigt = true;
    return anfrage<Gruppe>(`${API_BASIS}/admin/groups/${pfad(gruppe)}/role`, {
      methode: "PUT",
      rumpf,
    });
  }

  // -------------------------------------------------------------- Prüfspur

  /** Die letzten `limit` Einträge, neueste zuerst. */
  pruefspur(limit: number): Promise<PruefspurEintrag[]> {
    return anfrage<PruefspurEintrag[]>(
      `${API_BASIS}/admin/audit?limit=${encodeURIComponent(String(limit))}`,
    );
  }

  /** Hängen die Zeilen der Prüfspur aneinander? */
  pruefspurStand(): Promise<PruefspurStand> {
    return anfrage<PruefspurStand>(`${API_BASIS}/admin/audit/status`);
  }

  // ------------------------------------------------- Nutzungsstatistik (41)

  /**
   * `GET /admin/usage?from=…&to=…`: welche Werkzeuge in diesem Zeitraum
   * benutzt wurden – als Summe, ohne Gerät und ohne Person.
   */
  nutzung(von: string, bis: string): Promise<NutzungStand> {
    return anfrage<NutzungStand>(
      `${API_BASIS}/admin/usage?from=${pfad(von)}&to=${pfad(bis)}`,
    );
  }
}
