Deutsch: [intune.de.md](intune.de.md)

# Rolling out quiver with Intune

Two steps: upload the package, roll out the policies. Both are optional — quiver
runs without device management; the clients then update by hand from the
release.

## Windows

### 1. Upload the MSI

1. Download `quiver-<version>-windows-x86_64.msi` from the release.
2. Intune → **Apps** → **Windows** → **Add** → **Line-of-business app**.
3. Select the MSI, name it `mcp-quiver`, publisher `Patrick Weppelmann`,
   version as in the file name.
4. Install command: `msiexec /i "quiver-<version>-windows-x86_64.msi" /qn`.
   Uninstall command: `msiexec /x "{ProductCode}" /qn` (Intune fills in the
   product code from the MSI).
5. Requirement: 64-bit Windows 10/11. Detection rule: leave the MSI defaults
   (product code and version).
6. Assign to a group; a newer MSI with the same `UpgradeCode` replaces the old
   version.

The MSI is **per user**: it installs into `%LOCALAPPDATA%\Programs\mcp-quiver`
and needs no administrator rights. Its `MajorUpgrade` replaces an older version;
the Restart Manager closes a running `quiver.exe` (WM_CLOSE, orderly) and starts
it again after the update. Uninstalling leaves the profile
(`%APPDATA%\mcp-quiver`) alone.

### 2. Roll out the policies

Intune → **Devices** → **Configuration** → **Create** → **Custom** (Windows
10 and later) with the ADMX/ADML from `verteilung/vorgaben/`:

* **quiver.admx** goes into the ADMX store, **de-DE/quiver.adml** and
  **en-US/quiver.adml** with it.
* Then set under **mcp-quiver**:
  * *Server address*: e.g. `https://quiver.example.test` — fixed, not editable
    in the window,
  * *Start at sign-in*: on or off,
  * *Update hint text*: e.g. `Version {version} is available via device
    management`,
  * *Install updates itself*: off, if the client must **not** offer the update
    (then only the hint; Intune installs it),
  * *Send anonymous usage statistics*: on (default) or off. Off means: the
    client counts nothing and sends nothing, and the switch in the window is
    locked.

The values land in `HKLM\Software\Policies\mcp-quiver`; quiver only reads them.
> Since 0.8 the values are called `UpdateNotice` and `UpdateOffer`; the previous
> `UpdateHinweis` and `UpdateAngebot` are **permanently** still read, and the
> ADMX policies keep their names. If you write the values into the registry
> directly, you may use the new names. The file on Linux is now `policy.json`;
> an existing `vorgaben.json` is still read, and the new file wins.

The policy names are the **one exception** to the JSON rule: JSON in the client
is camelCase, while `policy.json` and the registry keep the names of the ADMX
template (`ServerUrl`, `Autostart`, `UpdateNotice`, `UpdateOffer`,
`UsageReport`).

No ADMX? A single registry template with the same values does the same.

## macOS

### 1. Upload the `.pkg`

1. Download `quiver-<version>-macos-<arch>.pkg` from the release (`arm64` for
   Apple Silicon, `x86_64` for Intel).
2. Intune → **Apps** → **macOS** → **Add** → **macOS app (PKG)**.
3. Install command: `installer -pkg "quiver-<version>-macos-<arch>.pkg" -target /`
   (Intune defaults to this).
4. Detection rule: bundle `de.weppelmann.mcp-quiver` or the file
   `/Applications/quiver.app`.

The `.pkg` installs into `/Applications` and replaces an older version. Its
`preinstall` script quits a running client (SIGTERM, orderly) and notes that it
was running; `postinstall` starts it again for the signed-in user. The profile
(`~/Library/Application Support/mcp-quiver`) stays untouched.

The `.dmg` remains for manual installation.

### 2. Roll out the policies

Intune → **Devices** → **Configuration** → **Create** → **New policy** →
**macOS** → **Templates** → **Custom**. Import
`verteilung/vorgaben/de.weppelmann.mcp-quiver.mobileconfig` (replace
`https://quiver.example.test` first).

The profile writes the managed preferences for `de.weppelmann.mcp-quiver` — the
only place quiver reads them from. The user's own preferences are ignored. The
template sets `ServerUrl`, `Autostart`, `UpdateNotice`, `UpdateOffer` and
`UsageReport` (usage statistics, default on).

## Automatic upload

The first step of both platforms — getting a package in as a new version of
the existing app — also works without the portal, from a pipeline. The script
`verteilung/intune/hochladen.py` lifts **existing** apps; it does not create
any, and it touches nothing but the content and the version fields.

### Prerequisite: an app registration

In the tenant that holds the apps: **Entra admin center → Applications → App
registrations → New registration**

