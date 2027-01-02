<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/marke/logo-dunkel.png">
    <img src="assets/marke/logo-hell.png" alt="mcp-quiver" width="128">
  </picture>
</p>

<h1 align="center">mcp-quiver</h1>

> **Quiver is now [WyrmForge](https://github.com/patimweb-labs/wyrmforge).** New versions are only released there.
> The last Quiver client offers the move itself once your server runs WyrmForge, and brings servers, credentials,
> agents and settings along. [How to move](https://github.com/patimweb-labs/wyrmforge/blob/main/docs/umzug.de.md) (German)

<p align="center">
  <strong>One quiver of tools for every agent on every device.</strong><br>
  Admins pick the MCP tools once. Every device gets them, ready to use —<br>
  and the credentials never leave the device.
</p>

<p align="center">
  <a href="https://github.com/patimweb-labs/mcp-quiver/releases/latest"><strong>Download</strong></a> ·
  <a href="docs/getting-started.md">Getting started</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="README.de.md">Deutsch</a>
</p>

<p align="center">
  <a href="https://github.com/patimweb-labs/mcp-quiver/actions/workflows/pruefen.yml"><img alt="Check" src="https://github.com/patimweb-labs/mcp-quiver/actions/workflows/pruefen.yml/badge.svg"></a>
  <a href="https://github.com/patimweb-labs/mcp-quiver/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/patimweb-labs/mcp-quiver"></a>
  <a href="https://hub.docker.com/r/smotherer/mcp-quiver-server"><img alt="Docker Hub" src="https://img.shields.io/docker/v/smotherer/mcp-quiver-server?label=docker%20hub&sort=semver"></a>
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-blue"></a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/bilder/fenster-dark-tools-1200-en.png">
  <img src="docs/bilder/fenster-light-tools-1200-en.png" alt="The quiver window: tools, agents and protocol in one place">
</picture>

## Why quiver

Every agent wants its own MCP servers, its own config file and its own copy of
your passwords. quiver turns that into one library, one endpoint and one vault.

|   |   |
| --- | --- |
| **One endpoint for every agent** | pi, Claude Code, OpenCode, GitHub Copilot, Hermes — all talk to `127.0.0.1:8741/mcp`. Pair an agent once, paste the snippet, done. |
| **Assign once, every device follows** | Bundle tools into sets, give sets to groups (local or Microsoft Entra ID). The client installs, updates and removes the programs by itself. |
| **Credentials stay on the device** | Passwords and tokens live in an encrypted vault whose key sits in the system key store. Never on the server, never in an agent. |
| **Any MCP server** | Own Rust tools, `npx`, `uvx`, `docker` or remote servers over Streamable HTTP — one catalogue, based on the MCP Registry's `server.json`. |
| **You see what agents do** | A readable protocol of every call — tool, agent, duration, result — with secrets masked. It never leaves the device. |
| **macOS, Windows, Linux** | One small native client for all three. The server is a single hardened container. |

## See it

| Pair an agent | Every call, readable |
| --- | --- |
| ![Pairing an agent: pi, Claude Code, OpenCode, GitHub Copilot, Hermes](docs/bilder/fenster-dark-koppeln-800-en.png) | ![Protocol page: every call with agent, tool, state and duration](docs/bilder/fenster-dark-protokoll-800-en.png) |
| **The library** | **Groups decide who gets what** |
| ![Library: entries with version, state and switches](docs/bilder/admin-dark-bibliothek.png) | ![Groups: one from Microsoft Entra ID, one local, each with its sets](docs/bilder/admin-dark-gruppen.png) |

The [client overview](docs/bilder/fenster-dark-uebersicht-1200.png) shows issues,
recent calls and installed apps. Use **Mod+K** to find a tool and **Agents** to
limit a paired agent to selected entries. Both the client and the
[admin console](docs/bilder/admin-light-ueberblick-en.png) support English and
German. The language switch remembers your choice locally. The administration
UI shows assignment paths and lets admins preview
the device impact of a set before saving it. Both interfaces offer dark, light
and mono themes.

[Quiver Apps](crates/app/README.md) adapt to the available space. [Mini-Mail](docs/bilder/app-mini-mail-dark-640.png) switches from three panes to tabs in narrow windows.

On enrolled devices, **Apps → Load server catalog** shows apps assigned to
your groups and the tools each app requests. Installing or replacing a local
copy requires an explicit choice. See the [catalog format](docs/api.md#device).

## How it works

```
 pi        ──┐                         ┌───────────── quiver server ─────────────┐
 Claude    ──┼──► quiver (client) ◄───►│ library of MCP tools (own + external)   │
 Hermes …  ──┘    one endpoint         │ assignment by groups (local / Entra ID) │
                  runs the tools       │ administration in the browser           │
                  holds the logins     └─────────────────────────────────────────┘
```

1. **Admins** fill the library and assign sets to groups in the browser.
2. **The client** signs the device in, fetches what its user may use, verifies
   every program against the official release and asks only for what is missing
   on this device.
3. **Agents** call tools through the one local endpoint. The client adds the
   credentials; the agent only ever sees tools.

The server never runs a tool and never sees a tool password — by design.

## Get started

**Server** — one container, then open `http://localhost:8740`:

```bash
docker run -d --name quiver --restart unless-stopped \
  -p 127.0.0.1:8740:8740 -v quiver-data:/data \
  -e QUIVER_PUBLIC_URL=http://localhost:8740 \
  --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges \
  --memory 512m --pids-limit 256 \
  smotherer/mcp-quiver-server:latest
docker logs -f quiver        # shows the one-time setup code
```

**Client** — download for your system from the
[latest release](https://github.com/patimweb-labs/mcp-quiver/releases/latest):
`.dmg` for macOS, `.msi` for Windows, `.deb`, `.rpm` or AppImage for Linux.

**Client updates** are checked automatically. Select **Update now** to install
the version and restart Quiver. The download icon in the header reopens a
dismissed [update prompt](docs/updates.md).

**Agent** — open quiver, *Agents → Pair agent*, paste the snippet.

Step by step, with Entra ID: [Getting started](docs/getting-started.md) ·
all packages and options: [Installation](docs/installation.md).

## Security in short

- Credentials only on the device, encrypted, key in macOS Keychain, Windows
  Credential Manager or Linux Secret Service.
- Each agent has its own token and never receives a tool credential.
- Programs run only if their checksum is part of the official release — or you
  confirm them explicitly.
- No analytics, no call home; the protocol stays local.
- The server: distroless, read-only, no capabilities, audit trail.

Details and honest limits: [Security and data](docs/security.md).

## Documentation

| | |
| --- | --- |
| [Getting started](docs/getting-started.md) | from an empty server to the first tool call |
| [Installation](docs/installation.md) | server, client packages, updates, verifying downloads |
| [Client](docs/client.md) | window, tray, tools, agents, export, protocol |
| [Roles](docs/roles.md) | who may do what in the administration |
| [Operation](docs/betrieb.md) | environment, proxy, backup, upgrades |
| [Entra ID](docs/entra.md) | connecting Microsoft Entra ID |
| [Device management](docs/intune.md) | Intune, policies, silent installs |
| [Security and data](docs/security.md) | where data lives and what leaves the device |
| [Troubleshooting](docs/troubleshooting.md) | common symptoms and fixes |
| [Status](docs/status.md) | what works and what does not yet |
| [SPEC](SPEC.md) · [Decisions](docs/adr/) | the reasoning behind the design |

## Contributing

Issues and pull requests are welcome — start with
[CONTRIBUTING.md](CONTRIBUTING.md); the binding rules for people and agents are
in [AGENTS.md](AGENTS.md). Security issues please **not** as a public issue but
through GitHub Private Vulnerability Reporting ([SECURITY.md](SECURITY.md)).

## License

[MIT](LICENSE)
