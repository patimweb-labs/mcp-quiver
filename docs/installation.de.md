# Installation

**English:** [installation.md](installation.md)

Zwei Teile: der **Server** (einmal, beim Betreiber) und der **Client** (auf
jedem Gerät). Die Ersteinrichtung danach steht in
[getting-started.de.md](getting-started.de.md).

## Server (Docker)

Das Abbild ist auf schlanken Betrieb gebaut: Die Laufzeit ist das Programm und
sonst nichts — **keine Shell, keine Paketverwaltung** (distroless), Benutzer
`10001:999`, alle Basis-Abbilder auf einen Digest festgelegt. Ein Port
(`8740`), ein Volume für die Daten.

Die [`compose.yaml`](../compose.yaml) im Repository ist der Referenzaufruf:
nicht beschreibbares Dateisystem, `cap_drop: [ALL]`, `no-new-privileges`,
Grenzen für Speicher und Prozesse, der Port nur auf Loopback (für https steht
ein TLS-Proxy davor).

```bash
docker compose up -d
docker compose logs -f quiver          # zeigt den Einmal-Code der Ersteinrichtung
```

Dann die Basis-URL öffnen und den einen Root-Benutzer anlegen. Dieselbe Adresse
als öffentliche Adresse des Servers und im Browser verwenden, sonst antwortet
der Server mit `421`. `http` ist nur auf Loopback erlaubt; alles andere muss
`https` sein.

Das Abbild ist
[`smotherer/mcp-quiver-server`](https://hub.docker.com/r/smotherer/mcp-quiver-server).
Härtung, die vollständige Liste der Umgebungsvariablen, Sicherungen und
Aktualisieren: [betrieb.de.md](betrieb.de.md). `docker compose up -d --build`
baut das Abbild aus derselben Datei lokal.

## Client

`quiver` ist das Programm auf dem Gerät. Fertige Pakete kommen aus den
[Releases](https://github.com/patimweb-labs/mcp-quiver/releases/latest):

| System | Datei | Installation |
| --- | --- | --- |
| macOS, Apple Silicon | `quiver-<version>-macos-arm64.dmg` | öffnen, `quiver.app` nach *Programme* ziehen |
| macOS, Intel | `quiver-<version>-macos-x86_64.dmg` | dasselbe |
| macOS, verwaltet | `quiver-<version>-macos-<arch>.pkg` | für die Geräteverwaltung, siehe [intune.de.md](intune.de.md) |
| Windows x86_64 | `quiver-<version>-windows-x86_64.msi` | Doppelklick — installiert für den aktuellen Benutzer, kein Administrator |
| Windows x86_64, portabel | `quiver-<version>-windows-x86_64.zip` | entpacken, `quiver.exe` starten |
| Debian, Ubuntu | `mcp-quiver_<version>_<amd64\|arm64>.deb` | `sudo apt install ./mcp-quiver_<version>_amd64.deb` |
| Fedora, openSUSE | `mcp-quiver-<version>-1.<x86_64\|aarch64>.rpm` | `sudo dnf install ./mcp-quiver-<version>-1.x86_64.rpm` |
| jedes Linux | `quiver-<version>-linux-<x86_64\|aarch64>.AppImage` | `chmod +x`, starten |
| jedes Linux | `quiver-<version>-linux-<x86_64\|aarch64>.tar.gz` | auspacken, `bin/quiver` starten |

Nach dem ersten Start sitzt der Client im Tray und stellt die Tools unter
`http://127.0.0.1:8741/mcp` bereit.

### Woher die Tools kommen

Die Werkzeuge aus [quiver-tools](https://github.com/patimweb-labs/quiver-tools)
verteilt der Server, dieselben auf allen drei Systemen. Ein Eintrag in der
Bibliothek nennt deshalb in der Regel nur den Programmnamen (`quiver-devops`);
ein fester Pfad geht weiterhin, gilt aber nur auf Geräten mit genau diesem Pfad.
Welche Werkzeuge dabei sind und aus welchem Commit, steht im Release-Text und in
[client.de.md](client.de.md#woher-die-programme-kommen).

### Unsignierte Pakete

Die Pakete sind **unsigniert**: Gatekeeper und SmartScreen fragen beim ersten
Start einmal nach. Was das heißt und wie man daran vorbeikommt:
[release.de.md](release.de.md#was-unsigniert-bedeutet).

### Updates

Updates bietet der Client selbst an: Er erfährt die neue Version von seinem
eigenen Server und bietet, wenn es ein Paket für seine Installation gibt,
**Jetzt aktualisieren** an — laden vom Server, prüfen gegen `SHA256SUMS`,
Selbsttest, tauschen, neu starten; das Profil bleibt unberührt
([updates.de.md](updates.de.md)). Dieselbe Arbeit erledigt die
Geräteverwaltung (Intune) oder eine Installation von Hand aus dem Release; der
Betreiber kann das Angebot abschalten — [intune.de.md](intune.de.md).

### Einen Download prüfen

Jedes Release trägt `SHA256SUMS` und einen Herkunftsnachweis:

```bash
sha256sum -c SHA256SUMS
gh attestation verify <datei> --repo patimweb-labs/mcp-quiver
```

Ein Paket selbst bauen: [release.de.md](release.de.md#ein-paket-lokal-bauen).
