English: [api.md](api.md)

# Die HTTP-API

quiver-server spricht zwei Fassungen desselben Vertrags:

| Fassung | Präfix | Namen | Wer sie benutzt |
| --- | --- | --- | --- |
| **v1** | `/api/v1` | deutsch (`titel`, `quelle`, `zustand`, `laeuft`, …) | bereits ausgerollte Clients 0.6.x / 0.7.x |
| **v2** | `/api/v2` | englisch camelCase (`title`, `source`, `state`, `running`, …) | Clients und Verwaltung ab 0.8 |

**v1 bleibt Byte für Byte gleich, mindestens bis 1.0.** Es ist ab 0.8 nicht
veraltet, sondern eingefroren. Beide Fassungen rufen dieselben Handler auf und
teilen dieselben Rechte, dieselbe CSRF-Prüfung, dieselbe Drossel, dieselbe
Host-Prüfung und dieselben Grenzen. v2 ist v1 mit englischen Namen – kein
zweiter Server.

Die Übersetzung geschieht an der Grenze (`crates/server/src/uebersetzung.rs`):
die Typen serialisieren englisch, die Antworten unter `/api/v1` werden
zurückübersetzt. Übersetzt werden nur **Strukturschlüssel** und **Tag-Werte** –
Titel, Beschreibungen, Feldnamen und Feldwerte sind Daten des Admins und
bleiben, wie sie sind.

## Namenskonvention

**JSON ist camelCase.** Das gilt für die API v2 (`desiredRevision`, `lastSeen`,
`signIn`) und für jede Datei, die der Client schreibt:

| Datei | Beispiele |
| --- | --- |
| `state.json` | `serverUrl`, `localValues`, `disabledOnDevice`, `logForAgents`, `usageReport`, `callTimeouts`, `tokenHash` |
| `usage.json` | `version`, `days`, `rows`, `reportId` (die anonymen Tageszähler) |
| `ui.json` | `theme`, `language` |
| `trust.json` | `programs`, `commands` |
| `update-pending.json` | `target`, `backup`, `attempts` |
| `update-restart.json` | ein Pfad (eine JSON-Zeichenkette) |
| `logs/calls-*.jsonl` | `durationMs`, `responseSize` |
| `logs/processes-*.jsonl` | `time`, `entry`, `text` |
| Export `mcp-quiver/settings` v2 | `entries`, `values`, `disabledOnDevice` |

**Ein Wahrheitswert ist JSON `true`/`false`** – nie die Zeichenketten `"an"`,
`"aus"`, `"ja"` oder `"nein"`. Das gilt für Schalter in lokalen Werten, im
Soll-Zustand, je Gerät und im Export. Alte Textwerte aus 0.7 werden als
Wahrheitswert gelesen und als Wahrheitswert zurückgeschrieben. An die Tools
geht `true`/`false` als Umgebungswert.

**Die eine Ausnahme ist die Richtlinie.** `policy.json` und die
ADMX-/Registry-Richtlinien behalten ihre Richtliniennamen (`ServerUrl`,
`Autostart`, `UpdateNotice`, `UpdateOffer`), weil sie Intune spiegeln. JSON im
Client ist camelCase; Richtliniennamen sind Richtliniennamen.

Deutsche Namen aus 0.7 und die snake_case-Schreibweisen des unveröffentlichten
PR #34 bleiben dort lesbar, wo sie existierten; neu geschrieben wird nur
camelCase.

## Endpunkte

Die Wege gelten relativ zum Präfix. `Gerät` = Geräte-Token
(`Authorization: Bearer …`), `Sitzung` = Sitzungscookie, `Recht` = nötiges
Recht.

### Gerät

| Methode | v1 | v2 | Wer |
| --- | --- | --- | --- |
| POST | `/anmelden` | `/sign-in` | offen (Einmal-Code) |
| GET | `/geraet/apps` | `/device/apps` | Gerät |
| GET | `/geraet/soll` | `/device/desired` | Gerät, `?system=…&arch=…` |
| GET | `/geraet/tools/{name}` | `/device/tools/{name}` | Gerät, `?system=…&arch=…` |
| GET | `/geraet/ereignisse` | `/device/events` | Gerät (SSE) |
| POST | `/geraet/meldung` | `/device/report` | Gerät |
| POST | `/geraet/abmelden` | `/device/sign-out` | Gerät |
| GET | `/geraet/updates` | `/device/updates` | Gerät |
| GET | `/geraet/updates/paket/{name}` | `/device/updates/package/{name}` | Gerät |
| POST | `/geraet/nutzung` | `/device/usage` | Gerät |

