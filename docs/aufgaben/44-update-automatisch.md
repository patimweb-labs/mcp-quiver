# Aufgabe 44: Der Client aktualisiert sich ohne Knopf

## Ziel

Der Benutzer soll nichts tun. Bisher bot der Client ein Update mit dem Knopf
„Jetzt aktualisieren“ an (Aufgabe 39). Unter Intune kam ein verfügbares
`.dmg` unter macOS gar nicht nach, und auch unter Windows blieb das Update
liegen, bis jemand klickte.

## Ablauf

1. `update::lauf` fragt den Server gleich nach dem Start und dann alle sechs
   Stunden (wie bisher).
2. Danach entscheidet `update::auto_schritt` (reine Funktion):
   - kein Paket für diese Installation (`Angebot::Keins`), Vorgabe aus oder
     schon zweimal versucht: **nichts**;
   - ein Werkzeugaufruf läuft (`Auslastung::ist_muessig`): **später**, in fünf
     Minuten wieder;
   - sonst: **einspielen**.
3. Vor dem Einspielen zählt `update-auto.json` im Profil den Versuch
   (`{"version": …, "versuche": …}`), dann läuft `update_einspielen`: derselbe
   Weg wie der Knopf (laden, Größe und SHA-256, Prüfsumme bei GitHub,
   Selbsttest, tauschen, Neustart vormerken).
4. Das Fenster schließt nach `Getauscht` und startet die neue Fassung, wie
   beim Knopf. Ohne Fenster (`--kopflos`) endet der Lauf ebenso.

## Vorgabe

`UpdateAutomatic` (alter Name `UpdateAutomatisch`, in ADMX so benannt),
Standard an. `UpdateOffer=false` schaltet beides ab.

## Grenzen

- `.deb`/`.rpm` und Programmordner ohne Schreibrecht bekommen weiter nur den
  Hinweis. Ein Bündel unter macOS braucht nur Schreibrecht in sich; ohne
  Schreibrecht im Ordner darüber wird `Contents` getauscht (Sicherung
  `Contents.old` im Bündel). Gehört es root, bleibt es beim Hinweis.
- Höchstens zwei Versuche je Version; danach bleibt der Knopf.

## Tests

- `update/tests.rs`: Entscheidung (bereit, beschäftigt, zwei Versuche,
  Vorgaben, kein Paket) und Zählung je Version.
- `vorgaben/tests.rs`: die Vorgabe in JSON, plist und Registry, ADMX nennt sie.
- `art/tests.rs`: ein Bündel ohne Schreibrecht im Ordner darüber.
- `tausch/tests.rs`: `Contents` wird getauscht, Marke und Rückfall.
- `tests/update.rs`: `der_client_spielt_das_update_automatisch_ein` gegen einen
  echten Server und eine Attrappe der Veröffentlichung.
