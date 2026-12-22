# Quiver-Apps im schmalen Fenster

Eine App kann dieselben Daten bei unterschiedlicher Breite zeigen. Entscheidend
ist der Platz im jeweiligen Container. Auch eine Karte innerhalb einer Spalte
kann deshalb auf eine einzelne Spalte zurückfallen.

| [Mini-Mail](../crates/app/beispiele/mini-mail.json) | [Galerie](../crates/app/beispiele/galerie.json) |
| --- | --- |
| ![Ordner, Nachrichten und Lesebereich als Reiter](bilder/app-mini-mail-dark-640.png) | ![Vier Kennzahlen in zwei Zeilen](bilder/app-galerie-uebersicht-dark-640.png) |

## Apps über den Server verteilen

Im Datenverzeichnis des Servers liegt optional `apps.json`. Jeder Eintrag
enthält eine Liste von Gruppenkennungen und ein vollständiges App-Objekt.
Dieses Beispiel erzeugt aus der Galerie eine Datei für die Gruppe `team`.

```bash
jq '[{groups: ["team"], app: .}]' crates/app/beispiele/galerie.json > apps.json
```

Der Betreiber prüft die Pakete vor der Freigabe und legt die Datei nur für
berechtigte Personen schreibbar ab. Keine Anmeldedaten oder persönlichen
Beispieldaten einbetten. Der Server liest die Datei bei jeder Abfrage neu.
Mindestens eine Gruppe muss zum Gerät gehören. Eine fehlende Datei oder
fehlende Zuordnung ergibt eine leere Liste. Doppelte IDs im Ergebnis oder
ungültige zugewiesene Pakete brechen die Abfrage ab. Datei und Antwort dürfen
jeweils höchstens 8 MiB groß sein.

![Katalog und deklarierte Rechte](bilder/fenster-dark-katalog-1200.png)

**Apps → Serverkatalog laden** zeigt die deklarierten Lese- und Änderungsrechte.
Der lokale Endpunkt begrenzt die App auf die genannten Tools. Der Katalog
erteilt keine zusätzlichen Tool-Rechte. Die Modi stammen aus dem Paket.
Ein Vergleich der JSON-Inhalte erkennt Änderungen unabhängig von Leerzeichen.
**Lokale Version ersetzen** kann auch eine ältere Fassung einspielen. Offene
Apps zuerst schließen. Der Entzug einer Gruppenzuweisung entfernt das Angebot
bei der nächsten Abfrage. Lokal installierte Kopien bleiben bestehen.

## Das passende Layout wählen

- **Gleich große Kacheln** gehören in ein `Grid`. `columns` setzt die Obergrenze
  von 1 bis 12. `minColumnWidth` ist `sm`, `md` oder `lg`. Die letzte Zeile
  behält die Spaltenbreite. Unsichtbare Kinder belegen keine Zelle.
- **Unterschiedlich breite Bereiche** gehören in eine `Row` mit gewichteten
  Kindern. Sobald die schmalste Spalte zu eng wird, fließen die Kinder in ein
  Raster. `wrap: false` schaltet den automatischen Umbruch aus.
- **Arbeitsbereiche** wie Ordner, Liste und Detail liegen in einer gewichteten
  `Row` direkt unter der Wurzel. Bei wenig Platz zeigt Quiver die Kinder als
  Reiter. `paneTitle` am Kind benennt den Reiter, sonst steht dort seine Nummer.
  `selected` bindet den Index ab 0 an das Modell. Mini-Mail wechselt nach dem
  erfolgreichen Lesen in den Lesebereich. Eine fehlgeschlagene Anfrage lässt
  die Liste geöffnet.
- **Breite Tabellen** scrollen innerhalb der Tabelle. Für eine große Anzahl
  von Spalten bleibt eine Auswahl der wichtigsten Werte sinnvoll.
- **Leere Ansichten** erhalten mit `EmptyState` eine Überschrift, einen
  Hinweis und optional einen Button als `child`. `kind` wählt das Symbol für
  `empty`, `noResults` oder `error`. Ein eigenes `icon` hat Vorrang.

Vor dem Erzeugen einer App den Katalog des Zielclients abfragen. Ältere
Versionen lehnen ihnen unbekannte Komponenten beim Laden ab. Bereits
installierte App-Dateien erhalten die Layoutlogik mit dem Client-Update.
Neue Inhalte wie die benannten Reiter des Beispiels stehen in der jeweiligen
App-Datei.

## Vergleich mit der UI-Bibliothek

Grundlage sind die [öffentlichen Vue-Komponenten](https://github.com/Smotherer007/weppelmann-ui/blob/8c8a85aa02144d37cf0f8fb044e1f445e10c19c3/packages/components/src/index.ts)
und der [Quiver-Katalog](../crates/app/katalog.json). Die Zuordnung beschreibt
den Einsatzzweck. Einzelne Eigenschaften und Tastenkürzel können abweichen.

| Bereich | Entsprechung in Quiver-Apps | Offene Punkte |
| --- | --- | --- |
| Eingaben | TextField einschließlich mehrzeiligem Text, CheckBox mit Schalter, Slider, DateTimeInput | Gruppierte Felder mit gemeinsamer Beschriftung |
| Auswahl | ChoicePicker mit durchsuchbarer Combobox, Dropdown, Radio, Segmenten oder Chips, auch Mehrfachauswahl | Auswahlkarten mit Titel und Beschreibung |
| Navigation | NavItem, Tabs, gewichtete Row mit Reitern, Modal, ActionMenu | Ausblendbares Detailpanel |
| Rückmeldung | Alert, Badge, Progress, EmptyState, Statuszeile der Laufzeit | Kurzzeitige Meldungen mit optionaler Aktion und ein separat platzierbarer Spinner |
| Daten | Table, KeyValue, Chart, Gauge, Stat, Timeline | Spaltenprioritäten und eine kompakte Zeilenansicht für sehr breite Tabellen |
| Medien | Image für eingebettete Bilder, Avatar, Icon, externe Wiedergabe für Video und Audio | Keine eingebettete Audio- oder Videowiedergabe |

Für lange Listen wie das Land in der Galerie setzt du am `ChoicePicker`
`"display": "combobox"`. Die Suche ignoriert Groß- und Kleinschreibung und
filtert die sichtbaren Beschriftungen. Pfeiltasten wechseln den Treffer,
Enter übernimmt ihn und Escape verwirft die Suche. Der gebundene Wert
bleibt beim Tippen unverändert.

## Prüfen

`cargo test -p quiver-app` prüft unter anderem den Wechsel zwischen breiter
und schmaler Darstellung, Tastatur, Hand-Cursor und Datenbindungen in Vorlagen.
Mit `QUIVER_IMAGES=/tmp/quiver-bilder cargo test -p quiver-app --test bilder`
entstehen Galerie und Mini-Mail bei 640 und 1280 Punkten in allen drei Themes.
