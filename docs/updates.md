Deutsch: [updates.de.md](updates.de.md)

# Updates: who asks, who shows, who installs

The server learns that a newer version exists and shows it in the
administration. The client learns it **from its server** and offers the update:
"Update now" or dismiss the prompt. The client verifies the checksum directly with GitHub. Whoever runs no
device management can still update by hand from the release packages; the design
is in [ADR 0005](adr/0005-client-update.md), the step-by-step for Intune is in
[intune.md](intune.md).

## At a glance

| Piece | Where |
| --- | --- |
| Server asks | GitHub release of the repository, at most every 6 hours, jitter up to 30 min |
| Switch | `QUIVER_UPDATES=true\|false` (default `true`; old values `an`/`aus` are still read) — switches the query **and** the package delivery |
| Identifier / payload | none — one anonymous GET, nothing else |
| Remembered in | table `update_stand` (schema 6), so a restart does not ask again |
| Server keeps | the package under `<data>/updates/<version>/`, checked against `SHA256SUMS` |
| Client asks | only its own server (`GET /api/v1/geraet/updates`, `…/updates/paket/{name}`) |
| Client shows | window and tray: version, operator's text, link to the changes, "Update now" / "Later" |
| Client installs | itself — after checksum, size and self-test (see below), by default after clicking **Update now** |
| Administration shows | `GET /api/v1/admin/updates`: newest client version, newer server version, devices with older clients |
| Device management | MSI or `.pkg` via Intune — [intune.md](intune.md) |

## What the server asks

`GET https://api.github.com/repos/patimweb-labs/mcp-quiver/releases/latest` —
unauthenticated, with `User-Agent: quiver`. Read from the answer:

* `tag_name` → the version (`v0.3.0` becomes `0.3.0`),
* `html_url` → the link to the changes,
* `published_at` → for display only,
* `assets` → file names, sizes and download URLs of the packages.

A draft or a pre-release is **not** an offer: it is rejected. Values that do not
fit are ignored and logged; a failed question leaves the last known state
untouched and shows the reason in the administration.

Whether a version is "new" is decided by a version comparison, never by the
order of the answers: `0.3.0` is newer than `0.2.9`, `1.0.0-rc.1` is older than
`1.0.0`. An unreadable version is never newer — so no answer can cause a
downgrade hint.

The source is fixed to the project's repository in production; tests and
development may point `QUIVER_UPDATE_SOURCE` at a loopback address.

## Where packages are fetched from

The server fetches a package only from the hosts a GitHub release names:
`github.com`, `objects.githubusercontent.com` and
`release-assets.githubusercontent.com` (loopback in tests). Any other address —
including an `https` address on the local network — is not fetched; the list is
`DOWNLOAD_HOSTS` in `crates/domain/src/updates.rs`, and a redirect to another
address does not count.

## How much space the store may use

The packages live under `<data>/updates/<version>/` — the same directory as the
database. So that a full disk cannot stop every write:

* **2 GiB** in total. If the store is larger, the **oldest** version goes; the
  store is pruned at start-up and after every new package.
* With less than **1 GiB** free, nothing more is fetched: the device gets
  **503** instead of a half-written package.
* One download per version and package. Ten devices fetching the same package
  at the same time produce one download and nine answers from the store.

## What the client shows

The client asks its server at most every six hours (jitter 30 minutes) and gets
the newest published version, the link and the packages for its system. If the
version is newer than the running client, a hint appears as a **toast in the
bottom right corner** over the content and in the tray line:

The tray shows the version. On managed devices, it only refers to device
management if the client cannot offer installation. A custom `UpdateNotice`
takes precedence.

The toast is about 360 px wide (narrower when the window plus its margins
cannot fit that), floats over the page — the content does not move — and can be closed using the cross at the top right.
During installation the card shows progress and cannot be closed.

**Update now** installs the update and restarts Quiver. The **Show update**
download icon in the header reopens a dismissed prompt. If the package is
missing, use **Check again**. When the server supplies a matching package,
the prompt reopens even for the same version.

