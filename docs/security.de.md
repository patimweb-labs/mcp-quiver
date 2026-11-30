# Sicherheit und Daten

**English:** [security.md](security.md)

Wo Daten liegen, was das Gerät verlässt und was der Server nie sieht. Jeder
Härtungswert des Servers steht in [haertung.md](haertung.md).

- **Der Server führt keine Tools aus.** Er speichert Bibliothek, Zuweisung und
  Benutzer. Er sieht nie ein Tool-Passwort, ein Tool-Token oder einen
  Tool-Aufruf.
- **Zugangsdaten liegen am Gerät.** Der Client hält sie in einer
  verschlüsselten Tresor-Datei (`XChaCha20-Poly1305`, Ordner `0700`, Dateien
  `0600`); der Schlüssel dazu liegt **nicht daneben**, sondern im
  Schlüsselspeicher des Systems (macOS Schlüsselbund, Windows
  Anmeldeinformationsverwaltung, Linux Secret Service) und wird nur vom Client
  abgefragt ([ADR 0006](adr/0006-hauptschluessel-im-schluesselspeicher.md)).
  Werkzeuge bekommen beim Start ihren eigenen, daraus abgeleiteten Schlüssel;
  der Tresor des Clients bleibt für sie unlesbar. Das schützt vor
  versehentlichem Lesen — `cat`, `grep`, eine Sicherung der Dateien, ein
  Agent. Es ist **kein** Schutz gegen Schadsoftware, die als derselbe Benutzer
  läuft: Sie kann den Schlüsselspeicher ebenso abfragen. Wo kein Systemspeicher
  vorhanden ist, nimmt der Client eine Datei im Profil und sagt es im Fenster
  („nur als Datei geschützt“).
- **Agenten sehen Tools, keine Zugangsdaten.** Jeder Agent bekommt sein eigenes
  Token für den lokalen Endpunkt. Ein Tool-Passwort oder ein Microsoft-Token
  erreicht ihn nie; der Client fügt beides ein, wenn er das Tool startet oder
  aufruft.
- **Anmeldung passiert im Client und im Browser.** Der Client spricht nie mit
  Microsoft; das tut der Server. Die Sitzung der Verwaltung liegt in einem
  HttpOnly-Cookie, ändernde Anfragen tragen einen CSRF-Kopf und werden gegen
  die Basis-URL geprüft.
- **Das Protokoll bleibt lokal.** Jeder Aufruf steht als JSONL im Profil des
  Clients, nach 7 Tagen gelöscht und auf 50 MB begrenzt. Geheimschlüssel und
  jeder Wert aus dem Tresor werden maskiert, bevor eine Zeile auf die Platte
  geht. Der Server bekommt keine Aufrufe und keine Zähler.
- **Der Server ist mit Absicht klein.** Distroless, nicht beschreibbares
  Dateisystem, `cap-drop=ALL`, `no-new-privileges`, Grenzen für Speicher und
  Prozesse. Der `Host`-Kopf muss zur Basis-URL passen, CSP ohne Inline, HSTS
  bei https, Grenzen für Rumpf und Zeit, gedrosselte Anmeldung, eine Prüfspur
  über 180 Tage.
- **Die Programme kommen vom Server, ihre Herkunft aus dem Release.** Das Soll
  sagt nur, *welche* Bytes der Server will; woher sie stammen, prüft der Client
  gegen die offizielle Veröffentlichung auf GitHub (je Tools-Fassung
  `PROGRAMME.json`, ältere Fassungen über `SHA256SUMS` und das Archiv). Ein
  verteiltes Programm startet nur, wenn `(name, system, arch, sha256)` in dieser
  Liste steht — oder wenn der Benutzer im Fenster genau diese Prüfsumme
  bestätigt („Nicht aus dem offiziellen Release“, mit Name, Fassung, den ersten
  16 Zeichen und einer Rückfrage). Fremde Befehle (`npx`, `uvx`, `docker`, feste
  Pfade, Anmelde- und Einrichtungsbefehle) starten erst nach einer Bestätigung
  je Fingerabdruck aus Programm, Argumenten und Variablennamen. Nichts wird
  offen durchgewunken: Ist GitHub nicht erreichbar, laufen geprüfte Programme
  weiter und neue warten. Ehrliche Grenze: Es gibt keine Signatur — wer das
  GitHub-Repo **und** den Server übernimmt, kann beides abstimmen.
- **Der Client spricht mit GitHub — und mit sonst niemandem.** Nur für die
  Programmliste und die Prüfsumme eines Update-Pakets: `https`,
  Weiterleitungen nur zu den Auslieferungs-Hosts von GitHub, Größen- und
  Zeitgrenzen, kein Geräte-Token und kein anderer Kopf. Alles andere geht über
  den eigenen Server: Der fragt die GitHub-Veröffentlichungen höchstens alle
  sechs Stunden, mit Streuung, ohne Kennung und ohne Nutzdaten, und der
  Betreiber kann das abschalten ([betrieb.de.md](betrieb.de.md)). Der Client
  zeigt einen ruhigen Hinweis mit dem Text des Betreibers und einem Link auf die
  Änderungen — und, wenn es ein Paket für seine Installation gibt, bietet er an,
  es einzuspielen: vom Server, geprüft gegen `SHA256SUMS` (vom Server **und**
  direkt vom Client), mit Selbsttest, getauscht, Profil unberührt. Die
  Geräteverwaltung (Intune) kann das übernehmen oder nur den Hinweis lassen —
  [intune.de.md](intune.de.md). Keine Analyse, kein Ruf nach Hause.
- **Der Server spricht nur mit Microsoft, wenn Entra eingerichtet ist.**

## Daten des Servers

Der Datenordner enthält `quiver.db` (mit WAL und SHM), den Schlüssel
`schluessel` für verschlüsselte Refresh-Token, optionales
Entra-Schlüsselmaterial und die Sicherungen. Das Volume sichern; `schluessel`
**getrennt** von der Datenbank aufbewahren, denn zusammen sind sie ein
Zugangsdatum. Vor einer Migration schreibt der Server eine Sicherung und prüft
die Integrität von Datenbank und Sicherung; die letzten drei Sicherungen bleiben
im Datenordner. Einzelheiten: [betrieb.de.md](betrieb.de.md).
