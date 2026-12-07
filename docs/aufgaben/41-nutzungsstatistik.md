# Aufgabe 41: Anonyme Nutzungsstatistik

## Ziel

Der Betreiber soll sehen, **welche Tools gut genutzt werden und welche nicht**,
um gezielt nachzufragen, was besser werden muss. Mehr nicht: keine Auswertung
von Personen oder Geräten.

Heute protokolliert nur der Client die Aufrufe (`crates/client/src/protokoll.rs`,
7 Tage). Der Client verdichtet sie künftig zu **anonymen Tageszählern** und
schickt sie dem Server; der Server **summiert nur**.

## Grundsätze (Abnahme hängt daran)

1. **Anonym.** Der Bericht enthält keine Geräte-, Benutzer-, Host- oder
   Sitzungskennung, keine Argumente, keine Antworten, keine Fehlertexte, keine
   frei wählbaren Namen. Der Server authentifiziert das Gerät (gegen Spam),
   **speichert und protokolliert aber nicht, wer berichtet hat** – auch nicht in
   der Prüfspur, im Zugriffslog (`spur`) oder in `tracing`. Er addiert die
   Zähler in Summen; einzelne Berichte bleiben nicht erhalten.
2. **Grob statt fein.** Nur Tageszähler (UTC-Tag), nur abgeschlossene Tage, einmal
   am Tag versendet mit zufälligem Versatz. So lässt sich ein Bericht nicht über
   die Uhrzeit einem Gerät zuordnen.
3. **Abschaltbar.** Firmenvorgabe `UsageReport` (an/aus, Standard an) wie
   `ServerUrl`; dazu ein Schalter im Client (Standard an). Die Vorgabe geht vor.
   Der Client zeigt sichtbar an, ob und was gesendet wird.
4. **Keine Wirkung auf Aufrufe.** Zählen darf nie einen Aufruf verlangsamen oder
   scheitern lassen (wie das Protokoll).

## Vertrag (`crates/protocol`, hier ausdrücklich erlaubt)

`POST {PRAEFIX}/geraet/nutzung` (v2-Name englisch, z. B. `/device/usage`, wie die
anderen Wege über `fassung.weg`), Gerät-Token, Antwort **204**.

```jsonc
{
  "reportId": "uuid v4, zufällig je Bericht",   // nur für Idempotenz
  "day": "2026-12-06",                          // UTC, abgeschlossen, höchstens 7 Tage alt
  "rows": [
    {
      "entry": "abap",                          // EintragId
      "tool": "abap_read",                      // [a-z0-9_]{1,128}
      "agent": "claude-code",                   // feste Aufzählung, s. u.
      "calls": 12,
      "errors": 1,
      "duration": [3, 6, 2, 1, 0]               // Anzahl je Dauerklasse
    }
  ]
}
```

- **Agent** als feste Aufzählung, nie freier Text: `claude-code`, `claude-desktop`,
  `codex`, `pi`, `cursor`, `vscode`, `other`. Die Zuordnung aus dem `clientInfo`
  des MCP-Clients steht im Client an einer Stelle mit Tests.
- **Dauerklassen**, additiv: `< 100 ms`, `< 1 s`, `< 5 s`, `< 30 s`, `≥ 30 s`.
  (Median/P95 lassen sich nicht addieren; Klassen schon.)
- Eingebaute Tools (`quiver__…`) zählen unter Eintrag `quiver` mit.
- JSON-Schlüssel englisch camelCase.

Server prüft und lehnt ab (400): Tag in der Zukunft oder älter als 7 Tage, mehr
als 2000 Zeilen, Körper größer als 256 KiB, Tool-Name nicht im Muster,
`errors > calls`, Summe `duration` ≠ `calls`. Unbekannter Eintrag: Zeile
verwerfen, Rest annehmen. Doppelte `reportId` (innerhalb von 10 Tagen): 204 ohne
erneutes Zählen. Drossel: höchstens 20 Berichte je Gerät und Tag, nur im
Speicher.

## Server

- Tabelle `nutzung (day, entry, tool, agent, calls, errors, d0..d4, PRIMARY KEY
  (day, entry, tool, agent))`, Einfügen = Addieren (`ON CONFLICT DO UPDATE`).
  Tabelle `nutzung_berichte (report_id PRIMARY KEY, day)` nur für die
  Idempotenz, ohne Bezug zum Gerät; älter als 10 Tage löschen.