![Update requiring system confirmation](bilder/fenster-light-update-rechte-560.png)

Installable offers are dismissed **per version**. The version is stored as `dismissedUpdateVersion`
in the profile (`ui.json`), so the toast stays away across restarts — until a
**newer** version appears. The tray line keeps its hint; the cross only clears
the toast.

If a package for **this** installation exists, the toast offers **Update now** —
download, check, self-test, swap (below). There is always a link to the changes
(it opens in the system browser) and **Check again**. While swapping, the toast
shows a ring and the progress, after the swap "Version X is installed", and a
failed swap the error with its reason — progress and "installed" without a
cross, an error with one.

## How the client swaps itself

1. **Stop the tools.** Running calls get up to 10 seconds to finish, then the
   entries are stopped. Nothing is swapped in the middle of a call.
2. **Download** the package from its own server (device token) into
   `<profile>/updates/<version>/`. The client checks `Content-Length` and the
   SHA-256 from the server's answer while streaming; a mismatch deletes the file.
3. **Check and self-test.** First the client looks up the package checksum
   **directly at GitHub**
   (`…/mcp-quiver/releases/download/v{version}/SHA256SUMS`, `https` only, no
   redirect other than to the delivery hosts, no device token). If it differs
   or cannot be reached, there is no update and the message says so. Then it
   unpacks (ZIP/`tar.gz` with `flate2`, `.dmg` with `hdiutil`/`ditto`) and runs
   the new binary as `quiver --selbsttest`: exit 0, no window, no profile. If it
   fails, nothing changes.
4. **Swap** according to the installation type (see the table in
   [ADR 0005](adr/0005-client-update.md)): rename the old file to `<name>.old`,
   put the new one next to it, write a marker into the profile.
5. **Restart.** The window says "Version X is installed", closes, and only
   after the profile has been released does the new version start. On the second
   start without proof the old version comes back (`<name>.old`). The marker and
   the restart request live in the profile (0600); both paths must match this
   installation (`ziel` = own program or bundle, `sicherung` = `<ziel>.old`).
   Anything else is dropped and reported, never touched.

The **profile is never touched**: settings, vault, device token, entries,
access data, tool sign-ins, autostart and the downloaded tools stay exactly as
they were. A test compares the profile before and after the swap.

## What the administration shows

The overview page shows the newest published client version, when it was last
asked, whether the **server** itself is older, and which devices report an older
client. The devices page marks those devices next to their client version.

The server never updates itself; if it is older, it is rebuilt and redeployed
(container image) — see [betrieb.md](betrieb.md).

## Failures

| Case | Behaviour |
| --- | --- |
| GitHub not reachable | last known state stays, the error appears in the administration; no buttons |
| `QUIVER_UPDATES=false` | nobody asks and nothing is delivered; the administration says so |
| no answer yet | client shows nothing; administration says "not asked yet" |
| unreadable version | rejected, logged, nothing shown |
| checksum wrong | server does not deliver, client does not swap; message in the window |
| self-test fails | nothing is swapped; the message names the reason |
| new version does not start | second start restores `<name>.old` |

## Automatic (task 44)

With `UpdateAutomatic=true` or by default in headless mode, no click is needed. Right after start and then every six hours the client
asks its server. If a package for **its** installation is ready, it installs it
by itself: the same path as the button (download, size and SHA-256, checksum at
GitHub, self-test, swap), then it restarts. While a tool call is running it
waits and asks again after five minutes. Each version is tried at most twice
(counted in `update-auto.json` in the profile): if the new version does not
come up, the fallback restores the old one, and that one does not install it a
third time. The button stays.

### With a password: the button, never the automation

If the swap needs administrator rights, the "Update now" button stays and the
**system** asks for the password. The automation never does this, otherwise a
password dialog would pop up unasked.

| System | When | How |
| --- | --- | --- |
| Linux | `.deb`/`.rpm` known to the package manager (`rpm -qf`/`dpkg -S`) | `pkexec` (Polkit dialog), then `apt-get install` or `dnf install` (fallback `rpm -U`) |
| Windows | `.zip` in a folder without write access (not on managed devices) | User Account Control (UAC), PowerShell swaps the file |
| macOS | bundle without write access (not on managed devices) | administrator dialog (`osascript`), then the bundle is swapped |

