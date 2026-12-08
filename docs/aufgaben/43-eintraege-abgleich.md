# Aufgabe 43: Server gleicht die Einträge der eigenen Tools ab

## Ziel

Die Bibliothekseinträge der eigenen Werkzeuge (ABAP, DevOps, …) liegen in der
Datenbank und bleiben auf dem Stand ihres ersten Imports (0.1.0), obwohl das
Abbild quiver-tools 0.9.0 mitbringt. Neue Felder (der Schalter `execute`) und
`connectionTest` erreichen niemanden, und der Import lehnt einen vorhandenen
Eintrag ab. Der Server soll die Einträge beim Start auf den Stand des Abbilds
bringen.

## Ablauf

1. **Abbild.** `verteilung/programme.sh` lädt neben den Archiven das Asset
   `ENTRIES.json` derselben `QUIVER_TOOLS_VERSION`, prüft es gegen
   `SHA256SUMS` (wie die Programme) und legt es nach
   `<ZIEL>/ENTRIES.json` – im Abbild `/opt/quiver/tools/ENTRIES.json`, neben
   den Programmen. Fehlt das Asset (ältere Releases), baut das Abbild weiter
   und sagt es im Log.

   ```json
   { "version": "0.9.0", "entries": [ <Ausgabe von quiver-<tool> eintrag>, … ] }
   ```

   Jeder Eintrag ist das, was `quiver-<tool> eintrag` ausgibt: ein `Eintrag`
   mit deutschen Schlüsseln (`titel`, `felder`, `mehrfach` …), den `Eintrag`
   über seine Aliase liest. Ein `server.json` wird ersatzweise über
   `quiver_bibliothek::importieren` gelesen. (Die erste Fassung las nur
   `server.json` und verwarf auf dem Server alle 15 Einträge.)

2. **Abgleich beim Start** (`crates/server/src/abgleich.rs`), für jeden
   Eintrag der Datei:
   - Gibt es in der Datenbank einen Eintrag mit derselben `id`, ist er
     `herkunft = eigen`, und ist seine `version` (Semver) **kleiner** als die
     gelieferte → ersetzen (über `importieren` gelesen, mit
     `grenzen::eintrag_pruefen` geprüft). **`aktiv` bleibt** (Abschalten durch
     den Admin), `herkunft` bleibt `eigen`.
   - Gleiche oder höhere Fassung, `herkunft = fremd`, oder keine `id` in der
     Datenbank → nichts tun. **Ein Abbild legt keine Werkzeuge an.**
   - Je Ersetzung: eine Zeile in der Prüfspur (Art `abgleich`, Akteur `server`,
     „Eintrag abap aus quiver-tools 0.9.0 abgeglichen (0.1.0 → 0.9.0)“), eine
     Info-Zeile im Log; danach **einmal** `melde_aenderung`.
   - Fehler brechen den Start nicht ab: fehlende Datei, kaputte Datei, ein
     ungültiger Eintrag → Warnung im Log, betroffener Eintrag unverändert.
   - Sätze und Werte bleiben unangetastet (`schalter_normalisieren` gilt
     weiter).

3. **Verwaltung.** Der Abgleich läuft beim Start, ein Hinweis „neuere Fassung
   liegt bereit“ ist damit unnötig. Die Prüfspur zeigt die neue Art `abgleich`
   mit eigenem Namen (`admin/src/logik/pruefspur.ts`). Ein egui-Gegenstück zur
   Bibliothek gibt es nicht (das Fenster ist der Client).

4. **Doku.** `docs/betrieb*.md` (Abschnitt „Die eigenen Einträge der
   Bibliothek“), `SPEC.md` §4.

## Regeln

- Keine neue Abhängigkeit: der Semver-Vergleich steht in `abgleich.rs`
  (`ist_neuer`, mit Tests). Was sich nicht als Fassung lesen lässt
  (`unbekannt`, leer), ersetzt nichts.
- Die Suche gilt nur dort, wo die Programme liegen (`QUIVER_PROGRAMS` bzw.
  `/opt/quiver/tools`) – der Datenordner ist keine Quelle.
- Öffentliches Repo: keine Firmen-, Personen- oder Systemnamen.

## Tests

`crates/server/src/abgleich.rs` (Einheit, Datenbank im Speicher):

- ältere Fassung wird ersetzt, `aktiv = false` bleibt, `connectionTest` und
  neue `mehrfach`-Felder kommen an,
- gleiche/höhere Fassung bleibt, `fremd` bleibt, unbekannte `id` wird nicht
  angelegt,
- ungültiger Eintrag lässt den Rest weiterlaufen, fehlende Datei ist kein
  Fehler, kaputte Datei ist einer,
- der Prüfspur-Eintrag entsteht (Art, Akteur, Text),
- Semver: `0.9.9 < 0.9.10`, `0.9 < 0.9.0`, `1.0.0-rc.1 < 1.0.0`,
  `unbekannt` ersetzt nichts.

`crates/server/tests/abgleich.rs` (Abnahme über die API): Start ersetzt den
veralteten Eintrag, legt keinen neuen an, lässt `fremd` in Ruhe, schreibt die
Prüfspur; kaputte und fehlende Datei starten weiter.

`crates/server/tests/verteilung.rs`: `ENTRIES.json` landet neben den
Programmen, fehlt sie, baut das Abbild weiter und sagt es, eine falsche
Prüfsumme bricht ab, bevor entpackt wird.

## Offen

- Der Abgleich läuft nur beim Start; eine geänderte `ENTRIES.json` im laufenden
  Server wird nicht bemerkt (bewusst: sonst könnte ein Schreibfehler im Ordner
  die Bibliothek mitten im Betrieb ändern).
- Die Verwaltung zeigt nicht an, mit welcher quiver-tools-Fassung abgeglichen
  wurde. Das bräuchte ein Feld in `/admin/ueberblick` (v1-Vertrag plus
  Übersetzungstabelle plus goldene Abzüge) – für den Nutzen zu teuer; der
  Prüfspur-Eintrag nennt die Fassung.
