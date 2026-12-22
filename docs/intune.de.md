Englisch: [intune.md](intune.md)

# quiver mit Intune ausrollen

Zwei Schritte: Paket hochladen, Vorgaben ausrollen. Beides ist optional — quiver
läuft auch ohne Geräteverwaltung; dann aktualisiert man die Clients von Hand aus
dem Release.

## Windows

### 1. Das MSI hochladen

1. `quiver-<version>-windows-x86_64.msi` aus dem Release laden.
2. Intune → **Apps** → **Windows** → **Hinzufügen** → **Branchen-App (MSI)**.
3. MSI auswählen, Name `mcp-quiver`, Herausgeber `Patrick Weppelmann`, Version
   wie im Dateinamen.
4. Installationsbefehl: `msiexec /i "quiver-<version>-windows-x86_64.msi" /qn`.
   Deinstallationsbefehl: `msiexec /x "{ProductCode}" /qn` (den ProductCode
   trägt Intune aus dem MSI ein).
5. Voraussetzung: 64-bit Windows 10/11. Erkennungsregel: die Vorgaben des MSI
   stehen lassen (ProductCode und Version).
6. Einer Gruppe zuweisen; ein neueres MSI mit derselben `UpgradeCode` ersetzt
   die alte Fassung.

Das MSI ist **je Benutzer**: es installiert nach
`%LOCALAPPDATA%\Programs\mcp-quiver` und braucht keine Administratorrechte. Das
`MajorUpgrade` ersetzt eine ältere Fassung; der Restart Manager schließt eine
laufende `quiver.exe` (WM_CLOSE, geordnet) und startet sie nach dem Update
wieder. Deinstallieren lässt das Profil (`%APPDATA%\mcp-quiver`) stehen.

### 2. Die Vorgaben ausrollen

Intune → **Geräte** → **Konfiguration** → **Erstellen** → **Benutzerdefiniert**
(Windows 10 und höher) mit ADMX/ADML aus `verteilung/vorgaben/`:

* **quiver.admx** in den ADMX-Speicher, **de-DE/quiver.adml** und
  **en-US/quiver.adml** dazu.
* Dann unter **mcp-quiver** einstellen:
  * *Server-Adresse*: z. B. `https://quiver.example.test` — fest, im Fenster
    nicht änderbar,
  * *Beim Anmelden starten*: an oder aus,
  * *Text des Update-Hinweises*: z. B. `Version {version} kommt über die
    Geräteverwaltung`,
  * *Anonyme Nutzungsstatistik senden*: an (Vorgabe) oder aus. Aus heißt: der
    Client zählt nichts und sendet nichts, und der Schalter im Fenster ist
    gesperrt.

Die Werte landen in `HKLM\Software\Policies\mcp-quiver`; quiver liest sie nur.
> Die Schlüssel heißen seit 0.8 `UpdateNotice` und `UpdateOffer`; die bisherigen
> `UpdateHinweis` und `UpdateAngebot` werden **dauerhaft** weiter gelesen, die
> ADMX-Richtlinien behalten ihre Namen. Wer die Werte direkt in die Registry
> schreibt, kann die neuen Namen verwenden. Die Datei unter Linux heißt jetzt
> `policy.json`; ein vorhandenes `vorgaben.json` wird weiter gelesen und die
> neue Datei geht vor.

Die Richtliniennamen sind die **eine Ausnahme** von der JSON-Regel: im Client
ist JSON camelCase, in `policy.json` und in der Registry heißen die Werte wie in
der ADMX-Vorlage (`ServerUrl`, `Autostart`, `UpdateNotice`, `UpdateOffer`,
`UsageReport`).

Kein ADMX? Eine einzelne Registry-Vorlage mit denselben Werten tut es auch.

## macOS

### 1. Das `.pkg` hochladen

1. `quiver-<version>-macos-<arch>.pkg` aus dem Release laden (`arm64` für Apple
   Silicon, `x86_64` für Intel).
2. Intune → **Apps** → **macOS** → **Hinzufügen** → **macOS-App (PKG)**.
3. Installationsbefehl: `installer -pkg "quiver-<version>-macos-<arch>.pkg"
   -target /` (das ist auch die Vorgabe von Intune).
4. Erkennungsregel: Bündel `de.weppelmann.mcp-quiver` oder die Datei
   `/Applications/quiver.app`.

Das `.pkg` installiert nach `/Applications` und ersetzt eine ältere Fassung. Das
Skript `preinstall` beendet einen laufenden Client (SIGTERM, geordnet) und merkt
sich, dass er lief; `postinstall` startet ihn für den angemeldeten Benutzer
wieder. Das Profil (`~/Library/Application Support/mcp-quiver`) bleibt
unberührt.

