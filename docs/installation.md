# Installation

**Deutsch:** [installation.de.md](installation.de.md)

Two parts: the **server** (once, at the operator) and the **client** (on every
device). The first setup after installing is in
[getting-started.md](getting-started.md).

## Server (Docker)

The image is built for lean operation: the runtime is the program and nothing
else — **no shell, no package manager** (distroless), user `10001:999`, all base
images pinned by digest. One port (`8740`), one volume for the data.

The repository's [`compose.yaml`](../compose.yaml) is the reference call:
read-only file system, `cap_drop: [ALL]`, `no-new-privileges`, memory and PID
limits, the port bound to loopback only (a TLS proxy sits in front for https).

```bash
docker compose up -d
docker compose logs -f quiver          # shows the one-time setup code
```

Then open the base URL and create the one root user. Use the **same** address
as the server's public URL and in the browser, otherwise the server answers
`421`. `http` is only allowed on loopback; anything else must be `https`.

The image is [`smotherer/mcp-quiver-server`](https://hub.docker.com/r/smotherer/mcp-quiver-server).
Hardening details, the full environment table, backups and upgrades:
[betrieb.md](betrieb.md). `docker compose up -d --build` builds the image
locally from the same file.

## Client

`quiver` is the program on the device. Ready-made packages come from
[Releases](https://github.com/patimweb-labs/mcp-quiver/releases/latest):

| System | File | Install |
| --- | --- | --- |
| macOS, Apple Silicon | `quiver-<version>-macos-arm64.dmg` | open, drag `quiver.app` to *Applications* |
| macOS, Intel | `quiver-<version>-macos-x86_64.dmg` | same |
| macOS, managed | `quiver-<version>-macos-<arch>.pkg` | for device management, see [intune.md](intune.md) |
| Windows x86_64 | `quiver-<version>-windows-x86_64.msi` | double click — installs for the current user, no administrator |
| Windows x86_64, portable | `quiver-<version>-windows-x86_64.zip` | unzip, run `quiver.exe` |
| Debian, Ubuntu | `mcp-quiver_<version>_<amd64\|arm64>.deb` | `sudo apt install ./mcp-quiver_<version>_amd64.deb` |
| Fedora, openSUSE | `mcp-quiver-<version>-1.<x86_64\|aarch64>.rpm` | `sudo dnf install ./mcp-quiver-<version>-1.x86_64.rpm` |
| any Linux | `quiver-<version>-linux-<x86_64\|aarch64>.AppImage` | `chmod +x`, run it |
| any Linux | `quiver-<version>-linux-<x86_64\|aarch64>.tar.gz` | unpack, run `bin/quiver` |

After the first start the client sits in the tray and serves the tools at
`http://127.0.0.1:8741/mcp`.

### Where the tools come from

The tools from [quiver-tools](https://github.com/patimweb-labs/quiver-tools) are
distributed by the server, the same ones on all three systems. An entry in the
library therefore normally names just the program (`quiver-devops`); a fixed
path still works, but only on machines with exactly that path. Which tools are
included, and from which commit, is named in the release notes and in
[client.md](client.md#where-the-programs-come-from).

### Unsigned packages

The packages are **unsigned**: Gatekeeper and SmartScreen ask once on the first
start. What that means and how to get past it:
[release.md](release.md#what-unsigned-means).

### Updates

The client offers updates itself: it learns the new version from its own server
and, if a package for its installation exists, offers **Update now** — download
from the server, check against `SHA256SUMS`, self-test, swap, restart; the
profile stays untouched ([updates.md](updates.md)). Device management (Intune)
or a manual install from the release does the same job, and an operator can
switch the offer off — [intune.md](intune.md).

### Verifying a download

Every release carries `SHA256SUMS` and a build provenance:

```bash
sha256sum -c SHA256SUMS
gh attestation verify <file> --repo patimweb-labs/mcp-quiver
```

Building a package yourself: [release.md](release.md#building-a-package-locally).
