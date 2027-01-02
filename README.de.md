<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/marke/logo-dunkel.png">
    <img src="assets/marke/logo-hell.png" alt="mcp-quiver" width="128">
  </picture>
</p>

<h1 align="center">mcp-quiver</h1>

> **Quiver heißt jetzt [WyrmForge](https://github.com/patimweb-labs/wyrmforge).** Neue Versionen gibt es nur noch dort.
> Der letzte Quiver-Client bietet den Umzug selbst an, sobald dein Server WyrmForge ist, und nimmt Server, Zugänge,
> Agenten und Einstellungen mit. [So geht der Umzug](https://github.com/patimweb-labs/wyrmforge/blob/main/docs/umzug.de.md)

<p align="center">
  <strong>Ein Köcher voller Tools für jeden Agenten auf jedem Gerät.</strong><br>
  Admins wählen die MCP-Tools einmal aus. Jedes Gerät bekommt sie einsatzbereit —<br>
  und die Zugangsdaten verlassen das Gerät nie.
</p>

<p align="center">
  <a href="https://github.com/patimweb-labs/mcp-quiver/releases/latest"><strong>Download</strong></a> ·
  <a href="docs/getting-started.de.md">Erste Schritte</a> ·
  <a href="#dokumentation">Dokumentation</a> ·
  <a href="README.md">English</a>
</p>

<p align="center">
  <a href="https://github.com/patimweb-labs/mcp-quiver/actions/workflows/pruefen.yml"><img alt="Prüfen" src="https://github.com/patimweb-labs/mcp-quiver/actions/workflows/pruefen.yml/badge.svg"></a>
  <a href="https://github.com/patimweb-labs/mcp-quiver/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/patimweb-labs/mcp-quiver"></a>
  <a href="https://hub.docker.com/r/smotherer/mcp-quiver-server"><img alt="Docker Hub" src="https://img.shields.io/docker/v/smotherer/mcp-quiver-server?label=docker%20hub&sort=semver"></a>
  <a href="LICENSE"><img alt="Lizenz: MIT" src="https://img.shields.io/badge/license-MIT-blue"></a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/bilder/fenster-dark-tools-1200.png">
  <img src="docs/bilder/fenster-light-tools-1200.png" alt="Das quiver-Fenster: Tools, Agenten und Protokoll an einem Ort">
</picture>

## Warum quiver

Jeder Agent will seine eigenen MCP-Server, seine eigene Konfigurationsdatei und
seine eigene Kopie deiner Passwörter. quiver macht daraus eine Bibliothek, einen
Endpunkt und einen Tresor.

|   |   |
| --- | --- |
| **Ein Endpunkt für alle Agenten** | pi, Claude Code, OpenCode, GitHub Copilot, Hermes — alle sprechen mit `127.0.0.1:8741/mcp`. Agent einmal koppeln, Schnipsel einfügen, fertig. |
| **Einmal zuweisen, jedes Gerät folgt** | Tools zu Sätzen bündeln, Sätze Gruppen geben (lokal oder Microsoft Entra ID). Der Client installiert, aktualisiert und entfernt die Programme selbst. |
| **Zugangsdaten bleiben am Gerät** | Passwörter und Token liegen in einem verschlüsselten Tresor, dessen Schlüssel im Schlüsselspeicher des Systems sitzt. Nie auf dem Server, nie in einem Agenten. |
| **Jeder MCP-Server** | Eigene Rust-Tools, `npx`, `uvx`, `docker` oder entfernte Server über Streamable HTTP — ein Katalog, auf Basis des `server.json` der MCP Registry. |
| **Du siehst, was Agenten tun** | Ein lesbares Protokoll jedes Aufrufs — Tool, Agent, Dauer, Ergebnis — mit maskierten Geheimnissen. Es verlässt das Gerät nie. |
| **macOS, Windows, Linux** | Ein kleiner, nativer Client für alle drei. Der Server ist ein einzelner, gehärteter Container. |

## So sieht es aus

| Agent koppeln | Jeder Aufruf, lesbar |
| --- | --- |
| ![Agent koppeln: pi, Claude Code, OpenCode, GitHub Copilot, Hermes](docs/bilder/fenster-dark-koppeln-800.png) | ![Protokollseite: jeder Aufruf mit Agent, Tool, Zustand und Dauer](docs/bilder/fenster-dark-protokoll-800.png) |
| **Die Bibliothek** | **Gruppen entscheiden, wer was bekommt** |
| ![Bibliothek: Einträge mit Version, Zustand und Schaltern](docs/bilder/admin-dark-bibliothek.png) | ![Gruppen: eine aus Microsoft Entra ID, eine lokal, jede mit ihren Sätzen](docs/bilder/admin-dark-gruppen.png) |

Die [Übersicht](docs/bilder/fenster-light-uebersicht-1200.png) zeigt Probleme,
letzte Aufrufe und installierte Apps. Mit **Mod+K** suchst du ein Tool.
Unter **Agenten** kannst du den Zugriff auf einzelne Einträge begrenzen.
Die Verwaltung zeigt Zuweisungswege und berechnet vor dem Speichern, welche
Geräte ein geänderter Satz betrifft. Beide Oberflächen bieten die Themes
dark, light und mono. Client und Verwaltung sprechen Deutsch und Englisch.
Der Sprachschalter merkt sich die Auswahl lokal.

[Quiver-Apps](crates/app/README.md) passen sich dem Platz im Fenster an. [Mini-Mail](docs/bilder/app-mini-mail-dark-640.png) wechselt bei wenig Platz von drei Spalten zu Reitern.

Unter **Apps → Serverkatalog laden** siehst du die Apps deiner Gruppen
und ihre angeforderten Tools. Du entscheidest, welche du installierst oder
ersetzt. [Katalog einrichten](docs/quiver-apps.md#apps-über-den-server-verteilen).

## So funktioniert es

```
 pi        ──┐                         ┌───────────── quiver-Server ─────────────┐
 Claude    ──┼──► quiver (Client) ◄───►│ Bibliothek: MCP-Tools (eigene + fremde) │
 Hermes …  ──┘    ein Endpunkt         │ Zuweisung über Gruppen (lokal / Entra)  │
                  führt Tools aus      │ Verwaltung im Browser                   │
                  hält die Logins      └─────────────────────────────────────────┘
```

1. **Admins** füllen die Bibliothek und weisen Sätze Gruppen zu — im Browser.
2. **Der Client** meldet das Gerät an, holt, was sein Benutzer nutzen darf,
   prüft jedes Programm gegen das offizielle Release und fragt nur ab, was auf
   diesem Gerät fehlt.
3. **Agenten** rufen Tools über den einen lokalen Endpunkt auf. Die
   Zugangsdaten fügt der Client ein; der Agent sieht immer nur Tools.

Der Server führt nie ein Tool aus und sieht nie ein Tool-Passwort — mit Absicht.

## Loslegen

**Server** — ein Container, danach `http://localhost:8740` öffnen:

```bash
docker run -d --name quiver --restart unless-stopped \
  -p 127.0.0.1:8740:8740 -v quiver-data:/data \
  -e QUIVER_PUBLIC_URL=http://localhost:8740 \
  --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges \
  --memory 512m --pids-limit 256 \
  smotherer/mcp-quiver-server:latest
docker logs -f quiver        # zeigt den Einmal-Code der Ersteinrichtung
```

**Client** — für dein System aus dem
[neuesten Release](https://github.com/patimweb-labs/mcp-quiver/releases/latest)
laden: `.dmg` für macOS, `.msi` für Windows, `.deb`, `.rpm` oder AppImage für
Linux.

**Client-Updates** werden automatisch gesucht. Mit **Jetzt aktualisieren** installierst
du die Version und startest Quiver neu. Das Download-Symbol in der Kopfzeile
öffnet einen geschlossenen [Update-Hinweis](docs/updates.de.md) wieder.

**Agent** — quiver öffnen, *Agenten → Agent koppeln*, Schnipsel einfügen.

Schritt für Schritt, mit Entra ID: [Erste Schritte](docs/getting-started.de.md) ·
alle Pakete und Optionen: [Installation](docs/installation.de.md).

## Sicherheit in Kürze

- Zugangsdaten nur am Gerät, verschlüsselt, Schlüssel im macOS-Schlüsselbund,
  in der Windows-Anmeldeinformationsverwaltung oder im Linux Secret Service.
- Jeder Agent hat sein eigenes Token und bekommt nie ein Tool-Zugangsdatum.
- Programme starten nur, wenn ihre Prüfsumme zum offiziellen Release gehört —
  oder wenn du sie ausdrücklich bestätigst.
- Keine Analyse, kein Ruf nach Hause; das Protokoll bleibt lokal.
- Der Server: distroless, nicht beschreibbar, ohne Rechte, mit Prüfspur.

Einzelheiten und ehrliche Grenzen: [Sicherheit und Daten](docs/security.de.md).

## Dokumentation

| | |
| --- | --- |
| [Erste Schritte](docs/getting-started.de.md) | vom leeren Server bis zum ersten Tool-Aufruf |
| [Installation](docs/installation.de.md) | Server, Client-Pakete, Updates, Downloads prüfen |
| [Client](docs/client.de.md) | Fenster, Tray, Tools, Agenten, Export, Protokoll |
| [Rollen](docs/roles.de.md) | wer in der Verwaltung was darf |
| [Betrieb](docs/betrieb.de.md) | Umgebung, Proxy, Sicherung, Aktualisieren |
| [Entra ID](docs/entra.de.md) | Microsoft Entra ID anbinden |
| [Geräteverwaltung](docs/intune.de.md) | Intune, Vorgaben, stille Installation |
| [Sicherheit und Daten](docs/security.de.md) | wo Daten liegen und was das Gerät verlässt |
| [Fehlersuche](docs/troubleshooting.de.md) | häufige Symptome und Abhilfe |
| [Stand](docs/status.de.md) | was läuft und was noch nicht |
| [SPEC](SPEC.md) · [Entscheidungen](docs/adr/) | die Begründung hinter dem Entwurf |

## Mitentwickeln

Issues und Pull Requests sind willkommen — Einstieg in
[CONTRIBUTING.md](CONTRIBUTING.md); die verbindlichen Regeln für Menschen und
Agenten stehen in [AGENTS.md](AGENTS.md). Sicherheitslücken bitte **nicht** als
öffentliches Issue, sondern über GitHub Private Vulnerability Reporting
([SECURITY.md](SECURITY.md)).

## Lizenz

[MIT](LICENSE)