Das `.dmg` bleibt für die Installation von Hand.

### 2. Die Vorgaben ausrollen

Intune → **Geräte** → **Konfiguration** → **Erstellen** → **Neue Richtlinie** →
**macOS** → **Vorlagen** → **Benutzerdefiniert**. Die Datei
`verteilung/vorgaben/de.weppelmann.mcp-quiver.mobileconfig` importieren (vorher
`https://quiver.example.test` ersetzen).

Das Profil schreibt die verwalteten Einstellungen für
`de.weppelmann.mcp-quiver` — die einzige Stelle, aus der quiver sie liest. Die
eigenen Einstellungen des Benutzers bleiben unberücksichtigt. Die Vorlage setzt
`ServerUrl`, `Autostart`, `UpdateNotice`, `UpdateOffer` und `UsageReport`
(Nutzungsstatistik, Standard an).

## Automatisch hochladen

Der erste Schritt beider Plattformen — ein Paket als neue Fassung in die
bestehende App bringen — geht auch ohne Portal, aus einer Pipeline. Das
Skript `verteilung/intune/hochladen.py` hebt **vorhandene** Apps; es legt
keine an und fasst nichts an außer Inhalt und Versionsangaben.

### Voraussetzung: eine App-Registrierung

Im Mandanten, in dem die Apps liegen: **Entra Admin Center → Anwendungen →
App-Registrierungen → Neue Registrierung**

| Feld | Wert |
| --- | --- |
| Name | `mcp-quiver Verteilung` |
| Unterstützte Kontotypen | **Nur Konten in diesem Organisationsverzeichnis** (ein Mandant) |
| Umleitungs-URI | keine |

Dann zwei Dinge — das zweite nur ohne Föderation:

* **API-Berechtigungen → Berechtigung hinzufügen → Microsoft Graph →
  Anwendungsberechtigungen →** `DeviceManagementApps.ReadWrite.All`,
  danach **Administratorzustimmung für den Mandanten erteilen**.
* **Zertifikate & Geheimnisse → Clientgeheimnisse → Neues Clientgeheimnis**.
  Den Wert sofort kopieren — er wird einmal angezeigt. Das ist das
  Client-Secret. **Nur nötig, wenn nicht föderiert angemeldet wird** (siehe
  unten); sonst bleibt dieser Punkt leer.

Notiert werden Mandanten-ID und Anwendungs-ID (Client). Mehr ist nicht nötig:
keine delegierte Berechtigung, kein Benutzer, keine Portalsitzung.

### Anmeldung ohne Secret (Workload-Identity-Föderation)

Ein Client-Secret ist ein Passwort mit Ablaufdatum: es kann kopiert, verloren
und vergessen werden. Besser weist sich die Pipeline mit einem **kurzlebigen
OIDC-Token** aus, das Azure DevOps für sie ausstellt; Entra tauscht es gegen
ein Graph-Token. Im Mandanten liegt dann kein Geheimnis.

**1. Föderierte Anmeldeinformation an der App-Registrierung.** Entra Admin
Center → Anwendungen → App-Registrierungen → *mcp-quiver Verteilung* →
**Zertifikate & Geheimnisse → Föderierte Anmeldeinformationen →
Anmeldeinformation hinzufügen → Szenario: Anderer Identitätsanbieter**:

| Feld | Wert |
| --- | --- |
| Aussteller | `https://vstoken.dev.azure.com/<organisations-id>` |
| Antragstellerkennung | `sc://<organisation>/<projekt>/<name-der-service-connection>` |
| Zielgruppe | `api://AzureADTokenExchange` |

Aussteller und Antragstellerkennung stehen in der Service Connection unter
**Zusammenfassung**. Beide müssen zeichengenau passen; sonst lehnt Entra den
Tausch mit `AADSTS70021` ab.

**2. Die Service Connection.** Projekt → **Projekteinstellungen → Service
Connections → Neue Service Connection → Azure Resource Manager → Manuell**
(kein automatischer Ablauf, kein Abonnement nötig). Unter
**Authentifizierung** → **Workload-Identity-Föderation** wählen und **keine
Azure-Rollen** vergeben: das Skript spricht nur mit Graph, nicht mit Azure
Resource Manager. Der Name der Verbindung ist Teil der
Antragstellerkennung oben.

**3. Das Token in der Pipeline holen.** Azure DevOps stellt es über die
OIDC-Anfrageadresse der Service Connection bereit:

```yaml
- script: |
    curl -sS -H "Authorization: Bearer $(System.AccessToken)" \
      "$(System.OidcRequestUri)?api-version=7.1&serviceConnectionId=$(serviceConnectionId)" \
      | python3 -c 'import json,sys; print(json.load(sys.stdin)["oidcToken"])' \
      > "$(Pipeline.Workspace)/oidc-token"
    INTUNE_CLIENT_ASSERTION_FILE="$(Pipeline.Workspace)/oidc-token" \
      python3 verteilung/intune/hochladen.py --version $(version)
```

