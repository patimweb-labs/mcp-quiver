Englisch: [updates.md](updates.md)

# Updates: wer fragt, wer zeigt, wer installiert

Der Server erfährt, dass eine neuere Fassung veröffentlicht ist, und zeigt es in
der Verwaltung. Der Client erfährt es **von seinem Server** und bietet das
Update an: „Jetzt aktualisieren“ — oder er lässt sich als Toast wegklicken.
Vor der Installation prüft der Client die Prüfsumme direkt bei GitHub. Wer keine Geräteverwaltung hat, kann weiter von Hand aus den Paketen
des Releases aktualisieren; den Entwurf begründet
[ADR 0005](adr/0005-client-update.md), Schritt für Schritt für Intune steht in
[intune.de.md](intune.de.md).

## Auf einen Blick

| Stück | Wo |
| --- | --- |
| Server fragt | GitHub-Release des Repositories, höchstens alle 6 Stunden, Streuung bis 30 min |
| Schalter | `QUIVER_UPDATES=true\|false` (Vorgabe `true`; alte Werte `an`/`aus` werden weiter gelesen) — schaltet die Abfrage **und** die Paketauslieferung |
| Kennung / Nutzdaten | keine — ein anonymer GET, sonst nichts |
| Gemerkt in | Tabelle `update_stand` (Schema 6), damit ein Neustart nicht sofort wieder fragt |
| Server legt ab | das Paket unter `<data>/updates/<version>/`, geprüft gegen `SHA256SUMS` |
| Client fragt | nur seinen Server (`GET /api/v1/geraet/updates`, `…/updates/paket/{name}`) |
| Client zeigt | Fenster (Toast unten rechts) und Tray: Version, Text des Betreibers, Link auf die Änderungen, „Jetzt aktualisieren“ und ein Kreuz |
| Client installiert | sich selbst — nach Prüfsumme, Größe und Selbsttest (siehe unten), standardmäßig nach Klick auf **Jetzt aktualisieren** |
| Verwaltung zeigt | `GET /api/v1/admin/updates`: neueste Client-Version, neuere Server-Version, Geräte mit älterem Client |
| Geräteverwaltung | MSI oder `.pkg` über Intune — [intune.de.md](intune.de.md) |

## Was der Server fragt

`GET https://api.github.com/repos/patimweb-labs/mcp-quiver/releases/latest` —
ohne Kennung, mit `User-Agent: quiver`. Gelesen wird aus der Antwort:

* `tag_name` → die Version (`v0.3.0` wird `0.3.0`),
* `html_url` → der Link auf die Änderungen,
* `published_at` → nur zur Anzeige,
* `assets` → Dateinamen, Größen und Adressen der Pakete.

Ein Entwurf oder eine Vorabfassung ist **kein** Angebot: er wird abgelehnt.
Werte, die nicht passen, werden verworfen und im Protokoll genannt; eine
gescheiterte Frage lässt den letzten bekannten Stand stehen und zeigt den Grund
in der Verwaltung.

Ob eine Version „neu“ ist, entscheidet ein Versionsvergleich, nie die
Reihenfolge der Antworten: `0.3.0` ist neuer als `0.2.9`, `1.0.0-rc.1` ist
älter als `1.0.0`. Eine unlesbare Version ist nie neuer — damit kann keine
Antwort einen Rückschritt-Hinweis auslösen.

Die Quelle ist im Betrieb fest auf das Repository des Projekts gestellt; Tests
und Entwicklung dürfen `QUIVER_UPDATE_SOURCE` auf eine Loopback-Adresse zeigen
lassen.

## Woher Pakete geladen werden

Der Server holt ein Paket nur von den Hosts, die ein GitHub-Release nennt:
`github.com`, `objects.githubusercontent.com` und
`release-assets.githubusercontent.com` (in Tests Loopback). Eine andere
Adresse — auch eine `https`-Adresse im eigenen Netz — wird nicht geholt; die
Liste steht als `DOWNLOAD_HOSTS` in `crates/domain/src/updates.rs`, und
Weiterleitungen auf eine andere Adresse gelten nicht.

## Wie viel Platz die Ablage belegen darf

Die Pakete liegen unter `<data>/updates/<version>/` — im selben Verzeichnis
wie die Datenbank. Damit eine volle Platte nicht jede Schreiboperation anhält:

* **2 GiB** insgesamt. Ist die Ablage größer, weicht die **älteste** Version;
  aufgeräumt wird beim Start und nach jedem neuen Paket.
