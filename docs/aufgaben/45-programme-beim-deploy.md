# Aufgabe 45: Die Programme kommen beim Deploy, nicht mit dem Abbild

## Ziel

Das Abbild trug alle Werkzeug-Programme aller Systeme (mehrere hundert MB),
und jede neue Fassung von quiver-tools hieß: Dockerfile, Test und Doku
anheben, neues Server-Release, neues Abbild. Die Fassung soll dem Betrieb
gehören.

## Umsetzung

- `Dockerfile`: `ARG QUIVER_TOOLS_VERSION=` ist leer. Die Stufe `programme`
  bleibt; mit `--build-arg` baut sie die Programme wie bisher mit.
- Der Betrieb ruft `verteilung/programme.sh` mit `ZIEL=<ordner>` auf (dieselben
  Prüfungen: `SHA256SUMS`, `LISTE.json`, `ENTRIES.json`) und bindet den Ordner
  **nur lesbar** unter `/opt/quiver/tools` ein. `QUIVER_PROGRAMS` bleibt beim
  Standard.
- Die Regel aus Aufgabe 37 gilt weiter: der Dienst liefert nichts aus einem
  Ordner aus, den er selbst beschreiben kann.

## Preis

Was ein Abbild an Programmen verteilt, steht nicht mehr im Commit von
mcp-quiver, sondern in der Compose-Datei des Betriebs.
