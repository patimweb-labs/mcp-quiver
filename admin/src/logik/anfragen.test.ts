import { describe, expect, it } from "vitest";

import type { FreigabeAnfrage } from "../api/intern";
import {
  abgelaufen,
  anzahl_offen,
  herkunft_zeile,
  offene_anfragen,
  restzeit,
} from "./anfragen";

function anfrage(teil: Partial<FreigabeAnfrage> = {}): FreigabeAnfrage {
  return {
    id: "a1",
    user_code: "K7QM-3XPA",
    geraet_name: "Rechner-01",
    system: "macos",
    arch: "arm64",
    client_version: "0.8.2",
    ip: "10.0.0.5",
    erstellt: "2026-01-01T10:00:00Z",
    ablauf: "2026-01-01T10:10:00Z",
    stand: "offen",
    ...teil,
  };
}

describe("offene Anfragen", () => {
  it("zählt und sortiert nur die offenen, älteste zuerst", () => {
    const liste = [
      anfrage({ id: "b", erstellt: "2026-01-01T10:05:00Z" }),
      anfrage({ id: "a", erstellt: "2026-01-01T10:01:00Z" }),
      anfrage({ id: "c", stand: "bestaetigt" }),
      anfrage({ id: "d", stand: "abgelehnt" }),
    ];
    expect(offene_anfragen(liste).map((eintrag) => eintrag.id)).toEqual([
      "a",
      "b",
    ]);
    expect(anzahl_offen(liste)).toBe(2);
    expect(anzahl_offen([])).toBe(0);
  });
});

describe("Frist", () => {
  const jetzt = new Date("2026-01-01T10:05:30Z");

  it("rechnet die Restzeit in Minuten und Sekunden", () => {
    expect(restzeit("2026-01-01T10:10:00Z", jetzt)).toBe("4:30");
    expect(restzeit("2026-01-01T10:05:31Z", jetzt)).toBe("0:01");
    expect(restzeit("2026-01-01T10:05:30Z", jetzt)).toBeNull();
    expect(restzeit("2026-01-01T10:05:00Z", jetzt)).toBeNull();
    expect(restzeit("keine Zeit", jetzt)).toBeNull();
  });

  it("kennt den Ablauf", () => {
    expect(abgelaufen(anfrage(), jetzt)).toBe(false);
    expect(abgelaufen(anfrage({ ablauf: "2026-01-01T10:05:00Z" }), jetzt)).toBe(
      true,
    );
    expect(abgelaufen(anfrage({ ablauf: "unsinn" }), jetzt)).toBe(true);
  });
});

describe("Zeile", () => {
  it("nennt System, Architektur und Client", () => {
    expect(herkunft_zeile(anfrage())).toBe("macos/arm64 · Client 0.8.2");
    expect(herkunft_zeile(anfrage({ client_version: "" }))).toBe("macos/arm64");
    expect(
      herkunft_zeile(anfrage({ system: "", arch: "", client_version: "" })),
    ).toBe("—");
  });
});
