Deutsch: [api.de.md](api.de.md)

# The HTTP API

quiver-server speaks two versions of the same contract:

| Version | Prefix | Names | Who uses it |
| --- | --- | --- | --- |
| **v1** | `/api/v1` | German (`titel`, `quelle`, `zustand`, `laeuft`, …) | already shipped clients 0.6.x / 0.7.x |
| **v2** | `/api/v2` | English camelCase (`title`, `source`, `state`, `running`, …) | clients and admin UI from 0.8 on |

**v1 stays byte for byte the same, at least until 1.0.** It is not deprecated
in 0.8: it is frozen. Both versions call the same handlers, share the same
rights, the same CSRF check, the same rate limit, the same host check and the
same request limits. v2 is v1 with English names — not a second server.

The translation happens at the boundary (`crates/server/src/uebersetzung.rs`):
the types serialize English, and the answers under `/api/v1` are translated
back. Only **structure keys** and **tag values** are translated — titles,
descriptions, field names and field values are data of the admin and stay as
they are.

## Naming convention

**JSON is camelCase.** That holds for the API v2 (`desiredRevision`,
`lastSeen`, `signIn`) and for every file the client writes:

| File | Examples |
| --- | --- |
| `state.json` | `serverUrl`, `localValues`, `disabledOnDevice`, `logForAgents`, `usageReport`, `callTimeouts`, `tokenHash` |
| `usage.json` | `version`, `days`, `rows`, `reportId` (the anonymous daily counters) |
| `ui.json` | `theme`, `language` |
| `trust.json` | `programs`, `commands` |
| `update-pending.json` | `target`, `backup`, `attempts` |
| `update-restart.json` | a path (a JSON string) |
| `logs/calls-*.jsonl` | `durationMs`, `responseSize` |
| `logs/processes-*.jsonl` | `time`, `entry`, `text` |
| export `mcp-quiver/settings` v2 | `entries`, `values`, `disabledOnDevice` |

**A truth value is JSON `true`/`false`** — never the strings `"an"`, `"aus"`,
`"ja"` or `"nein"`. This holds for switches in local values, in the desired
state, per device and in the export. Old text values from 0.7 are read as
booleans and written back as booleans. Tools receive `true`/`false` as the
environment value.

**The one exception is policy.** `policy.json` and the ADMX/registry policies
keep their policy names (`ServerUrl`, `Autostart`, `UpdateNotice`,
`UpdateOffer`) because they mirror Intune. JSON inside the client is
camelCase; policy names are policy names.

German names from 0.7 and the snake_case spellings of unreleased PR #34 are
readable as aliases where they existed; new files are written camelCase only.

## Endpoints

Paths are relative to the prefix. `device` = device token (`Authorization:
Bearer …`), `session` = session cookie, `right` = required right.

### Device

| Method | v1 | v2 | Who |
| --- | --- | --- | --- |
| POST | `/anmelden` | `/sign-in` | open (one-time code) |
| GET | `/geraet/apps` | `/device/apps` | device |
| GET | `/geraet/soll` | `/device/desired` | device, `?system=…&arch=…` |
| GET | `/geraet/tools/{name}` | `/device/tools/{name}` | device, `?system=…&arch=…` |
| GET | `/geraet/ereignisse` | `/device/events` | device (SSE) |
| POST | `/geraet/meldung` | `/device/report` | device |
| POST | `/geraet/abmelden` | `/device/sign-out` | device |
| GET | `/geraet/updates` | `/device/updates` | device |
| GET | `/geraet/updates/paket/{name}` | `/device/updates/package/{name}` | device |
| POST | `/geraet/nutzung` | `/device/usage` | device |

For app distribution, place `apps.json` in the server data directory. Each
array item contains `groups` (group IDs) and `app` (a complete Quiver app
object). The device endpoint returns a JSON array of JSON strings containing
only packages matching at least one device group. No file means an empty
catalog. Both the file and response are limited to 8 MiB. Duplicate IDs in
one device’s catalog or invalid assigned packages fail the entire request.
Installing a copy does not grant access to new tools. Removing an assignment
stops distribution and leaves local copies in place.

The SSE event is called `soll` in v1 and `desired` in v2. Its payload is the
revision.

