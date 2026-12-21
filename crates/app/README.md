# quiver-app (Spike)

Eine Quiver-App ist **nur eine JSON-Datei**: eine A2UI-Oberfläche (Fassung 1.0),
eine Freigabeliste von Tools und Abläufe. Ein Agent (pi, Hermes, Claude …)
schreibt die Datei; er braucht dafür weder Rust noch Node. `quiver-app` zeichnet
sie nativ mit den Quiver-Bausteinen (Tokens, Themes, Hand-Cursor) und ruft die
Tools über den lokalen Quiver-Endpunkt. Die App enthält keinen Code und sieht nie
Zugangsdaten.

**Im Quiver-Client:** Seite **Apps** → „App hinzufügen“ (die `app.json`
wählen) → „Öffnen“. Jede App läuft als **eigener Prozess** (`quiver
--app-fenster <id>`, gestartet vom Client) mit eigenem Titel, Icon und
Eintrag in Taskleiste oder Dock – unter Linux, Windows und macOS gleich. Die
Verknüpfung (`quiver --app <id>`) liegt je System dort, wo man Programme sucht:
Linux `~/.local/share/applications`, Windows Startmenü `Quiver Apps`, macOS
`~/Applications/Quiver Apps`. Die Anmeldung
übernimmt der Client: er koppelt beim Öffnen einen Agenten „App · <Name>“
(sichtbar auf der Seite Agenten) mit frischem Token und gibt es dem Prozess
über stdin – nie als Argument, nie auf den Datenträger.
`quiver --app <id>` öffnet die App in der laufenden Instanz oder startet
quiver weggelegt und öffnet sie.

Für Agenten und zum Ausprobieren ohne Client gibt es weiter das kleine
Programm `quiver-app`:

```bash
quiver-app pruefen beispiele/mini-mail.json        # für Agenten: ist die Datei gültig?
quiver-app anleitung | katalog | icons              # Wissen für Agenten
QUIVER_TOKEN=… quiver-app beispiele/mini-mail.json # eigenständig öffnen (Token von Hand)
```

![Mini-Mail, dunkel](../../docs/bilder/app-mini-mail-dark.png)
![Galerie, Übersicht](../../docs/bilder/app-galerie-uebersicht-dark.png)
![Galerie, Diagramme](../../docs/bilder/app-galerie-diagramme-light.png)
![Galerie, Bausteine](../../docs/bilder/app-galerie-bausteine-light.png)

Die Bilder entstehen ohne Fenster:
`QUIVER_IMAGES=docs/bilder cargo test -p quiver-app --test bilder`.

## Für Agenten

[`ANLEITUNG.md`](ANLEITUNG.md) erklärt Format, Abläufe und Gestaltung,
[`katalog.json`](katalog.json) listet alle Bausteine und Funktionen. Beides ist
ins Programm eingebaut (`quiver-app anleitung`, `quiver-app katalog`), damit ein
Agent es ohne Repo abrufen kann. Tests halten Katalog, Renderer und Beispiel
der Anleitung gleich; `pruefen` lehnt unbekannte Bausteine, Funktionen und Icons
ab.

## Wie A2UI genutzt wird

| A2UI | hier |
|---|---|
| Agent sendet `createSurface` | steht als `surface` in der App-Datei |
| Renderer zeichnet aus einem Katalog | egui mit den Quiver-Bausteinen, Katalog `https://weppelmann.de/quiver/a2ui/v1/catalog.json` |
| `action` geht an den Agenten | geht an die **Laufzeit**: Ablauf aus `actions`, ohne Sprachmodell |
| Agent antwortet mit `updateDataModel` | die Laufzeit schreibt Tool-Ergebnisse (`into`) ins Datenmodell |

