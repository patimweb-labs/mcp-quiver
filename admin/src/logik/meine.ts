// Die eigene Geräteliste in Worte fassen (Aufgabe 24).
//
// Reine Rechnung: `MeineGeraete.vue` zeigt, was hier steht (AGENTS.md §2.4).
// Kein Zugriff auf den Client, keine Zeit — `zeitpunkt` rechnet selbst.

import type { MeinGeraet } from "../api/typen";
import type { Ton } from "./ton";

export interface Lage {
  text: string;
  ton: Ton;
}

/** Der Zustand eines eigenen Geräts in einem Satz. */
export function geraet_lage(geraet: MeinGeraet): Lage {
  if (geraet.gesperrt) {
    return { text: "gesperrt", ton: "warnung" };
  }
  if (geraet.verbunden) {
    return { text: "verbunden", ton: "gut" };
  }
  return { text: "nicht verbunden", ton: "leise" };
}

/** Was auf dem Gerät läuft — ohne Zahl, wenn nichts läuft. */
export function geraet_hinweis(geraet: MeinGeraet): string {
  if (geraet.gesperrt) {
    return "Gesperrt: dieses Gerät bekommt keine Tools. Die Verwaltung kann die Sperre aufheben.";
  }
  if (geraet.tools === 0) {
    return "Noch kein Tool läuft auf diesem Gerät.";
  }
  return geraet.tools === 1
    ? "Ein Tool läuft auf diesem Gerät."
    : `${geraet.tools} Tools laufen auf diesem Gerät.`;
}

/** Die Rückfrage vor dem Abmelden: was passiert danach? */
export function bestaetigungsfrage(geraet: MeinGeraet): string {
  return (
    `„${geraet.name}“ wird am Server abgemeldet. ` +
    "Das Gerät bekommt danach keine Tools mehr und muss sich neu einbinden."
  );
}