- Aufbewahrung der Summen: 400 Tage, danach löschen (beim Start und täglich).
- Migration wie die übrigen Tabellen in `speicher.rs`, mit Test.
- `GET {PRAEFIX}/admin/nutzung?from=YYYY-MM-DD&to=YYYY-MM-DD` (nur Admin):
  - je Eintrag und Tool: Aufrufe, Fehler, Fehlerquote, Dauerklassen, Verlauf je Tag,
  - je Agent: Aufrufe,
  - **ungenutzt:** Einträge der Bibliothek (und, wo der Server die Tool-Namen
    eines Eintrags kennt, dessen Tools) ohne einen Aufruf im Zeitraum.

## Client

- Zähler im Speicher je (Tag, Eintrag, Tool, Agent), gefüttert an derselben
  Stelle, an der heute `aufruf_schreiben` aufgerufen wird. Persistiert in
  `usage.json` im Profilordner (Rechte wie `state.json`, atomar schreiben),
  damit ein Neustart nichts verliert. Höchstens 8 Tage, Älteres verwerfen.
- Versand: abgeschlossene Tage, einmal täglich nach zufälligem Versatz
  (0–6 h nach Mitternacht UTC bzw. nach dem Start), nur wenn verbunden. Bei 204
  löschen, sonst später erneut mit **derselben** `reportId`.
- Schalter in den Einstellungen des Fensters: „Anonyme Nutzungsstatistik
  senden“ mit einer Zeile Erklärung (welche Daten, wofür) und dem Hinweis, wenn
  die Firma es vorgibt (dann gesperrt). Hand-Cursor auf Klickbarem.
- Vorgabe `UsageReport` in `vorgaben.rs` (Registry/Managed Preferences/
  `policy.json`), in `verteilung/vorgaben/quiver.admx` + beide `.adml`, in der
  `.mobileconfig` und in `policy.json`.

## Admin-Oberfläche (Vue, `admin/`)

Neue Ansicht **„Nutzung“** in der Navigation (nur Admin):
- Zeitraum 7 / 30 / 90 Tage.
- Tabelle Eintrag → Tools aufklappbar: Aufrufe, Trend (kleine Linie je Tag),
  Fehlerquote (ab 10 % hervorgehoben), Dauerverteilung als schmaler Balken.
  Sortierbar, Standard: Aufrufe absteigend.
- Abschnitt **„Nicht genutzt“** im Zeitraum.
- Anteil je Agent als einfacher Balken.
- Leerer Zustand mit Erklärung („Clients senden einmal täglich; erste Zahlen ab
  morgen“).
- Bestehende Bausteine und Stil der anderen Ansichten verwenden; keine neue
  Diagramm-Bibliothek (SVG von Hand reicht).

## Doku

- `docs/client.de.md` und `docs/client.md`: Abschnitt Nutzungsstatistik –
  genau welche Felder gesendet werden, und welche nicht.
- `docs/intune.de.md`, `docs/betrieb.de.md`: Vorgabe `UsageReport`.
- `docs/api.de.md`/`docs/api.md`: beide Wege.
- `SPEC.md`: Weg in der Tabelle ergänzen (hier erlaubt).

## Tests (alle lokal, nie gegen echte Dienste)

- Protokoll: Serde rund, Validierung (jede Ablehnung oben einzeln).
- Server: Addieren zweier Berichte, Idempotenz, unbekannter Eintrag, Aufbewahrung,
  Admin-Abfrage inkl. „ungenutzt“, Nicht-Admin → 403, **kein Geräte-Bezug in der
  Datenbank** (Test liest alle Spalten der neuen Tabellen), kein Eintrag in der
  Prüfspur.
- Client: Zählen, Dauerklassen, Agent-Zuordnung, Persistenz über Neustart,
  Versand nur abgeschlossener Tage, Wiederholung mit gleicher `reportId`,
  Vorgabe aus → nichts wird gesendet, Schalter aus → nichts wird gesendet.
- Vue: vorhandene Testart des Admin-Ordners nutzen (falls vorhanden), sonst
  Build grün.

## Prüfbefehl

`cargo fmt --all --check && cargo clippy --all-targets -- -D warnings && cargo test --workspace`
und im Ordner `admin/` Build plus Tests, wie in `CONTRIBUTING.md` beschrieben.