| Field | Value |
| --- | --- |
| Name | `mcp-quiver distribution` |
| Supported account types | **Accounts in this organizational directory only** (one tenant) |
| Redirect URI | none |

Then two things — the second only when not using federation:

* **API permissions → Add a permission → Microsoft Graph → Application
  permissions →** `DeviceManagementApps.ReadWrite.All`, followed by **Grant
  admin consent** for the tenant.
* **Certificates & secrets → Client secrets → New client secret**. Copy the
  value right away — it is shown once. That is the client secret. **Only
  needed when not signing in federated** (see below); otherwise leave this
  empty.

Note the tenant id and the application (client) id. Nothing else is needed:
no delegated permission, no user, no portal session.

### Sign-in without a secret (workload identity federation)

A client secret is a password with an expiry date: it can be copied, lost and
forgotten. Better: the pipeline identifies itself with a **short-lived OIDC
token** that Azure DevOps issues for it, and Entra exchanges it for a Graph
token. No secret then lives in the tenant.

**1. Federated credential on the app registration.** Entra admin center →
Applications → App registrations → *mcp-quiver distribution* →
**Certificates & secrets → Federated credentials → Add credential →
Scenario: Other identity provider**:

| Field | Value |
| --- | --- |
| Issuer | `https://vstoken.dev.azure.com/<organization-id>` |
| Subject identifier | `sc://<organization>/<project>/<service-connection-name>` |
| Audience | `api://AzureADTokenExchange` |

Issuer and subject identifier stand in the service connection under
**Summary**. Both have to match character for character; otherwise Entra
rejects the exchange with `AADSTS70021`.

**2. The service connection.** Project → **Project settings → Service
connections → New service connection → Azure Resource Manager → Manual** (no
automatic flow, no subscription needed). Under **Authentication** pick
**Workload identity federation** and grant **no Azure roles**: the script talks
to Graph only, never to Azure Resource Manager. The name of the connection is
part of the subject identifier above.

**3. Fetching the token in the pipeline.** Azure DevOps offers it through the
OIDC request URI of the service connection:

```yaml
- script: |
    curl -sS -H "Authorization: Bearer $(System.AccessToken)" \
      "$(System.OidcRequestUri)?api-version=7.1&serviceConnectionId=$(serviceConnectionId)" \
      | python3 -c 'import json,sys; print(json.load(sys.stdin)["oidcToken"])' \
      > "$(Pipeline.Workspace)/oidc-token"
    INTUNE_CLIENT_ASSERTION_FILE="$(Pipeline.Workspace)/oidc-token" \
      python3 verteilung/intune/hochladen.py --version $(version)
```

* `serviceConnectionId` is the id of the connection (it stands in its URL in
the portal), not the name.
* The token is valid for a few minutes: use it right after fetching it, do not
cache it, do not keep it as an artefact.
* Prefer `INTUNE_CLIENT_ASSERTION_FILE` over `INTUNE_CLIENT_ASSERTION` — the
file keeps the token out of the process environment and therefore out of
every child process.

**4. Order.** The script takes `INTUNE_CLIENT_ASSERTION_FILE` first, then
`INTUNE_CLIENT_ASSERTION`, then `INTUNE_CLIENT_SECRET`. If none is set it stops
with a message that names both ways. `INTUNE_TENANT_ID` and
`INTUNE_CLIENT_ID` are always required.

**Recommendation: federation before secret.** No secret in the tenant, nothing
to rotate, no expiry date in the calendar. The secret stays the fallback for
runs outside Azure DevOps.

### Environment

```bash
export INTUNE_TENANT_ID=00000000-0000-0000-0000-000000000000
export INTUNE_CLIENT_ID=00000000-0000-0000-0000-000000000000
export INTUNE_CLIENT_ASSERTION_FILE=/path/to/oidc-token   # preferred
# export INTUNE_CLIENT_ASSERTION=…     # the same token directly
# export INTUNE_CLIENT_SECRET=…        # only without federation
export INTUNE_APP_WINDOWS=00000000-0000-0000-0000-000000000000
export INTUNE_APP_MACOS=00000000-0000-0000-0000-000000000000
export QUIVER_RELEASE_REPO=patimweb-labs/mcp-quiver   # optional, this is the default
```

`INTUNE_APP_WINDOWS` and `INTUNE_APP_MACOS` are the app ids of the two objects
created by hand earlier (they stand in the URL of the app page in the portal).
Only the app for the selected platform has to be set.

Three more variables exist for the tests: `INTUNE_GRAPH_BASE`,
`INTUNE_LOGIN_BASE` and `QUIVER_RELEASE_BASE` point the script at a local fake
instead of Graph and GitHub. The test suite uses them; the pipeline does not.

### Running

