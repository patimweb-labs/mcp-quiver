import { describe, it, expect, afterEach } from "vitest";
import { sprache, spracheAus, ue } from "./sprache";
import { seite_titel } from "./logik/navigation";
import { rollen_text } from "./logik/rollen";
import { THEMA_TEXT } from "./logik/thema";
import { quote_text } from "./logik/nutzung";
import en from "./en.json";

describe("Sprache der Verwaltung", () => {
  afterEach(() => { sprache.value = "de"; });

  it("wechselt auch die Navigation, Rollen und Formate", () => {
    expect(spracheAus("fr")).toBe("de");
    expect(seite_titel("geraete")).toBe("Geräte");
    sprache.value = "en";
    expect(seite_titel("geraete")).toBe("Devices");
    expect(rollen_text("benutzer")).toBe("Member");
    expect(THEMA_TEXT.dark).toBe("Dark");
    expect(quote_text(4, 1)).toBe("25.0%");
    expect(ue("Gerät {0} gespeichert.", "Geräte {0}")).toBe("Saved device Geräte {0}.");
  });

  it("behält alle Platzhalter und übersetzt keine Nutzdaten", () => {
    const slots = (text: string) => (text.match(/\{\d+\}/g) ?? []).sort();
    for (const [de, text] of Object.entries(en)) {
      expect(text.trim()).not.toBe("");
      expect(slots(text), de).toEqual(slots(de));
    }
  });
});
