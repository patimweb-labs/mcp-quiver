# ADR 0009 — Update mit Passwort statt nur Hinweis

**Stand:** 2026-12-14 · **Aufgabe:** 46 · **Ergänzt:** [ADR 0005](0005-client-update.md)

## Kontext

ADR 0005 und Aufgabe 44 tauschen den Client selbst, solange der Benutzer in den
Programmordner schreiben darf. Wer quiver als `.deb`/`.rpm` (Linux) oder in
einem Systemordner (Windows-ZIP, macOS-Bündel als root) hat, bekam nur den
Hinweis „braucht Administratorrechte“ und musste von Hand einspielen. Unter
Fedora kam das bei jedem Update vor.

## Entscheidung

1. Braucht der Tausch Administratorrechte, bleibt der Knopf „Jetzt
   aktualisieren“ (`Angebot::MitRechten`). Das **System** fragt nach dem
   Passwort: `pkexec` (Linux), Benutzerkontensteuerung über PowerShell
   (Windows), Administrator-Dialog über `osascript` (macOS).
2. **Nie die Automatik.** Sie spielt nur `Angebot::Bereit` ein; ein Passwortdialog
   geht nur auf, weil der Benutzer geklickt hat.
3. Vor dem Dialog laufen die bisherigen Prüfungen (Größe, SHA-256, Prüfsumme bei
   GitHub, Selbsttest, wo möglich). Das Skript mit Rechten kopiert das Paket in
   einen Ordner, den nur der Administrator beschreibt, **prüft die SHA-256
   dort noch einmal** und installiert von dort. Pfade und Prüfsumme kommen als
   Argumente, nie als Skripttext.
4. Unter Linux nur, wenn die Paketverwaltung die Datei kennt (`rpm -qf`,
   `dpkg -S`): ein Baum unter `/opt` oder `/usr/local` wird sonst nicht „über
   dnf“ ersetzt, und das Angebot hörte nie auf.
5. Auf einem **verwalteten** Gerät (irgendeine Vorgabe liegt vor) bleibt es für
   Windows-ZIP und macOS-Bündel beim Hinweis: dort gehört der Ordner der
   Geräteverwaltung (ADR 0005, Intune).

## Preis

* **Kein Rückfall.** Die alte Fassung bleibt als `.old` liegen, gehört aber dem
  Administrator; der Rückfall des Benutzers kann sie nicht zurückholen.
* **Kein Selbsttest bei `.deb`/`.rpm`.** Es wird nicht entpackt; die Prüfsumme
  bei GitHub und die als Administrator wiederholte SHA-256 müssen genügen.
* **Ein Skript mit Administratorrechten** im Client — klein, fest im Code, mit
  Tests der Bausteine. Ein Fehler darin wäre ein Rechteproblem.
* **Windows und macOS sind bisher nur über Tests der Skript-Bausteine
  geprüft**, nicht auf echten Geräten.
* Fehler im Dialog lassen sich nicht immer von einem Abbruch unterscheiden
  (`osascript` und PowerShell melden beides mit Exit 1).
