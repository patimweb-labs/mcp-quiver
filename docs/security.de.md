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

## Der offene Anfrage-Endpunkt

Ohne Entra darf ein Gerät eine Anmeldung anfragen, die ein Admin bestätigt
([api.de.md](api.de.md#geräteanmeldung-per-bestätigung-nur-v2)). Der
Anfrage-Weg ist **offen** – ein noch nicht gebundenes Gerät hat kein Token –,
deshalb ist er eingezäunt:

- **Drossel je IP**: die ersten 30 Anfragen sind frei, danach wächst die
  Wartezeit (dieselbe Kurve wie beim Anmelde-Start). Ein Fremder kann die
  Verwaltung nicht von einer Adresse aus fluten.
- **Höchstens 50 offene Anfragen** insgesamt. Darüber antwortet der Server mit
  `429` und schreibt eine Zeile in die Prüfspur (kein Gerät wird gebunden,
  nichts ändert sich).
- **Zehn Minuten je Anfrage**; abgelaufene Zeilen räumt die nächste Anfrage
  weg. Ein Abfragen mit unbekanntem Token antwortet `expired` – dieselbe
  Antwort wie bei einer abgelaufenen, damit sich ein Token nicht durchprobieren
  lässt.
- **Größengrenzen für jedes Feld** (Gerätename ≤ 80 Zeichen ohne Steuerzeichen,
  Client-Fassung ≤ 64, `system`/`arch` aus den bekannten Listen). Die Verwaltung
  zeigt alle nur als Text, nie als Markup.
- **Das `pollToken` ist das Geheimnis**, 32 zufällige Byte; gespeichert wird nur
  sein SHA-256. Es wird **einmal** ausgeliefert: mit der ersten
  `approved`-Antwort ist die Anfrage verbraucht, das Geräte-Token entsteht, und
  jedes weitere Abfragen mit demselben Token antwortet `expired`. Der
  Mindestabstand ist fünf Sekunden (sonst `slowDown` mit `retryAfter`), und ein
  Abfragen ist **eine** Datenbankarbeit – zwei gleichzeitige Abfragen können
  nicht beide ein Token bekommen.
- **Der `userCode` ist kein Geheimnis.** Acht Zeichen aus einem Alphabet ohne
  `0/O/1/I`, eindeutig unter den offenen Anfragen, nur zum Vergleich durch
  Menschen. Wer ihn kennt, kann trotzdem nichts bestätigen; dafür braucht es
  eine Admin-Sitzung mit dem Recht `verwalten`, `Origin`, `X-CSRF` und die
  Prüfspur – dieselben Rechte wie bei `/admin/codes`.
- **Die Prüfspur** nennt Code, Gerätename, IP und Ergebnis bei jeder
  Bestätigung und Ablehnung (und beim `429` oben). Das `pollToken` steht nie in
  der Spur, in keinem Log und in keiner Antwort an einen Agenten.

## Daten des Servers

Der Datenordner enthält `quiver.db` (mit WAL und SHM), den Schlüssel
`schluessel` für verschlüsselte Refresh-Token, optionales
Entra-Schlüsselmaterial und die Sicherungen. Das Volume sichern; `schluessel`
**getrennt** von der Datenbank aufbewahren, denn zusammen sind sie ein
Zugangsdatum. Vor einer Migration schreibt der Server eine Sicherung und prüft
die Integrität von Datenbank und Sicherung; die letzten drei Sicherungen bleiben
im Datenordner. Einzelheiten: [betrieb.de.md](betrieb.de.md).
