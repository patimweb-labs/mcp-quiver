import { describe, expect, it } from "vitest";

import type { NutzungEintrag } from "../api/intern";
import {
  agentenanteile,
  dauer_stuecke,
  fehlerquote,
  heute_utc,
  nach_eintrag,
  quote_auffaellig,
  quote_text,
  sortiere,
  tag_vor,
  verlauf,
  verlauf_pfad,
  zeitraum,
} from "./nutzung";

function eintrag(
  name: string,
  werkzeug: string,
  aufrufe: number,
  fehlerzahl: number,
  dauer: number[] = [aufrufe, 0, 0, 0, 0],
): NutzungEintrag {
  return { eintrag: name, werkzeug, aufrufe, fehlerzahl, dauer, tage: [] };
}

describe("Zeitraum und Tag", () => {
  it("rechnet den Tag vor heute in UTC", () => {
    expect(tag_vor("2026-12-06", 0)).toBe("2026-12-06");
    expect(tag_vor("2026-12-06", 1)).toBe("2026-12-05");
    expect(tag_vor("2026-03-01", 1)).toBe("2026-02-28");
    // Über den Jahreswechsel.
    expect(tag_vor("2026-01-01", 1)).toBe("2025-12-31");
  });

  it("nimmt die letzten 7, 30 oder 90 Tage einschließlich heute", () => {
    expect(zeitraum(7, "2026-12-06")).toEqual({
      von: "2026-11-30",
      bis: "2026-12-06",
    });
    expect(zeitraum(30, "2026-12-06").von).toBe("2026-11-07");
    expect(zeitraum(90, "2026-12-06").von).toBe("2026-09-08");
  });

  it("nimmt heute als UTC-Tag, nicht als Ortszeit", () => {
    expect(heute_utc(new Date("2026-12-06T23:30:00Z"))).toBe("2026-12-06");
    expect(heute_utc(new Date("2026-12-06T00:30:00Z"))).toBe("2026-12-06");
  });
});

describe("Fehlerquote", () => {
  it("rechnet den Anteil und schreibt ihn mit Komma", () => {
    expect(fehlerquote(200, 25)).toBeCloseTo(0.125);
    expect(quote_text(200, 25)).toBe("12,5 %");
    expect(quote_text(0, 0)).toBe("0,0 %");
    // Mehr Fehler als Aufrufe gibt es nicht; die Quote bleibt bei 1.
    expect(fehlerquote(2, 5)).toBe(1);
  });

  it("hebt ab 10 Prozent hervor", () => {
    expect(quote_auffaellig(100, 9)).toBe(false);
    expect(quote_auffaellig(100, 10)).toBe(true);
    expect(quote_auffaellig(10, 1)).toBe(true);
    // Ohne Aufrufe ist nichts auffällig.
    expect(quote_auffaellig(0, 0)).toBe(false);
  });
});

describe("Dauerbalken", () => {
  it("macht aus den Klassen Anteile, ohne leere Stücke", () => {
    const stuecke = dauer_stuecke([6, 3, 0, 1, 0]);
    expect(stuecke.map((stueck) => stueck.name)).toEqual(["< 100 ms", "< 1 s", "< 30 s"]);
    expect(stuecke.map((stueck) => stueck.anzahl)).toEqual([6, 3, 1]);
    expect(stuecke[0].anteil).toBeCloseTo(0.6);
    expect(stuecke.reduce((summe, stueck) => summe + stueck.anteil, 0)).toBeCloseTo(1);
  });

  it("bleibt leer, wenn nichts gemessen wurde", () => {
    expect(dauer_stuecke([0, 0, 0, 0, 0])).toEqual([]);
    expect(dauer_stuecke([])).toEqual([]);
  });
});

describe("Verlauf", () => {
  it("füllt fehlende Tage mit Null", () => {
    const punkte = verlauf(
      [{ tag: "2026-12-05", aufrufe: 4, fehlerzahl: 0 }],
      "2026-12-04",
      "2026-12-06",
    );
    expect(punkte).toEqual([0, 4, 0]);
  });

  it("zeichnet eine Linie im Kasten", () => {
    const pfad = verlauf_pfad([0, 10, 5], 100, 20);
    expect(pfad).toBe("M0.0,20.0 L50.0,0.0 L100.0,10.0");
    // Alles bei Null: eine flache Linie am unteren Rand.
    expect(verlauf_pfad([0, 0], 10, 8)).toBe("M0.0,8.0 L10.0,8.0");
    expect(verlauf_pfad([], 10, 8)).toBe("");
  });
});

describe("Sortierung", () => {
  const liste = [
    eintrag("beta", "lesen", 10, 5),
    eintrag("alpha", "lesen", 10, 0),
    eintrag("gamma", "schreiben", 40, 2, [0, 0, 0, 20, 20]),
  ];

  it("sortiert nach Aufrufen, absteigend als Standard", () => {
    expect(sortiere(liste, "aufrufe", "ab").map((e) => e.eintrag)).toEqual([
      "gamma",
      "alpha",
      "beta",
    ]);
    expect(sortiere(liste, "aufrufe", "auf").map((e) => e.eintrag)).toEqual([
      "alpha",
      "beta",
      "gamma",
    ]);
  });

  it("sortiert nach Fehlerquote und nach schweren Aufrufen", () => {
    expect(sortiere(liste, "fehlerquote", "ab").map((e) => e.eintrag)[0]).toBe("beta");
    expect(sortiere(liste, "dauer", "ab").map((e) => e.eintrag)[0]).toBe("gamma");
    expect(sortiere(liste, "eintrag", "auf").map((e) => e.eintrag)).toEqual([
      "alpha",
      "beta",
      "gamma",
    ]);
  });
});

describe("Agenten und Gruppen", () => {
  it("rechnet Anteile je Agent und nennt sie aus der festen Liste", () => {
    const anteile = agentenanteile([
      { agent: "pi", aufrufe: 1 },
      { agent: "claude-code", aufrufe: 3 },
      { agent: "other", aufrufe: 0 },
    ]);
    expect(anteile[0]).toMatchObject({ agent: "claude-code", name: "Claude Code" });
    expect(anteile[0].anteil).toBeCloseTo(0.75);
    expect(anteile[1].anteil).toBeCloseTo(0.25);
    expect(anteile[2].anteil).toBe(0);
    expect(agentenanteile([])).toEqual([]);
  });

  it("bündelt die Werkzeuge je Eintrag mit Summen", () => {
    const gruppen = nach_eintrag([
      eintrag("abap", "lesen", 3, 0),
      eintrag("abap", "schreiben", 2, 1),
      eintrag("devops", "starten", 1, 0),
    ]);
    expect(gruppen.map((gruppe) => gruppe.eintrag)).toEqual(["abap", "devops"]);
    expect(gruppen[0]).toMatchObject({ aufrufe: 5, fehlerzahl: 1 });
    expect(gruppen[0].werkzeuge.map((w) => w.werkzeug)).toEqual(["lesen", "schreiben"]);
  });
});