* Bleiben weniger als **1 GiB** frei, wird nichts mehr geladen: das Gerät
  bekommt **503** statt eines halb geschriebenen Pakets.
* Je Version und Paket läuft **ein** Ladevorgang. Zehn Geräte, die dasselbe
  Paket gleichzeitig abrufen, ergeben einen Download und neun Antworten aus
  der Ablage.

## Was der Client zeigt

Der Client fragt seinen Server höchstens alle sechs Stunden (Streuung 30
Minuten) und bekommt die neueste veröffentlichte Version, den Link und die
Pakete für sein System. Ist die Version neuer als der laufende Client,
erscheint ein Hinweis — als **Toast unten rechts über dem Inhalt** und in der
Tray-Zeile:

Die Tray-Zeile nennt die Version. Bei verwalteten Geräten verweist sie nur
dann auf die Geräteverwaltung, wenn der Client die Version nicht selbst
anbietet. Ein eigener Text in `UpdateNotice` hat Vorrang.

Der Toast ist rund 360 px breit (schmaler wird er, wenn das Fenster samt Rand
nicht mehr hergibt), schwebt über der Seite — der Inhalt verschiebt sich nicht —
und lässt sich oben rechts über das Kreuz schließen. Während der Installation
zeigt die Karte den Fortschritt und lässt sich nicht schließen.

**Jetzt aktualisieren** startet die Installation und anschließend Quiver neu.
Das Download-Symbol **Update anzeigen** in der Kopfzeile öffnet die Karte
erneut. Fehlt das Paket, fragt **Erneut prüfen** den Server. Sobald dieser ein
passendes Paket liefert, erscheint das Angebot auch für dieselbe Version.

![Installation mit Systembestätigung](bilder/fenster-dark-update-rechte-560.png)

Für ein installierbares Angebot gilt **je Version**: die Version steht als `dismissedUpdateVersion`
im Profil (`ui.json`), der Toast bleibt also auch nach einem Neustart weg — bis
eine **neuere** Version erscheint. Die Tray-Zeile behält den Hinweis; das Kreuz
räumt nur den Toast weg, nicht die Tatsache.

Gibt es ein Paket für **diese** Installation, steht im Toast **Jetzt
aktualisieren** — laden, prüfen, Selbsttest, tauschen (siehe unten). Daneben
stehen immer ein Link auf die Änderungen (er öffnet den Systembrowser) und
**Erneut prüfen**. Während des Tauschs zeigt der Toast Ring und Fortschritt,
nach dem Tausch „Neue Version X ist eingespielt“ und einen gescheiterten Tausch
den Fehler mit Grund — Fortschritt und „Getauscht“ ohne Kreuz, ein Fehler mit.

## Wie der Client sich selbst tauscht

1. **Werkzeuge beenden.** Laufende Aufrufe bekommen bis zu 10 Sekunden, dann
   werden die Einträge gestoppt. Mitten in einem Aufruf wird nicht getauscht.
2. **Laden** vom eigenen Server (Geräte-Token) nach
   `<profil>/updates/<version>/`. Der Client prüft `Content-Length` und die
   SHA-256 aus der Antwort des Servers schon beim Schreiben; was nicht passt,
   wird gelöscht.
3. **Prüfen und Selbsttest.** Zuerst schlägt der Client die Prüfsumme des
   Pakets **direkt bei GitHub** nach
   (`…/mcp-quiver/releases/download/v{version}/SHA256SUMS`, nur `https`, keine
   Weiterleitung außer zu den Auslieferungs-Hosts, kein Geräte-Token). Weicht
   sie ab oder ist sie nicht erreichbar, gibt es kein Update und die Meldung
   sagt es. Danach entpacken (ZIP/`tar.gz` mit `flate2`, `.dmg` mit
   `hdiutil`/`ditto`) und die neue Fassung als `quiver --selbsttest` starten:
   Exit 0, ohne Fenster, ohne Profil. Scheitert das, bleibt alles, wie es ist.
4. **Tauschen** je Art der Installation (Tabelle in
   [ADR 0005](adr/0005-client-update.md)): die alte Datei wird zu
   `<name>.old`, die neue daneben gelegt, eine Marke ins Profil geschrieben.