```bash
python3 verteilung/intune/hochladen.py --version 0.12.0 --dry-run
python3 verteilung/intune/hochladen.py --version 0.12.0
python3 verteilung/intune/hochladen.py --version 0.12.0 --only macos
```

Per app the script does this: download `quiver-<version>-…` and `SHA256SUMS`
from the public release and check the checksum; read the app and its type
(MSI or DMG — a different type is an error); stop if the version is already
there; read the version fields from the package; create a `contentVersion`,
upload the encrypted content in blocks, `commit`, wait for
`commitFileSuccess`; then patch the version fields and read the app back. It
prints one line per step and, at the end, one line per app (`aktualisiert x →
y`, `schon aktuell` or `Fehler`). Exit code ≠ 0 if anything failed. Neither the
secret nor the assertion nor a token nor a SAS address ever appears in the
output — also not in an error message; a rejected sign-in leaves only `error`
and `error_description`, shortened, but with the trace and correlation id kept.

`--dry-run` downloads and verifies, reads the apps and prints what it would
write; it writes nothing.

Needed on the runner: Python 3.9 or newer, `openssl` (encryption) and
`msitools` for `msiinfo` (reading the MSI): `apt-get install -y msitools`.

### Limits

* only **existing** apps — a missing app or a wrong app id is an error,
  nothing is created.
* macOS **arm64 only**: one app object carries one package. Intel Macs would
  need a second app object, which the script does not know.
* assignments, requirements, detection rules, name, description, publisher
  and *Ignore app version* stay as they are.
* the `.dmg` is not opened (it cannot be, on Linux). The bundle id
  `de.weppelmann.mcp-quiver` is part of the build, the version comes from
  `--version`; both are checked against the file name.
* the version in Intune has to be the one the product reports to the server,
  otherwise clients report an older version than they run.

## Linux (without Intune)

Root writes `/etc/mcp-quiver/policy.json` (see
`verteilung/vorgaben/policy.json`) — owner root, mode 0644. The keys are
`ServerUrl`, `Autostart`, `UpdateNotice`, `UpdateOffer` and `UsageReport`;
switches are real `true`/`false`. A file that is
world-writable or not owned by root is ignored and logged.

## What the devices show

The client shows a quiet hint when the server reports a newer version. With a
policy in place the text comes from `UpdateNotice` (default: "Version X comes
via device management"). The administration lists every device whose client is
older — see [updates.md](updates.md).

### Self-update or device management

If a package for the installation is available, the client also offers **Update
now**: it downloads the package from its own server, checks size and SHA-256,
starts the new version as `quiver --selbsttest` and only then swaps it. The
profile (settings, vault, device token, tool sign-ins) stays untouched; the
running tools are stopped first, and the client restarts itself.

The desktop waits for **Update now** by default. With
`UpdateAutomatic=true` it installs eligible packages automatically as soon as no
tool call is running. Exactly **one** party
should own the version on a device:

- **The client** (recommended if the fleet should always be current): Intune
  only for the first install, assignment *Available*, `UpdateOffer` not
  `false`. On macOS the client needs write access to its `.app`. Intune puts
  the bundle into `/Applications` as root; a shell script (as system, daily)
  hands it to the signed-in user:

  ```sh
  user=$(stat -f '%Su' /dev/console)
  [ -d /Applications/quiver.app ] && chown -R "$user":staff /Applications/quiver.app
  ```

  The client then swaps the bundle's content (`Contents`); `/Applications`
  itself needs no write access. Set *Ignore app version* on the macOS app in
  Intune, otherwise Intune sees a foreign version after the self-update and
  installs the `.dmg` again.
- **Intune:** set *Install updates itself* to **off** (`UpdateAngebot=false`):
  the client then shows the hint only, no button. On macOS Intune does not
  update an available `.dmg` by itself; that needs the *Required* assignment.

The `.pkg` and the MSI fit both ways: Intune can install them, and the client
uses the same packages (MSI per user, `.dmg` with the `.app`) when it is allowed
to.

## Checking the packages before rollout

```bash
# macOS: look inside, do not install
pkgutil --expand-full quiver-<version>-macos-arm64.pkg /tmp/quiver-pkg
ls /tmp/quiver-pkg/*.pkg/Payload/Applications/quiver.app/Contents/MacOS/quiver
ls /tmp/quiver-pkg/*.pkg/Scripts/

# Windows: silent install, upgrade, uninstall — on a test machine
msiexec /i quiver-<version>-windows-x86_64.msi /qn
msiexec /i quiver-<next>-windows-x86_64.msi /qn
msiexec /x quiver-<next>-windows-x86_64.msi /qn
```

The CI does the same on pull requests (Windows runner and macOS runner), so a
broken package fails there first.
