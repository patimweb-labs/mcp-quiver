# 40 – Geräteanmeldung per Bestätigung

Nach 20 und 22. Der umgekehrte Weg zum Einmal-Code, ähnlich dem Device Flow
(RFC 8628) – **nur ohne Entra**. Mit Entra antworten alle neuen Wege mit 404,
so wie `/admin/codes`.

## Ablauf

1. Der User trägt am Gerät nur die Server-Adresse ein und wählt „Anmeldung beim
   Admin anfragen“.
2. Der Client fragt `POST /api/v2/device/approval-requests` an und zeigt den
   kurzen `userCode` (`K7QM-3XPA`), einen Countdown und „Wartet auf
   Bestätigung“.
3. Der Admin sieht die Anfrage unter **Geräte → Anfragen** (Code, Gerätename,
   System und Architektur, Client-Fassung, IP, Zeit), vergleicht den Code und
   bestätigt **mit den Gruppen** – oder lehnt ab.
4. Der Client fragt den Stand ab (`…/poll`), hält `interval` und `slowDown` ein
   und bekommt nach der Bestätigung das Geräte-Token **genau einmal**. Danach
   läuft alles wie nach einem Einmal-Code; `denied` und `expired` werden mit
   „Erneut anfragen“ gemeldet.

## Grenzen des offenen Wegs

Drossel je IP (30 frei, dann wachsend), höchstens 50 offene Anfragen (`429` und
Eintrag in die Prüfspur), zehn Minuten Frist, Größengrenzen je Feld. Der
`userCode` ist kein Geheimnis; das `pollToken` (32 Byte) steht nur als Hash in
der Datenbank und nur im Arbeitsspeicher des Clients.

## Datenbank

Neue Tabelle `approval_requests` (Schema 9). Eine 0.8-Datenbank (Schema 8)
öffnet ohne Verlust; die Tabelle kommt bei der Migration dazu.

## Prüfen

`crates/server/tests/freigabe.rs` (glücklicher Weg mit Gruppen und Soll,
Ablehnen, Frist, doppeltes und zu schnelles Abfragen, Obergrenze und Drossel,
Entra → 404, Rechte und CSRF, Prüfspur, alte Datenbank),
`crates/client/tests/server_anmeldung.rs` (drei Wege gegen den echten Server),
`crates/fenster/tests/oberflaeche.rs` (alle Zustände, drei Themes),
`admin/scripts/pruefung.mjs` (Anfrage per Skript, Bestätigen in der
Oberfläche, Gerät bekommt sein Soll).
