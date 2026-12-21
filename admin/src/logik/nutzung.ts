import { ue, sprache } from "../sprache";
// Die Nutzungsstatistik als reine Rechnung (Aufgabe 41): Zeitraum, Sortierung,
// Fehlerquote, Dauerbalken, Trend und Agentenanteile.
//
// Die Ansicht entscheidet nichts – sie zeigt, was hier steht. Alles bekommt
// „heute" als Parameter, damit es ohne Uhr prüfbar ist.

import type { AgentArt, NutzungEintrag, NutzungStand, NutzungTag } from "../api/intern";

/** Die Zeiträume, die die Ansicht anbietet (Tage einschließlich heute). */
export const ZEITRAEUME = [7, 30, 90] as const;
export type Zeitraum = (typeof ZEITRAEUME)[number];

/** Wonach sortiert wird. */
export type Sortierschluessel = "aufrufe" | "eintrag" | "fehlerquote" | "dauer";
export type Richtung = "auf" | "ab";

/** Ein Tag im Format `JJJJ-MM-TT` (UTC), `tage` Tage vor `heute`. */
export function tag_vor(heute: string, tage: number): string {
  const datum = new Date(`${heute}T00:00:00Z`);
  if (Number.isNaN(datum.getTime())) return heute;
  datum.setUTCDate(datum.getUTCDate() - tage);
  return datum.toISOString().slice(0, 10);
}

/** Der Zeitraum für die Abfrage: von … bis (einschließlich heute). */
export function zeitraum(tage: Zeitraum, heute: string): { von: string; bis: string } {
  return { von: tag_vor(heute, tage - 1), bis: heute };
}

/** Heute in UTC als `JJJJ-MM-TT` – derselbe Tag, den der Server rechnet. */
export function heute_utc(jetzt: Date = new Date()): string {
  return jetzt.toISOString().slice(0, 10);
}

/** Die Fehlerquote 0…1; ohne Aufrufe 0. */
export function fehlerquote(aufrufe: number, fehlerzahl: number): number {
  if (aufrufe <= 0) return 0;
  return Math.min(1, Math.max(0, fehlerzahl / aufrufe));
}

/** Ab dieser Quote wird sie hervorgehoben (10 %). */
export const QUOTE_HERVOR = 0.1;

/** Ist die Fehlerquote auffällig? (ab 10 %, wie in der Aufgabe) */
export function quote_auffaellig(aufrufe: number, fehlerzahl: number): boolean {
  return aufrufe >= 1 && fehlerquote(aufrufe, fehlerzahl) >= QUOTE_HERVOR;
}

/** `12,3 %` – eine Nachkommastelle, deutsches Komma. */
export function quote_text(aufrufe: number, fehlerzahl: number): string {
  const quote = fehlerquote(aufrufe, fehlerzahl) * 100;
  if (sprache.value === "en") return `${quote.toFixed(1)}%`;
  return `${quote.toFixed(1).replace(".", ",")} %`;
}

/** Die Namen der Dauerklassen, in der Reihenfolge des Vertrags. */
export const DAUERKLASSEN = [
  "< 100 ms",
  "< 1 s",
  "< 5 s",
  "< 30 s",
  "≥ 30 s",
] as const;

export interface Dauerstueck {
  /** Der Name der Klasse. */
  name: string;
  /** Der Anteil 0…1. */
  anteil: number;
  /** Wie viele Aufrufe in dieser Klasse liegen. */
  anzahl: number;
}

/**
 * Die Dauerklassen als Balkenstücke. Klassen ohne Aufrufe fallen weg, damit
 * der Balken nicht aus lauter Nichts besteht; die Anteile bleiben trotzdem auf
 * **alle** Aufrufe bezogen (dann ist der Balken kürzer – das ist ehrlich).
 */
export function dauer_stuecke(dauer: number[]): Dauerstueck[] {
  const gesamt = dauer.reduce((summe, anzahl) => summe + Math.max(0, anzahl), 0);
  if (gesamt === 0) return [];
  return dauer
    .map((anzahl, i) => ({
      name: DAUERKLASSEN[i] ?? ue("Klasse {0}", i + 1),
      anzahl: Math.max(0, anzahl),
      anteil: Math.max(0, anzahl) / gesamt,
    }))
    .filter((stueck) => stueck.anzahl > 0);
}

/**
 * Der Verlauf für die kleine Linie: ein Punkt je Tag des Zeitraums, auch für
 * Tage ohne Aufrufe (sonst sähe eine Lücke wie ein Einbruch aus).
 */
export function verlauf(tage: NutzungTag[], von: string, bis: string): number[] {
  const zahlen = new Map<string, number>();
  for (const tag of tage) zahlen.set(tag.tag, tag.aufrufe);
  const punkte: number[] = [];
  let lauf = new Date(`${von}T00:00:00Z`);
  const ende = new Date(`${bis}T00:00:00Z`);
  if (Number.isNaN(lauf.getTime()) || Number.isNaN(ende.getTime())) {
    return tage.map((tag) => tag.aufrufe);
  }
  // Höchstens so viele Punkte, wie der Zeitraum Tage hat (kein Endloslauf bei
  // kaputten Daten).
  for (let i = 0; i <= 400 && lauf.getTime() <= ende.getTime(); i += 1) {
    punkte.push(zahlen.get(lauf.toISOString().slice(0, 10)) ?? 0);
    lauf = new Date(lauf.getTime() + 86_400_000);
  }
  return punkte;
}

