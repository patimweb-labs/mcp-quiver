import { ue } from "../sprache";
// Rollen als Daten (Aufgabe 24). Die Ansichten zählen keine Rollen auf und
// prüfen keine Namen: Sie lesen diese Tabelle. Kommt eine Rolle dazu, wird
// hier ein Eintrag ergänzt – Filter, Anzeige und Rang folgen von selbst.
//
// Der Server bleibt die Wahrheit über Rechte (`Rolle::rechte` in
// `quiver-domain`, geprüft in `crates/server/src/zugriff.rs`). Hier steht
// dieselbe Tabelle für Menü und Anzeige; ein Test vergleicht beide Seiten.

import type { Recht, Rolle } from "../api/typen";
import type { Ton } from "./ton";

export interface RollenEintrag {
  wert: Rolle;
  /** Was im Kopf und in der Tabelle steht. */
  titel: string;
  /** Kurze Erklärung für Filter und Rückfragen. */
  unter: string;
  /** Höher gilt: Bei mehreren Wegen gewinnt die höchste Rolle. */
  rang: number;
  /** Notzugang: nicht änderbar, nicht löschbar (ADR 0002). */
  fest: boolean;
  /** Bedeutung der Farbe in der Tabelle. */
  ton: Ton;
  /**
   * Die Rechte dieser Rolle (Spiegel von `Rolle::rechte` in `quiver-domain`,
   * Aufgabe 24). Menüs und Adressen fragen danach, nie nach dem Rang.
   */
  rechte: Recht[];
  /** Rolle, die der Knopf setzt; `null` oder weggelassen heißt: kein Wechsel. */
  wechsel?: Rolle | null;
}

/** Root und Admin dürfen alles; der Unterschied ist der Schutz, nicht das Recht. */
const RECHTE_ALLE: Recht[] = [
  "eigenes-sehen",
  "eigene-geraete",
  "verwalten",
  "benutzer-verwalten",
  "rollen-vergeben",
  "pruefspur-sehen",
];

export const ROLLEN: readonly RollenEintrag[] = [
  {
    wert: "root",
    titel: "Root",
    get unter() { return ue("Notzugang ohne Entra; nicht änderbar"); },
    rang: 2,
    fest: true,
    ton: "akzent",
    rechte: RECHTE_ALLE,
    wechsel: null,
  },
  {
    wert: "admin",
    titel: "Admin",
    get unter() { return ue("darf Bibliothek, Gruppen, Geräte und Benutzer verwalten"); },
    rang: 1,
    fest: false,
    ton: "normal",
    rechte: RECHTE_ALLE,
    wechsel: "benutzer",
  },
  {
    wert: "benutzer",
    get titel() { return ue("Mitarbeiter"); },
    get unter() { return ue("sieht eigene Geräte und zugewiesene Tools"); },
    rang: 0,
    fest: false,
    ton: "leise",
    rechte: ["eigenes-sehen", "eigene-geraete"],
    wechsel: "admin",
  },
];

export const ROLLE_TEXT = Object.fromEntries(
  ROLLEN.map((eintrag) => [eintrag.wert, eintrag.titel]),
) as Record<Rolle, string>;

export function rolle_eintrag(rolle: Rolle): RollenEintrag {
  return (
    ROLLEN.find((eintrag) => eintrag.wert === rolle) ??
    ROLLEN[ROLLEN.length - 1]
  );
}

export function rollen_text(rolle: Rolle): string {
  return rolle_eintrag(rolle).titel;
}

export function rang(rolle: Rolle): number {
  return rolle_eintrag(rolle).rang;
}

/** Ist die Rolle fest (Root)? Dann gibt es keine Aktionen. */
export function rolle_fest(rolle: Rolle): boolean {
  return rolle_eintrag(rolle).fest;
}

/** Darf diese Rolle dieses Recht? Ein Nachschlagen, kein Rangvergleich. */
export function darf(rolle: Rolle, recht: Recht): boolean {
  return rolle_eintrag(rolle).rechte.includes(recht);
}

/** Darf diese Rolle die Verwaltung (Bibliothek, Sätze, Gruppen, Geräte)? */
export function darf_verwalten(rolle: Rolle): boolean {
  return darf(rolle, "verwalten");
}

/** Alle Rechte der Rolle – für Hinweise und Tests. */
export function rechte(rolle: Rolle): Recht[] {
  return [...rolle_eintrag(rolle).rechte];
}

/** Die Farbe einer Rolle in der Tabelle. */
export function rolle_ton(rolle: Rolle): Ton {
  return rolle_eintrag(rolle).ton;
}

/** Was die Rolle bedeutet – für Hinweise und Rückfragen. */
export function rolle_unter(rolle: Rolle): string {
  return rolle_eintrag(rolle).unter;
}

/** Der Teil einer Sicht, der die Herkunft der Rolle nennt. */
export interface Herkunftstraeger {
  rolle: Rolle;
  rolle_herkunft?: string | null;
}

/**
 * „Admin über Gruppe Betrieb“ (Aufgabe 24) – oder `""`, wenn die Rolle am
 * Benutzer selbst steht.
 */
export function rolle_herkunft_text(stand: Herkunftstraeger): string {
  const herkunft = stand.rolle_herkunft;
  if (!herkunft) return "";
  return ue("{0} über Gruppe {1}", rollen_text(stand.rolle), herkunft);
}

/** Die höhere von zwei Rollen (der Server nimmt die höchste). */
export function hoehere_rolle(a: Rolle, b: Rolle): Rolle {
  return rang(a) >= rang(b) ? a : b;
}