5. **Neustart.** Das Fenster sagt „Neue Version X ist eingespielt“, schließt,
   und erst nachdem das Profil freigegeben ist, startet die neue Fassung. Beim
   zweiten Start ohne Beweis kommt die alte Fassung zurück (`<name>.old`).
   Marke und Neustart-Bitte stehen im Profil (0600); beide Pfade müssen zur
   eigenen Aufstellung passen (`ziel` = eigenes Programm bzw. Bündel,
   `sicherung` = `<ziel>.old`). Was nicht passt, wird verworfen und gemeldet,
   nicht angefasst.

Das **Profil wird nie angefasst**: Einstellungen, Tresor, Geräte-Token,
Angaben, Zugänge, Anmeldungen der Werkzeuge, Autostart und die geladenen
Programme bleiben, wie sie waren. Ein Test vergleicht das Profil vor und nach
dem Tausch.

## Was die Verwaltung zeigt

Die Übersicht zeigt die neueste veröffentlichte Client-Version, wann zuletzt
gefragt wurde, ob der **Server** selbst älter ist, und welche Geräte einen
älteren Client melden. Die Geräteseite markiert diese Geräte neben ihrer
Client-Version.

Der Server aktualisiert sich nicht selbst; ist er älter, wird er neu gebaut und
ausgerollt (Container-Abbild) — siehe [betrieb.de.md](betrieb.de.md).

## Wenn etwas schiefgeht

| Fall | Verhalten |
| --- | --- |
| GitHub nicht erreichbar | letzter bekannter Stand bleibt, der Fehler steht in der Verwaltung; keine Knöpfe |
| `QUIVER_UPDATES=false` | niemand fragt und nichts wird ausgeliefert; die Verwaltung sagt es |
| noch keine Antwort | Client zeigt nichts; Verwaltung sagt „noch nicht gefragt“ |
| unlesbare Version | abgelehnt, protokolliert, nichts wird gezeigt |
| Prüfsumme falsch | der Server liefert nicht, der Client tauscht nicht; Meldung im Fenster |
| Selbsttest scheitert | nichts wird getauscht; die Meldung nennt den Grund |
| neue Fassung startet nicht | beim zweiten Start kommt `<name>.old` zurück |

## Automatisch (Aufgabe 44)

Mit `UpdateAutomatic=true` oder standardmäßig im kopflosen Betrieb ist kein Klick nötig. Gleich nach dem Start und danach alle sechs
Stunden fragt der Client seinen Server. Steht ein Paket für **seine**
Installation bereit, spielt er es selbst ein: derselbe Weg wie der Knopf
(laden, Größe und SHA-256, Prüfsumme bei GitHub, Selbsttest, tauschen), danach
startet er neu. Läuft gerade ein Werkzeugaufruf, wartet er und fragt nach
fünf Minuten wieder. Jede Version wird höchstens zweimal versucht (Zählung in
`update-auto.json` im Profil): kommt die neue Fassung nicht hoch, holt der
Rückfall die alte zurück, und die spielt sie nicht ein drittes Mal ein. Dann
bleibt der Knopf.

### Mit Passwort: der Knopf, nie die Automatik

Braucht der Tausch Administratorrechte, bleibt der Knopf „Jetzt aktualisieren“
— und das **System** fragt nach dem Passwort. Die Automatik spielt das nie
ein, sonst ginge ungefragt ein Passwortdialog auf.

| System | Wann | Weg |
| --- | --- | --- |
| Linux | `.deb`/`.rpm`, die die Paketverwaltung kennt (`rpm -qf`/`dpkg -S`) | `pkexec` (Polkit-Dialog), dann `apt-get install` bzw. `dnf install` (Rückfall `rpm -U`) |
| Windows | `.zip` in einem Ordner ohne Schreibrecht (nicht auf verwalteten Geräten) | Benutzerkontensteuerung (UAC), PowerShell tauscht die Datei |
| macOS | Bündel ohne Schreibrecht (nicht auf verwalteten Geräten) | Administrator-Dialog (`osascript`), dann Bündel tauschen |

Vorher laufen dieselben Prüfungen wie sonst (Größe, SHA-256, Prüfsumme bei
GitHub, Selbsttest, wo es geht). Das Skript mit Administratorrechten kopiert das
**Paket** in einen Ordner, den nur der Administrator beschreibt, prüft dort die
SHA-256 **noch einmal** und installiert bzw. entpackt von dort; Pfade und Prüfsumme kommen als Argumente. Bricht der
Benutzer den Dialog ab, passiert nichts: das Fenster zeigt den Abbruch, "Erneut prüfen" bringt das Angebot zurück. Einen
Rückfall (`<name>.old` zurückholen) gibt es hier nicht, weil die alte Fassung
dann dem Administrator gehört. Nach der Installation startet der Client neu.

