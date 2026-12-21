import { ref } from "vue";
import englisch from "./en.json";

export type Sprache = "de" | "en";
export const speicher = "quiver-lang";
export function spracheAus(wert?: string | null): Sprache {
  return wert === "en" ? "en" : "de";
}

function start(): Sprache {
  try {
    return spracheAus(localStorage.getItem(speicher));
  } catch {
    return "de";
  }
}

export const sprache = ref<Sprache>(start());
export function waehleSprache(wert: string): void {
  sprache.value = spracheAus(wert);
  document.documentElement.lang = sprache.value;
  try {
    localStorage.setItem(speicher, sprache.value);
  } catch {
    // In privaten Fenstern bleibt die Auswahl für diese Sitzung erhalten.
  }
}

/** Nur feste Texte übersetzen. Namen und andere Werte erst danach einsetzen. */
export function ue(text: keyof typeof englisch, ...werte: unknown[]): string {
  const vorlage = sprache.value === "en" ? englisch[text] : text;
  return vorlage.replace(/\{(\d+)\}/g, (_, i) => String(werte[Number(i)]));
}