`POST /geraet/nutzung` takes the **anonymous daily counters** of a completed day
and answers `204`:

```jsonc
{
  "reportId": "9f8c1b2e-4a5d-4c3b-8e7f-0a1b2c3d4e5f", // UUID v4, for idempotency only
  "day": "2026-12-06",                                 // UTC, at most 7 days old
  "rows": [
    {
      "entry": "abap",                                 // entry id or `quiver`
      "tool": "abap_read",                             // [a-z0-9_]{1,128}
      "agent": "claude-code",                          // fixed enumeration
      "calls": 12,
      "errors": 1,
      "duration": [3, 6, 2, 1, 0]                      // count per duration class
    }
  ]
}
```

The agent is a **fixed enumeration**: `claude-code`, `claude-desktop`, `codex`,
`pi`, `cursor`, `vscode`, `other`. The duration classes are additive:
`< 100 ms`, `< 1 s`, `< 5 s`, `< 30 s`, `≥ 30 s`; their sum is `calls`.
Built-in tools (`quiver__…`) count under the entry `quiver`.

Rejected with `400`: a day in the future or older than seven days, more than
2000 rows, a body over 256 KiB, a tool name outside the pattern,
`errors > calls`, the sum of the duration classes ≠ `calls`, an unknown agent.
An **unknown entry** is not an error: the row is dropped and the rest is
counted. The same `reportId` counts **once** within ten days (`204` without
counting again). At most 20 reports per device and day, otherwise `429`.