**Noch nicht auf echten Geräten geprüft:** Windows (UAC) und macOS
(Administrator-Dialog) sind bisher nur über die Skript-Bausteine getestet.

Wo es auch so nicht geht, bleibt es beim Hinweis (kein Paket für diese
Installation, unbekannte Installation). Abschalten: `UpdateAutomatic=false`
(nur die Automatik) oder `UpdateOffer=false` (nur der Hinweis).

## Vorgaben

Die Einstellungen des Betreibers (`ServerUrl`, `Autostart`,
`UpdateNotice`, `UpdateOffer`, `UpdateAutomatic`; bis 0.7 `UpdateHinweis`, `UpdateAngebot`, wird
weiter gelesen) werden **nur** aus dem verwalteten Bereich der
Plattform gelesen, nie von quiver geschrieben: `HKLM\Software\Policies\mcp-quiver`
unter Windows, die verwalteten Einstellungen für `de.weppelmann.mcp-quiver`
unter macOS, `/etc/mcp-quiver/policy.json` unter Linux (root-eigen, nicht
welt-schreibbar). `UpdateOffer=false` schaltet das Angebot ab, `UpdateAutomatic=false` nur das
Einspielen ohne Knopf. Das Angebot ist standardmäßig aktiv. Vorlagen mit Platzhalter-Adresse liegen in `verteilung/vorgaben/`; das
Ausrollen steht in [intune.de.md](intune.de.md).

## Migration von 0.7 auf 0.8

Alles, was außerhalb des Programms sichtbar ist, heißt seit 0.8 englisch. Eine
vorhandene Installation läuft **ohne Zutun** weiter: der Client zieht sein
Profil beim ersten Start einmalig um, und alte Namen werden weiter gelesen.

| 0.7 | 0.8 |
| --- | --- |
| `<Profil>/zustand.json` | `<Profil>/state.json` (Schlüssel camelCase/englisch; alte werden gelesen; Wahrheitswerte `true`/`false`) |
| `<Profil>/oberflaeche.json` | `<Profil>/ui.json` |
| `<Profil>/tresor/` | `<Profil>/vault/` (`tresor.json` → `vault.json`, `tresor.schluessel` → `vault.key`, `tresor.sperre` → `vault.lock`) |
| `<Profil>/protokoll/` | `<Profil>/logs/` (`aufrufe-*` → `calls-*`, `prozesse-*` → `processes-*`) |
| `<Profil>/freigabe/` | `<Profil>/releases/` (reiner Zwischenspeicher) |
| `<Profil>/vertrauen.json` | `<Profil>/trust.json` |
| `<Profil>/instanz.sperre` / `instanz.port` | `<Profil>/instance.lock` / `instance.port` |
| `<Profil>/kern.sperre` | `<Profil>/core.lock` |
| `<Profil>/update-offen.json` / `update-neustart.json` | `update-pending.json` / `update-restart.json` |
| `quiver-einstellungen-<datum>.json`, Format `mcp-quiver/einstellungen` (1) | `quiver-settings-<datum>.json`, Format `mcp-quiver/settings` (2); Format 1 wird weiter importiert |
| `QUIVER_PROFIL`, `QUIVER_TRESOR`, `QUIVER_MCP_ADRESSE` | `QUIVER_PROFILE`, `QUIVER_VAULT` (Wert `memory`; `speicher` gilt weiter), `QUIVER_MCP_ADDRESS` |

Liegen alter und neuer Name **beide** da, gewinnt der neue; der alte wandert als
`<name>.old-<zeit>` daneben und wird nicht gelöscht. Ein zweiter Start ändert
nichts mehr. Eine laufende **alte** Fassung wird weiter erkannt (der neue Client
prüft auch `instanz.sperre`), damit nach einem Update nie zwei Instanzen laufen.
Der Tresor wird erst nach erfolgreichem Lesen am neuen Ort umgezogen; der
Schlüsselbund (`mcp-quiver`/`master-key`) und die HKDF-Infos bleiben unverändert.

Der Server liest die alten Variablennamen weiter; ist der alte Name gesetzt,
gewinnt er (siehe [betrieb.de.md](betrieb.de.md)). Das Abbild nutzt `/data`
statt `/daten`; ein ausdrücklich gesetzter Datenordner behält seinen Pfad.

Die Entscheidung steht in [ADR 0009](adr/0009-update-mit-passwort.md).
