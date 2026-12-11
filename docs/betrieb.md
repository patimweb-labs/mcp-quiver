Deutsch: [betrieb.de.md](betrieb.de.md)

# Running quiver-server

The server is a library and a control plane; it runs no tools. It ships as one
container image with one port (8740) and one volume (`/data`).

**Inhalt** · [Container](#container) · [First setup](#first-setup) ·
[Address and Host](#address-and-host) · [Entra ID](#entra-id) ·
[Programs for the devices](#programs-for-the-devices) ·
[The library's own entries](#the-librarys-own-entries) ·
[Configuration](#configuration) · [Reverse proxy](#reverse-proxy) ·
[Backup](#backup) · [Upgrading](#upgrading) · [Logs](#logs) ·
[Troubleshooting](#troubleshooting)

## Container

```bash
docker build -t mcp-quiver-server .
docker run -d --name quiver -p 127.0.0.1:8740:8740 \
  -e QUIVER_PUBLIC_URL=http://localhost:8740 \
  --read-only --tmpfs /tmp:size=32m,mode=1777 \
  --cap-drop=ALL --security-opt=no-new-privileges:true \
  --memory 512m --pids-limit 256 \
  --log-driver json-file --log-opt max-size=10m --log-opt max-file=3 \
  -v quiver-daten:/data mcp-quiver-server
```

`compose.yaml` is the same call in a file:

```bash
cp .env.example .env     # fill in, never put secrets in the repository
docker compose up -d
docker compose logs -f
```

The file uses the image from `QUIVER_IMAGE` (default: a local build) and keeps
the port on loopback, where the TLS-terminating proxy sits.

The image is built for lean operation: the runtime is the program and nothing
else — **no shell, no package manager** (distroless), user `10001:999`, all base
images pinned by digest. There is no shell inside to be exploited.

`tools/container-pruefung.sh` starts exactly such a container under its own
name and volume (`quiver-pruefung-*`) on a free port, checks the limits, the
health route, `docker exec`, a second start on the same volume and the exit code
after `docker stop` (0, not 137), and removes it again.

### What the container may do

| Property | Value |
| --- | --- |
| Root file system | read-only (`--read-only`), only `/tmp` is a tmpfs |
| Capabilities | none (`--cap-drop=ALL`) |
| Privilege escalation | impossible (`no-new-privileges`) |
| Memory / processes | 512 MB / 256 PIDs |
| Log | rotated (10 MB × 3) |
| Listen address | all addresses:8740; the publish keeps it on `127.0.0.1` |
| Health | `quiver-server gesund` asks the server over loopback only |

### Data and permissions

Existing volumes keep working: the data directory belongs to `10001:999` (UID
*and* GID), so a volume created by an earlier version opens without a manual
`chown`. Inside the volume the data directory is `0700` and `quiver.db`,
`-wal`, `-shm`, the backups (`.before-*`), `entra-*` and `schluessel` are `0600`;
only the last three backups are kept. The process sets its umask at start-up,
so these permissions apply from the first second, and a restart corrects files
that were changed by hand (symlinks are not followed).

`docker exec -it quiver quiver-server …` keeps working without a shell, because
the binary sits in `/usr/local/bin`.

Without a Docker Hub login, build with
`--build-arg BASIS=public.ecr.aws/docker/library`.

## First setup

Open the base URL. The first page is the **initial setup**: it asks for the
e-mail and password of the one root user (12 to 256 characters, Argon2id) and
signs that user in. The setup is only available for 15 minutes after the server
starts, and only with a one-time code that the server prints once at start-up —
the code is required whenever the server listens on more than loopback (so
always in the container), regardless of the base URL:

```
INFO quiver_server::einrichtung: Ersteinrichtung: Code für diesen Start: …
```

The window follows the server's uptime, not the wall clock; after it closes,
restart the server. A forgotten password is replaced through the command line,
and always through `--stdin`:

```bash
read -rsp 'New password: ' P; echo; printf '%s\n' "$P" | \
  docker exec -i quiver quiver-server root-setzen <e-mail> --stdin; unset P
```

`docker exec -i` without `-t`, because the image is distroless and has no
`stty`: the prompt cannot hide what is typed, and instead of echoing the
password onto the terminal the binary stops with a message pointing at
`--stdin`. The shell reads the password itself (`read -rsp`), keeps it out of
the command line and out of the shell history, and `unset P` clears it
afterwards. There is no admin token any more; `QUIVER_ADMIN_TOKEN` is ignored
and `data/admin-token` is removed as soon as a root user exists.

The container always listens on all addresses; the publish above keeps it on
`127.0.0.1` only. That is why the base URL may be plain `http`: with anything
but an https base URL the server refuses to start unless the host is
loopback. The one-time code is still required, because the listen address
decides, not the base URL. Only an explicit `QUIVER_SETUP=ohne-code`
together with a loopback base URL lifts it, and that is logged loudly at
start-up. Whoever can reach the port during the first 15 minutes could
otherwise create the root. Publish on `127.0.0.1` or use an `https` base URL.

Sign-in afterwards: e-mail and password for the root, and **Sign in with
Microsoft** once Entra is configured. The session lives in an HttpOnly cookie
(`SameSite=Lax`, `Secure` and `__Host-` on https, 12 h absolute, 60 min idle);
nothing is kept in the browser's storage.

If the setup window is closed: `docker restart quiver`, then reload the page.
The code changes with every start.

## Address and Host

`QUIVER_PUBLIC_URL` is the only address the server accepts. Every request must
carry a `Host` header that matches it — on all routes, including the start page
and the device API. A mismatch is answered with **421 without a body**. The one
exception is `GET /gesund`, and only over loopback (for the health check).

A base URL other than `http://localhost…`/`http://127.0.0.1…` must be `https`;
the server refuses to start otherwise.

## Entra ID

**Full guide, click by click and with the Azure CLI, including troubleshooting:
[entra.md](entra.md).** This is the short version.

Without Entra the server issues one-time device codes from the admin UI. With
Entra, devices sign in through the browser and groups come from the token.

1. Register an application in your Entra tenant (single tenant). Add
   `<base URL>/auth/callback` as a redirect URI (web platform). Leave
   implicit ID and access tokens **off**.
2. Make the app emit the groups assigned to the application (`groups` claim,
   object ids only, no directory read permission). Very large group lists are
   rejected on purpose; limit the assignment instead.
3. Choose an identity — **exactly one** of the two:
   * **Certificate (recommended, `private_key_jwt`):** `quiver-server
     entra-schluessel` creates an RSA 3072 key and a self-signed certificate
     valid for one year. It prints **only** the public certificate, the
     thumbprint and the expiry; upload that certificate to the application in
     Entra (the certificate is also written to
     `<data>/entra-schluessel.crt.pem`). The private key
     (`<data>/entra-schluessel.pem`, mode 0600) never leaves the server. No
     client secret, which many tenants forbid by policy.
   * **Secret:** in `<data>/entra-secret` (or `QUIVER_ENTRA_SECRET_FILE`).
4. Start the server with `QUIVER_PUBLIC_URL=https://quiver.example.test`,
   `QUIVER_ENTRA_TENANT=<tenant GUID>`, `QUIVER_ENTRA_CLIENT_ID=<app id>` and
   the key (default `<data>/entra-schluessel.pem`, or
   `QUIVER_ENTRA_KEY_FILE`) **or** the secret. If both are present the
   server refuses to start; if one of the three pieces is missing, it does not
   start either. Permissions more open than 0600 are reported in the log.
5. No mapping step: every group id seen in a token creates a group
   "Entra-Gruppe <first 8 characters>" **once**, without tool sets – so it
   grants nothing until an admin assigns a set in the admin UI. After that the
   title and sets belong to the admin; Entra only replaces the members. Users
   without a group get no tools. With `QUIVER_ENTRA_GROUP_NAMES=true` the server
   also fetches the group's display name via Graph (read scope
   `GroupMember.Read.All`; the app needs the tenant's consent). The name
   replaces the automatic title as long as the admin has not set one of their
   own, and is shown small below the title in the admin UI. Without the switch
   the server never calls Graph; either way, permissions run on the object id
   only.
6. Root can appoint admins; an Entra user must sign in once before
   `quiver-server admin-setzen --oid <object id>` works.

**Rotating the certificate without downtime:** `quiver-server entra-schluessel
--erneuern` creates a second key (the active one stays untouched);
`--umschalten` makes it active, and the running server picks it up without a
restart. Both certificates are registered in Entra, so there is no gap. From 30
days before expiry the server warns in the log, in the admin UI and in the audit
trail (once per day). Existing keys are never overwritten.

The server refreshes each user's token hourly (with jitter) and when a device
connects after more than an hour. If Entra is unreachable, the last state stays
valid for at most 24 hours. If a user is blocked, no longer assigned, or their
token is revoked, their devices lose their tools on the next check. If an admin
deletes a group that came from Entra, it stays deleted; the admin UI can adopt
it again. At most 200 groups are created this way.

## Programs for the devices

The server runs no tools; it keeps their programs ready (task 37). Devices
download them with their device token via
`GET /api/v1/geraet/tools/<name>?system=…&arch=…`; only what is in **that**
device's desired state is served — a revocation takes effect immediately (403).

Two sources, and both are named explicitly:

| Folder | Content |
| --- | --- |
| `/opt/quiver/tools/<system>/<arch>/` | what the image brings (release of quiver-tools), `root:root`, read-only |
| `QUIVER_PROGRAMS=<folder>` | the operator's own programs; `<folder>/<system>/` covers every architecture, `<folder>/<system>/<arch>/` one |

`<system>` is `windows`, `macos` or `linux`, `<arch>` is `x64` or `arm64`. The
more specific location wins, and what the operator puts there wins over the
image.

The data folder is **not** a source. It belongs to the service, which writes
the database and the keys there; and from a folder the service user itself can
write to, the server serves nothing — start-up then logs a warning and the
folder is dropped. Put your own programs in a directory owned by `root` that
the service can only read (for example a separate, read-only mounted volume).

Put the programs themselves there (executable; `.exe` on Windows) and
optionally a `LISTE.json` with the version:

```json
{"version":"1.2.3","programme":[{"name":"quiver-devops","version":"1.2.3"}]}
```

Size and SHA-256 are always computed from the file — the list only supplies the
version. A program above 128 MiB is not distributed. The folders are owned by
`root` and read-only; **nothing** can be uploaded or changed through the web UI. What is
available is shown by `GET /api/v1/admin/programme` (admin: the program per
entry, the running version per device from the device's report).

A changed file changes the revision of the desired state; the server notices it
within 30 seconds and notifies the devices. An image **without** programs
is valid: the log then says “keine Programme” at start-up and devices receive
nothing (their configuration stays).

**The programs arrive at deploy time, not with the image** (task 45). The image
stays small, and a new tools version needs no new image.
`verteilung/programme.sh` downloads the release, checks every archive against
`SHA256SUMS` and every program against `LISTE.json`, and puts them together with
`ENTRIES.json` into a folder. That folder is mounted read-only at
`/opt/quiver/tools`:

```bash
QUIVER_TOOLS_VERSION=0.12.1 ZIEL=/srv/quiver/tools/0.12.1 verteilung/programme.sh
```

```yaml
    volumes:
      - /srv/quiver/tools/0.12.1:/opt/quiver/tools:ro
```

With the version in the path, `docker compose up -d` recreates the container
for a new version. The script needs bash, curl, sha256sum (or shasum), tar and
sed. To have the programs in the image instead:

```bash
docker build --build-arg QUIVER_TOOLS_VERSION=0.12.1 -t mcp-quiver-server .
```

## The library's own entries

The entries of our own tools (ABAP, DevOps, …) are rows in the server's
library. They don't come from the web UI but with the image: a release of
quiver-tools ships an **`ENTRIES.json`** next to the programs
(task 43), and `verteilung/programme.sh` puts it at
`/opt/quiver/tools/ENTRIES.json` after checking it against `SHA256SUMS`:

```json
{"version":"0.9.0","entries":[ <output of quiver-<tool> eintrag>, … ]}
```

**At start-up** – and only then – the server goes through the file once:

| Case | What happens |
| --- | --- |
| entry exists, `origin = own`, its `version` is **lower** than the delivered one | replaced by the delivered entry (read with `importieren`, checked against the same limits as in the UI) |
| same or higher version | nothing – the admin may have changed it on purpose |
| `origin = external` | nothing – a borrowed entry belongs to the admin |
| no entry with that id | nothing – **an image never creates tools**, that is a decision for the library |

**`active` stays.** What the admin switched off stays switched off. A default
value the admin gave a field (say, the address of the own company) stays as long
as the release brings no default of its own for that field. Everything
else (title, description, fields, `connectionTest`, the new `execute` switch)
comes from the release. Sets and their values are not touched: they hang on
field names, and a switch is still read as `true`/`false`
(`schalter_normalisieren`). Each replacement writes one line to the audit trail
(`art = abgleich`, actor `server`, e.g. “Eintrag abap aus quiver-tools 0.9.0
abgeglichen (0.1.0 → 0.9.0)”) and an info line to the log; afterwards the
devices are notified **once** so they reconcile.

Nothing here can stop the start: a missing file (older release), an unreadable
one, and a single invalid entry each produce a warning in the log, and the
affected entry stays as it is. Because the reconciliation only runs at start,
the server is *not* watched for a changed `ENTRIES.json` – a changed file takes
effect on the next start (`docker restart quiver`).

With an empty `QUIVER_TOOLS_VERSION` the image has no `ENTRIES.json`; the
build then says that nothing will be reconciled. The file is only read from the
folders from which programs come (`QUIVER_PROGRAMS` and the image): a folder
the service itself can write to is dropped at start-up already, and the data
folder does not count.

## Configuration

| Variable | Meaning |
| --- | --- |
| `QUIVER_PUBLIC_URL` | Base URL (`https`, or `http` only on loopback; default `http://localhost:<port of QUIVER_ADDRESS>`) |
| `QUIVER_ADDRESS` | Listen address (default `0.0.0.0:8740`) |
| `QUIVER_DATA` | Data folder (default `./data`) |
| `QUIVER_ADMIN_DIST` | Built admin UI (default `./admin/dist`) |
| `QUIVER_ENTRA_TENANT` | Tenant GUID (never `common`/`organizations`) |
| `QUIVER_ENTRA_CLIENT_ID` | Application (client) id |
| `QUIVER_ENTRA_SECRET_FILE` | Client secret file (default `<data>/entra-secret`); exactly one of secret and key |
| `QUIVER_ENTRA_KEY_FILE` | Private key for `private_key_jwt` (default `<data>/entra-schluessel.pem`) |
| `QUIVER_SETUP` | `mit-code` (default) or `ohne-code` (only with a loopback base URL) |
| `QUIVER_ENTRA_AUTHORITY` | Alternative authority, loopback only (tests) |
| `QUIVER_ENTRA_GROUP_NAMES` | `true` fetches group names via Graph; default `false` (old values `an`/`aus` are still read), any other value prevents startup |
| `QUIVER_ENTRA_GRAPH` | Base URL for Graph, loopback only (tests); fixed to `https://graph.microsoft.com` in production |
| `QUIVER_PROXIES` | CIDR list trusted for `X-Forwarded-For` |
| `QUIVER_PROGRAMS` | Folders with the programs to distribute, `:`-separated (default `/opt/quiver/tools`); folders the service can write to are not served |
| `QUIVER_LEGACY_DEVICES` | `gesperrt` (default once Entra is configured, otherwise `erlaubt`) for devices without a user |
| `QUIVER_UPDATES` | `true` (default) or `false` (old values `an`/`aus` are still read): may the server ask the GitHub releases for a new version — and deliver its packages to the devices? At most every six hours, no identifier, no payload. See [updates.md](updates.md) |
| `QUIVER_UPDATE_SOURCE` | loopback only (tests): base of the release query; fixed to the project repository in production |

> **Migration 0.7 → 0.8.** The old variable names (`QUIVER_ADRESSE`,
> `QUIVER_DATEN`, `QUIVER_OEFFENTLICH`, `QUIVER_PROGRAMME`,
> `QUIVER_ENTRA_GRUPPENNAMEN`, `QUIVER_ENTRA_SECRET_DATEI`,
> `QUIVER_ENTRA_SCHLUESSEL_DATEI`, `QUIVER_ALTGERAETE`, `QUIVER_EINRICHTUNG`,
> `QUIVER_UPDATE_QUELLE`) are still read. **If the old name is set, it wins** –
> an unchanged compose file therefore keeps overriding the new image's
> defaults and nothing moves. Every old name logs a warning. The image now uses
> `/data` instead of `/daten`; a data folder that was set explicitly keeps its
> path. The volume name deliberately stays `quiver-daten`: it identifies
> existing data.

`.env.example` is the template.

## Usage statistics

In the admin UI under **Usage** the operator sees which tools are used and
which are not. Clients count per day (UTC), entry, tool and agent and send the
sums to `POST /api/v2/device/usage`; the server **adds** them up and discards
the individual report.

* Stored are `nutzung` (day, entry, tool, agent, calls, errors, five duration
  classes) and `nutzung_berichte` (the report id, for idempotency). **No**
  column names a device, user, host or session, and the report does **not**
  write to the audit trail either.
* Retention: sums 400 days, report ids 10 days. Cleaned up at startup and then
  daily.
* Throttle: at most 20 reports per device and day — in memory only; it falls
  away with the day.
* Turning it off: the `UsageReport` organisation policy (default on, template
  in `verteilung/vorgaben/`, see [intune.md](intune.md)) or the switch in the
  client window. The policy wins; when off, the client counts and sends nothing.

The sums live in the same database as everything else and are therefore part of
the backup.

## Reverse proxy

Terminate TLS at the proxy, pass `Host` through unchanged, and list the proxy's
network in `QUIVER_PROXIES` (CIDR, comma separated) so the server trusts
`X-Forwarded-For` for throttling and the audit trail. The publish stays on
`127.0.0.1`; the proxy is the only way in.

## Backup

All state lives in `/data` (the volume):

* `quiver.db` with `-wal` and `-shm` — library, sets, groups, users, devices,
  audit trail, sessions, usage totals;
* `schluessel` — the key that encrypts refresh tokens. **Back it up, but
  separately from the database:** without it the tokens are useless, with it
  together the backup is a credential;
* `entra-schluessel.pem` and `entra-schluessel.crt.pem` if Entra uses a certificate;
* `.before-*` — automatic backups before a migration (the last three are kept).

Stop the container or use SQLite's backup API; copying a live `quiver.db`
without the WAL can lose the newest transactions. A restore is: stop, replace
the data folder, start.

## Upgrading

Replace the image and restart:

```bash
docker compose pull
docker compose up -d
```

Before a migration the server writes a backup and checks the integrity of both
files. Database migrations have no way back; to go back, restore the data
folder from the backup.

## Logs

`RUST_LOG` controls the level (`info` in the image). The process logs to
stdout; Docker rotates it. Every end of the client and every "left in the
tray" is a client-side log line (see [client.md](client.md)), not here.

During the first 15 minutes the log contains the one-time setup code. Treat the
log of that window as a secret.

## Troubleshooting

| Message / symptom | Cause and remedy |
| --- | --- |
| `421` on every page | `Host` does not match `QUIVER_PUBLIC_URL`. Open exactly that address; `localhost` and `127.0.0.1` are different. Behind a proxy: pass `Host` through. |
| Server refuses to start: base URL not https | Use `https`, or publish on loopback and use `http://localhost:…`. |
| Setup page says the window is closed | The first 15 minutes are over. `docker restart quiver`, reload. |
| Setup asks for a code that is not known | It is in the log of **this** start: `docker logs quiver \| grep Einrichtung`. |
| `docker exec … quiver-server` does not work | Use the absolute path or the name in `PATH` (`/usr/local/bin/quiver-server`); there is no shell. |
| Device gets no tools | The group has no set, the set is empty, or the entry is inactive. Check admin → Groups/Sets/Library. |
| Card says “This tool does not exist for this system.” | The program is not in the server store for that system/arch — see *Programs for the devices*. |
| Card stays on “Downloading from the server …” | The server store has no program for the device's system, or the file changed during transfer (503 in the log). Check `GET /admin/programme`. |
| Entra sign-in fails (`AADSTS…`) | See the table in [entra.md](entra.md#when-it-gets-stuck). |
| Group names stay "Entra-Gruppe …" | `QUIVER_ENTRA_GROUP_NAMES=true` and consent for `GroupMember.Read.All` are both required. |
| Certificate warning from 30 days before expiry | Renew with `entra-schluessel --erneuern`, upload, then `--umschalten`; see [entra.md](entra.md#renew-the-certificate-annually-without-downtime). |
| `docker stop` ends with 137 | SIGTERM did not reach the process; the image ends with 0. Check that the container was not killed by the runtime. |
| Health check fails | `quiver-server gesund` must answer over loopback; check the port and that the process is up. |
