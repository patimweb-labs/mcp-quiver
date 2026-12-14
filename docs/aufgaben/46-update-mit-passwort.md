# Aufgabe 46: Update mit Passwort und die Version im Fenster

## Ziel

Auf Installationen, die den Tausch nicht ohne Administratorrechte schaffen
(`.deb`/`.rpm`, Systemordner), soll „Jetzt aktualisieren“ trotzdem gehen: das
System fragt nach dem Passwort. Außerdem steht die laufende Version immer in
der Seitenleiste.

## Umsetzung

- `Angebot::MitRechten` (neu), `update::angebot_waehlen` entscheidet.
- `tausch::mit_rechten_einspielen`: `pkexec` / `osascript` / PowerShell.
- `datei_passt` erkennt `.deb`/`.rpm` (ihre Namen nennen das System nicht).
- `Aufstellung::dieses` verlangt für Deb/Rpm, dass die Paketverwaltung die
  Datei kennt.
- Seitenleiste: „Version x.y.z“, schmal nur „x.y.z“.

## Offen

- Windows (UAC) und macOS (Administrator-Dialog) auf echten Geräten prüfen.
- Verwaltungsoberfläche (Vue): dieselbe Versionszeile in `Seitenleiste.vue`.
- `AngebotGrund::BrauchtRechte` wird nicht mehr erzeugt.
