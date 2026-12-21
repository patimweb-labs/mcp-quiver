Deutsch: [client.de.md](client.de.md)

# The quiver client

`quiver` is the program on the device: it installs and runs the tools, keeps
the credentials and is the one endpoint every agent talks to. This page
describes what the window does, where the files are and what stays private.
Installation per platform is in the [installation guide](installation.md).

**Inhalt** · [Start and tray](#start-and-tray) · [Signing in](#signing-in) ·
[Agents](#agents) · [The tools page](#the-tools-page) ·
[Protocol and privacy](#protocol-and-privacy) · [Window and layout](#window-and-layout) ·
[Environment](#environment) · [Client log](#client-log) ·
[Troubleshooting](#troubleshooting)

## Start and tray

On enrolled devices the **Overview** shows running entries, connected agents
and the three most recent calls. Select an issue to open its entry, or launch
an installed app directly.

**Copy diagnostics** and **Save support report** provide the same local
snapshot with the version, connection, endpoint and vault status, and counts.
The report omits addresses, names, error messages and call contents. Quiver
does not send it anywhere.


After the first start the client sits in the tray; agents reach the tools at
`http://127.0.0.1:8741/mcp`.

Closing the window does not stop quiver: the core, the MCP endpoint and the
sync keep running, and the tray icon stays. The **first** time, a dialog says
so ("quiver keeps running in the tray") and offers **Keep in tray** or **Quit
quiver**; after that, closing puts the window away without asking (remembered
in `ui.json` as `closeHintShown`). To **quit**, use the tray menu or
**Ctrl+Q** (Cmd+Q on a Mac). Ctrl+C and SIGTERM stop the core in order. Every
end and every "left in the tray" is written to the log **with its cause**
(tray, Ctrl+Q/Cmd+Q, window, Ctrl+C, SIGTERM, second instance, system logout). A second
start (double click while quiver sits in the tray) shows the window of the
running instance and ends itself — one instance per device.

![The close dialog](bilder/fenster-dark-schliessen-560-en.png)

The tray menu shows the state (`Verbunden · 4 Tools · 1 Agent`), opens the
window, toggles **Start at login** and quits. The same switch sits on the
*Connection* page; whether it is on is read from the system (LaunchAgent,
registry value or `.desktop` file), not remembered by the window. Autostart
always starts with `--background` (until 0.11: `--hintergrund`, still accepted)
and therefore **without a window**: at login quiver sits in the tray only.

On Windows **two** values belong to it. Next to
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (the command) Windows
remembers under `…\CurrentVersion\Explorer\StartupApproved\Run` whether the
user switched the entry off — that is the *Startup apps* switch in Windows
Settings and the *Status* column in Task Manager. An entry that is off there
starts nothing, even if the Run value is present. The client therefore reads
both (the checkbox shows "off" when Windows will not start the entry) and, when
switching it on, re-enables **only our own** value; other entries are left
alone.

On start the client checks whether an **existing** entry still matches the
running program: if it points at another or vanished program, or at an old or
missing argument, it is rewritten — with the running program and `--background`,
old → new in the log. A missing entry is not created: the client catches up, it
never switches autostart on by itself. If quiver runs from a Cargo target
directory (`target/debug`, `target/release` or below `CARGO_TARGET_DIR`) or from
a throwaway path (App Translocation on macOS, AppImage mount on Linux), nothing
is rewritten; a developer build only enters autostart through the switch. Inside
a `.app` bundle the entry holds the executable (`…/Contents/MacOS/quiver`), for
an AppImage the path from `$APPIMAGE`, on Windows the MSI install location
(`%LOCALAPPDATA%\Programs\mcp-quiver`).

In the background quiver is visible **only** in the tray: no Dock icon, no
Cmd+Tab entry, no taskbar button. With the window open it behaves like a normal
program — Dock, Cmd+Tab and the taskbar are there so you can find it and switch
to it. On macOS the client switches the application's activation policy at
runtime (`Regular` with a window, `Accessory` when put away); `LSUIElement`
stays `false`, because a fixed setting could only do one of the two. On Windows
the put-away window takes its taskbar button with it. On Wayland a window
cannot be hidden, so it is minimised there; on X11 and XWayland it is hidden
like on Windows.

## Signing in

The *Connection* page first asks **only** for the server address (`https`
everywhere, `http` only on `127.0.0.1`, `::1` or `localhost`). The last address
is pre-filled, also after signing out. **Continue** asks the server which ways
it offers (`GET /api/v1/anmeldearten`) and then shows **either** *Sign in with
Microsoft* **or** the one-time code field — never both. A server that offers
neither says so in plain words.

With Entra the browser opens; the client itself never talks to Microsoft. The
server returns exactly one one-time code to a listener on `127.0.0.1` (path
`/quiver`, free port, five minutes, one answer, `zustand` compared in constant
time) and the client exchanges it with its own PKCE verifier. While waiting, the
page says *Continue in the browser …* and offers *Open browser again* and
*Cancel*. Afterwards it shows *Signed in as …* and the device. An old device
token is sent along, so a repeated sign-in keeps the **same** device.

If the server rejects the device, the reason decides what happens:
`gesperrt` and `kein-zugriff` stop every tool, remove the token and say what to
do; `neu-anmelden` (and any unknown reason) stops every tool but **keeps the
device token and all settings** and offers *Sign in again*, with a hint in the
tray. A 401 (device removed or token invalid) asks for a new sign-in as before.
*Sign out* asks first, says what happens (agents lose all tools, settings
remain), deletes the device **on the server** and keeps the server address. If
the server cannot be reached, the client says so. An agent cannot trigger any
of this.

## Agents

Agents connect through the local endpoint and are paired **once** in the
window (*Agents* → *Pair agent*). The kind decides the snippet: pi, Claude Code,
OpenCode, GitHub Copilot and Hermes each bring their own ready-made text, and
the token can be renewed at any time — the old one stops working immediately.

![Pairing dialog](../docs/bilder/fenster-dark-koppeln-800.png)

![Agents page: one endpoint, one token per agent](../docs/bilder/fenster-dark-agenten-800.png)

Agents cannot switch tools off, sign in or trigger a setup. There is no tool
for it.

Under **Tool permissions**, clear **All current and future entries** for a
paired agent. Uncheck any entries the agent should no longer use. **Save**
applies the selection to open sessions too. With no entries selected, the
built-in Quiver helpers remain available. Client-launched apps see only the
tools listed in their package.

## The tools page

**Mod+K** searches IDs, titles, descriptions and tool names. **Favorite**
pins entries to the top and **Compact** collapses their details. Both settings
persist locally. **Calls** opens the filtered protocol.


Each card shows the entry, its state and what is missing. An entry can be
switched off by the admin without being deleted (*Aktiv* in the editor or the
switch in the row). It stays in the library and in sets but runs on no device;
the client stops it on its next sync.

Some tools keep their credentials in **profiles** (several wikis, mailboxes,
hosts, SAP systems). Such entries carry a *setup*; the tools card then shows
**Set up**. The client runs the same program with the same environment and the
same `${field}` placeholders as the runtime and waits until the user closes the
page in the browser: exit 0 means done and the entry restarts (new profiles take
effect immediately), exit 1 means cancelled, anything else is shown as an error
on the card. While it runs, **Cancel** sits next to it; after 15 minutes it ends
by itself, and quitting the client cleans it up. Credentials never pass through
an agent. In the admin interface the command sits in the *Einrichtung
(optional)* section and the list shows a *mit Einrichtung* badge.

![Setup on the tools card](../docs/bilder/fenster-dark-einrichten-800.png)

An entry can be **switched off on this device alone**: every card on the *Tools*
page carries the switch *Active on this device* on the right, on by default.
Switching it off ends the running process within a second, drops its tools from
`tools/list` and tells every connected agent (`list_changed`). A call after that
answers “<title> is switched off on this device — switch it on in the quiver
window under Tools”, never “unknown”. Values, connections, secrets and the
sign-in are kept — only *Sign in*, *Set up* and *Test connection* are locked
while it is off. The
choice survives restarts, syncs, changes to the entry on the server and an
import (**off stays off**; the backup carries it), and the admin interface shows
“am Gerät abgeschaltet” as a neutral state, not a problem. Agents cannot switch
anything; there is no tool for it.

Some tools need **several similar credentials** that the user adds one by one —
SSH connections with a name, host, port and user, for instance. Such entries
carry a *list of connections* (admin: *Mehrere Zugänge (optional)* with a
heading, a singular label and fields, source only *device*); the tools card then
shows “Verbindungen (2)” with **Verbindung hinzufügen** and the expandable list:
edit, delete (with a confirmation) and, per stored secret, a separate **Geheimnis
löschen** — handy when the login password should go once the key is set up.
Secrets live in the encrypted vault file, the remaining values in the client
configuration.
On start the tool receives all connections as JSON in `QUIVER_ZUGAENGE`; an
entry without any connection still runs and reports “no connection” itself.

![Connections on the tools card](../docs/bilder/fenster-dark-zugaenge-800.png)

An entry may carry a **test command** (`connectionTest`, the admin interface
writes it from what the tool reports). Then every row of the connection list
carries **Verbindung testen**, and so does the settings dialog of an entry
without a list. A click runs the same program with the same environment and the
same `${field}` placeholders as the start, and checks the values **as they
stand in the form** — for secrets the value just typed, otherwise the stored
one. With several connections the tool sees only the one being tested
(`QUIVER_ZUGAENGE` with a single element). The limit is 30 seconds; quitting the
client ends the process. Exit 0 is green with the first three lines of stdout;
anything else is red with the first three lines of stderr (or stdout if there is
no stderr), and every stored secret value in that text is replaced by `••••`.
The result stays below the row or the button until a value changes or the test
runs again — a running test shows a spinner instead of the button. The test
restarts nothing, never reaches the server, and appears in the local log like a
setup command, without values. Without `connectionTest` there is no button.

Some fields carry a **help link** next to the input (admin: *Link text* and
*Link address*, `${feld}` placeholders allowed — for example
`${url}/settings/api-and-access`). The button is only clickable once every
placeholder can be filled from what stands in the dialog right now; otherwise
it is greyed out and says which field is still missing. A click opens the
address in the default browser — nothing else, no login, no listener.

![Settings dialog with a help link](../docs/bilder/fenster-dark-angaben-800.png)

An admin can **pre-fill** values from the server (set dialog, per field
*Vorschlag* or *Fest*; secrets are not offered at all). A *suggestion* arrives
filled in and stays editable, with **Auf Vorschlag zurücksetzen** next to it as
soon as the user types something else. A *fixed* value is greyed out and cannot
be changed — the note says “von deiner Firma vorgegeben”. A required field that
is pre-filled counts as answered. Fixed values and adopted suggestions are not
stored on the device, so a change by the admin takes effect with the next sync,
without signing in again.

![Settings dialog with a fixed value and a suggestion](../docs/bilder/fenster-dark-vorgaben-800.png)

Fields carry a **kind** (admin: *Art* and *Titel*): text, password, number,
switch (checkbox), address (checked for `http(s)://`) or a choice list with
fixed options. A *title* replaces the field name in the dialog — “SAP-Benutzer”
instead of `benutzer`. The field list scrolls with an always visible bar; while
“Speichern” is disabled, the reason stands next to it (“Es fehlt: SAP-Benutzer,
ADT-Adresse”). Empty, non-required fields are always allowed.

The settings of a device can be **backed up and restored on another device**:
the tools page carries *Exportieren* and *Importieren* in its header. The file
`quiver-settings-<date>.json` holds the values and connection lists of all
tools; on request also the secrets — then encrypted with XChaCha20-Poly1305 and a
key derived with Argon2id (password of at least eight characters, file mode
0600). The device token, agent tokens and the tools' own sign-ins are never part
of it; they belong to the device and to the sign-in. An import first shows a
preview (new, changes, skipped), then merges instead of replacing — what exists
only on this device stays — and restarts the affected entries. Entries this
device does not have are skipped; a wrong password changes nothing. The choice
“switched off on this device” travels with the file and shows up in the
preview — off stays off.
The file identifier is `mcp-quiver/settings` (version 2). Backups from 0.6 and
0.7 (`mcp-quiver/einstellungen`, version 1, German keys) can still be imported.

The variables in the table below are English since 0.8; the previous names
(`QUIVER_PROFIL`, `QUIVER_MCP_ADRESSE`, `QUIVER_TRESOR`) are still read. If the
old name is set, it wins, and the log warns.

## Where the programs come from

The client no longer ships any tools. It receives them from the server
(task 37): on sign-in, at start-up and on every sync it compares the desired
state with what is in the profile. If a program is missing or its checksum does
not match, it downloads it, verifies size and SHA-256 and restarts it. Tools are
therefore always at the server's version.

Storage **next to** the profile, in the device's data folder
(`~/Library/Application Support/mcp-quiver`, on Linux `~/.local/share/mcp-quiver`,
on Windows `%LOCALAPPDATA%\mcp-quiver` — **not** the roaming profile):
`tools/<name>/<sha256>/<program>` and `data/<eintrag_id>/` for the tools' own
data. Directory 0700, file 0700 (on Windows: a DACL for the current user only,
inheritance off). An old `<profile>/tools` folder is cleaned up after the first
successful load from the new place (best effort; if Windows still holds a
running file, the next sync tries again). It is
written to a temporary file in the target directory, size and checksum are
counted while writing, then `fsync` and rename; only then is the file made
executable. Before **every** start it is verified again (same file, no link,
size and SHA-256 **and** its origin, see below); if anything is off, it is
downloaded again. Old versions are removed after the first successful start.
Loading runs outside the lock (which only covers the rename), has a limit of 120
seconds and aborts when no byte arrives for 30 seconds: a hanging server does
not hold up another entry, and “Stop” takes effect immediately.

An entry therefore names just the **program name**, such as `quiver-devops`.

### The second source: the official release

The checksum in the desired state only says *that* the bytes are the same as in
it — not *who* made them. A hijacked server (or a TLS middlebox with its own CA)
could otherwise name its own file with its own checksum. So the client reads the
origin straight from GitHub: per tools version
`…/patimweb-labs/quiver-tools/releases/download/v{version}/PROGRAMME.json`
(from tools 0.3.0). Older versions do not have that file; there the client loads
`SHA256SUMS` and the archive for its system
(`quiver-tools-{version}-{system}-{arch}.tar.gz`, at most 128 MiB), verifies it
against `SHA256SUMS` and reads `LISTE.json` from it.

Limits: `https` only, redirects only to `github.com`,
`objects.githubusercontent.com` and `release-assets.githubusercontent.com`,
size and time limits, **no** device token and no other header. The result is
cached per version in `<profile>/releases/<version>.json` (0600, atomic). If
GitHub cannot be reached, programs already verified or confirmed keep running;
a new one waits with “Being checked against the official release …” (backoff,
at most every 30 minutes; “Check again” asks immediately).

If the program is not in the list, the card says so — with name, version and
the first 16 characters of the checksum — and offers **“Trust this program”**.
The confirmation comes first, then the act; exactly this checksum is confirmed,
in `<profile>/trust.json` (0600). Only the window can do that: the server
and the MCP endpoint have no way in.

**Foreign commands** — `npx`, `uvx`, `docker`, fixed paths, sign-in and setup
commands too — start only after one confirmation per fingerprint of program,
argument list and the *names* of the environment variables (not their values).
The card shows the full command. What is confirmed is the template, not the
substituted value: the account changes, the command does not. If the server
changes the command, it is a different fingerprint and therefore a new
question. After this update every existing foreign command needs that
confirmation **once** — the card says why.

Honest about what this does not protect: whoever controls **repository and
server** can publish their own version and put it into the desired state in the
same move (only a signature with a key outside the repository would help — that
does not exist yet), and whoever can write the profile can write confirmations
themselves (file permissions are what stands against that, nothing more).

What the server has for which system:

| System | Query |
| --- | --- |
| Windows x64 | `system=windows&arch=x64` |
| macOS arm64 | `system=macos&arch=arm64` |
| macOS x64 | `system=macos&arch=x64` |
| Linux x64 | `system=linux&arch=x64` |
| Linux arm64 | `system=linux&arch=arm64` |

If the server does not have the program for the device's system, the card says
“This tool does not exist for this system.” — not an error, no red state. An
entry with an **old fixed path** heals itself: only the program name counts.
Messages in the window never name someone else's file path, only the name and
the reason; the full path is in the log.

When an entry is no longer assigned (removed from the group, locked, access
withdrawn) the client stops the tool and **deletes the program**; the
configuration (settings, accounts, secrets, the tool's sign-in) stays and
applies again as soon as the entry comes back. Signing out on the device
likewise deletes only the programs. While loading, the card shows “Downloading
from the server …” or “Updated”. If the server cannot be reached, the programs
already downloaded keep running under the previous rules.

`QUIVER_TOOLS_DIR` remains for development: a folder with the programs lying
flat (for instance a checkout). It overrides the profile store so a program can
be tried without a server.

### The display while loading

While syncing or downloading, a sentence with a spinner sits at the top of the
tools page: “Connecting to the server …”, “Downloading tools (3 of 12)”,
“Starting …”. At the end it briefly says “Everything up to date” (or “2 tools
updated”) and disappears after four seconds. On the card it says “Downloading …
42 %” (the share, as soon as the size is known) or “Updated”; the tray shows the
same state in short form.

The display appears **only when there is something to do**: anything shorter
than 300 ms is not shown (no flicker), and while nothing runs the window does
not repaint. If the system asks for reduced motion (egui without animations),
the sentence appears without a spinning ring.

The **“Update tools”** button (on the page and in the tray) asks the server
immediately. It is disabled while a sync runs. Afterwards the display reports
“Everything up to date” or how many programs came; if there is no connection
(not yet bound or just disconnected), the client says so in the note above the
cards instead of asking into the void.

If something goes wrong while loading, the card names the reason and offers
**“Try again”** next to it. A program that fails to load does not hold up the
others.

## Signing a tool in

Some tools sign in on the user's behalf (Microsoft 365, ZEP). The sign-in is
always triggered by the user in the window, never by an agent; the card shows
**one** sentence and **one** named button. No button is ever just a symbol,
not even in a narrow window:

| State | Sentence on the card | Button |
| --- | --- | --- |
| not signed in | “Not signed in” | **Sign in** |
| check running | “Checking sign-in …”, spinner | none (disabled) |
| signing in | “Signing in via browser …” | none |
| signed in | “Signed in as …” | **Sign out** |
| expiring | “Signed in as … – the sign-in expires soon” | **Sign in** |
| failed | the reason in one sentence | **Check again** |

The check is a look into the tool's vault, not a browser round: it gets **10 s**.
If the tool does not answer, a sentence and **Check again** remain — not a
spinner that never stops. “Check again” only asks for the status; it signs
nobody in and does not restart the entry while nobody is signed in. A tool that
knows when its token expires reports it with **exit 3**; the card then offers
“Sign in” before work stops in the middle.

![Signing in on the tools card](../docs/bilder/fenster-dark-anmeldung-800.png)

If the program is missing on this device, the card says **once**: “This tool is
not installed on this device.” — no technical error, no sign-in and no setup
button (there would be nothing to start). The hint for the admin (“please
provide it on the server”) goes to the entry's log. If the server does not have
the program for this system, the card says “This tool does not exist for this
system.” instead — also without a button.

On **Windows** the client starts tools and sign-in commands without a console
window of their own (`CREATE_NO_WINDOW`): no black console flashes up, and a
tool is a background process. Signing in happens in the default browser. The
way back from the browser runs over `http://127.0.0.1:<port>` — the client and
its tools bind **only** to 127.0.0.1, so the Windows firewall stays out of the
way and nothing is reachable from outside. A tool's token lives in the tool's
vault under `%APPDATA%`, never with an agent.

## One card, one button per effect

Every card carries exactly one button for the settings: if required values are
missing, **Complete settings**; otherwise the **pencil** (“Edit”). If there is
nothing to enter, there is no pencil either — with an access list, **Add …**
leads to the list. What is missing appears on one line (“Needs input: path”),
not once more underneath. Every further button on a card has its own named
effect: **Sign in**, **Sign out**, **Check again**, **Set up**, **Cancel**,
**Export**, **Import**.

## Updating quiver

The client never asks the internet. Every six hours it asks **its server**
whether a newer version is published (`GET /api/v1/geraet/updates`, with the
device token). If there is one, a toast appears in the bottom right corner over
the content — the content does not move — and a hint in the tray line: the
version, the operator's text and a link to the changes. If a package for this
installation exists, the toast offers **Update now**.

**Update now** does the following, in this order:

1. running tools are stopped (running calls get up to 10 s to finish),
2. the package is downloaded from the own server into
   `<profile>/updates/<version>/`, checking `Content-Length` and SHA-256 from the
   server's answer while streaming,
3. the new version is unpacked and started as `quiver --selbsttest` — exit 0, no
   window, no profile; if that fails nothing changes,
4. the old program is renamed to `<name>.old`, the new one is put next to it,
   and the window says "Version X is installed" and closes,
5. the new version starts once the profile has been released. If it does not
   come up, the second start puts the old one back.

The **cross** in the toast's top right corner clears the hint for this version —
permanently: the version is stored as `dismissedUpdateVersion` in the profile
(`ui.json`), so the toast stays away across restarts and only comes back for a
newer version. The tray line keeps its hint. There is no cross while swapping and
after the swap: something is running there.

Which packages are used is decided by the client from its own path: portable ZIP
and per-user MSI on Windows, `.app` from the `.dmg` on macOS, AppImage and
`tar.gz` on Linux. An installation from `.deb`/`.rpm` (system directories) or a
folder without write permission only gets the hint — quiver does not touch a
program folder that belongs to the system, and it never asks for root.

The **profile is not touched**: settings, vault, device token, entries, access
data, tool sign-ins, autostart and the downloaded tools stay as they are. That
is checked by a test that compares the profile before and after the swap.

`quiver --selbsttest` is a plain check: it prints the version, exits 0 and
touches neither the profile nor a window. It is what the self-update runs before
swapping.

The button is only the fallback now: since task 44 the client does the same
**by itself** as soon as it knows the package and no tool call is running
(after start and then every six hours), at most twice per version. The policy
`UpdateAutomatic=false` keeps it at the button.

If the operator switched the offer off (`UpdateAngebot` policy), the hint
remains; installing is then done by device management (Intune) or by hand from
the release. Details: [updates.md](updates.md).

## Where the key lives

The tools' secrets (refresh tokens for m365 and zep, SSH private keys) lie
encrypted in **their** data folder. The key for them does not lie next to them
but in the **system key store** — and only the client uses it:

| System | Where the main key lives |
| --- | --- |
| macOS | Keychain (`mcp-quiver`, account `hauptschluessel`) |
| Windows | The user's Credential Manager |
| Linux | Secret Service over D-Bus (GNOME Keyring, KWallet, KeePassXC) — pure Rust |

Without a system store (say a Linux without Secret Service) the client uses the
file `<profile>/vault/vault.key` (0600). The log carries a warning and
the connection page says “Key: protected as a file only”, with the reason — the
protection is weaker then.

HKDF-SHA256 derives two kinds of keys from the main key:

- the client vault's key (`quiver-client-vault/v1`),
- one per tool (`quiver-tool/v1/<eintrag_id>`).

When starting a **distributed** tool from version 0.4.0 on, the client passes
its data folder (`QUIVER_TOOL_DATA`) and `QUIVER_KEY=stdin`; the
**first line** on stdin is the entry's key, followed by the MCP stream. Foreign
commands (`npx`, `docker`, fixed paths) and older tools get nothing; the key
never appears in the environment, in arguments or in the protocol.

“Always allow” applies **per client build**, not per tool: the prompt appears
once after a client update, not for every tool.

**What this protects — and what it does not.** An agent, a `cat`, a `grep` or a
backup of the profile and data folders yields no plaintext, and a tool does not
reach the client's vault. Against malware running as the same user it does
**not** help on Windows and Linux: it can query the system store just like the
client. Only a password at startup would help there, and that does not exist
yet.

If a vault was unreadable (say a new main key), the client moves the old file
aside as `vault.json.unreadable-<time>`, continues empty and says “sign-ins
needed again” in the window — the old file is never deleted.

## Protocol and privacy

The window's **Protocol** page lists every tool call an agent triggers (time,
agent, entry, tool, duration, result) and, in the *Tool logs* tab, what the tool
printed on stderr. A click on a row opens the details: arguments, error text
and a preview of the response. Filters narrow by entry, tool, agent, period
(last hour, today, 7 days) and errors only.

Everything stays on the device: `<profile>/logs/calls-YYYY-MM-DD.jsonl`
and `processes-YYYY-MM-DD.jsonl`, deleted after 7 days and never more than 50 MB
in total. The server receives no calls.

![Protocol page](../docs/bilder/fenster-dark-protokoll-800.png)

Every JSON file of the client is **camelCase** (`localValues`,
`disabledOnDevice`, `logForAgents`, `usageReport`, `callTimeouts`, `durationMs`). A truth value
is always JSON `true`/`false`, never `"an"`/`"aus"`; old text values from 0.7
are read as booleans. The only exception is the policy names in `policy.json`
(`ServerUrl`, `UpdateOffer`, …), because they mirror ADMX/Intune.

**Who may read it.** The profile folder is `0700`; everything inside — the
profile state (`state.json`), the window settings (`ui.json`), the
protocols, the client log (`quiver.log`), the vault files and the lock file —
is `0600`. That holds when the
files are created (atomic write: a temporary file next to the target, then a
rename, so nothing is ever half written and a symlink at the target is replaced
rather than followed) and again at every start, which corrects files that were
changed by hand. A file that was already executable keeps that bit and becomes
`0700` instead (a tool such as rea keeps its runtime in its data folder). On Windows these mode bits do not exist; there the ACL
inheritance of the user profile is what keeps other accounts out, so the profile
lives in the user's own `%APPDATA%`.

**Masked, always:** keys whose name contains `pass`, `token`, `secret`, `key`,
`pat`, `auth` or `cookie` become `<verborgen>`, and every value from the vault
is replaced — also as a substring, in arguments, preview, error text and tool
log lines. Truncation: 200 characters per value, 4 KB of arguments, 500
characters of preview, 2000 of error text.

Agents can read the protocol themselves through two read-only tools,
`quiver__protokoll` and `quiver__tool_log`. Both return **only metadata** until
“Agents may see log contents” is switched on under *Agents* (stored in
`state.json`); error texts stay masked either way, and calls to these two
tools never appear in the protocol themselves.

**Your own programs.** On connecting, every agent learns that it can build
small programs for the user that use Quiver as their only interface. The third
built-in tool, `quiver__programm_anleitung`, returns the guide. Such a program
gets its own token via *Agents* → *Pair agent*, knows nothing but the endpoint
address and never sees credentials. Its calls appear under its own name in the
protocol.

**Quiver apps.** If the program should have a window, the agent builds a
Quiver app: a JSON file it writes with `quiver__app_anleitung` and
`quiver__app_katalog` and checks with `quiver__app_pruefen`. *Apps* → *Add app*
brings it into Quiver; *Open* starts it as its own program with its own icon
in the taskbar or Dock, *Add to start menu* creates the shortcut (Linux,
Windows, macOS). Quiver handles sign-in: each app appears under *Agents* as
“App · <name>”.

**Older server.** The client speaks API v2 only. If the server answers a v2
path with 404, it is older than the client: the window says “The server is older
than this client – please update the server first (version 0.8 or newer)”,
running tools keep running, the profile is left untouched, and the client
retries periodically. There is no silent fallback to v1.

## Usage statistics

The operator should see **which tools are used well and which are not**, so
they can ask what needs improving. Nothing more: no analysis of people or
devices.

The **Connection** page in the window has the switch *Send anonymous usage
statistics* (default: on). It lives in `state.json` as `usageReport`; the
organisation policy `UsageReport` wins — if it is off, the client counts and
sends nothing and the checkbox is locked.

**What is counted and sent** — per day (UTC), entry, tool and kind of agent:

| Field | Content |
| --- | --- |
| `day` | the completed day (`2026-12-06`), at most 7 days old |
| `entry` / `tool` | entry id and tool name (`abap`, `abap_read`); built-in tools count under `quiver` |
| `agent` | fixed enumeration: `claude-code`, `claude-desktop`, `codex`, `pi`, `cursor`, `vscode`, `other` |
| `calls` / `errors` | how often called, how often an error came out |
| `duration` | count per duration class: `< 100 ms`, `< 1 s`, `< 5 s`, `< 30 s`, `≥ 30 s` |
| `reportId` | random id of the report (UUID v4), only so the server does not count twice |

**What is not sent:** no device, user, host or session id, no arguments, no
responses, no error texts, no free-form names. The kind of agent is the **only**
mapping derived from the `clientInfo` of the MCP client — and it is a fixed
enumeration, never a name someone made up.

**When it is sent:** only **completed** days, once a day, with a random offset
(0–6 h after midnight UTC, or after start) and only while the client is
connected. The time of a report therefore cannot be tied to a device. If the
server does not accept a report, it stays and goes out on the next attempt with
the **same** `reportId`.

**Where the numbers live:** `<profile>/usage.json`, permissions like
`state.json` (`0600`, written atomically). At most eight days; anything older
falls away. After an accepted report the day is deleted. When the statistics are
off — switch or policy — nothing is counted, nothing is sent and the file is
deleted.

Counting costs nothing: it happens in memory, at the same place as the log, and
an error there never makes a tool call fail.

## Window and layout

Same layout as the admin interface: header, navigation on the left, content as
cards, three themes from the same tokens.

**Window size.** Below 760 px the navigation shrinks to icons (the name sits in
the tooltip), the content stops at 1100 px and stays centred, and filter and
button bars wrap instead of running over the edge. Below 700 px a form puts its
label above the field and the header moves theme and language into a menu; the
protocol table then drops *Agent* and *Duration* (both stay in the detail
dialog). The breakpoints are tokens (`breakpoint.*`), so the admin interface
uses the same numbers.

The screenshots are produced by the UI test (with a stand-in core, no server and
no runtime) — every page and dialog at 560 × 460, 800 × 600 and 1200 × 820, as
`fenster-<theme>-<page>-<width>.png`:

```bash
QUIVER_IMAGES=docs/bilder cargo test -p quiver-fenster --test oberflaeche
QUIVER_IMAGES=docs/bilder cargo test -p quiver-oberflaeche --test muster
```

## Environment

All optional:

| Variable | Meaning |
| --- | --- |
| `QUIVER_PROFILE` | Profile folder (default `~/Library/Application Support/mcp-quiver` and equivalents); a separate profile brings its own programs and tool data |
| `QUIVER_MCP_ADDRESS` | MCP endpoint (default `127.0.0.1:8741`; a second port lets two instances run side by side) |
| `QUIVER_AUTOSTART_DIR` | Folder for the autostart file (macOS and Linux; tests and other sessions) |
| `QUIVER_VAULT=memory` (`speicher` still works) | Keep secrets in memory instead of the vault file (for trying things out without traces) |
| `QUIVER_TOOLS_DIR` | Folder with the programs lying flat instead of the storage in the data folder (development) |

`--headless` runs the core only (until Ctrl+C); `--background` (still also
`--hintergrund`) brings the tray without the window.

`--autostart-an`, `--autostart-aus` and `--autostart-stand` switch autostart
without a window: `an` writes the entry, `aus` removes it, `stand` only reports
`an` or `aus`. Same program logic as the switch in the window — meant for
management scripts, for diagnosis and for the smoke test in CI. The answer goes
to stdout and to the log.

## Client log

The client log goes to stderr **and** to `<profile>/quiver.log` (4 MB at most,
after that the file starts over on the next launch). The file matters because
quiver starts at login without a console: in the Windows release
(`windows_subsystem = "windows"`) there is no stderr, so the file is the
**only** trace. If there is no tray icon, this is the first file to look at — it
holds the start, the autostart verdict, the tray and the cause of every end.
`RUST_LOG` still applies (e.g. `RUST_LOG=debug`).

## Troubleshooting

| Symptom | Cause and remedy |
| --- | --- |
| Gatekeeper / SmartScreen blocks the first start | The packages are unsigned. macOS: right click → *Open* (or *System settings → Privacy & Security → Open anyway*). Windows: *More information → Run anyway*. |
| "The server cannot be reached" | Check the address: `https` everywhere except loopback, and no trailing path. The admin UI must be reachable under that address too. |
| The client shows "Sign in again" | The server asked for a new sign-in (token too old, unused for 60 days, or device removed). Settings and the device token are kept. |
| Tools stay "missing settings" | The card names the fields. Fill them under the pencil; secrets go into the vault. |
| “This tool is not installed on this device.” | The entry names a foreign program (`npx`, `uvx`, …) that `PATH` does not know. Enter a fixed path or make sure it is on `PATH`. The reason is in the entry's log. |
| “This tool does not exist for this system.” | The server does not have the program for this OS/architecture. The admin puts it on the server (see *Operations*); not an error on the device. |
| The card stays on “Downloading from the server …” | The server cannot be reached or the checksum does not match. The entry's log names the reason; programs already downloaded keep running. |
| The card stays on “Signing in via browser …” or “Checking sign-in …” | A tool is not answering. After 10 s (check) or 5 min (browser) it ends by itself with a sentence and a button; if it keeps hanging, look at the entry's log and restart the client. |
| A tool fails with "process ended" | Open *Tool logs* on the Protocol page; stderr is kept there (masked). |
| An agent sees no tools | It must be paired and use the token from *Agents*. Check the endpoint `http://127.0.0.1:8741/mcp` and that the entry is not switched off on this device. |
| Two clients fight over the port | Give the second one `QUIVER_MCP_ADDRESS=127.0.0.1:8742` and a different `QUIVER_PROFILE`. |
| After login quiver does not start although "Start at login" is on | On Windows check whether the entry is switched off: Task Manager → *Startup apps*, or `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run`, value `mcp-quiver` (first byte `02` = on, `03` = off). `quiver.exe --autostart-an` switches it on again and rewrites the Run value. Then look at `<profile>\quiver.log`: it says whether the client started. |
| quiver starts but neither a window nor a tray icon shows up | Look at `<profile>\quiver.log` (the Windows release has no console, stderr is empty). `--background` starts without a window; a second start of `quiver.exe` brings it back. |
| Forgot the vault password | There is no recovery; the secrets must be entered again. The values outside the vault are kept. |
| Setup page hangs | It ends after 15 minutes; cancel it. Quitting the client cleans up a running setup. |
