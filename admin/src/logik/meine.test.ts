import { describe, expect, it } from "vitest";

import type { MeinGeraet } from "../api/typen";
import { bestaetigungsfrage, geraet_hinweis, geraet_lage } from "./meine";

function geraet(teil: Partial<MeinGeraet> = {}): MeinGeraet {
  return {
    id: "g1",
    name: "Arbeitsrechner",
    gesperrt: false,
    verbunden: false,
    zuletzt_gesehen: null,
    tools: 0,
    ...teil,
  };
}

describe("eigenes Gerät in Worten", () => {
  it("gesperrt geht vor verbunden", () => {
    expect(geraet_lage(geraet({ gesperrt: true, verbunden: true }))).toEqual({
      text: "gesperrt",
      ton: "warnung",
    });
  });

  it("verbunden und nicht verbunden sind unterscheidbar", () => {
    expect(geraet_lage(geraet({ verbunden: true })).ton).toBe("gut");
    expect(geraet_lage(geraet()).ton).toBe("leise");
  });

  it("zählt die laufenden Tools in Worten", () => {
    expect(geraet_hinweis(geraet())).toContain("Noch kein Tool");
    expect(geraet_hinweis(geraet({ tools: 1 }))).toBe(
      "Ein Tool läuft auf diesem Gerät.",
    );
    expect(geraet_hinweis(geraet({ tools: 3 }))).toBe(
      "3 Tools laufen auf diesem Gerät.",
    );
    expect(geraet_hinweis(geraet({ gesperrt: true, tools: 3 }))).toContain(
      "Gesperrt",
    );
  });

  it("die Rückfrage nennt den Namen und die Folge", () => {
    const text = bestaetigungsfrage(geraet());
    expect(text).toContain("Arbeitsrechner");
    expect(text).toContain("neu einbinden");
  });
});
