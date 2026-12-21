import { ue } from "../sprache";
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
    return { text: ue("gesperrt"), ton: "warnung" };
  }
  if (geraet.verbunden) {
    return { text: ue("verbunden"), ton: "gut" };
  }
  return { text: ue("nicht verbunden"), ton: "leise" };
}

/** Was auf dem Gerät läuft — ohne Zahl, wenn nichts läuft. */
export function geraet_hinweis(geraet: MeinGeraet): string {
  if (geraet.gesperrt) {
    return ue("Gesperrt: dieses Gerät bekommt keine Tools. Die Verwaltung kann die Sperre aufheben.");
  }
  if (geraet.tools === 0) {
    return ue("Noch kein Tool läuft auf diesem Gerät.");
  }
  return geraet.tools === 1
    ? ue("Ein Tool läuft auf diesem Gerät.")
    : ue("{0} Tools laufen auf diesem Gerät.", geraet.tools);
}

/** Die Rückfrage vor dem Abmelden: was passiert danach? */
export function bestaetigungsfrage(geraet: MeinGeraet): string {
  return (
    ue("„{0}“ wird am Server abgemeldet. ", geraet.name) +
    ue("Das Gerät bekommt danach keine Tools mehr und muss sich neu einbinden.")
  );
}
