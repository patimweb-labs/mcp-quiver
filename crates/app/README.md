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
```

## Wie A2UI genutzt wird

| A2UI | hier |
|---|---|
| Agent sendet `createSurface` | steht als `surface` in der App-Datei |
| Renderer zeichnet aus einem Katalog | egui mit den Quiver-Bausteinen, Katalog `https://weppelmann.de/quiver/a2ui/v1/catalog.json` |
| `action` geht an den Agenten | geht an die **Laufzeit**: Ablauf aus `actions`, ohne Sprachmodell |
| Agent antwortet mit `updateDataModel` | die Laufzeit schreibt Tool-Ergebnisse (`into`) ins Datenmodell |

Katalog: `Column`, `Row`, `List` (auch als Vorlage), `Card`, `Text`, `TextField`,
`CheckBox`, `Button`, `Divider`. Funktionen: `equals`, `not`, `and`, `or`,
`isEmpty`, `formatString`. Quiver-Erweiterungen: `visible`, `selected` (Button),
`strong` (Text), `action` an `TextField` (Enter) und `CheckBox`, `weight`
(alle Kinder einer Row gewichtet ⇒ Spalten mit eigener Bildlaufleiste).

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
- Keine Screenshot-Tests (`egui_kittest`), keine Vue-Gegenstück.
- Kein Weg, eine App aus dem Client heraus zu installieren oder zu verwalten.