/**
 * Ein `d`-Pfad für den Verlauf in einem Kasten `breite` × `hoehe`.
 *
 * Kein Diagramm, nur eine Linie: von Tag zu Tag verbunden, oben der höchste
 * Wert. Alles bei Null ergibt eine flache Linie am unteren Rand.
 */
export function verlauf_pfad(
  punkte: number[],
  breite: number,
  hoehe: number,
): string {
  if (punkte.length === 0) return "";
  const hoechster = Math.max(1, ...punkte);
  const schritt = punkte.length > 1 ? breite / (punkte.length - 1) : 0;
  return punkte
    .map((wert, i) => {
      const x = i * schritt;
      const y = hoehe - (wert / hoechster) * hoehe;
      return `${i === 0 ? "M" : "L"}${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");
}

/** Ein Anteil je Agent – ein Balkenstück, keine Torte. */
export interface Agentenanteil {
  agent: AgentArt;
  aufrufe: number;
  anteil: number;
  name: string;
}

/** Die Anzeigenamen der Agenten (feste Aufzählung, nie ein freier Name). */
export const AGENT_NAMEN: Record<AgentArt, string> = {
  "claude-code": "Claude Code",
  "claude-desktop": "Claude Desktop",
  codex: "Codex",
  pi: "pi",
  cursor: "Cursor",
  vscode: "VS Code",
  other: ue("Andere"),
};

/** Die Aufrufe je Agent als Anteile (absteigend, Summe 1). */
export function agentenanteile(
  agenten: { agent: AgentArt; aufrufe: number }[],
): Agentenanteil[] {
  const gesamt = agenten.reduce((summe, eintrag) => summe + Math.max(0, eintrag.aufrufe), 0);
  return agenten
    .map((eintrag) => ({
      agent: eintrag.agent,
      aufrufe: eintrag.aufrufe,
      anteil: gesamt > 0 ? Math.max(0, eintrag.aufrufe) / gesamt : 0,
      name: AGENT_NAMEN[eintrag.agent] ?? ue("Andere"),
    }))
    .sort((a, b) => b.aufrufe - a.aufrufe);
}

/** Wonach die Tabelle steht; die Reihenfolge ist die der Aufgabe. */
export function sortiere(
  eintraege: NutzungEintrag[],
  schluessel: Sortierschluessel,
  richtung: Richtung,
): NutzungEintrag[] {
  const wert = (eintrag: NutzungEintrag): number | string => {
    switch (schluessel) {
      case "eintrag":
        return eintrag.eintrag;
      case "fehlerquote":
        return fehlerquote(eintrag.aufrufe, eintrag.fehlerzahl);
      case "dauer": {
        // Die schweren Aufrufe zählen: ein Werkzeug, das oft lange braucht,
        // steht oben.
        const gesamt = eintrag.dauer.reduce((summe, anzahl) => summe + anzahl, 0);
        if (gesamt === 0) return 0;
        return (eintrag.dauer[3] + eintrag.dauer[4]) / gesamt;
      }
      case "aufrufe":
      default:
        return eintrag.aufrufe;
    }
  };
  const kopie = [...eintraege];
  kopie.sort((a, b) => {
    const links = wert(a);
    const rechts = wert(b);
    const vergleich =
      typeof links === "string" || typeof rechts === "string"
        ? String(links).localeCompare(String(rechts), sprache.value)
        : links - rechts;
    if (vergleich !== 0) return richtung === "ab" ? -vergleich : vergleich;
    // Gleiche Werte: Eintrag und Werkzeug entscheiden – immer aufsteigend,
    // damit die Reihenfolge nicht bei jedem Zeichnen springt.
    return (
      a.eintrag.localeCompare(b.eintrag, sprache.value) ||
      a.werkzeug.localeCompare(b.werkzeug, sprache.value)
    );
  });
  return kopie;
}

/** Ist nichts passiert? Dann erklärt die Ansicht, warum. */
export function ist_leer(stand: NutzungStand): boolean {
  return stand.eintraege.length === 0;
}

/** Die Einträge, aufgeklappt nach Eintrag (für die Tabelle mit Zeilen). */
export interface Eintragsgruppe {
  eintrag: string;
  aufrufe: number;
  fehlerzahl: number;
  werkzeuge: NutzungEintrag[];
}

/** Die Zeilen nach Eintrag bündeln; die Reihenfolge der Zeilen bleibt. */
export function nach_eintrag(eintraege: NutzungEintrag[]): Eintragsgruppe[] {
  const gruppen = new Map<string, Eintragsgruppe>();
  for (const eintrag of eintraege) {
    const vorhanden = gruppen.get(eintrag.eintrag);
    if (vorhanden) {
      vorhanden.aufrufe += eintrag.aufrufe;
      vorhanden.fehlerzahl += eintrag.fehlerzahl;
      vorhanden.werkzeuge.push(eintrag);
      continue;
    }
    gruppen.set(eintrag.eintrag, {
      eintrag: eintrag.eintrag,
      aufrufe: eintrag.aufrufe,
      fehlerzahl: eintrag.fehlerzahl,
      werkzeuge: [eintrag],
    });
  }
  return [...gruppen.values()];
}
