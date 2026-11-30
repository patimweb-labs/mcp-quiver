# Fehlersuche

**English:** [troubleshooting.md](troubleshooting.md)

Die häufigsten Symptome. Mehr am Client:
[client.de.md](client.de.md#fehlersuche); mehr am Server:
[betrieb.de.md](betrieb.de.md#fehlersuche).

| Symptom | Ursache und Abhilfe |
| --- | --- |
| `421` auf jeder Seite | Der `Host`-Kopf und die öffentliche Adresse des Servers sind verschieden. Genau diese Adresse öffnen; `localhost` ≠ `127.0.0.1`. Hinter einem Proxy den `Host` durchreichen. |
| Der Server startet nicht | Die Basis-URL ist nicht `https` und nicht Loopback, Entra ist nur halb eingerichtet, oder Geheimnis und Schlüssel sind beide da. Das Log nennt den Grund. |
| Die Ersteinrichtung sagt, das Fenster ist zu | Die ersten 15 Minuten sind vorbei: `docker restart quiver`, neu laden. Der Code steht im Log **dieses** Starts. |
| Gatekeeper oder SmartScreen blockiert den Client | Das Paket ist unsigniert. macOS: Rechtsklick → *Öffnen*. Windows: *Weitere Informationen → Trotzdem ausführen*. |
| macOS fragt nach einem Update nach dem Schlüsselbund | Der Client liest seinen Tresor-Schlüssel aus dem Schlüsselbund; das Paket ist unsigniert, deshalb fragt macOS einmal je Version. *Immer erlauben* wählen. |
| Ein Gerät bekommt keine Tools | Die Gruppe hat keinen Satz, der Satz ist leer, oder der Eintrag ist abgeschaltet. Auch prüfen, ob der Benutzer direktes Mitglied der Entra-Gruppe ist. |
| Der Client erreicht den Server nicht | Prüfen, ob der Servername auf dem Gerät aufgelöst wird (VPN, Split-DNS); der Client zeigt den Server dann als nicht erreichbar. |
| Der Client sagt „Erneut anmelden“ | Das Geräte-Token ist zu alt, 60 Tage ungenutzt oder das Gerät wurde entfernt. Angaben bleiben. |
| Ein Agent sieht keine Tools | Er muss gekoppelt sein und sein Token unter `http://127.0.0.1:8741/mcp` nutzen; der Eintrag darf auf diesem Gerät nicht abgeschaltet sein. |
| Entra-Fehler `AADSTS…` | Siehe Tabelle in [entra.de.md](entra.de.md#wenn-es-klemmt). |
