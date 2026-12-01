// Reine Rechnungen zur Geräteanmeldung per Bestätigung (Aufgabe 40).
//
// Die Ansicht entscheidet nichts: was offen ist, wie lange es noch gilt und
// wie eine Anfrage in einer Zeile heißt, steht hier – mit Tests.

import type { FreigabeAnfrage } from "../api/intern";

/** Die Anfragen, die noch auf eine Entscheidung warten (älteste zuerst). */
export function offene_anfragen(anfragen: FreigabeAnfrage[]): FreigabeAnfrage[] {
  return [...anfragen]
    .filter((anfrage) => anfrage.stand === "offen")
    .sort((a, b) => a.erstellt.localeCompare(b.erstellt));
}

/** Wie viele Anfragen warten? (Für die Zahl an der Navigation.) */
export function anzahl_offen(anfragen: FreigabeAnfrage[]): number {
  return offene_anfragen(anfragen).length;
}

/** Ist die Frist vorbei? Der Server entscheidet; das hier ist nur Anzeige. */
export function abgelaufen(anfrage: FreigabeAnfrage, jetzt: Date): boolean {
  const bis = Date.parse(anfrage.ablauf);
  if (Number.isNaN(bis)) return true;
  return jetzt.getTime() >= bis;
}

/**
 * Die Restzeit als `m:ss`, oder `null`, wenn die Frist vorbei ist.
 *
 * Gerechnet wird in ganzen Sekunden: eine Anzeige, die zwischen zwei Bildern
 * springt, wäre unruhig.
 */
export function restzeit(ablauf: string, jetzt: Date): string | null {
  const bis = Date.parse(ablauf);
  if (Number.isNaN(bis)) return null;
  const rest = Math.floor((bis - jetzt.getTime()) / 1000);
  if (rest <= 0) return null;
  const minuten = Math.floor(rest / 60);
  const sekunden = rest % 60;
  return `${minuten}:${String(sekunden).padStart(2, "0")}`;
}

/** Eine Zeile zum Vergleichen: „macos/arm64 · Client 0.8.2“. */
export function herkunft_zeile(anfrage: FreigabeAnfrage): string {
  const system = [anfrage.system, anfrage.arch].filter(Boolean).join("/");
  const fassung = anfrage.client_version.trim();
  const teile = [system, fassung ? `Client ${fassung}` : ""].filter(Boolean);
  return teile.length > 0 ? teile.join(" · ") : "—";
}
