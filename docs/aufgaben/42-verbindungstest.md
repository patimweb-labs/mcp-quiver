# Aufgabe 42: Verbindung testen im Fenster

## Ziel

Wer im quiver-Fenster einen Zugang einträgt (ein ABAP-System, eine
DevOps-Organisation, eine Confluence-Site …), soll **sofort** sehen, ob Adresse,
Zertifikat, Benutzer und Passwort stimmen – ohne einen Agenten zu fragen. Dafür
bekommt jeder Zugang einen Knopf **„Verbindung testen“**.

Die Tools können das schon: jedes Programm aus quiver-tools kennt den Befehl
`testen` (meldet jeden Zugang aus der Umgebung wirklich an, Exit 0 = ok, Text
auf stdout; sonst Fehler mit Text, ohne Geheimnisse). Es fehlt nur der Weg vom
Fenster dorthin.

## Vertrag (`crates/domain`, hier ausdrücklich erlaubt)

`Eintrag` bekommt ein optionales Feld:

```jsonc
"connectionTest": ["testen"]   // Argumente für das Programm des Eintrags; fehlt/leer = kein Knopf
```

- Serde: `rename = "connectionTest"`, `default`, `skip_serializing_if` leer.
- Ältere Clients müssen einen Eintrag **mit** dem Feld weiter lesen können
  (prüfen, dass weder `Eintrag` noch ein umschließender Typ unbekannte Felder
  ablehnt; Test mit einem JSON, das das Feld trägt, gegen den Typ ohne Feld ist
  nicht möglich – also prüfen, dass kein `deny_unknown_fields` im Weg liegt, und
  das im Bericht belegen).
- Der Server übernimmt das Feld aus der Beschreibung des Tools (Aufgabe 35/37:
  wie die anderen Felder des Eintrags auch) und reicht es unverändert durch.

## Ablauf im Client

- Ausführen wie beim Start des Eintrags (gleiches Programm, gleiche Prüfungen,
  gleiche Umgebung), aber:
  - bei Einträgen mit **mehreren Zugängen** (`multiple`) enthält die Umgebung
    **nur den getesteten Zugang**;
  - getestet werden die **Werte im Formular**, auch wenn sie noch nicht
    gespeichert sind (geheime Felder: der eingegebene Wert, sonst der
    gespeicherte);
  - Frist 30 s, abbrechbar; höchstens ein Test je Zugang gleichzeitig.
- Ergebnis: Exit 0 → grün, die ersten drei Zeilen von stdout. Sonst rot, die
  ersten drei Zeilen von stderr, ersatzweise stdout. Vorher **jeden Wert eines
  geheimen Feldes** im Text durch `••••` ersetzen (Sicherheitsnetz, die Tools
  sollen ohnehin nichts davon ausgeben).
- Nichts davon geht an den Server; der Test steht im lokalen Protokoll wie ein
  Einrichtungsbefehl (ohne Werte).

## Fenster (egui)

- In der Liste der Zugänge je Zeile ein kleiner Knopf „Verbindung testen“
  (Symbol + Text, Hand-Cursor). Im Bearbeiten-Dialog derselbe Knopf, der die
  Formularwerte testet.
- Während des Tests Drehsymbol statt Knopf; danach das Ergebnis unter der Zeile
  bzw. im Dialog, bis sich ein Wert ändert oder erneut getestet wird.
- Einträge ohne mehrere Zugänge: Knopf in den Einstellungen des Eintrags.
- Ohne `connectionTest` kein Knopf.
- Texte deutsch und englisch in `texte.json`.

## Tests

- Domain: Serde rund mit und ohne Feld.
- Client: Umgebung enthält nur den getesteten Zugang; Formularwerte statt
  gespeicherter; Frist; Exit-Codes; Schwärzen geheimer Werte; kein Aufruf ohne
  `connectionTest`. Mit dem Test-Programm aus `crates/client/src/bin/` (bzw.
  einem kleinen neuen), nie mit echten Diensten.
- Fenster: Knopf erscheint nur mit `connectionTest`, Klick erzeugt die Aktion,
  Ergebnis wird angezeigt (Muster der vorhandenen Oberflächentests).

## Doku

`docs/client.de.md`/`docs/client.md` (Knopf), `docs/api*.md` bzw. die Doku des
Eintragsformats (Feld `connectionTest`), `SPEC.md` (Eintrag-Feld, hier erlaubt).
