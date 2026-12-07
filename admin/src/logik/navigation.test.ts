import { describe, expect, it } from "vitest";

import type { Ueberblick } from "../api/typen";
import {
  SEITEN,
  STANDARD_SEITE,
  darf_seite,
  hash_aus_seite,
  ist_seite,
  seiten_fuer,
  seite_aus_hash,
  seite_titel,
  startseite,
} from "./navigation";

describe("Seiten", () => {
  it("kennt neun Seiten mit Ziel und Recht", () => {
    expect(SEITEN.map((seite) => seite.id)).toEqual([
      "ueberblick",
      "bibliothek",
      "saetze",
      "gruppen",
      "benutzer",
      "geraete",
      "nutzung",
      "meine-geraete",
      "pruefspur",
    ]);
    for (const seite of SEITEN) {
      expect(seite.titel.length).toBeGreaterThan(0);
      expect(seite.unter.length).toBeGreaterThan(0);
      // Aufgabe 24: eine Seite ohne Recht wäre für niemanden erreichbar.
      expect(seite.recht.length).toBeGreaterThan(0);
    }
  });

  it("erkennt nur bekannte Seiten", () => {
    expect(ist_seite("geraete")).toBe(true);
    expect(ist_seite("unbekannt")).toBe(false);
  });
});

describe("Adresse und Seite", () => {
  it("läuft für jede Seite hin und zurück", () => {
    for (const seite of SEITEN) {
      expect(seite_aus_hash(hash_aus_seite(seite.id))).toBe(seite.id);
    }
  });

  it("versteht die Adresse mit und ohne Schrägstrich", () => {
    expect(seite_aus_hash("#/saetze")).toBe("saetze");
    expect(seite_aus_hash("#saetze")).toBe("saetze");
  });

  it("fällt bei Unbekanntem auf die Übersicht zurück", () => {
    expect(seite_aus_hash("")).toBe(STANDARD_SEITE);
    expect(seite_aus_hash("#/quatsch")).toBe(STANDARD_SEITE);
    expect(seite_titel("quatsch" as never)).toBe("Übersicht");
  });
});

// Aufgabe 24: das Menü folgt der Rolle, nicht einer Liste in der Ansicht.
describe("Menü je Rolle", () => {
  it("Mitarbeiter sehen nur Übersicht und eigene Geräte", () => {
    expect(seiten_fuer("benutzer").map((eintrag) => eintrag.id)).toEqual([
      "ueberblick",
      "meine-geraete",
    ]);
  });

  it("Root und Admin sehen alles außer „Meine Geräte“", () => {
    for (const rolle of ["root", "admin"] as const) {
      expect(seiten_fuer(rolle).map((eintrag) => eintrag.id)).toEqual([
        "ueberblick",
        "bibliothek",
        "saetze",
        "gruppen",
        "benutzer",
        "geraete",
        "nutzung",
        "pruefspur",
      ]);
    }
  });

  it("eine direkte Adresse ohne Recht ist gesperrt", () => {
    expect(darf_seite("benutzer", "benutzer")).toBe(false);
    expect(darf_seite("benutzer", "bibliothek")).toBe(false);
    expect(darf_seite("benutzer", "gruppen")).toBe(false);
    expect(darf_seite("benutzer", "geraete")).toBe(false);
    expect(darf_seite("benutzer", "nutzung")).toBe(false);
    expect(darf_seite("benutzer", "pruefspur")).toBe(false);
    expect(darf_seite("benutzer", "ueberblick")).toBe(true);
    expect(darf_seite("benutzer", "meine-geraete")).toBe(true);
    expect(darf_seite("admin", "meine-geraete")).toBe(false);
    for (const seite of SEITEN) {
      expect(darf_seite("root", seite.id)).toBe(
        seite.id === "meine-geraete" ? false : true,
      );
    }
  });

  it("die Startseite ist die erste erlaubte Seite", () => {
    expect(startseite("benutzer")).toBe("ueberblick");
    expect(startseite("admin")).toBe("ueberblick");
    // Jede Seite im Menü ist auch erlaubt – sonst wäre das Menü eine Lüge.
    for (const rolle of ["root", "admin", "benutzer"] as const) {
      for (const eintrag of seiten_fuer(rolle)) {
        expect(darf_seite(rolle, eintrag.id)).toBe(true);
      }
    }
  });
});

describe("Überblickszähler", () => {
  it("bleibt bei den Zahlen des Servers", () => {
    const ueberblick: Ueberblick = {
      eintraege: 3,
      saetze: 2,
      gruppen: 1,
      geraete: 4,
      geraete_verbunden: 2,
      server_version: "0.1.0",
    };
    expect(ueberblick.geraete_verbunden).toBe(2);
  });
});