* `serviceConnectionId` ist die Id der Verbindung (steht in ihrer Adresse im
  Portal), kein Name.
* Das Token gilt wenige Minuten: direkt nach dem Holen verwenden, nicht
  zwischenspeichern, nicht als Artefakt ablegen.
* `INTUNE_CLIENT_ASSERTION_FILE` statt `INTUNE_CLIENT_ASSERTION` bevorzugen —
  die Datei hält das Token aus der Prozessumgebung und damit aus jedem
  Kindprozess heraus.

**4. Reihenfolge.** Das Skript nimmt zuerst `INTUNE_CLIENT_ASSERTION_FILE`,
dann `INTUNE_CLIENT_ASSERTION`, dann `INTUNE_CLIENT_SECRET`. Ist nichts
gesetzt, bricht es mit einer Meldung ab, die beide Wege nennt.
`INTUNE_TENANT_ID` und `INTUNE_CLIENT_ID` sind immer Pflicht.

**Empfehlung: Föderation vor Secret.** Kein Geheimnis im Mandanten, nichts zu
rotieren, kein Ablaufdatum im Kalender. Das Secret bleibt der Rückfallweg für
Läufe außerhalb von Azure DevOps.

### Umgebung

```bash
export INTUNE_TENANT_ID=00000000-0000-0000-0000-000000000000
export INTUNE_CLIENT_ID=00000000-0000-0000-0000-000000000000
export INTUNE_CLIENT_ASSERTION_FILE=/pfad/zum/oidc-token   # bevorzugt
# export INTUNE_CLIENT_ASSERTION=…     # dasselbe Token direkt
# export INTUNE_CLIENT_SECRET=…        # nur ohne Föderation
export INTUNE_APP_WINDOWS=00000000-0000-0000-0000-000000000000
export INTUNE_APP_MACOS=00000000-0000-0000-0000-000000000000
export QUIVER_RELEASE_REPO=patimweb-labs/mcp-quiver   # optional, das ist die Vorgabe
```

`INTUNE_APP_WINDOWS` und `INTUNE_APP_MACOS` sind die appIds der beiden von
Hand angelegten Objekte (sie stehen in der Adresse der App-Seite im Portal).
Nur die App der gewählten Plattform muss gesetzt sein.

Drei weitere Variablen gibt es für die Tests: `INTUNE_GRAPH_BASE`,
`INTUNE_LOGIN_BASE` und `QUIVER_RELEASE_BASE` richten das Skript auf einen
lokalen Fake statt auf Graph und GitHub. Die Testreihe nutzt sie, die
Pipeline nicht.

### Aufruf

```bash
python3 verteilung/intune/hochladen.py --version 0.12.0 --dry-run
python3 verteilung/intune/hochladen.py --version 0.12.0
python3 verteilung/intune/hochladen.py --version 0.12.0 --only macos
```

Je App tut das Skript Folgendes: `quiver-<version>-…` und `SHA256SUMS` aus dem
öffentlichen Release laden und die Prüfsumme vergleichen; die App und ihren
Typ lesen (MSI oder DMG — ein anderer Typ ist ein Fehler); aufhören, wenn die
Fassung schon drinsteht; die Versionsangaben aus dem Paket lesen; eine
`contentVersion` anlegen, den verschlüsselten Inhalt blockweise hochladen,
`commit`, auf `commitFileSuccess` warten; dann die Versionsfelder patchen und
die App gegenlesen. Es schreibt eine Zeile je Schritt und am Ende eine Zeile
je App (`aktualisiert x → y`, `schon aktuell` oder `Fehler`). Der
Rückgabewert ist ≠ 0, sobald etwas scheitert. Weder das Geheimnis noch die
Assertion noch ein Token noch eine SAS-Adresse erscheint in der Ausgabe — auch
nicht in einer Fehlermeldung; von einer abgelehnten Anmeldung bleiben nur
`error` und `error_description` übrig, gekürzt, aber mit Trace- und
Correlation-ID.

`--dry-run` lädt und prüft, liest die Apps und zeigt, was geschrieben würde;
geschrieben wird nichts.

Auf dem Läufer gebraucht: Python 3.9 oder neuer, `openssl` (Verschlüsselung)
und `msitools` für `msiinfo` (MSI lesen): `apt-get install -y msitools`.

### Grenzen

* nur **vorhandene** Apps — eine fehlende App oder eine falsche appId ist ein
  Fehler, angelegt wird nichts.
