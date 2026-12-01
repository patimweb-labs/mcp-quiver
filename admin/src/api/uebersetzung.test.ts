import { describe, expect, it } from "vitest";

import { nachDeutsch, nachEnglisch } from "./uebersetzung";

describe("Übersetzung an der Grenze", () => {
  it("macht aus der englischen v2-Antwort die innere deutsche Form", () => {
    const antwort = nachDeutsch({
      device: { id: "d1", name: "Rechner", groups: [], locked: false },
      desiredRevision: "r1",
      lastSeen: null,
      connected: true,
    });
    expect(antwort).toEqual({
      geraet: { id: "d1", name: "Rechner", gruppen: [], gesperrt: false },
      soll_revision: "r1",
      zuletzt_gesehen: null,
      verbunden: true,
    });
  });

  it("übersetzt Tag-Werte und lässt Feldnamen in Ruhe", () => {
    const eintrag = nachDeutsch({
      id: "echo",
      title: "Echo",
      fields: [
        { name: "password", description: "", source: "secret", kind: "switch", default: true },
      ],
      values: { password: true, titel: "bleibt" },
      active: true,
    }) as Record<string, unknown>;
    expect(eintrag.titel).toBe("Echo");
    expect(eintrag.aktiv).toBe(true);
    const feld = (eintrag.felder as Record<string, unknown>[])[0];
    expect(feld.beschreibung).toBe("");
    expect(feld.quelle).toBe("geheim");
    expect(feld.art).toBe("schalter");
    expect(feld.standard).toBe("an");
    // Wertkarte: Schlüssel bleiben, Wahrheitswerte werden `an`/`aus`.
    expect(eintrag.werte).toEqual({ password: "an", titel: "bleibt" });
  });

  it("schickt Änderungen englisch und Wahrheitswerte als Bool", () => {
    const rumpf = nachEnglisch({
      titel: "Echo",
      aktiv: true,
      werte: { schalter: "an", text: "hallo" },
      quelle: "geheim",
      art: "schalter",
    });
    expect(rumpf).toEqual({
      title: "Echo",
      active: true,
      values: { schalter: true, text: "hallo" },
      source: "secret",
      kind: "switch",
    });
  });

  it("lässt die Anmeldung und die Ersteinrichtung unverändert", () => {
    expect(nachDeutsch({ configured: false, setup: "open", codeRequired: true })).toEqual({
      eingerichtet: false,
      einrichtung: "offen",
      code_noetig: true,
    });
  });
});
