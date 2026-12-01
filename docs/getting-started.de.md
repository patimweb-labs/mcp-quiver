# Erste Schritte

**English:** [getting-started.md](getting-started.md)

Vom leeren Server bis zum Agenten, der sein erstes Tool benutzt. Server und
Client installieren: [installation.de.md](installation.de.md).

1. **Server einrichten.** Container starten, Basis-URL öffnen und den einen
   Root-Benutzer mit dem Einmal-Code aus dem Log anlegen. Das Fenster der
   Ersteinrichtung schließt nach 15 Minuten; danach setzt ein neues Passwort:

   ```bash
   read -rsp 'Neues Passwort: ' P; echo; printf '%s\n' "$P" | \
     docker exec -i quiver quiver-server root-setzen <E-Mail> --stdin; unset P
   ```

   Immer `--stdin` und `docker exec -i` (ohne `-t`): Im Abbild fehlt `stty`,
   deshalb kann das Programm die Eingabe nicht verbergen und bricht ab, statt
   das Passwort sichtbar zu lesen. Einzelheiten:
   [betrieb.de.md](betrieb.de.md#ersteinrichtung).
2. **Entra ID anbinden (optional).** Anwendung registrieren,
   `<Basis-URL>/auth/callback` eintragen, das Zertifikat hochladen, das
   `quiver-server entra-schluessel` ausgibt, und den Server mit Mandant und
   Client-Id starten. Vollständige Anleitung mit der Azure-CLI:
   [entra.de.md](entra.de.md). Ohne Entra werden Geräte mit Einmal-Codes aus
   der Verwaltung gekoppelt – oder über eine Anfrage, die der Admin unter
   *Geräte → Anfragen* bestätigt
   ([api.de.md](api.de.md#geräteanmeldung-per-bestätigung-nur-v2)).
3. **Bibliothek füllen und zuweisen.** Unter *Bibliothek* einen Eintrag
   anlegen oder ein `server.json` importieren; Einträge zu einem *Satz*
   bündeln; unter *Gruppen* den Satz einer Gruppe zuweisen. Mit Entra
   erscheinen Gruppen, sobald sich ihr erstes Mitglied anmeldet — ohne Sätze,
   es wird also nichts versehentlich gewährt.
4. **Client verbinden.** Paket installieren, Fenster öffnen, Server-Adresse
   eintragen und anmelden. Mit Entra öffnet sich der Browser; ohne Entra den
   Einmal-Code aus der Verwaltung eingeben oder *Anmeldung beim Admin
   anfragen* wählen, den Code zeigen und warten. Das Gerät wird im Browser
   bestätigt.
5. **Agent anbinden.** Unter *Agenten* *Agent koppeln* wählen, die Art
   aussuchen und den Schnipsel in die Konfiguration des Agenten einsetzen. Der
   Endpunkt bleibt `http://127.0.0.1:8741/mcp`; das Token gehört zu diesem
   Agenten und lässt sich jederzeit ersetzen.

Was der Client im Einzelnen tut — Anmelden, Tray, Zugänge, Einrichten, Export,
Protokoll: [client.de.md](client.de.md). Wer in der Verwaltung was darf:
[roles.de.md](roles.de.md).