The server stores sums only and **nothing** about the device — see
[usage statistics](betrieb.md#usage-statistics).

`GET /admin/nutzung` (v2 `/admin/usage`) answers with `{start, end, entries,
agents, unused}`: per entry and tool `calls`, `errors`, `duration` (five
classes) and `days` (the history per day), per agent the sum `calls`, and the
library entries **without** a call in the period. The **error rate** is not in
the body: it is `errors / calls`, a pure calculation, and is computed in the
admin UI — so it does not exist twice.

### Device sign-in by approval (v2 only)

Without Entra a device may ask for a sign-in that an admin approves — the
reverse of the one-time code, similar to the device flow (RFC 8628). These
paths exist **only in v2**, and they answer `404` on a server with Entra (just
like `/admin/codes`).

| Method | v2 | Who |
| --- | --- | --- |
| POST | `/device/approval-requests` — `{deviceName, system, arch, clientVersion}` → `{userCode, pollToken, expiresIn, interval}` | open (throttled) |
| POST | `/device/approval-requests/poll` — `{pollToken}` → `pending` \| `slowDown` \| `approved` \| `denied` \| `expired` | open |
| GET | `/admin/approval-requests` → open requests | admin (manage) |
| POST | `/admin/approval-requests/{id}/approve` — `{groups: [...]}` | admin (manage) |
| POST | `/admin/approval-requests/{id}/deny` | admin (manage) |

`userCode` looks like `K7QM-3XPA` (alphabet without `0/O/1/I`) and is **not** a
secret: it is what a human compares. `pollToken` is 32 random bytes; the server
stores only its hash, and it is delivered in the answer exactly once — the
second poll with the same token answers `expired`. `approved` carries the same
payload as `POST /sign-in` (`device`, `token`, optional `user`). `slowDown`
carries `retryAfter` (seconds). The device honours `interval`.

Limits: ten minutes per request, at most 50 open requests, a per-IP throttle on
the open path, and length limits on every field (name ≤ 80, version ≤ 64,
`system`/`arch` must be known values). See
[security.md](security.md#the-open-approval-endpoint).

### Sign-in and own session

| Method | v1 | v2 | Who |
| --- | --- | --- | --- |
| GET | `/anmeldearten` | `/sign-in-methods` | open |
| POST | `/auth/root` | `/auth/root` | open |
| POST | `/auth/geraet/tausch` | `/auth/device/exchange` | open |
| GET | `/auth/ich` | `/auth/me` | session |
| POST | `/auth/abmelden` | `/auth/sign-out` | session |

### My area

| Method | v1 | v2 | Right |
| --- | --- | --- | --- |
| GET | `/mir/profil` | `/me/profile` | own view |
| GET | `/mir/tools` | `/me/tools` | own view |
| GET | `/mir/geraete` | `/me/devices` | own devices |
| PUT, DELETE | `/mir/geraete/{id}` | `/me/devices/{id}` | own devices |

### Administration

| Method | v1 | v2 | Right |
| --- | --- | --- | --- |
| GET | `/admin/eintraege` | `/admin/entries` | manage |
| POST | `/admin/eintraege/import` | `/admin/entries/import` | manage |
| GET, PUT, DELETE | `/admin/eintraege/{id}` | `/admin/entries/{id}` | manage |
| GET | `/admin/saetze` | `/admin/sets` | manage |
| GET, PUT, DELETE | `/admin/saetze/{id}` | `/admin/sets/{id}` | manage |
| POST | `/admin/saetze/{id}/vorschau` | `/admin/sets/{id}/preview` | manage |
| GET | `/admin/gruppen` | `/admin/groups` | manage |
| GET, PUT, DELETE | `/admin/gruppen/{id}` | `/admin/groups/{id}` | manage |
| PUT | `/admin/gruppen/{id}/rolle` | `/admin/groups/{id}/role` | assign roles |
| GET | `/admin/gruppen/{id}/mitglieder` | `/admin/groups/{id}/members` | manage users |
| PUT | `/admin/gruppen/{id}/mitglieder/{oid}` | `/admin/groups/{id}/members/{oid}` | manage users |
| GET | `/admin/geraete` | `/admin/devices` | manage |
| PUT, DELETE | `/admin/geraete/{id}` | `/admin/devices/{id}` | manage |
| POST | `/admin/codes` | `/admin/codes` | manage |
| GET | `/admin/ueberblick` | `/admin/overview` | manage |
| GET | `/admin/updates` | `/admin/updates` | manage |
| GET | `/admin/programme` | `/admin/programs` | manage |
| GET | `/admin/entra-schluessel` | `/admin/entra-certificate` | manage |
| GET | `/admin/entra-gruppen` | `/admin/entra-groups` | manage |
| PUT | `/admin/entra-gruppen/{id}` | `/admin/entra-groups/{id}` | manage |
| GET | `/admin/benutzer` | `/admin/users` | manage users |
| PUT, DELETE | `/admin/benutzer/{oid}` | `/admin/users/{oid}` | manage users |
| POST | `/admin/benutzer/{oid}/pruefen` | `/admin/users/{oid}/check` | manage users |
| GET | `/admin/benutzer/{oid}/gruppen` | `/admin/users/{oid}/groups` | manage users |
| PUT | `/admin/benutzer/{oid}/gruppen/{gruppe}` | `/admin/users/{oid}/groups/{group}` | manage users |
| GET | `/admin/pruefspur` | `/admin/audit` | see audit |
| GET | `/admin/pruefspur/stand` | `/admin/audit/status` | see audit |
| GET | `/admin/nutzung` | `/admin/usage` | manage, `?from=YYYY-MM-DD&to=YYYY-MM-DD` |

The preview accepts the same set as PUT and uses the usual Origin and CSRF
checks. It does not save the draft. All counts refer to devices. `changed`
counts changed desired states. `gained` and `lost` count devices gaining or
losing at least one entry and may overlap. `conflicts` separately counts
devices for which the new desired state cannot be computed.

### Browser pages of sign-in

These are not under `/api`; the browser follows the redirects from Entra to
them.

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
| `/auth/callback` | `/auth/callback` (unchanged — registered at Entra) |

## Structure keys

v1 on the left, v2 on the right. The full table lives in
`crates/server/src/uebersetzung.rs` and is checked by tests: no English key
maps to two German names, so the translation has an inverse.

| v1 | v2 | where |
| --- | --- | --- |
| `titel` | `title` | entry, set, group, tool |
| `beschreibung` | `description` | entry, field |
| `herkunft` | `origin` | entry |
| `laufzeit` | `runtime` | entry |
| `felder` | `fields` | entry, multiple |
| `aktiv` | `active` | entry |
| `anmeldung` | `signIn` | entry |
| `einrichtung` | `setup` | entry, auth status |
| `mehrfach` | `multiple` | entry |
| `verbindungstest` | `connectionTest` | entry (test command) |
| `art` | `kind` | runtime, field kind, certificate, package, audit, action |
| `quelle` | `source` | field |
| `pflicht` | `required` | field |
| `standard` | `default` | field |
| `anmelden` / `abmelden` | `login` / `logout` | entry sign-in commands |
| `einrichten` | `run` | entry setup commands |
| `eintrag` | `entry` | set entry, desired entry |
| `werte` | `values` | set entry, desired entry, access |
| `fest` | `fixed` | set entry, desired entry, defaults |
| `vorschlag` | `suggestion` | defaults |
| `saetze` | `sets` | group |
| `prioritaet` | `priority` | set |
| `eintraege` | `entries` | set, desired, report, overview |
| `gruppen` | `groups` | device, user, code, overview |
| `gesperrt` | `locked` | device, user |
| `geraet` | `device` | sign-in answer, device state, outdated client |
| `soll_revision` | `desiredRevision` | device state |
| `meldung` | `report` | device state |
| `zuletzt_gesehen` | `lastSeen` | device |
| `zuletzt` | `lastActive` | user, Entra group |
| `verbunden` | `connected` | device |
| `besitzer` | `owner` | device |
| `programme` | `programs` | desired, report |
| `groesse` | `size` | program, update package |
| `revision` | `revision` | desired, report |
| `zustand` | `state` | entry state |
| `fehler` | `error` | error body, update state |
| `grund` | `reason` | error body |
| `rolle` | `role` | user, group, my profile |
| `rolle_herkunft` | `roleOrigin` | user, my profile |
| `benutzer` | `user` | sign-in answer, `/auth/ich` |
| `token_stand` | `tokenState` | user |
| `geraete` | `devices` | user, my profile, overview |
| `entra_ids` | `entraIds` | user group |
| `aus_entra` | `fromEntra` | user group, group member |
| `von_hand` | `byHand` | user group, group member |
| `aus_geraet` | `fromDevice` | user group |
| `von` / `seit` | `by` / `since` | user group, group member |
| `anzeigename` | `displayName` | Entra group |
| `geloescht` | `deleted` | Entra group |
| `name_entra` / `name_entra_am` | `entraName` / `entraNameAt` | Entra group |
| `aufnehmen` | `adopt` | Entra group |
| `ablauf` | `expiresAt` | Entra certificate |
| `tage_uebrig` | `daysLeft` | Entra certificate |
| `warnung` | `warning` | Entra certificate |
| `fingerabdruck` | `fingerprint` | Entra certificate |
| `hinweis` | `hint` | Entra certificate |
| `altes_token` | `previousToken` | device exchange |
| `vorhanden` | `present` | membership change |
| `selbst_bestaetigt` | `selfConfirmed` | membership, role, user change |
| `eingerichtet` | `configured` | auth status |
| `code_noetig` | `codeRequired` | auth status |
| `gueltig_bis` | `validUntil` | code |
| `minuten` / `unbegrenzt` | `minutes` / `unlimited` | code request |
| `aktuelle_version` | `currentVersion` | update offer |
| `neueste_version` | `latestVersion` | update offer/state |
| `aenderungen` | `changes` | update offer/state |
| `pakete` | `packages` | update offer |
| `abfrage_an` | `polling` | update state |
| `zuletzt_geprueft` | `lastChecked` | update state |
| `server_veraltet` | `serverOutdated` | update state |
| `veraltete_clients` | `outdatedClients` | update state |
| `server_version` | `serverVersion` | update state, overview |
| `geraete_verbunden` | `devicesConnected` | overview |
| `zeit` | `at` | audit entry |
| `kind` (= `art`) | `kind` | audit entry: `verwaltung`→`admin`, `geraet`→`device`, `gruppe`→`group`, `rolle`→`role`, `anmeldung`→`sign-in`, `hinweis`→`notice`, `kommandozeile`→`command-line` (the database keeps the German word, the chain hangs on it) |
| `akteur` | `actor` | audit entry |
| `anzahl` | `count` | audit entry |
| `unveraendert` / `zeilen` | `unchanged` / `lines` | audit status |
| `anfang` / `ende` | `start` / `end` | usage status (the queried period) |
| `agenten` | `agents` | usage status |
| `ungenutzt` | `unused` | usage status |
| `werkzeug` | `tool` | usage row |
| `aufrufe` / `fehlerzahl` | `calls` / `errors` | usage row |
| `dauer` | `duration` | usage row (duration classes) |
| `tag` / `tage` | `day` / `days` | usage report, history |

Names that are identical in both versions (`id`, `name`, `version`, `code`,
`email`, `text`, `url`, `sha256`, `system`, `arch`, `entra`, `tools`,
`revision`) are not listed.

## Tag values

| v1 | v2 | field |
| --- | --- | --- |
| `eigen` / `fremd` | `own` / `external` | `origin` |
| `server` / `client` / `geheim` | `server` / `client` / `secret` | `source` |
| `schalter` | `switch` | field kind |
| `passwort` / `zahl` / `ordner` / `auswahl` | `password` / `number` / `folder` / `choice` | field kind |
| `keine` / `geheimnis` / `schluessel` | `none` / `secret` / `certificate` | certificate kind |
| `vorschlag` / `fest` | `suggestion` / `fixed` | default kind |
| `laeuft` | `running` | entry state |
| `wartet-auf-werte` | `waiting-for-values` | entry state |
| `startet` / `wird-geladen` / `aktualisiert` | `starting` / `downloading` / `updating` | entry state |
| `am-geraet-aus` | `disabled-on-device` | entry state |
| `fehler` | `error` | entry state |
| `gesperrt` / `neu-anmelden` / `kein-zugriff` | `locked` / `sign-in-again` / `no-access` | error `reason` |
| `benutzer` | `user` | role (`root`/`admin` unchanged) |
| `gueltig` / `neu_anmelden` | `valid` / `sign-in-again` | `tokenState` |
| `offen` / `geschlossen` | `open` / `closed` | setup state |
| `starten` / `neustarten` / `stoppen` | `start` / `restart` / `stop` | client action |

## Booleans are real booleans

In v2 a yes/no is a JSON `true`/`false` — nowhere `"an"`, `"aus"`, `"ja"`,
`"nein"`, `"1"` or `"0"`. That holds for all flags, for switch fields
(`default`, pre-filled values, values in the desired state) and for
`server.json`/`_meta`.

v1 is unchanged: it writes `"an"`/`"aus"` where it always did, and reads both.
Field values that are not switches stay text.

Old data (`"an"`, `"aus"`, `"ja"`, `"nein"`, `"true"`, `"false"`) is read as a
boolean for switch fields.

## Environment variables

Switches in the environment read `true`/`false`. The old values (`an`, `aus`,
`ja`, `nein`, `1`, `0`) are still read, so no installation has to change at
once; the documentation shows only `true`/`false`.

## What the tools see

The client resolves the configuration and passes field values to a tool as
environment variables. A switch is written as `true`/`false` (it used to be
`an`/`aus`). Every tool of quiver-tools from 0.1.0 on accepts both spellings
(`schalter_aus` reads `an`, `ja`, `1`, `true`, `ein`, `on`), so no version gate
is needed for this. `QUIVER_ZUGAENGE` and the rest of the tool contract are
unchanged.

## Errors

```json
{"fehler": "…"}
```
v1, and

```json
{"error": "…", "reason": "locked"}
```
v2. The text itself is a German message for the user in both versions; only
the key changed. `reason` is machine-readable and only present on device
answers.

The `ETag` of a resource is computed over the English representation for both
versions: it is opaque, generated and compared by the same server, and
`If-Match` therefore works in both versions. It is not part of the contract and
may change with any release.

## Stability

- **v1** is frozen for already shipped clients; it stays at least until 1.0.
- **v2** may gain fields (clients ignore unknown fields) and endpoints.
  Renaming or removing a field needs a new prefix.
- The tool contract (`QUIVER_ZUGAENGE`, `QUIVER_*` environment variables, the
  command line of a tool) is not part of this renaming and did not change.
- Field names inside an entry (`fields[].name`, e.g. `passwort`) are data of
  the admin and are never translated.
