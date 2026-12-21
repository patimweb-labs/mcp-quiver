English: [client.md](client.md)

# Der Client quiver

`quiver` ist das Programm auf dem Gerät: Es installiert und führt die Tools aus,
verwahrt die Zugangsdaten und ist der eine Endpunkt, mit dem jeder Agent
spricht. Diese Seite beschreibt, was das Fenster tut, wo die Dateien liegen und
was privat bleibt. Die Installation je Plattform steht in der
[Installationsanleitung](installation.de.md).

**Inhalt** · [Start und Tray](#start-und-tray) · [Anmelden](#anmelden) ·
[Agenten](#agenten) · [Die Tools-Seite](#die-tools-seite) ·
[Protokoll und Datenschutz](#protokoll-und-datenschutz) ·
[Fenster und Layout](#fenster-und-layout) · [Umgebung](#umgebung) ·
[Protokoll des Clients](#protokoll-des-clients) · [Fehlersuche](#fehlersuche)

## Start und Tray

Auf eingebundenen Geräten zeigt die **Übersicht** laufende Einträge, verbundene
Agenten und die letzten drei Aufrufe. Ein Klick unter **Handlungsbedarf** öffnet
den passenden Eintrag. Installierte Apps lassen sich direkt starten.

**Diagnose kopieren** und **Supportbericht speichern** liefern dieselbe lokale
Momentaufnahme mit Version, Verbindung, Endpunkt- und Tresorstatus sowie
Zählern. Der Bericht enthält keine Adressen, Namen, Fehlermeldungen oder
Aufrufinhalte. Quiver verschickt ihn nicht.

![Übersicht](bilder/fenster-dark-uebersicht-800.png)


Nach dem ersten Start sitzt der Client im Tray; Agenten erreichen die Tools
unter `http://127.0.0.1:8741/mcp`.

Das Fenster zu schließen beendet quiver nicht: Kern, MCP-Endpunkt und Abgleich
laufen weiter, das Tray-Symbol bleibt. Beim **ersten** Schließen sagt ein Dialog
das („quiver läuft im Tray weiter“) und bietet **In den Tray legen** oder
**quiver beenden**; danach legt das Schließen ohne Rückfrage weg (gemerkt in
`ui.json` als `closeHintShown`). **Beenden** geht über das Tray-Menü oder mit
**Strg+Q** (Cmd+Q auf dem Mac). Strg+C und SIGTERM halten den Kern geordnet an.
Jedes Ende und jedes „in den Tray gelegt“ steht **mit Ursache** im Protokoll
(Tray, Strg+Q/Cmd+Q, Fenster, Strg+C, SIGTERM, zweite Instanz, Abmelden des
Systems). Ein zweiter Start (Doppelklick, während quiver im Tray sitzt)
zeigt das Fenster der laufenden Instanz und endet selbst — eine Instanz je Gerät.

![Der Schließen-Dialog](bilder/fenster-dark-schliessen-560.png)

Das Tray-Menü zeigt den Zustand (`Verbunden · 4 Tools · 1 Agent`), öffnet das
Fenster, schaltet **Beim Anmelden starten** und beendet. Derselbe Schalter steht
auf der Seite *Verbindung*; ob er an ist, wird aus dem System gelesen
(LaunchAgent, Registry-Wert oder `.desktop`-Datei), nicht im Fenster gemerkt.
Der Autostart startet immer mit `--background` (bis 0.11: `--hintergrund`, gilt
weiter) und damit **ohne Fenster**: quiver sitzt beim Anmelden nur im Tray.

Unter Windows gehören **zwei** Werte dazu. Neben
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (dem Befehl) merkt sich
Windows unter `…\CurrentVersion\Explorer\StartupApproved\Run`, ob der Benutzer
den Eintrag abgeschaltet hat — das ist der Schalter *Autostart* in den
Windows-Einstellungen und die Spalte *Status* im Task-Manager. Ein Eintrag, der
dort auf „aus“ steht, startet nichts, auch wenn der Run-Wert da ist. Der Client
liest deshalb beides (der Haken zeigt „aus“, wenn Windows den Eintrag nicht
startet) und schaltet beim Einschalten **nur unseren eigenen** Wert wieder auf
„an“; fremde Einträge bleiben unangetastet.

Beim Start prüft der Client, ob der **vorhandene** Eintrag noch zum
laufenden Programm passt: zeigt er auf ein anderes oder verschwundenes Programm
oder auf ein altes bzw. fehlendes Argument, wird er neu geschrieben — mit dem
laufenden Programm und `--background`, alt → neu im Protokoll. Einen fehlenden
Eintrag legt er nicht an: der Client zieht nach, er schaltet den Autostart nie
von selbst ein. Läuft quiver aus einem Cargo-Zielordner (`target/debug`,
`target/release` oder unterhalb von `CARGO_TARGET_DIR`) oder aus einem
Wegwerf-Pfad (App-Translocation unter macOS, AppImage-Einbindung unter Linux),
zieht er nichts nach; ein Entwickler-Build trägt sich nur über den Schalter ein.
Im `.app`-Bündel steht der Pfad zur ausführbaren Datei
(`…/Contents/MacOS/quiver`), bei einem AppImage der Pfad aus `$APPIMAGE`, unter
Windows das Installationsziel des MSI
(`%LOCALAPPDATA%\Programs\mcp-quiver`).

Im Hintergrund ist quiver **nur** im Tray zu sehen: kein Dock-Symbol, kein
Eintrag in Cmd+Tab, keine Taskleistenschaltfläche. Mit offenem Fenster verhält
es sich wie ein normales Programm — Dock, Cmd+Tab und Taskleiste sind da, damit
man es findet und wechseln kann. Unter macOS schaltet der Client dafür die
Aktivierungsrichtlinie der Anwendung zur Laufzeit um (`Regular` mit Fenster,
`Accessory` weggelegt); `LSUIElement` bleibt `false`, weil eine feste
Einstellung nur eines von beidem könnte. Unter Windows nimmt das weggelegte
Fenster seine Schaltfläche aus der Taskleiste mit. Unter Wayland lässt sich ein
Fenster nicht verstecken, dort wird minimiert; unter X11 und XWayland wird
versteckt wie unter Windows.

## Anmelden

Die Seite *Verbindung* fragt zuerst **nur** nach der Server-Adresse (`https`
überall, `http` nur auf `127.0.0.1`, `::1` oder `localhost`). Die zuletzt
benutzte Adresse ist vorbelegt, auch nach dem Abmelden. **Weiter** fragt den
Server, welche Wege er anbietet (`GET /api/v1/anmeldearten`), und zeigt danach
**entweder** *Mit Microsoft anmelden* **oder** das Feld für den Einmal-Code —
nie beides. Ein Server, der beides nicht anbietet, sagt das deutlich.

Mit Entra öffnet sich der Browser; der Client selbst spricht nie mit Microsoft.
Der Server schickt genau einen Einmal-Code an einen Lauscher auf `127.0.0.1`
(Pfad `/quiver`, freier Port, fünf Minuten, eine Antwort, `zustand` in konstanter
Zeit verglichen), und der Client tauscht ihn mit seinem eigenen PKCE-Verifier.
Währenddessen steht dort *Im Browser fortfahren …* mit *Browser erneut öffnen*
und *Abbrechen*. Danach *Angemeldet als …* und das Gerät. Ein altes
Geräte-Token wird mitgeschickt, damit ein erneutes Anmelden **dasselbe** Gerät
weiterführt.

Lehnt der Server das Gerät ab, entscheidet der Grund: `gesperrt` und
`kein-zugriff` stoppen alle Tools, löschen das Token und sagen, was zu tun ist;
`neu-anmelden` (und jeder unbekannte Grund) stoppt alle Tools, **behält aber
Geräte-Token und alle Angaben** und bietet *Erneut anmelden*, mit Hinweis im
Tray. Ein 401 (Gerät entfernt oder Token ungültig) verlangt wie bisher eine neue
Anmeldung. *Abmelden* fragt nach, sagt, was passiert (Agenten verlieren alle
Tools, Angaben bleiben), löscht das Gerät **am Server** und behält die
Server-Adresse. Ist der Server nicht erreichbar, sagt der Client das. Ein Agent
kann nichts davon auslösen.

## Agenten

Agenten verbinden sich über den lokalen Endpunkt und werden **einmal** im
Fenster gekoppelt (*Agenten* → *Agent koppeln*). Die Art bestimmt den Schnipsel:
pi, Claude Code, OpenCode, GitHub Copilot und Hermes bringen jeweils ihren
fertigen Text mit; das Token lässt sich jederzeit erneuern — das alte gilt sofort
nicht mehr.

![Koppeln-Dialog](../docs/bilder/fenster-dark-koppeln-800.png)

![Agenten-Seite: ein Endpunkt, ein Token je Agent](../docs/bilder/fenster-dark-agenten-800.png)

Agenten können nichts abschalten, sich nicht anmelden und keine Einrichtung
auslösen. Dafür gibt es kein Werkzeug.

Mit **Tool-Freigaben** kannst du je Agent die Option **Alle aktuellen und
zukünftigen Einträge** abwählen. Entferne die Haken bei den Einträgen, die der
Agent nicht verwenden soll. Nach **Speichern** gelten die Rechte auch für
offene Sitzungen. Ohne Haken bleiben die eingebauten Quiver-Hilfen verfügbar.
Vom Client gestartete Apps sehen nur die in ihrer Datei aufgeführten Tools.

## Die Tools-Seite

**Mod+K** öffnet die Suche nach Kennung, Titel, Beschreibung und Tool-Namen.
**Favorit** verschiebt einen Eintrag nach oben, **Kompakt** zeigt zunächst nur
die Kurzfassung. Beide Einstellungen bleiben lokal erhalten. **Aufrufe** öffnet
das gefilterte Protokoll.


Jede Karte zeigt den Eintrag, seinen Zustand und was fehlt. Auf der Admin-Seite
lässt sich ein Eintrag abschalten, ohne ihn zu löschen (*Aktiv* im
Bearbeiten-Dialog oder der Schalter in der Zeile). Er bleibt in Bibliothek und
Sätzen, läuft aber auf keinem Gerät; der Client beendet ihn beim nächsten
Abgleich.

Manche Tools verwalten ihre Zugänge in **Profilen** (mehrere Wikis, Postfächer,
Hosts, SAP-Systeme). Solche Einträge tragen eine *Einrichtung*; die Tools-Karte
zeigt dann **Einrichten**. Der Client startet dafür dasselbe Programm mit
derselben Umgebung und denselben `${feld}`-Platzhaltern wie die Laufzeit und
wartet, bis der User die Seite im Browser abschließt: Exit 0 heißt eingerichtet
und der Eintrag startet neu (neue Profile wirken sofort), Exit 1 heißt
abgebrochen, alles andere steht als Fehler in der Karte. Während sie läuft,
steht **Abbrechen** daneben; nach 15 Minuten endet sie von selbst, und beim
Beenden des Clients wird sie aufgeräumt. Zugangsdaten durchlaufen dabei nie
einen Agenten. In der Verwaltung steht der Befehl im Abschnitt *Einrichtung
(optional)*, die Liste zeigt das Abzeichen *mit Einrichtung*.

![Einrichten auf der Tools-Karte](../docs/bilder/fenster-dark-einrichten-800.png)

Ein Eintrag lässt sich **nur auf diesem Gerät abschalten**: jede Karte auf der
Seite *Tools* trägt rechts den Schalter *Auf diesem Gerät aktiv*, standardmäßig
an. Aus beendet den laufenden Prozess in unter einer Sekunde, nimmt seine
Werkzeuge aus `tools/list` und sagt jedem verbundenen Agenten Bescheid
(`list_changed`). Ein Aufruf danach antwortet „<Titel> ist auf diesem Gerät
abgeschaltet – im quiver-Fenster unter Tools einschalten“, nie „unbekannt“.
Angaben, Zugänge, Geheimnisse und die Anmeldung bleiben erhalten — nur
*Anmelden*, *Einrichten* und *Verbindung testen* sind gesperrt, solange der
Eintrag aus ist. Die Wahl
überlebt Neustart, Abgleich, Änderung am Server und einen Import (**aus bleibt
aus**; die Sicherung nimmt sie mit), und die Verwaltung zeigt „am Gerät
abgeschaltet“ als neutralen Zustand, nicht als Problem. Agenten können nichts
schalten; dafür gibt es kein Werkzeug.

Manche Tools brauchen **mehrere gleichartige Zugänge**, die der User nach und
nach anlegt — etwa SSH-Verbindungen mit Name, Host, Port und Benutzer. Solche
Einträge tragen eine *Zugangsliste* (Verwaltung: *Mehrere Zugänge (optional)*
mit Überschrift, Bezeichnung und Feldern, Quelle nur *Gerät*); die Tools-Karte
zeigt dann „Verbindungen (2)“ mit **Verbindung hinzufügen** und der
aufklappbaren Liste: bearbeiten, löschen (mit Rückfrage) und je gesetztem
Geheimnis ein eigenes **Geheimnis löschen** — praktisch, wenn das
Anmelde-Passwort weg soll, sobald der Schlüssel eingerichtet ist. Geheimes
liegt in der Tresor-Datei, die übrigen Werte in der Client-Konfiguration. Beim
Start bekommt das Tool alle Zugänge als JSON in `QUIVER_ZUGAENGE`; ein Eintrag
ohne Zugang läuft trotzdem und meldet selbst „kein Zugang“.

![Zugänge auf der Tools-Karte](../docs/bilder/fenster-dark-zugaenge-800.png)

Ein Eintrag kann einen **Testbefehl** tragen (`connectionTest`; die Verwaltung
übernimmt ihn aus der Beschreibung des Tools). Dann trägt jede Zeile der
Zugangsliste **Verbindung testen**, und der Angaben-Dialog eines Eintrags ohne
Liste denselben Knopf. Ein Klick führt dasselbe Programm mit derselben Umgebung
und denselben `${feld}`-Platzhaltern wie der Start aus und prüft die Werte **so,
wie sie im Formular stehen** — bei Geheimnissen den eben eingegebenen Wert,
sonst den gespeicherten. Bei mehreren Zugängen sieht das Tool nur den geprüften
(`QUIVER_ZUGAENGE` mit einem Element). Die Frist sind 30 Sekunden; das Beenden
des Clients bricht den Prozess ab. Exit 0 heißt grün mit den ersten drei Zeilen
von stdout, alles andere rot mit den ersten drei Zeilen von stderr (ohne stderr
von stdout) — jeder gespeicherte Geheimwert in diesem Text ist durch `••••`
ersetzt. Das Ergebnis steht unter der Zeile bzw. unter dem Knopf, bis sich ein
Wert ändert oder erneut getestet wird; während des Laufs steht dort ein
Drehsymbol statt des Knopfs. Der Test startet nichts neu, erreicht **nie** den
Server und steht im lokalen Protokoll wie ein Einrichtungsbefehl — ohne Werte.
Ohne `connectionTest` gibt es keinen Knopf.

Manche Felder bringen einen **Hilfe-Link** neben der Eingabe mit (Verwaltung:
*Link-Text* und *Link-Adresse*, Platzhalter `${feld}` erlaubt — zum Beispiel
`${url}/settings/api-and-access`). Der Knopf ist nur klickbar, wenn sich jeder
Platzhalter aus dem füllen lässt, was gerade im Dialog steht; sonst ist er
gesperrt und sagt, welches Feld noch fehlt. Ein Klick öffnet die Adresse im
Standardbrowser — sonst nichts, keine Anmeldung, kein Lauscher.

![Angaben-Dialog mit Hilfe-Link](../docs/bilder/fenster-dark-angaben-800.png)

Ein Admin kann Werte **vom Server vorbelegen** (Satz-Dialog, je Feld
*Vorschlag* oder *Fest*; Geheimnisse stehen dort gar nicht zur Wahl). Ein
*Vorschlag* kommt ausgefüllt an und bleibt änderbar; sobald der Benutzer etwas
anderes einträgt, steht daneben **Auf Vorschlag zurücksetzen**. Ein *fester*
Wert ist ausgegraut und nicht änderbar — dabei steht „von deiner Firma
vorgegeben“. Ein vorbelegtes Pflichtfeld gilt als gesetzt. Feste Werte und
übernommene Vorschläge speichert das Gerät nicht, deshalb wirkt eine Änderung
des Admins beim nächsten Abgleich, ohne neue Anmeldung.

![Angaben-Dialog mit fester Vorgabe und Vorschlag](../docs/bilder/fenster-dark-vorgaben-800.png)

Felder tragen eine **Art** (Verwaltung: *Art* und *Titel*): Text, Passwort,
Zahl, Schalter (Häkchen), Adresse (mit `http(s)://`-Prüfung) oder Auswahl mit
festen Optionen. Ein *Titel* ersetzt den Feldnamen im Dialog — so steht
„SAP-Benutzer“ statt `benutzer`. Die Feldliste scrollt mit immer sichtbarer
Leiste; solange „Speichern“ gesperrt ist, steht der Grund daneben („Es fehlt:
SAP-Benutzer, ADT-Adresse“). Leere, nicht verpflichtende Felder sind erlaubt.

Die Angaben eines Geräts lassen sich **sichern und auf einem anderen Gerät
wieder einspielen**: Auf der Tools-Seite stehen dafür *Exportieren* und
*Importieren* in der Kopfzeile. Die Datei `quiver-settings-<datum>.json`
enthält die Werte und die Zugangslisten aller Tools; auf Wunsch auch die
Geheimnisse — dann verschlüsselt mit XChaCha20-Poly1305 und einem Schlüssel aus
Argon2id (Passwort mit mindestens acht Zeichen, Dateirechte 0600). Geräte-Token,
Agent-Tokens und die Anmeldungen der Tools selbst sind nie dabei, die gehören zum
Gerät bzw. zur Anmeldung. Der Import zeigt erst eine Vorschau (neu, ändert,
übersprungen), mischt dann statt zu ersetzen — was nur am Gerät steht, bleibt —
und startet die betroffenen Einträge neu. Einträge, die es hier nicht gibt,
werden übersprungen; ein falsches Passwort ändert nichts. Die Wahl „auf diesem
Gerät abgeschaltet“ geht mit und steht in der Vorschau — aus bleibt aus.

## Woher die Programme kommen

Der Client bringt **keine** Werkzeuge mehr mit. Er bekommt sie vom Server
(Aufgabe 37): bei der Anmeldung, beim Start und bei jedem Abgleich vergleicht
er den Soll-Zustand mit dem, was im Profil liegt. Fehlt ein Programm oder
stimmt seine Prüfsumme nicht, lädt er es vom Server, prüft Größe und SHA-256
und startet es neu. Werkzeuge sind damit immer auf dem Stand des Servers.

Ablage **neben** dem Profil, im Datenordner des Geräts
(`~/Library/Application Support/mcp-quiver`, unter Linux `~/.local/share/mcp-quiver`,
unter Windows `%LOCALAPPDATA%\mcp-quiver` — **nicht** das umherziehende Roaming):
`tools/<name>/<sha256>/<programm>` und `data/<eintrag_id>/` für die Daten der
Werkzeuge. Ordner 0700, Datei 0700 (unter Windows: eine DACL nur für den
Benutzer, Vererbung aus). Ein alter `<profil>/tools`-Ordner wird nach dem
ersten erfolgreichen Laden am neuen Ort aufgeräumt (best effort; hält Windows
noch eine laufende Datei fest, kommt der nächste Abgleich wieder dran). Geladen wird in
eine Zwischendatei im Zielordner, Größe und Prüfsumme werden beim Schreiben
mitgezählt, danach `fsync` und umbenennen; erst dann wird die Datei ausführbar.
Vor **jedem** Start wird sie erneut geprüft (dieselbe Datei, kein Verweis,
Größe und SHA-256 **und** die Herkunft, siehe unten); stimmt etwas nicht, wird
sie neu geladen. Alte Fassungen fallen nach dem ersten erfolgreichen Start weg.
Das Laden läuft außerhalb der Sperre (die gilt nur für das Umbenennen), hat eine
Frist von 120 Sekunden und bricht ab, wenn 30 Sekunden kein Byte kommt: ein
hängender Server hält keinen anderen Eintrag an, und „Stoppen“ wirkt sofort.

Ein Eintrag nennt dazu nur den **Programmnamen**, etwa `quiver-devops`.

### Die zweite Quelle: das offizielle Release

Die Prüfsumme im Soll sagt, *dass* die Bytes dieselben sind wie im Soll — nicht,
*wer* sie gemacht hat. Ein gekaperter Server (oder eine TLS-Stelle mit eigener
CA) könnte sonst eine eigene Datei mit eigener Prüfsumme nennen. Deshalb liest
der Client die Herkunft direkt bei GitHub: je Tools-Fassung
`…/patimweb-labs/quiver-tools/releases/download/v{version}/PROGRAMME.json`
(ab Tools 0.3.0). Ältere Fassungen haben die Datei nicht; dort lädt er
`SHA256SUMS` und das Archiv für dieses System
(`quiver-tools-{version}-{system}-{arch}.tar.gz`, höchstens 128 MiB), prüft es
gegen `SHA256SUMS` und liest `LISTE.json` daraus.

Grenzen: nur `https`, Weiterleitungen nur zu `github.com`,
`objects.githubusercontent.com` und `release-assets.githubusercontent.com`,
Größen- und Zeitgrenzen, **kein** Geräte-Token und kein anderer Kopf. Das
Ergebnis liegt je Fassung in `<profil>/releases/<fassung>.json` (0600, atomar).
Ist GitHub nicht erreichbar, laufen bereits geprüfte und bestätigte Programme
weiter; ein neues wartet mit „Wird beim offiziellen Release geprüft …“ (Abstand
wachsend, höchstens alle 30 Minuten; „Erneut prüfen“ fragt sofort).

Steht das Programm nicht in der Liste, sagt die Karte das — mit Name, Fassung
und den ersten 16 Zeichen der Prüfsumme — und bietet **„Diesem Programm
vertrauen“** an. Erst die Rückfrage, dann die Tat; bestätigt wird genau diese
Prüfsumme, in `<profil>/trust.json` (0600). Nur das Fenster kann das:
Server und MCP-Endpunkt haben keinen Weg dorthin.

**Fremde Befehle** — `npx`, `uvx`, `docker`, feste Pfade, auch Anmelde- und
Einrichtungsbefehle — starten erst nach einer Bestätigung je Fingerabdruck aus
Programm, Argumentliste und den *Namen* der Umgebungsvariablen (nicht ihren
Werten). Die Karte zeigt den vollständigen Befehl. Bestätigt wird die Vorlage,
nicht der eingesetzte Wert: das Konto wechselt, der Befehl nicht. Ändert der
Server den Befehl, ist es ein anderer Fingerabdruck und damit eine neue Frage.
Nach diesem Update braucht jeder bestehende fremde Befehl **einmal** diese
Bestätigung — die Karte sagt, warum.

Ehrlich, was das nicht schützt: wer **Repo und Server** übernimmt, kann eine
eigene Fassung veröffentlichen und sie im selben Zug ins Soll schreiben (dagegen
hilft nur eine Signatur mit einem Schlüssel außerhalb des Repos — die gibt es
noch nicht), und wer das Profil beschreiben kann, kann Bestätigungen selbst
schreiben (dagegen stehen die Dateirechte, nicht mehr).

Für welches System der Server was hat:

| System | Angabe im Abruf |
| --- | --- |
| Windows x64 | `system=windows&arch=x64` |
| macOS arm64 | `system=macos&arch=arm64` |
| macOS x64 | `system=macos&arch=x64` |
| Linux x64 | `system=linux&arch=x64` |
| Linux arm64 | `system=linux&arch=arm64` |

Hat der Server ein Programm für das System des Geräts nicht, sagt die Karte
„Für dieses System gibt es das Tool nicht.“ — kein Fehler, kein roter Zustand.
Ein Eintrag mit einem **alten festen Pfad** heilt sich selbst: es zählt nur
noch der Programmname. Meldungen im Fenster nennen nie einen fremden
Dateipfad, nur den Namen und den Grund; der volle Pfad steht im Protokoll.

Wird ein Eintrag nicht mehr zugewiesen (aus der Gruppe, gesperrt, Zugang
entzogen), stoppt der Client das Tool und **löscht das Programm**; die
Konfiguration (Angaben, Zugänge, Geheimnisse, Anmeldung des Tools) bleibt und
gilt wieder, sobald der Eintrag zurückkommt. Beim Abmelden am Gerät werden
ebenso nur die Programme gelöscht. Die Karte zeigt während des Ladens „Wird
vom Server geladen …“ oder „Aktualisiert“. Ist der Server nicht erreichbar,
laufen die bereits geladenen Programme nach den bisherigen Regeln weiter.

`QUIVER_TOOLS_DIR` bleibt für die Entwicklung: ein Ordner, in dem die
Programme flach liegen (etwa ein ausgecheckter Stand). Er überschreibt die
Ablage im Profil, sodass sich ein Programm ohne Server ausprobieren lässt.

### Die Anzeige beim Laden

Solange abgeglichen oder geladen wird, steht am Kopf der Werkzeugseite ein
Satz mit Drehsymbol: „Verbinde mit dem Server …“, „Tools werden geladen (3 von
12)“, „Wird gestartet …“. Am Ende steht dort kurz „Alles aktuell“ (oder „2
Tools aktualisiert“) und verschwindet nach vier Sekunden. Auf der Karte steht
„Wird geladen … 42 %“ (der Anteil, sobald die Größe bekannt ist) oder
„Aktualisiert“; das Tray zeigt denselben Stand in kurzer Form.

Die Anzeige steht **nur, wenn es etwas zu tun gibt**: was unter 300 ms dauert,
erscheint nicht (kein Flackern), und solange nichts läuft, zeichnet das Fenster
nicht neu. Hat das System „weniger Bewegung“ eingestellt (egui ohne
Animationen), steht der Text ohne drehenden Ring.

Der Knopf **„Tools aktualisieren“** (auf der Seite und im Tray) fragt sofort
beim Server nach. Während einer läuft, ist er gesperrt. Danach meldet die
Anzeige „Alles aktuell“ oder wie viele Programme kamen; besteht keine
Verbindung (noch nicht eingebunden oder gerade getrennt), sagt der Client das
im Hinweis über den Karten, statt ins Leere zu fragen.

Geht beim Laden etwas schief, steht der Grund auf der Karte, und daneben gibt
es **„Erneut versuchen“**. Ein Programm, das nicht lädt, hält die anderen
nicht auf.

## Die Anmeldung eines Tools

Manche Werkzeuge melden sich für den Benutzer an (Microsoft 365, ZEP). Die
Anmeldung löst immer der Benutzer im Fenster aus, nie ein Agent; die Karte
zeigt dazu **einen** Satz und **einen** benannten Knopf. Kein Knopf besteht je
nur aus einem Zeichen, auch nicht im schmalen Fenster:

| Zustand | Satz auf der Karte | Knopf |
| --- | --- | --- |
| nicht angemeldet | „Nicht angemeldet“ | **Anmelden** |
| Prüfung läuft | „Prüfe Anmeldung …“ mit Drehsymbol | keiner (gesperrt) |
| Anmeldung im Browser | „Anmeldung im Browser läuft …“ | keiner |
| angemeldet | „Angemeldet als …“ | **Abmelden** |
| läuft ab | „Angemeldet als … – die Anmeldung läuft bald ab“ | **Anmelden** |
| fehlgeschlagen | der Grund in einem Satz | **Erneut prüfen** |

Die Prüfung ist ein Blick in den Tresor des Werkzeugs, kein Browser-Ablauf:
sie hat **10 s** Zeit. Antwortet das Werkzeug nicht, steht danach ein Satz und
**Erneut prüfen** da — kein Drehsymbol, das nie aufhört. „Erneut prüfen“
fragt nur den Status ab; es meldet niemanden an und startet den Eintrag nicht
neu, solange niemand angemeldet ist. Ein Werkzeug, das den Ablauf seines
Tokens kennt, meldet ihn mit **Exit 3**; dann bietet die Karte „Anmelden“ an,
bevor mitten in der Arbeit Schluss ist.

![Anmeldung auf der Tools-Karte](../docs/bilder/fenster-dark-anmeldung-800.png)

Fehlt das Programm auf diesem Gerät, steht auf der Karte **einmal** „Dieses
Tool ist auf diesem Gerät nicht installiert.“ — kein technischer Fehler, kein
Anmelde- und kein Einrichtungsknopf (es gäbe nichts zu starten). Den Hinweis
für den Admin („bitte auf dem Server bereitstellen“) schreibt der Client ins
Protokoll des Eintrags. Hat der Server das Programm für dieses System nicht,
steht dort „Für dieses System gibt es das Tool nicht.“ — ebenfalls ohne Knopf.

Unter **Windows** startet der Client die Werkzeuge und die Anmeldebefehle ohne
eigenes Konsolenfenster (`CREATE_NO_WINDOW`): es blitzt keine schwarze Konsole
auf, und ein Werkzeug ist ein Hintergrundprozess. Angemeldet wird im
Standardbrowser. Der Rückweg aus dem Browser läuft über `http://127.0.0.1:<port>`
— der Client und seine Werkzeuge binden dafür **nur** an 127.0.0.1, damit die
Windows-Firewall nicht dazwischenkommt und nichts von außen erreichbar ist.
Das Token des Werkzeugs liegt im Tresor des Werkzeugs unter `%APPDATA%`, nie
beim Agenten.

## Eine Karte, ein Knopf je Wirkung

Jede Karte trägt genau einen Knopf für die Angaben: fehlen Pflichtangaben,
**Angaben ergänzen**; ist alles da, den **Stift** („Bearbeiten“). Gibt es
nichts einzutragen, steht auch kein Stift da — bei einer Zugangsliste führt
**… hinzufügen** zur Liste. Was fehlt, steht in einer Zeile („Braucht Angaben:
Pfad“), nicht zusätzlich darunter. Jeder weitere Knopf einer Karte hat seine
eigene, benannte Wirkung: **Anmelden**, **Abmelden**, **Erneut prüfen**,
**Einrichten**, **Abbrechen**, **Verbindung testen**, **Erneut testen**,
**Exportieren**, **Importieren**.

## quiver aktualisieren

Der Client fragt nie das Internet. Alle sechs Stunden fragt er **seinen Server**,
ob eine neuere Fassung veröffentlicht ist (`GET /api/v1/geraet/updates`, mit dem
Geräte-Token). Ist es so, erscheint ein Toast unten rechts über dem Inhalt —
der Inhalt bleibt, wo er ist — und ein Hinweis in der Tray-Zeile: die Version,
der Text des Betreibers und ein Link auf die Änderungen. Gibt es ein Paket für
diese Installation, bietet der Toast **Jetzt aktualisieren** an.

**Jetzt aktualisieren** tut Folgendes, in dieser Reihenfolge:

1. laufende Werkzeuge werden beendet (laufende Aufrufe bekommen bis zu 10 s),
2. das Paket kommt vom eigenen Server nach `<profil>/updates/<version>/`; dabei
   werden `Content-Length` und die SHA-256 aus der Antwort des Servers schon
   beim Schreiben geprüft,
3. die neue Fassung wird entpackt und als `quiver --selbsttest` gestartet —
   Exit 0, ohne Fenster, ohne Profil; scheitert das, bleibt alles, wie es ist,
4. die alte Datei wird zu `<name>.old`, die neue daneben gelegt; das Fenster
   sagt „Neue Version X ist eingespielt“ und schließt,
5. die neue Fassung startet, sobald das Profil freigegeben ist. Kommt sie nicht,
   stellt der zweite Start die alte wieder hin.

Das **Kreuz** oben rechts im Toast nimmt den Hinweis für diese Version weg — und
zwar dauerhaft: die Version steht als `dismissedUpdateVersion` im Profil
(`ui.json`), der Toast bleibt also auch nach einem Neustart weg und kommt erst
bei einer neueren Version wieder. Die Tray-Zeile behält ihren Hinweis. Während
des Tauschs und nach dem Tausch gibt es kein Kreuz: dort läuft etwas.

Welches Paket gilt, erkennt der Client an seinem eigenen Pfad: portables ZIP und
MSI je Benutzer unter Windows, `.app` aus dem `.dmg` unter macOS, AppImage und
`tar.gz` unter Linux. Eine Installation aus `.deb`/`.rpm` (Systemordner) oder ein
Ordner ohne Schreibrecht bekommt nur den Hinweis — quiver fasst keinen
Programmordner an, der dem System gehört, und fragt nie nach root.

Das **Profil wird nicht angefasst**: Einstellungen, Tresor, Geräte-Token,
Angaben, Zugänge, Anmeldungen der Werkzeuge, Autostart und die geladenen
Programme bleiben, wie sie waren. Das prüft ein Test, der das Profil vor und nach
dem Tausch vergleicht.

`quiver --selbsttest` ist eine schlichte Prüfung: Es nennt die Version, endet mit
0 und fasst weder Profil noch Fenster an. Genau das startet das Selbst-Update vor
dem Tausch.

Der Knopf ist nur noch der Notweg: Seit Aufgabe 44 tut der Client dasselbe
**von selbst**, sobald er das Paket kennt und kein Werkzeugaufruf läuft (nach
dem Start und dann alle sechs Stunden), höchstens zweimal je Version. Die
Vorgabe `UpdateAutomatic=false` lässt es beim Knopf.

Hat der Betreiber das Angebot abgeschaltet (Vorgabe `UpdateAngebot`), bleibt der
Hinweis; eingespielt wird dann durch die Geräteverwaltung (Intune) oder von Hand
aus dem Release. Einzelheiten: [updates.de.md](updates.de.md).

## Wo der Schlüssel liegt

Die Geheimnisse der Werkzeuge (Refresh-Tokens von m365 und zep,
SSH-Privatschlüssel) liegen verschlüsselt in **ihrem** Datenordner. Der
Schlüssel dazu liegt nicht daneben, sondern im **Schlüsselspeicher des
Systems** — und nur der Client greift darauf zu:

| System | Wo der Hauptschlüssel liegt |
| --- | --- |
| macOS | Schlüsselbund (`mcp-quiver`, Konto `hauptschluessel`) |
| Windows | Anmeldeinformationsverwaltung des Benutzers |
| Linux | Secret Service über D-Bus (GNOME Keyring, KWallet, KeePassXC) — rein in Rust |

Gibt es keinen Systemspeicher (etwa ein Linux ohne Secret Service), nimmt der
Client eine Datei `<profil>/vault/vault.key` (0600). Im Log steht eine
Warnung, und die Verbindungsseite sagt „Schlüssel: nur als Datei geschützt“
samt Grund — der Schutz ist dann schwächer.

Aus dem Hauptschlüssel entstehen per HKDF-SHA256 zwei Arten von Schlüsseln:

- der Schlüssel des Client-Tresors (`quiver-client-vault/v1`),
- je Werkzeug einer (`quiver-tool/v1/<eintrag_id>`).

Der Client gibt einem **verteilten** Werkzeug ab Fassung 0.4.0 beim Start
seinen Datenordner (`QUIVER_TOOL_DATA`) und den Hinweis
`QUIVER_KEY=stdin` mit; die **erste Zeile** auf stdin ist der Schlüssel
des Eintrags. Danach folgt der MCP-Strom. Fremde Befehle (`npx`, `docker`,
feste Pfade) und ältere Werkzeuge bekommen nichts davon; der Schlüssel steht nie
in der Umgebung, in Argumenten oder im Protokoll.

Ein Klick auf „Immer erlauben“ gilt **je Client-Fassung**, nicht je Werkzeug:
die Abfrage kommt also nach einem Update des Clients einmal, nicht bei jedem
Tool.

**Was das schützt — und was nicht.** Ein Agent, ein `cat`, ein `grep` oder eine
Sicherung der Profil- und Datenordner bringt keinen Klartext hervor, und ein
Werkzeug kommt nicht an den Tresor des Clients. Gegen Schadsoftware, die als
derselbe Benutzer läuft, hilft es unter Windows und Linux **nicht**: sie kann
den Systemspeicher genauso abfragen wie der Client. Dagegen hilft nur ein
Passwort beim Start; das gibt es noch nicht.

War ein Tresor nicht lesbar (etwa ein neuer Hauptschlüssel), legt der Client
die alte Datei als `vault.json.unreadable-<time>` beiseite, arbeitet leer weiter
und sagt im Fenster „Anmeldungen neu nötig“ — die alte Datei wird nie gelöscht.

## Protokoll und Datenschutz

Die Seite **Protokoll** im Fenster listet jeden Tool-Aufruf eines Agenten (Zeit,
Agent, Eintrag, Tool, Dauer, Ergebnis) und im Reiter *Tool-Logs*, was das Tool
auf stderr ausgegeben hat. Ein Klick auf eine Zeile öffnet die Einzelheiten:
Argumente, Fehlertext und eine Vorschau der Antwort. Filter grenzen nach
Eintrag, Tool, Agent, Zeitraum (letzte Stunde, heute, 7 Tage) und nur Fehler ein.

Alles bleibt auf dem Gerät: `<Profil>/logs/calls-JJJJ-MM-TT.jsonl` und
`processes-JJJJ-MM-TT.jsonl`, nach 7 Tagen gelöscht und insgesamt nie mehr als
50 MB. Der Server bekommt keine Aufrufe.

![Protokollseite](../docs/bilder/fenster-dark-protokoll-800.png)

Alle JSON-Dateien des Clients sind **camelCase** (`localValues`,
`disabledOnDevice`, `logForAgents`, `usageReport`, `callTimeouts`, `durationMs`). Ein
Wahrheitswert steht überall als JSON `true`/`false`, nie als `"an"`/`"aus"`;
alte Textwerte aus 0.7 werden beim Lesen zu Bool. Ausnahme sind allein die
Richtliniennamen in `policy.json` (`ServerUrl`, `UpdateOffer`, …), weil sie
ADMX/Intune spiegeln.

**Wer es lesen darf.** Der Profilordner ist `0700`; alles darin — der
Profilzustand (`state.json`), die Fenstereinstellungen (`ui.json`),
die Protokolle, das Client-Protokoll (`quiver.log`), die Tresor-Dateien und die
Sperrdatei — ist `0600`. Das gilt
beim Anlegen (atomar: eine Zwischendatei neben dem Ziel, dann umbenennen, damit
nie etwas halb geschrieben ist und ein Symlink am Ziel ersetzt statt verfolgt
wird) und wieder bei jedem Start, der von Hand verstellte Rechte nachzieht.
Eine Datei, die schon ausführbar war, behält das x-Bit und wird `0700` (ein
Werkzeug wie rea legt seine Laufzeit in seinen Datenordner).
Unter Windows gibt es diese Modusbits nicht; dort hält die Vererbung der ACL des
Benutzerprofils andere Konten heraus, deshalb liegt das Profil im eigenen
`%APPDATA%` des Benutzers.

**Immer maskiert:** Schlüssel, deren Name `pass`, `token`, `secret`, `key`,
`pat`, `auth` oder `cookie` enthält, werden `<verborgen>`, und jeder Wert aus
dem Tresor wird ersetzt — auch als Teilzeichenkette, in Argumenten, Vorschau,
Fehlertext und Tool-Log-Zeilen. Kürzung: 200 Zeichen je Wert, 4 KB Argumente,
500 Zeichen Vorschau, 2000 Fehlertext.

Agenten können das Protokoll selbst über zwei nur lesende Werkzeuge lesen,
`quiver__protokoll` und `quiver__tool_log`. Beide geben **nur Metadaten** zurück,
solange „Agenten dürfen Log-Inhalte sehen“ unter *Agenten* nicht eingeschaltet
ist (steht in `state.json`); Fehlertexte bleiben so oder so maskiert, und
Aufrufe dieser beiden Werkzeuge erscheinen selbst nie im Protokoll.

**Eigene Programme.** Beim Verbinden erfährt jeder Agent, dass er für den
Nutzer kleine Programme bauen kann, die Quiver als einzige Schnittstelle
nutzen. Das dritte eingebaute Werkzeug, `quiver__programm_anleitung`, liefert
die Anleitung dazu. Ein solches Programm bekommt ein eigenes Token über
*Agenten* → *Agent koppeln*, kennt sonst nur die Adresse des Endpunkts und
nie Zugangsdaten. Seine Aufrufe stehen unter seinem Namen im Protokoll.

**Quiver-Apps.** Soll das Programm ein Fenster haben, baut der Agent eine
Quiver-App: eine JSON-Datei, die er mit `quiver__app_anleitung` und
`quiver__app_katalog` schreibt und mit `quiver__app_pruefen` prüft. Unter
*Apps* → *App hinzufügen* kommt sie in Quiver; *Öffnen* startet sie als
eigenes Programm mit eigenem Icon in Taskleiste oder Dock, *Ins Startmenü*
legt die Verknüpfung an (Linux, Windows, macOS). Die Anmeldung übernimmt
Quiver: jede App erscheint unter *Agenten* als „App · <Name>“.

**Älterer Server.** Der Client spricht ausschließlich die API v2. Antwortet der
Server auf einem v2-Weg mit 404, ist er älter als der Client: das Fenster sagt
„Der Server ist älter als dieser Client – bitte zuerst den Server aktualisieren
(mindestens 0.8)“, laufende Tools laufen weiter, das Profil bleibt unberührt,
und der Client versucht es periodisch erneut. Einen stillen Rückfall auf v1
gibt es nicht.

## Nutzungsstatistik

Der Betreiber soll sehen, **welche Tools gut genutzt werden und welche nicht**,
um gezielt nachzufragen, was besser werden muss. Mehr nicht: keine Auswertung von
Personen oder Geräten.

Die Seite **Verbindung** im Fenster hat dazu den Schalter *Anonyme
Nutzungsstatistik senden* (Standard: an). Er steht in `state.json` als
`usageReport`; die Vorgabe der Firma `UsageReport` geht vor – steht sie auf
„aus“, zählt und sendet der Client nichts, und der Haken ist gesperrt.

**Was gezählt und gesendet wird** – je Tag (UTC), Eintrag, Werkzeug und Art des
Agenten:

| Feld | Inhalt |
| --- | --- |
| `day` | der abgeschlossene Tag (`2026-12-06`), höchstens 7 Tage alt |
| `entry` / `tool` | Kennung des Eintrags und Name des Werkzeugs (`abap`, `abap_read`); die eingebauten Werkzeuge zählen unter `quiver` |
| `agent` | feste Aufzählung: `claude-code`, `claude-desktop`, `codex`, `pi`, `cursor`, `vscode`, `other` |
| `calls` / `errors` | wie oft aufgerufen, wie oft dabei ein Fehler herauskam |
| `duration` | Anzahl je Dauerklasse: `< 100 ms`, `< 1 s`, `< 5 s`, `< 30 s`, `≥ 30 s` |
| `reportId` | zufällige Kennung des Berichts (UUID v4), nur damit der Server nicht doppelt zählt |

**Was nicht gesendet wird:** keine Geräte-, Benutzer-, Host- oder
Sitzungskennung, keine Argumente, keine Antworten, keine Fehlertexte, keine frei
wählbaren Namen. Die Art des Agenten ist die **einzige** Zuordnung, die aus dem
`clientInfo` des MCP-Clients entsteht – und sie ist eine feste Aufzählung, nie
der Name, den sich jemand ausgedacht hat.

**Wann gesendet wird:** nur **abgeschlossene** Tage, einmal am Tag, mit
zufälligem Versatz (0–6 h nach Mitternacht UTC bzw. nach dem Start) und nur,
wenn der Client verbunden ist. Aus dem Zeitpunkt eines Berichts lässt sich
deshalb kein Gerät zuordnen. Nimmt der Server einen Bericht nicht an, bleibt er
liegen und geht beim nächsten Versuch mit **derselben** `reportId` hinaus.

**Wo die Zahlen liegen:** `<Profil>/usage.json`, Rechte wie `state.json`
(`0600`, atomar geschrieben). Höchstens acht Tage; was älter ist, fällt weg. Nach
einem angenommenen Bericht ist der Tag gelöscht. Ist die Statistik aus –
Schalter oder Vorgabe –, wird nichts gezählt, nichts gesendet und die Datei
gelöscht.

Zählen kostet nichts: es passiert im Arbeitsspeicher, an derselben Stelle wie das
Protokoll, und ein Fehler dabei lässt einen Werkzeugaufruf nie scheitern.

## Fenster und Layout

Gleiches Layout wie die Verwaltung: Kopf, Navigation links, Inhalt als Karten,
drei Farbschemata aus denselben Tokens.

**Fenstergröße.** Unter 760 px schrumpft die Navigation auf Symbole (der Name
steht im Tooltip), der Inhalt endet bei 1100 px und bleibt mittig, und Filter-
und Knopfleisten brechen um, statt über den Rand zu laufen. Unter 700 px legt
ein Formular die Beschriftung über das Feld, und der Kopf verschiebt Theme und
Sprache in ein Menü; die Protokolltabelle lässt dann *Agent* und *Dauer* weg
(beides bleibt im Detaildialog). Die Umbruchpunkte sind Tokens
(`breakpoint.*`), die Verwaltung nutzt dieselben Zahlen.

Die Bilder entstehen im Oberflächentest (mit stehendem Kern, ohne Server und
ohne Laufzeit) — jede Seite und jeder Dialog bei 560 × 460, 800 × 600 und
1200 × 820, als `fenster-<theme>-<seite>-<breite>.png`:

```bash
QUIVER_IMAGES=docs/bilder cargo test -p quiver-fenster --test oberflaeche
QUIVER_IMAGES=docs/bilder cargo test -p quiver-oberflaeche --test muster
```

## Umgebung

Alles optional:

| Variable | Bedeutung |
| --- | --- |
| `QUIVER_PROFILE` | Profilordner (Standard `~/Library/Application Support/mcp-quiver` und Entsprechungen); ein eigenes Profil bringt eigene Programme und Werkzeug-Daten mit |
| `QUIVER_MCP_ADDRESS` | MCP-Endpunkt (Standard `127.0.0.1:8741`; ein zweiter Port lässt zwei Instanzen nebeneinander laufen) |
| `QUIVER_AUTOSTART_DIR` | Ordner für die Autostart-Datei (macOS und Linux; Tests und andere Sitzungen) |
| `QUIVER_VAULT=memory` (`speicher` gilt weiter) | Geheimnisse im Arbeitsspeicher statt in der Tresor-Datei (Läufe ohne Spuren, zum Ausprobieren) |
| `QUIVER_TOOLS_DIR` | Ordner mit flach liegenden Programmen statt der Ablage im Datenordner (Entwicklung) |

`--headless` startet nur den Kern (bis Strg+C); `--background` (weiter auch
`--hintergrund`) bringt das Tray ohne Fenster.

`--autostart-an`, `--autostart-aus` und `--autostart-stand` schalten den
Autostart ohne Fenster: `an` schreibt den Eintrag, `aus` entfernt ihn, `stand`
meldet nur `an` oder `aus`. Dieselbe Programmlogik wie der Schalter im Fenster —
gedacht für Skripte der Verwaltung, für die Fehlersuche und für den Rauchtest in
der CI. Die Antwort steht auf stdout und im Protokoll.

## Protokoll des Clients

Das Protokoll des Clients geht auf stderr **und** nach `<Profil>/quiver.log`
(höchstens 4 MB, danach beginnt die Datei beim nächsten Start neu). Die Datei
ist wichtig, weil quiver beim Anmelden ohne Konsole startet: im Windows-Release
(`windows_subsystem = "windows"`) gibt es kein stderr, dort ist die Datei die
**einzige** Spur. Steht in der Aufgabenleiste kein Symbol, ist das die erste
Datei, die man ansieht — dort stehen Start, Autostart-Befund, Tray und die
Ursache jedes Endes. `RUST_LOG` gilt weiterhin (etwa `RUST_LOG=debug`).

## Fehlersuche

| Symptom | Ursache und Abhilfe |
| --- | --- |
| Gatekeeper / SmartScreen blockiert den ersten Start | Die Pakete sind unsigniert. macOS: Rechtsklick → *Öffnen* (oder *Systemeinstellungen → Datenschutz & Sicherheit → Dennoch öffnen*). Windows: *Weitere Informationen → Trotzdem ausführen*. |
| „Der Server ist nicht erreichbar“ | Adresse prüfen: `https` überall außer Loopback, kein Pfad am Ende. Die Verwaltung muss unter derselben Adresse erreichbar sein. |
| Der Client zeigt „Erneut anmelden“ | Der Server verlangt eine neue Anmeldung (Token zu alt, 60 Tage ungenutzt oder Gerät entfernt). Angaben und Geräte-Token bleiben. |
| Tools bleiben bei „fehlende Angaben“ | Die Karte nennt die Felder. Über den Stift ausfüllen; Geheimes geht in den Tresor. |
| „Für dieses System gibt es das Tool nicht.“ | Der Server hat das Programm für dieses Betriebssystem/diese Architektur nicht. Der Admin legt es auf dem Server ab (siehe *Betrieb*); kein Fehler am Gerät. |
| Karte bleibt auf „Wird vom Server geladen …“ | Der Server ist nicht erreichbar oder die Prüfsumme passt nicht. Das Protokoll des Eintrags nennt den Grund; die bereits geladenen Programme laufen weiter. |
| „Dieses Tool ist auf diesem Gerät nicht installiert.“ | Der Eintrag nennt ein fremdes Programm (`npx`, `uvx`, …), das der `PATH` nicht kennt. Als festen Pfad eintragen oder dafür sorgen, dass es im `PATH` liegt. Der Grund steht im Protokoll des Eintrags. |
| Die Karte bleibt auf „Anmeldung läuft …“ oder „Prüfe Anmeldung …“ stehen | Ein Werkzeug antwortet nicht. Nach 10 s (Prüfung) bzw. 5 min (Browser) endet es von selbst mit einem Satz und einem Knopf; hängt es weiter, das Protokoll des Eintrags ansehen und den Client neu starten. |
| Ein Tool meldet „Prozess wurde beendet“ | Im Protokoll den Reiter *Tool-Logs* öffnen; stderr steht dort (maskiert). |
| Ein Agent sieht keine Tools | Er muss gekoppelt sein und das Token aus *Agenten* nutzen. Endpunkt `http://127.0.0.1:8741/mcp` prüfen und ob der Eintrag auf diesem Gerät abgeschaltet ist. |
| Zwei Clients streiten um den Port | Dem zweiten `QUIVER_MCP_ADDRESS=127.0.0.1:8742` und ein anderes `QUIVER_PROFILE` geben. |
| Nach dem Anmelden startet quiver nicht, obwohl der Haken „Beim Anmelden starten“ an ist | Unter Windows nachsehen, ob der Eintrag abgeschaltet ist: Task-Manager → *Autostart*, oder `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run`, Wert `mcp-quiver` (erstes Byte `02` = an, `03` = aus). `quiver.exe --autostart-an` schaltet ihn wieder an und schreibt den Run-Wert neu. Danach `<Profil>\quiver.log` ansehen: dort steht, ob der Client gestartet ist. |
| quiver startet, aber es ist kein Fenster und kein Tray-Symbol zu sehen | `<Profil>\quiver.log` ansehen (im Windows-Release gibt es keine Konsole, stderr ist leer). `--background` startet ohne Fenster; ihn zurückholen zeigt ein zweiter Start von `quiver.exe`. |
| Tresor-Passwort vergessen | Es gibt keinen Rückweg; die Geheimnisse müssen neu eingegeben werden. Die Werte außerhalb des Tresors bleiben. |
| Die Einrichtungsseite hängt | Sie endet nach 15 Minuten; abbrechen. Beim Beenden des Clients wird eine laufende Einrichtung aufgeräumt. |