* macOS **nur arm64**: ein App-Objekt trägt ein Paket. Intel-Macs bräuchten
  ein zweites App-Objekt, das das Skript nicht kennt.
* Zuweisungen, Anforderungen, Erkennungsregeln, Name, Beschreibung,
  Herausgeber und *App-Version ignorieren* bleiben, wie sie sind.
* das `.dmg` wird nicht geöffnet (unter Linux geht das nicht). Die Bundle-ID
  `de.weppelmann.mcp-quiver` gehört zum Bau, die Version kommt aus
  `--version`; beides wird gegen den Dateinamen geprüft.
* die Fassung in Intune muss die sein, die das Programm dem Server meldet —
  sonst melden Clients eine ältere Version, als sie laufen.

## Linux (ohne Intune)

Root schreibt `/etc/mcp-quiver/policy.json` (siehe
`verteilung/vorgaben/policy.json`) — Eigentümer root, Modus 0644. Eine Datei,
die welt-schreibbar ist oder nicht root gehört, wird ignoriert und protokolliert.
Die Schlüssel sind `ServerUrl`, `Autostart`, `UpdateNotice`, `UpdateOffer` und
`UsageReport`; Schalter sind echte `true`/`false`.

## Was die Geräte zeigen

Der Client zeigt einen ruhigen Hinweis, wenn der Server eine neuere Version
meldet. Liegt eine Vorgabe vor, kommt der Text aus `UpdateNotice` (Vorgabe:
„Version X kommt über die Geräteverwaltung“). Die Verwaltung listet jedes Gerät,
dessen Client älter ist — siehe [updates.de.md](updates.de.md).

### Selbst-Update oder Geräteverwaltung

Gibt es ein Paket für die Installation, bietet der Client zusätzlich **Jetzt
aktualisieren** an: Er lädt das Paket von seinem eigenen Server, prüft Größe und
SHA-256, startet die neue Fassung als `quiver --selbsttest` und tauscht erst
dann. Das Profil (Einstellungen, Tresor, Geräte-Token, Anmeldungen der
Werkzeuge) bleibt unberührt; laufende Werkzeuge werden vorher beendet, und der
Client startet sich selbst neu.

Der Desktop wartet standardmäßig auf **Jetzt aktualisieren**. Mit
`UpdateAutomatic=true` installiert er geeignete Pakete selbst, sobald kein
Werkzeugaufruf läuft. Pro Gerät sollte genau
**einer** die Version besitzen:

- **Der Client** (empfohlen, wenn die Flotte immer aktuell sein soll): Intune
  nur für die Erstinstallation, Zuweisung *Verfügbar*, `UpdateOffer` nicht auf
  `false`. Unter macOS braucht der Client Schreibrecht auf sein `.app`. Intune
  legt das Bündel als root nach `/Applications`; ein Shell-Skript (als
  system, täglich) übergibt es dem angemeldeten Benutzer:

  ```sh
  benutzer=$(stat -f '%Su' /dev/console)
  [ -d /Applications/quiver.app ] && chown -R "$benutzer":staff /Applications/quiver.app
  ```

  Danach tauscht der Client den Inhalt (`Contents`), `/Applications` selbst
  braucht kein Schreibrecht. Beim macOS-Paket in Intune *Version ignorieren*
  setzen, sonst sieht Intune nach dem Selbst-Update eine fremde Version und
  spielt das `.dmg` erneut ein.
- **Intune:** *Update selbst einspielen* auf **aus** stellen
  (`UpdateAngebot=false`): Der Client zeigt dann nur den Hinweis, keinen Knopf.
  Unter macOS aktualisiert Intune ein verfügbares `.dmg` nicht selbst, dafür
  braucht es die Zuweisung *Erforderlich*.

Das `.pkg` und das MSI passen zu beiden Wegen: Intune kann sie einspielen, und
der Client nimmt dieselben Pakete (MSI je Benutzer, `.dmg` mit dem `.app`),
wenn er es darf.

## Die Pakete vor dem Ausrollen prüfen

```bash
# macOS: hineinsehen, nicht installieren
pkgutil --expand-full quiver-<version>-macos-arm64.pkg /tmp/quiver-pkg
ls /tmp/quiver-pkg/*.pkg/Payload/Applications/quiver.app/Contents/MacOS/quiver
ls /tmp/quiver-pkg/*.pkg/Scripts/

# Windows: stille Installation, Update, Deinstallation — auf einem Testrechner
msiexec /i quiver-<version>-windows-x86_64.msi /qn
msiexec /i quiver-<next>-windows-x86_64.msi /qn
msiexec /x quiver-<next>-windows-x86_64.msi /qn
```

Die CI macht dasselbe auf Pull Requests (Windows-Läufer und macOS-Läufer), ein
kaputtes Paket scheitert also dort zuerst.