Der [App-Katalog](quiver-apps.md#apps-über-den-server-verteilen) liefert
ein JSON-Array mit je einem JSON-Text pro zugewiesener App. So bleiben die
Feldnamen und Bindungen der App auch bei der API-Übersetzung erhalten.

Das SSE-Ereignis heißt in v1 `soll` und in v2 `desired`. Seine Nutzlast ist die
Revision.

`POST /geraet/nutzung` nimmt die **anonymen Tageszähler** eines abgeschlossenen
Tages und antwortet `204`:

```jsonc
{
  "reportId": "9f8c1b2e-4a5d-4c3b-8e7f-0a1b2c3d4e5f", // UUID v4, nur für die Idempotenz
  "day": "2026-12-06",                                 // UTC, höchstens 7 Tage alt
  "rows": [
    {
      "entry": "abap",                                 // EintragId oder `quiver`
      "tool": "abap_read",                             // [a-z0-9_]{1,128}
      "agent": "claude-code",                          // feste Aufzählung
      "calls": 12,
      "errors": 1,
      "duration": [3, 6, 2, 1, 0]                      // Anzahl je Dauerklasse
    }
  ]
}
```

Der Agent ist eine **feste Aufzählung**: `claude-code`, `claude-desktop`,
`codex`, `pi`, `cursor`, `vscode`, `other`. Die Dauerklassen sind additiv:
`< 100 ms`, `< 1 s`, `< 5 s`, `< 30 s`, `≥ 30 s`; ihre Summe ist `calls`.
Eingebaute Werkzeuge (`quiver__…`) zählen unter dem Eintrag `quiver`.

Abgelehnt wird mit `400`: Tag in der Zukunft oder älter als sieben Tage, mehr als
2000 Zeilen, Rumpf über 256 KiB, Werkzeugname außerhalb des Musters,
`errors > calls`, Summe der Dauerklassen ≠ `calls`, unbekannter Agent. Ein
**unbekannter Eintrag** ist kein Fehler: die Zeile fällt weg, der Rest wird
gezählt. Dieselbe `reportId` zählt innerhalb von zehn Tagen **einmal** (`204`
ohne erneutes Zählen). Höchstens 20 Berichte je Gerät und Tag, sonst `429`.

Der Server speichert nur Summen und **nichts** über das Gerät – siehe
[Nutzungsstatistik](betrieb.de.md#nutzungsstatistik).

`GET /admin/nutzung` (v2 `/admin/usage`) antwortet mit `{start, end, entries,
agents, unused}`: je Eintrag und Werkzeug `calls`, `errors`, `duration` (fünf
Klassen) und `days` (der Verlauf je Tag), je Agent die Summe `calls` und die
Einträge der Bibliothek **ohne** Aufruf im Zeitraum. Die **Fehlerquote** steht
nicht im Rumpf: sie ist `errors / calls`, eine reine Rechnung, und wird in der
Verwaltung gebildet – so gibt es sie nicht zweimal.

### Geräteanmeldung per Bestätigung (nur v2)

Ohne Entra darf ein Gerät eine Anmeldung anfragen, die ein Admin bestätigt –
der umgekehrte Weg zum Einmal-Code, ähnlich dem Device Flow (RFC 8628). Diese
Wege gibt es **nur in v2**, und auf einem Server mit Entra antworten sie mit
`404` (wie `/admin/codes`).

| Methode | v2 | Wer |
| --- | --- | --- |
| POST | `/device/approval-requests` — `{deviceName, system, arch, clientVersion}` → `{userCode, pollToken, expiresIn, interval}` | offen (gedrosselt) |
| POST | `/device/approval-requests/poll` — `{pollToken}` → `pending` \| `slowDown` \| `approved` \| `denied` \| `expired` | offen |
| GET | `/admin/approval-requests` → offene Anfragen | Admin (verwalten) |
| POST | `/admin/approval-requests/{id}/approve` — `{groups: [...]}` | Admin (verwalten) |
| POST | `/admin/approval-requests/{id}/deny` | Admin (verwalten) |

`userCode` sieht aus wie `K7QM-3XPA` (Alphabet ohne `0/O/1/I`) und ist **kein**
Geheimnis: er dient dem Vergleich durch Menschen. `pollToken` sind 32 zufällige
Byte; der Server speichert nur den Hash, und ausgeliefert wird es **genau
einmal** – das zweite Abfragen mit demselben Token antwortet `expired`.
`approved` trägt dieselbe Nutzlast wie `POST /sign-in` (`device`, `token`,
optional `user`). `slowDown` nennt `retryAfter` (Sekunden). Das Gerät hält
`interval` ein.

Grenzen: zehn Minuten je Anfrage, höchstens 50 offene Anfragen, eine Drossel je
IP auf dem offenen Weg und Größengrenzen je Feld (Name ≤ 80, Fassung ≤ 64,
`system`/`arch` müssen bekannt sein). Siehe
[security.de.md](security.de.md#der-offene-anfrage-endpunkt).

### Anmelden und eigene Sitzung

| Methode | v1 | v2 | Wer |
| --- | --- | --- | --- |
| GET | `/anmeldearten` | `/sign-in-methods` | offen |
| POST | `/auth/root` | `/auth/root` | offen |
| POST | `/auth/geraet/tausch` | `/auth/device/exchange` | offen |
| GET | `/auth/ich` | `/auth/me` | Sitzung |
| POST | `/auth/abmelden` | `/auth/sign-out` | Sitzung |

### Mein Bereich

| Methode | v1 | v2 | Recht |
| --- | --- | --- | --- |
| GET | `/mir/profil` | `/me/profile` | eigenes sehen |
| GET | `/mir/tools` | `/me/tools` | eigenes sehen |
| GET | `/mir/geraete` | `/me/devices` | eigene Geräte |
| PUT, DELETE | `/mir/geraete/{id}` | `/me/devices/{id}` | eigene Geräte |

### Verwaltung

| Methode | v1 | v2 | Recht |
| --- | --- | --- | --- |
| GET | `/admin/eintraege` | `/admin/entries` | verwalten |
| POST | `/admin/eintraege/import` | `/admin/entries/import` | verwalten |
| GET, PUT, DELETE | `/admin/eintraege/{id}` | `/admin/entries/{id}` | verwalten |
| GET | `/admin/saetze` | `/admin/sets` | verwalten |
| GET, PUT, DELETE | `/admin/saetze/{id}` | `/admin/sets/{id}` | verwalten |
| POST | `/admin/saetze/{id}/vorschau` | `/admin/sets/{id}/preview` | verwalten |
| GET | `/admin/gruppen` | `/admin/groups` | verwalten |
| GET, PUT, DELETE | `/admin/gruppen/{id}` | `/admin/groups/{id}` | verwalten |
| PUT | `/admin/gruppen/{id}/rolle` | `/admin/groups/{id}/role` | Rollen vergeben |
| GET | `/admin/gruppen/{id}/mitglieder` | `/admin/groups/{id}/members` | Benutzer verwalten |
| PUT | `/admin/gruppen/{id}/mitglieder/{oid}` | `/admin/groups/{id}/members/{oid}` | Benutzer verwalten |
| GET | `/admin/geraete` | `/admin/devices` | verwalten |
| PUT, DELETE | `/admin/geraete/{id}` | `/admin/devices/{id}` | verwalten |
| POST | `/admin/codes` | `/admin/codes` | verwalten |
| GET | `/admin/ueberblick` | `/admin/overview` | verwalten |
| GET | `/admin/updates` | `/admin/updates` | verwalten |
| GET | `/admin/programme` | `/admin/programs` | verwalten |
| GET | `/admin/entra-schluessel` | `/admin/entra-certificate` | verwalten |
| GET | `/admin/entra-gruppen` | `/admin/entra-groups` | verwalten |
| PUT | `/admin/entra-gruppen/{id}` | `/admin/entra-groups/{id}` | verwalten |
| GET | `/admin/benutzer` | `/admin/users` | Benutzer verwalten |
| PUT, DELETE | `/admin/benutzer/{oid}` | `/admin/users/{oid}` | Benutzer verwalten |
| POST | `/admin/benutzer/{oid}/pruefen` | `/admin/users/{oid}/check` | Benutzer verwalten |
| GET | `/admin/benutzer/{oid}/gruppen` | `/admin/users/{oid}/groups` | Benutzer verwalten |
| PUT | `/admin/benutzer/{oid}/gruppen/{gruppe}` | `/admin/users/{oid}/groups/{group}` | Benutzer verwalten |
| GET | `/admin/pruefspur` | `/admin/audit` | Prüfspur sehen |
| GET | `/admin/pruefspur/stand` | `/admin/audit/status` | Prüfspur sehen |
| GET | `/admin/nutzung` | `/admin/usage` | verwalten, `?from=JJJJ-MM-TT&to=JJJJ-MM-TT` |

Die Vorschau erwartet denselben Satz wie PUT und den üblichen Origin- und
CSRF-Schutz. Sie speichert den Entwurf nicht. Alle Zahlen zählen Geräte.
`changed` erfasst geänderte Sollstände, `gained` und `lost` mindestens einen
neuen bzw. entfallenden Eintrag. Beide können dasselbe Gerät zählen.
`conflicts` zählt separat die Geräte ohne berechenbaren neuen Sollstand.

### Browserseiten der Anmeldung

Diese liegen nicht unter `/api`; der Browser folgt den Weiterleitungen von
Entra dorthin.

| v1 | v2 |
| --- | --- |
| `/auth/stand` | `/auth/status` |
| `/auth/einrichten` | `/auth/setup` |
| `/auth/stil.css` | `/auth/style.css` |
| `/auth/marke-dunkel.png` | `/auth/logo-dark.png` |
| `/auth/marke-hell.png` | `/auth/logo-light.png` |
| `/auth/geraet/start` | `/auth/device/start` |
| `/auth/geraet/bestaetigen` | `/auth/device/confirm` |
| `/auth/geraet/abbrechen` | `/auth/device/cancel` |
| `/auth/callback` | `/auth/callback` (unverändert – in Entra registriert) |

## Strukturschlüssel

Links v1, rechts v2. Die vollständige Tabelle steht in
`crates/server/src/uebersetzung.rs` und wird von Tests geprüft: kein englischer
Schlüssel zeigt auf zwei deutsche Namen, die Übersetzung hat also eine
Umkehrung.

| v1 | v2 | wo |
| --- | --- | --- |
| `titel` | `title` | Eintrag, Satz, Gruppe, Tool |
| `beschreibung` | `description` | Eintrag, Feld |
| `herkunft` | `origin` | Eintrag |
| `laufzeit` | `runtime` | Eintrag |
| `felder` | `fields` | Eintrag, Mehrfach |
| `aktiv` | `active` | Eintrag |
| `anmeldung` | `signIn` | Eintrag |
| `einrichtung` | `setup` | Eintrag, Einrichtungsstand |
| `mehrfach` | `multiple` | Eintrag |
| `verbindungstest` | `connectionTest` | Eintrag (Testbefehl) |
| `art` | `kind` | Laufzeit, Feldart, Ausweis, Paket, Spur, Aktion |
| `quelle` | `source` | Feld |
| `pflicht` | `required` | Feld |
| `standard` | `default` | Feld |
| `anmelden` / `abmelden` | `login` / `logout` | Anmelde-Befehle des Eintrags |
| `einrichten` | `run` | Einrichtungs-Befehl des Eintrags |
| `eintrag` | `entry` | Satzeintrag, Soll-Eintrag |
| `werte` | `values` | Satzeintrag, Soll-Eintrag, Zugang |
| `fest` | `fixed` | Satzeintrag, Soll-Eintrag, Vorgaben |
| `vorschlag` | `suggestion` | Vorgaben |
| `saetze` | `sets` | Gruppe |
| `prioritaet` | `priority` | Satz |
| `eintraege` | `entries` | Satz, Soll, Meldung, Überblick |
| `gruppen` | `groups` | Gerät, Benutzer, Code, Überblick |
| `gesperrt` | `locked` | Gerät, Benutzer |
| `geraet` | `device` | Anmeldeantwort, Gerätestand, veralteter Client |
| `soll_revision` | `desiredRevision` | Gerätestand |
| `meldung` | `report` | Gerätestand |
| `zuletzt_gesehen` | `lastSeen` | Gerät |
| `zuletzt` | `lastActive` | Benutzer, Entra-Gruppe |
| `verbunden` | `connected` | Gerät |
| `besitzer` | `owner` | Gerät |
| `programme` | `programs` | Soll, Meldung |
| `groesse` | `size` | Programm, Update-Paket |
| `zustand` | `state` | Eintragszustand |
| `fehler` | `error` | Fehlerkörper, Update-Stand |
| `grund` | `reason` | Fehlerkörper |
| `rolle` | `role` | Benutzer, Gruppe, eigenes Profil |
| `rolle_herkunft` | `roleOrigin` | Benutzer, eigenes Profil |
| `benutzer` | `user` | Anmeldeantwort, `/auth/ich` |
| `token_stand` | `tokenState` | Benutzer |
| `geraete` | `devices` | Benutzer, eigenes Profil, Überblick |
| `entra_ids` | `entraIds` | Benutzergruppe |
| `aus_entra` | `fromEntra` | Benutzergruppe, Gruppenmitglied |
| `von_hand` | `byHand` | Benutzergruppe, Gruppenmitglied |
| `aus_geraet` | `fromDevice` | Benutzergruppe |
| `von` / `seit` | `by` / `since` | Benutzergruppe, Gruppenmitglied |
| `anzeigename` | `displayName` | Entra-Gruppe |
| `geloescht` | `deleted` | Entra-Gruppe |
| `name_entra` / `name_entra_am` | `entraName` / `entraNameAt` | Entra-Gruppe |
| `aufnehmen` | `adopt` | Entra-Gruppe |
| `ablauf` | `expiresAt` | Entra-Ausweis |
| `tage_uebrig` | `daysLeft` | Entra-Ausweis |
| `warnung` | `warning` | Entra-Ausweis |
| `fingerabdruck` | `fingerprint` | Entra-Ausweis |
| `hinweis` | `hint` | Entra-Ausweis |
| `altes_token` | `previousToken` | Geräte-Tausch |
| `vorhanden` | `present` | Zuordnung ändern |
| `selbst_bestaetigt` | `selfConfirmed` | Zuordnung, Rolle, Benutzer ändern |
| `eingerichtet` | `configured` | Anmelde-Stand |
| `code_noetig` | `codeRequired` | Anmelde-Stand |
| `gueltig_bis` | `validUntil` | Code |
| `minuten` / `unbegrenzt` | `minutes` / `unlimited` | Code anlegen |
| `aktuelle_version` | `currentVersion` | Update-Angebot |
| `neueste_version` | `latestVersion` | Update-Angebot/-Stand |
| `aenderungen` | `changes` | Update-Angebot/-Stand |
| `pakete` | `packages` | Update-Angebot |
| `abfrage_an` | `polling` | Update-Stand |
| `zuletzt_geprueft` | `lastChecked` | Update-Stand |
| `server_veraltet` | `serverOutdated` | Update-Stand |
| `veraltete_clients` | `outdatedClients` | Update-Stand |
| `server_version` | `serverVersion` | Update-Stand, Überblick |
| `geraete_verbunden` | `devicesConnected` | Überblick |
| `zeit` | `at` | Prüfspur-Eintrag |
| `art` | `kind` | Prüfspur-Eintrag: `verwaltung`→`admin`, `geraet`→`device`, `gruppe`→`group`, `rolle`→`role`, `anmeldung`→`sign-in`, `hinweis`→`notice`, `kommandozeile`→`command-line` (in der Datenbank steht weiter das deutsche Wort, die Kette hängt daran) |
| `akteur` | `actor` | Prüfspur-Eintrag |
| `anzahl` | `count` | Prüfspur-Eintrag |
| `unveraendert` / `zeilen` | `unchanged` / `lines` | Prüfspur-Stand |
| `anfang` / `ende` | `start` / `end` | Nutzungsstand (Zeitraum der Abfrage) |
| `agenten` | `agents` | Nutzungsstand |
| `ungenutzt` | `unused` | Nutzungsstand |
| `werkzeug` | `tool` | Nutzungszeile |
| `aufrufe` / `fehlerzahl` | `calls` / `errors` | Nutzungszeile |
| `dauer` | `duration` | Nutzungszeile (Dauerklassen) |
| `tag` / `tage` | `day` / `days` | Nutzungsbericht, Verlauf |

Namen, die in beiden Fassungen gleich heißen (`id`, `name`, `version`, `code`,
`email`, `text`, `url`, `sha256`, `system`, `arch`, `entra`, `tools`,
`revision`), stehen nicht in der Tabelle.

## Tag-Werte

| v1 | v2 | Feld |
| --- | --- | --- |
| `eigen` / `fremd` | `own` / `external` | Herkunft |
| `server` / `client` / `geheim` | `server` / `client` / `secret` | Quelle |
| `schalter` | `switch` | Feldart |
| `passwort` / `zahl` / `ordner` / `auswahl` | `password` / `number` / `folder` / `choice` | Feldart |
| `keine` / `geheimnis` / `schluessel` | `none` / `secret` / `certificate` | Ausweisart |
| `vorschlag` / `fest` | `suggestion` / `fixed` | Vorgabeart |
| `laeuft` | `running` | Eintragszustand |
| `wartet-auf-werte` | `waiting-for-values` | Eintragszustand |
| `startet` / `wird-geladen` / `aktualisiert` | `starting` / `downloading` / `updating` | Eintragszustand |
| `am-geraet-aus` | `disabled-on-device` | Eintragszustand |
| `fehler` | `error` | Eintragszustand |
| `gesperrt` / `neu-anmelden` / `kein-zugriff` | `locked` / `sign-in-again` / `no-access` | Fehler-`reason` |
| `benutzer` | `user` | Rolle (`root`/`admin` unverändert) |
| `gueltig` / `neu_anmelden` | `valid` / `sign-in-again` | `tokenState` |
| `offen` / `geschlossen` | `open` / `closed` | Einrichtungslage |
| `starten` / `neustarten` / `stoppen` | `start` / `restart` / `stop` | Client-Aktion |

## Wahrheitswerte sind echte Booleans

In v2 ist ein Ja/Nein ein JSON-`true`/`false` – nirgends `"an"`, `"aus"`,
`"ja"`, `"nein"`, `"1"` oder `"0"`. Das gilt für alle Flags, für
Schalterfelder (`standard`, Vorbelegung, Werte im Soll) und für
`server.json`/`_meta`.

v1 ist unverändert: dort steht weiter `"an"`/`"aus"`, wo es immer stand, und
beides wird gelesen. Feldwerte, die keine Schalter sind, bleiben Text.

Alte Daten (`"an"`, `"aus"`, `"ja"`, `"nein"`, `"true"`, `"false"`) werden bei
Schalterfeldern als Wahrheitswert gelesen.

## Umgebungsvariablen

Schalter in der Umgebung lesen `true`/`false`. Die alten Werte (`an`, `aus`,
`ja`, `nein`, `1`, `0`) werden weiter gelesen, damit keine Installation sofort
umstellen muss; die Dokumentation zeigt nur noch `true`/`false`.

## Was die Tools sehen

Der Client setzt die Konfiguration zusammen und übergibt Feldwerte als
Umgebungsvariablen an ein Tool. Ein Schalter wird `true`/`false` geschrieben
(früher `an`/`aus`). Jedes Tool aus quiver-tools versteht seit 0.1.0 beide
Schreibweisen (`schalter_aus` liest `an`, `ja`, `1`, `true`, `ein`, `on`);
eine Versionsweiche braucht es dafür nicht. `QUIVER_ZUGAENGE` und der übrige
Tool-Vertrag sind unverändert.

## Fehler

```json
{"fehler": "…"}
```
in v1 und

```json
{"error": "…", "reason": "locked"}
```
in v2. Der Text selbst ist in beiden Fassungen eine deutsche Meldung für den
Benutzer; nur der Schlüssel hat sich geändert. `reason` ist maschinenlesbar und
steht nur in Geräte-Antworten.

Der `ETag` einer Ressource wird in beiden Fassungen über die englische Form
gerechnet: er ist undurchsichtig, wird vom selben Server erzeugt und verglichen,
und `If-Match` funktioniert deshalb in beiden Fassungen. Er ist nicht Teil des
Vertrags und kann sich mit jeder Veröffentlichung ändern.

## Bestand

- **v1** ist für bereits ausgerollte Clients eingefroren; es bleibt mindestens
  bis 1.0.
- **v2** darf Felder (Clients überlesen Unbekanntes) und Endpunkte dazubekommen.
  Umbenennen oder Entfernen eines Feldes braucht ein neues Präfix.
- Der Tool-Vertrag (`QUIVER_ZUGAENGE`, die `QUIVER_*`-Umgebungsvariablen, die
  Kommandozeile eines Tools) gehört nicht zu dieser Umbenennung und hat sich
  nicht geändert.
- Feldnamen innerhalb eines Eintrags (`fields[].name`, z. B. `passwort`) sind
  Daten des Admins und werden nie übersetzt.