The usual checks run first (size, SHA-256, checksum at GitHub, self-test where
possible). The script with administrator rights copies the **package** into a folder only the administrator can write, checks the SHA-256 **once more** there and installs/extracts from there; paths and checksum are
passed as arguments. If the user cancels the dialog nothing happens: the window shows the cancellation and "Check again" brings the offer back. There is no fallback (restoring `<name>.old`) because the old
version then belongs to the administrator. The client restarts afterwards.

**Not yet verified on real devices:** Windows (UAC) and macOS (administrator
dialog) are only covered through tests of the script building blocks.

Where even that does not work, only the notice remains (no package for this
installation, unknown installation). Switch off: `UpdateAutomatic=false`
(automation only) or `UpdateOffer=false` (notice only).

## Policies

The operator settings (`ServerUrl`, `Autostart`, `UpdateNotice`,
`UpdateOffer`, `UpdateAutomatic`; until 0.7 `UpdateHinweis`, `UpdateAngebot`, still read) are read only from the managed area of the platform, never
written by quiver: `HKLM\Software\Policies\mcp-quiver` on Windows, the managed
preferences for `de.weppelmann.mcp-quiver` on macOS, `/etc/mcp-quiver/policy.json`
on Linux (root-owned, not world-writable). `UpdateOffer=false` switches the
offer off, `UpdateAutomatic=false` only the installation without a click. Offers are on by default. Templates with a placeholder address are in
`verteilung/vorgaben/`; how to roll them out is in [intune.md](intune.md).

## Migration from 0.7 to 0.8

Everything visible outside the program is named in English since 0.8. An
existing installation keeps working **without any action**: the client moves its
profile once on first start, and old names are still read.

| 0.7 | 0.8 |
| --- | --- |
| `<profile>/zustand.json` | `<profile>/state.json` (camelCase English keys; old ones are read; truth values `true`/`false`) |
| `<profile>/oberflaeche.json` | `<profile>/ui.json` |
| `<profile>/tresor/` | `<profile>/vault/` (`tresor.json` → `vault.json`, `tresor.schluessel` → `vault.key`, `tresor.sperre` → `vault.lock`) |
| `<profile>/protokoll/` | `<profile>/logs/` (`aufrufe-*` → `calls-*`, `prozesse-*` → `processes-*`) |
| `<profile>/freigabe/` | `<profile>/releases/` (cache only) |
| `<profile>/vertrauen.json` | `<profile>/trust.json` |
| `<profile>/instanz.sperre` / `instanz.port` | `<profile>/instance.lock` / `instance.port` |
| `<profile>/kern.sperre` | `<profile>/core.lock` |
| `<profile>/update-offen.json` / `update-neustart.json` | `update-pending.json` / `update-restart.json` |
| `quiver-einstellungen-<date>.json`, format `mcp-quiver/einstellungen` (1) | `quiver-settings-<date>.json`, format `mcp-quiver/settings` (2); format 1 is still imported |
| `QUIVER_PROFIL`, `QUIVER_TRESOR`, `QUIVER_MCP_ADRESSE` | `QUIVER_PROFILE`, `QUIVER_VAULT` (value `memory`; `speicher` still works), `QUIVER_MCP_ADDRESS` |

If both the old and the new name exist, the new one wins; the old one is moved
aside as `<name>.old-<time>` and never deleted. A second start changes nothing.
A running **old** instance is still detected (the new client also checks
`instanz.sperre`), so two instances never run after an update. The vault is
moved only after it has been read successfully at the new location; the keyring
(`mcp-quiver`/`master-key`) and the HKDF infos stay unchanged.

The server keeps reading the old variable names; if the old name is set, it wins
(see [betrieb.md](betrieb.md)). The image uses `/data` instead of `/daten`; a
data folder that was set explicitly keeps its path.

The decision is recorded in [ADR 0009](adr/0009-update-mit-passwort.md).
