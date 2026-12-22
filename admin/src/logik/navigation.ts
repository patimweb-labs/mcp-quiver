import { ue } from "../sprache";
// Die Seiten der Verwaltung und ihr Ort in der Adresse. Die Adresse ist der
// einzige Zustand, der einen Neuladen überlebt (datenorientiert, §2.1).

import type { Recht, Rolle, Seite } from "../api/typen";
import { darf, darf_verwalten } from "./rollen";

export const STANDARD_SEITE: Seite = "ueberblick";

export interface Seiteneintrag {
  id: Seite;
  titel: string;
  /** Für die Navigation: kurze Erklärung, was hier liegt. */
  unter: string;
  /**
   * Das Recht, ohne das die Seite nicht sichtbar ist (Aufgabe 24). Eine
   * direkte Adresse ohne dieses Recht zeigt „kein Zugriff“.
   */
  recht: Recht;
  /** Nur für Mitarbeiter: Root und Admin haben die Verwaltungsseite. */
  nur_mitarbeiter?: boolean;
}

export const SEITEN: Seiteneintrag[] = [
  {
    id: "ueberblick",
    get titel() { return ue("Übersicht"); },
    get unter() { return ue("Zähler und Probleme"); },
    recht: "eigenes-sehen",
  },
  {
    id: "bibliothek",
    get titel() { return ue("Bibliothek"); },
    get unter() { return ue("Einträge und Vorlagen"); },
    recht: "verwalten",
  },
  {
    id: "saetze",
    get titel() { return ue("Sätze"); },
    get unter() { return ue("Sammlungen mit Werten"); },
    recht: "verwalten",
  },
  {
    id: "gruppen",
    get titel() { return ue("Gruppen"); },
    get unter() { return ue("Sätze für Gerätegruppen"); },
    recht: "verwalten",
  },
  {
    id: "benutzer",
    get titel() { return ue("Benutzer"); },
    get unter() { return ue("Rollen, Zugang, Prüfung"); },
    recht: "benutzer-verwalten",
  },
  { id: "geraete", get titel() { return ue("Geräte"); }, get unter() { return ue("Stand, Gruppen, Zugang"); }, recht: "verwalten" },
  {
    id: "nutzung",
    get titel() { return ue("Nutzung"); },
    get unter() { return ue("Welche Werkzeuge genutzt werden"); },
    recht: "verwalten",
  },
  {
    id: "meine-geraete",
    get titel() { return ue("Meine Geräte"); },
    get unter() { return ue("Eigene Geräte umbenennen und abmelden"); },
    recht: "eigene-geraete",
    nur_mitarbeiter: true,
  },
  {
    id: "pruefspur",
    get titel() { return ue("Prüfspur"); },
    get unter() { return ue("Wer wann was getan hat"); },
    recht: "pruefspur-sehen",
  },
];

export function ist_seite(wert: string): wert is Seite {
  return SEITEN.some((eintrag) => eintrag.id === wert);
}

/** `#/geraete` → `geraete`; Unbekanntes wird die Übersicht. */
export function seite_aus_hash(hash: string): Seite {
  const wert = hash.replace(/^#\/?/, "").trim();
  return ist_seite(wert) ? wert : STANDARD_SEITE;
}

export function hash_aus_seite(seite: Seite): string {
  return `#/${seite}`;
}

/** Der Titel einer Seite, für Kopf und Dokumenttitel. */
export function seite_titel(seite: Seite): string {
  return SEITEN.find((eintrag) => eintrag.id === seite)?.titel ?? ue("Übersicht");
}

/**
 * Darf diese Rolle diese Seite sehen? (Aufgabe 24)
 *
 * Die Antwort kommt aus dem Recht der Seite, nicht aus einer Liste von Rollen:
 * kommt ein Recht dazu, ändert sich hier nichts.
 */
export function darf_seite(rolle: Rolle, seite: Seite): boolean {
  const eintrag = SEITEN.find((wert) => wert.id === seite);
  if (!eintrag) return false;
  if (eintrag.nur_mitarbeiter && darf_verwalten(rolle)) return false;
  return darf(rolle, eintrag.recht);
}

/**
 * Die Seiten, die diese Rolle im Menü sieht (Aufgabe 24): Mitarbeiter nur
 * Übersicht und Meine Geräte, Root und Admin alles.
 */
export function seiten_fuer(rolle: Rolle): Seiteneintrag[] {
  return SEITEN.filter((eintrag) => darf_seite(rolle, eintrag.id));
}

/** Die erste Seite, die diese Rolle darf – Ziel nach der Anmeldung. */
export function startseite(rolle: Rolle): Seite {
  return seiten_fuer(rolle)[0]?.id ?? STANDARD_SEITE;
}
