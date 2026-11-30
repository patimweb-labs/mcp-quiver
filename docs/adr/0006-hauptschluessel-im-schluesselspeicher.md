# 0006 – Der Hauptschlüssel liegt im Schlüsselspeicher des Systems

Stand: 2026-11-30 · gilt für mcp-quiver (Client) · ergänzt und ersetzt in einem
Punkt [ADR 0001](0001-tresor-datei-statt-schluesselbund.md)

## Kontext

ADR 0001 hat den Schlüsselbund ganz entfernt: jedes Programm (Client,
quiver-m365, quiver-zep) legte eine eigene Tresor-Datei mit einer
Schlüsseldatei **daneben** an. Das war richtig für die Frage „wer fragt wann?“ —
macOS fragte nach jedem Build —, aber es hat einen Preis, der mit verteilten
Werkzeugen wichtiger wird:

- Ein Schlüssel **neben** den Daten schützt nur gegen versehentliches Lesen.
  Wer die Daten liest (ein Agent, ein `grep`, eine Sicherung, ein anderes
  Werkzeug mit demselben Benutzer), liest auch den Schlüssel.
- Jedes Werkzeug brauchte seine eigene Ablage und seine eigene Regel; die
  Anmeldungen (Refresh-Tokens von m365 und zep, SSH-Privatschlüssel) lagen in
  verschiedenen Ordnern, teils im Profil, teils in `%APPDATA%`.

Der Vertrag „Schlüssel vom Client“ v1 dreht das um: **ein** Hauptschlüssel je
Gerät, im Schlüsselspeicher des Systems, und daraus per HKDF ein Schlüssel je
Werkzeug sowie einer für den Client-Tresor. Der Client setzt den Schlüssel beim
Start; das Werkzeug liest ihn aus der **ersten Zeile von stdin** und legt ihn
nie ab.

## Entscheidung

1. Der Hauptschlüssel (32 Byte aus `OsRng`) liegt im Schlüsselspeicher des
   Systems: macOS Schlüsselbund, Windows Anmeldeinformationsverwaltung, Linux
   Secret Service. Dienst `mcp-quiver`, Konto `hauptschluessel`.
2. Umgesetzt mit der Kiste `keyring` (Fassung 4, Merkmal `v1`). Unter Linux
   läuft der Secret Service über `secret-service`/`zbus` **rein in Rust** —
   kein libdbus, kein C, keine `pkg-config`-Abhängigkeit. `keyring` 3 wäre
   entweder über `dbus-secret-service` (C) oder über zbus 4 gegangen; beides
   wäre schlechter als die vorhandene zbus-5-Kette.
3. Nur wenn der Systemspeicher **nicht verfügbar** ist, nimmt der Client eine
   Datei (`<profil>/tresor/tresor.schluessel`, 0600). Das steht als Warnung im
   Log und als Zeile im Fenster („nur als Datei geschützt“ samt Grund).
4. Abgeleitet wird mit HKDF-SHA256 (salt leer):
   `quiver-client-vault/v1` für den Client-Tresor,
   `quiver-tool/v1/<eintrag_id>` je Werkzeug.
5. Ein verteiltes Werkzeug ab Fassung 0.4.0 bekommt beim Start
   `QUIVER_TOOL_DATA` (Datenordner nur dieses Eintrags, 0700) und
   `QUIVER_KEY=stdin`; die erste Zeile auf stdin ist der Schlüssel (64
   Hex), danach folgt der MCP-Strom. Fremde Befehle und ältere Fassungen
   bekommen nichts.
6. Programme und Werkzeug-Daten liegen unter
   `dirs::data_local_dir()/mcp-quiver/` (`tools/`, `data/<eintrag_id>`), nicht
   im Profil.

## Folgen

- **Gut:** Der Schlüssel liegt nicht mehr neben den Daten. Ein Werkzeug kommt
  nicht an den Tresor des Clients, und der Client nicht an die Daten der
  Werkzeuge. Eine Sicherung der Dateien allein ist wertlos.
- **Gut:** Die Abfrage des Systems gilt je **Client-Fassung** („Immer
  erlauben“), nicht je Werkzeug — ein Dialog nach einem Client-Update, nicht
  einer je Tool.
- **Preis, ehrlich:** Schadsoftware, die als derselbe Benutzer läuft, kann den
  Schlüssel genauso abfragen wie der Client. Unter Windows und Linux ist das
  kein schwächerer Schutz als vorher — aber auch kein besserer. Gegen dieses
  Risiko hilft nur ein Passwort beim Start; das ist nicht Teil dieses
  Vertrags.
- **Preis:** Auf einem System ohne Secret Service (schlankes Linux, Container)
  bleibt es beim Dateischlüssel. Der Client sagt es, statt es zu verschweigen.
- **Preis:** Ein Umzug ist nötig, wenn ein Gerät von einer Fassung ohne
  Hauptschlüssel kommt: alten Tresor lesen, mit dem abgeleiteten Schlüssel
  schreiben, zurücklesen und vergleichen, erst dann die alte Schlüsseldatei
  löschen. Schlägt etwas fehl, bleibt der alte Stand unangetastet.
- Ist der Tresor unlesbar (etwa ein neuer Hauptschlüssel nach einer
  Wiederherstellung), wird er als `tresor.json.unlesbar-<zeit>` beiseitegelegt
  und es geht leer weiter: Anmeldungen sind neu nötig. Gelöscht wird nie.
