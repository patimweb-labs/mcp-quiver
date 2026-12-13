# quiver-app (Spike)

Eine Quiver-App ist **nur eine JSON-Datei**: eine A2UI-Oberfläche (Fassung 1.0),
eine Freigabeliste von Tools und Abläufe. Ein Agent (pi, Hermes, Claude …)
schreibt die Datei; er braucht dafür weder Rust noch Node. `quiver-app` zeichnet
sie nativ mit den Quiver-Bausteinen (Tokens, Themes, Hand-Cursor) und ruft die
Tools über den lokalen Quiver-Endpunkt. Die App enthält keinen Code und sieht nie
Zugangsdaten.

```bash
quiver-app pruefen beispiele/mini-mail.json        # für Agenten: ist die Datei gültig?
QUIVER_TOKEN=… quiver-app installieren beispiele/mini-mail.json   # Icon, Startmenü
quiver-app ~/.local/share/mcp-quiver/apps/mini-mail/app.json      # öffnen
quiver-app entfernen mini-mail
quiver-app anleitung | katalog | icons              # Wissen für Agenten
```

![Mini-Mail, dunkel](../../docs/bilder/app-mini-mail-dark.png)
![Galerie, hell](../../docs/bilder/app-galerie-uebersicht-light.png)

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
und Quiver-Bausteine für Auswertungen: `Table` (sortierbar), `Chart` (Säulen,
Balken, Linie, Fläche, Ring), `Stat`, `Chip`, `Progress`, `Avatar`. Icons sind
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

## Cheats dieses Spikes (vor einer Übernahme abbauen)

- Eigenes Programm `quiver-app` statt `quiver app <id>` im Client.
- Token als Datei (0600) im App-Ordner statt aus dem Tresor; der Nutzer koppelt
  den Agenten von Hand.
- Startmenü nur unter Linux (`.desktop`); Windows `.lnk` und macOS `.app` fehlen.
- Theme folgt dem System, nicht der Einstellung im Quiver-Client.
- Texte des Programms nur deutsch, nicht aus `texte.json`.
- Kein Vue-Gegenstück der Bausteine (die Admin-Oberfläche zeichnet keine Apps).
- Bilder aus dem Netz werden nicht geladen, Video und Audio öffnen extern.
- Zeitangaben aus Tools werden nicht umgerechnet (`formatDate` nur für ISO).
- Kein Weg, eine App aus dem Client heraus zu installieren oder zu verwalten.