Katalog: der ganze Basis-Katalog von A2UI – `Column`, `Row`, `List`, `Card`,
`Tabs`, `Modal`, `Divider`, `Text`, `Icon`, `Image`, `Video`, `AudioPlayer`,
`Button`, `TextField`, `CheckBox`, `ChoicePicker`, `Slider`, `DateTimeInput` –
und Quiver-Bausteine: `Grid` (responsiv), `EmptyState` (Leerzustand mit Aktion), `Table` (sortierbar), `Chart` (Säulen gruppiert oder
gestapelt, Balken, Linie und Fläche geglättet, Ring, Kuchen, Punktwolke,
Sparkline), `Gauge`, `Stat` (mit Verlaufslinie), `Chip`, `Badge`, `Progress`,
`Avatar`, `NavItem` (Navigation im Stil der Quiver-Seitenleiste), `Alert`,
`Accordion`, `KeyValue`, `Timeline`, `Steps`, `Link`, `Spacer`. Icons sind
87 Lucide-Icons (ISC, `icons/LUCIDE-LICENSE.txt`). Funktionen: Vergleiche und
Logik, Prüfungen (`email`, `length`, `numeric`, `regex`), `if`/`pick`,
Formate (deutsch) und Rechnen (`count`, `sum`, `avg`, `min`, `max`).

Layout wie Flexbox, in einem Durchlauf: Eine Zeile merkt sich Breite und Höhe
ihrer Kinder aus dem vorigen Durchlauf; das gewichtete Kind bekommt den Rest,
`justify` verteilt freien Platz, `wrap` bricht um. Eine gewichtete Zeile unter
`root` wird zum Gerüst aus Bereichen mit eigener Bildlaufleiste.

Abläufe kennen drei Schritte: `call` (Tool, `args` mit `@path`/`@context`,
`into`, `extract`, `done`), `set` und `run`. Tools mit `mode: act` laufen nur nach
einer Rückfrage im Fenster und werden nie wiederholt. Liefert ein Tool nur Text,
zieht `extract` (Regex mit benannten Gruppen, linear, begrenzt) Daten heraus.

## Kleine Fenster

[Mini-Mail](../../docs/bilder/app-mini-mail-dark-640.png) nutzt bei wenig
Platz Reiter für Ordner, Liste und Lesebereich. Die
[Galerie](../../docs/bilder/app-galerie-uebersicht-dark-640.png) verteilt
Kennzahlen mit `Grid` auf mehrere Zeilen. Breite Tabellen scrollen horizontal,
lange Dialoginhalte vertikal. Der [Komponentenvergleich](../../docs/quiver-apps.md) zeigt die Entsprechungen in Vue. Die [Anleitung](ANLEITUNG.md) beschreibt die
Einstellungen. Für ältere Clients, deren Katalog `Grid` noch nicht enthält,
bleibt `Row` die kompatible Wahl.

## Cheats dieses Spikes (vor einer Übernahme abbauen)

- Eigenständig (`quiver-app`) noch mit Token aus `QUIVER_TOKEN` oder einer
  Datei im App-Ordner; im Client gibt es das nicht mehr.
- Ein App-Agent darf alle Tools des Nutzers, nicht nur die Freigabeliste der
  App (die Laufzeit hält sich daran, der Endpunkt prüft es noch nicht).
- Windows und macOS sind gegen die APIs gebaut (Windows-Teil mit dem Ziel
  `x86_64-pc-windows-msvc` geprüft), aber noch nicht auf echten Geräten
  ausprobiert.
- Apps liegen im Datenordner des Systems, nicht im Profil des Clients.
- Texte des Programms nur deutsch, nicht aus `texte.json`.
- Kein Vue-Gegenstück der Bausteine (die Admin-Oberfläche zeichnet keine Apps).
- Bilder aus dem Netz werden nicht geladen, Video und Audio öffnen extern.
- Zeitangaben aus Tools werden nicht umgerechnet (`formatDate` nur für ISO).
- Apps verteilt der Server noch nicht; „App hinzufügen“ nimmt eine Datei.
