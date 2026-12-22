# SPEC – mcp-quiver

> Stand: Entwurf 0, 2026-11-23. Jede Festlegung mit Begründung und Preis.
> Offene Punkte stehen in §12 und werden als ADR in `docs/adr/` entschieden.

## 0. MVP (Stand 2026-11-23)

Ziel: das Grundkonstrukt mit schöner Oberfläche und Funktion. **Ohne Azure.**

- Der Weg ohne Azure bleibt vollständig: Gruppen liegen lokal auf dem Server,
  Geräte binden sich mit Einmal-Codes ein. Aufgabe 20 ergänzt den zweiten Weg
  über Entra ID; er ist optional und ändert den Code-Weg nicht.
- Gruppen liegen lokal auf dem Server (Admin-Oberfläche), nicht in Entra ID.
- Geräte binden sich mit einem Einmal-Code ein, den der Admin erzeugt (legt die Gruppen fest).
  Der Code gilt einmal – befristet (Minuten) oder ohne Ablauf, bis ein Gerät ihn einlöst.
- **Ohne Anmeldung kein Tool:** Der Client startet Tools erst, nachdem der Server das Gerät
  in diesem Lauf angenommen hat (erster erfolgreicher Abgleich); der gespeicherte Stand
  läuft beim Start nicht an. Lehnt der Server das Gerät ab (401/403 – entfernt oder
  gesperrt), stoppt der Client alle Tools, verwirft das Geräte-Token und bittet ums
  Neu-Einbinden. Der Ereignis-Strom eines entfernten Geräts endet sofort, und der
  Client hängt dabei an keinem einzelnen Ereignis: er fragt den Soll direkt nach dem
  Öffnen und am Ende des Stroms nach.
- Die Verwaltung meldet sich mit einer Sitzung an (Root per E-Mail/Passwort oder
  Entra mit Rolle `admin`); einen Admin-Token gibt es seit Aufgabe 20 nicht mehr.
- Laufzeiten im MVP: `stdio` (eigene Binaries, `npx`, `uvx`, `docker`) und `remote`. WASM folgt.
- **Abnahmekriterium:** Ein zugewiesenes MCP ist höchstens 5 s später beim Agenten nutzbar
  (Server meldet per SSE, Client gleicht ab und startet, Agenten bekommen `tools/list_changed`).
- Entra ID, Azure-Rollen und Signaturen kommen nach dem MVP; das Datenmodell hält dafür Platz
  (Zuweisungsquelle als Trait, Herkunft und Freigabe am Eintrag).

Umsetzungspakete: `docs/aufgaben/`.

## 1. Zweck

Eigene und fremde MCP-Tools **einmal** bauen und an **jeden** Agenten auf
**jedem** Gerät verteilen, ohne dass sich ein Agent um Installation,
Konfiguration oder Anmeldung kümmern muss.

Zielgruppe: ein Team oder eine Firma mit Microsoft Entra ID und mehreren
Agenten (pi, Hermes, später weitere) auf macOS, Windows und Linux.

## 2. Bausteine

| Baustein | Aufgabe | Technik |
|---|---|---|
| `quiver-server` | Bibliothek, Zuweisung, Verteilung, Admin-API | Rust, ein Container |
| Admin-Oberfläche | Bibliothek pflegen, Sätze zuweisen, Geräte sehen | Vue, wird vom Server ausgeliefert |
| `quiver` (Client) | Dienst auf dem Gerät: installiert, konfiguriert, führt aus, ein MCP-Endpunkt | Rust |
| Client-Fenster | Status, Anmeldung, fehlende Werte ergänzen, Agenten koppeln, Tray | Rust, egui |
| `quiver-agent-sdk` | Verbindung Agent → Client für Plugins | Rust |
| Plugin pi | dünne Hülle um das SDK – pi 1.5 kann MCP selbst (`pi mcp`), das Plugin ist erst für mehr als MCP nötig | Rust, `napi-rs` |
| Plugin Hermes | dünne Hülle um das SDK | Rust, `PyO3`/`maturin` |
| Tool-Satz Microsoft | Microsoft 365 über Graph | Rust |

**Festlegung:** Der Server ist **nur** Bibliothek und Steuerung. Er führt
keine Tools aus.
*Begründung:* einfach, keine Zugangsdaten der User auf dem Server; fällt der
Server **nach** der Anmeldung aus, laufen die Tools weiter. *Preis:* Systeme, die das Gerät nicht erreicht, sind nicht anbindbar.
Das Datenmodell lässt Platz für `ausfuehrung = zentral` (später, eigenes ADR).

## 3. Ablauf

```
1. Gerät einbinden   Client → Browser → Server: Entra-Login, Einmal-Code → Geräte-Token
2. Soll berechnen    Server: Gruppen des Users → Sätze → Einträge + Werte
3. Abgleich          Client: Soll vs. Ist → installieren / aktualisieren / entfernen
4. Vervollständigen  Client fragt nur fehlende client-/geheim-Felder ab
5. Bereitstellen     Client: ein MCP-Endpunkt mit allen erlaubten Tools
6. Aufruf            Agent → Client → Tool (Zugangsdaten fügt der Client ein)
```

Der Client holt den Soll-Zustand beim Start und hält danach eine Verbindung,
über die der Server Änderungen ankündigt (Server-Sent Events). Fällt sie aus,
fragt er in festen Abständen nach. Ohne Server läuft der letzte bekannte
Stand weiter.

## 4. Bibliothek

**Grundlage:** das `server.json`-Format der offiziellen MCP Registry.
*Begründung:* Standard, fremde MCPs lassen sich aus der Registry übernehmen.
*Preis:* eigene Felder müssen unter `_meta` in einem eigenen Namensraum liegen.

```
Eintrag = server.json
 ├─ Standard: name, version, packages/remotes, Variablen, Argumente
 └─ _meta["io.github.patimweb-labs.quiver/eintrag"]
     ├─ herkunft:   eigen | fremd
     ├─ laufzeit:   wasm | nativ | npx | uvx | oci | remote
     ├─ rechte:     Netz-Ziele, Dateipfade, Prozesse   (Sandbox, Freigabe)
     ├─ anmeldung:  keine | entra-delegiert(scopes) | geheimnis(feld)
     ├─ einrichtung: Argumentliste für die Seite des Tools im Browser
     ├─ mehrfach:   Liste gleichartiger Zugänge, die der User pflegt
     ├─ connectionTest: Argumentliste für „Verbindung testen“ (Aufgabe 42)
     └─ felder:     je Konfig-Feld: quelle = server | client | geheim
```

- **eigen:** von uns in Rust gebaut, signiert vom Server.
- **fremd:** übernommen (Registry, npm, PyPI, OCI, Remote-URL). Ein Admin muss
  jede Version ausdrücklich freigeben.
- **Versionen und Kanäle:** jeder Eintrag hat Versionen und optional Kanäle
  (`stabil`, `test`). Ein Satz verweist auf eine Version oder einen Kanal.

**Die eigenen Einträge kommen mit dem Abbild (Aufgabe 43).** Ein Release von
quiver-tools legt eine `ENTRIES.json` neben die Programme; der Server legt sie
beim Bauen des Abbilds neben den Programmen ab (gegen `SHA256SUMS` geprüft) und
gleicht sie **beim Start** einmal ab:

```
ENTRIES.json = { version: <quiver-tools>, entries: [ <Ausgabe von quiver-<tool> eintrag>, … ] }
```

- Ersetzt wird nur, wenn der Eintrag in der Datenbank **eigen** ist und seine
  Fassung **kleiner** ist als die gelieferte (Semver). Erhalten bleibt `aktiv`:
  Abschalten ist eine Entscheidung des Admins, keine veraltete Angabe. Ebenso
  bleibt der **Standardwert** eines Feldes (auch in `mehrfach`), wenn das
  gelieferte Feld keinen eigenen hat – etwa die Adresse der eigenen Firma.
- Nicht angelegt, nicht angefasst: unbekannte Kennungen (ein Abbild erzeugt
  keine Werkzeuge), fremde Einträge, gleiche oder höhere Fassungen.
- Sätze und Werte bleiben; sie hängen an Feldnamen.
- Jede Ersetzung steht in der Prüfspur (Art `abgleich`, Akteur `server`);
  Fehler – kaputte Datei, ein ungültiger Eintrag – sind eine Warnung im Log und
  halten den Start nicht auf.

*Begründung:* neue Felder eines Werkzeugs (etwa `connectionTest` oder der
Schalter `execute`) müssen ohne Handarbeit ankommen; der Import lehnt einen
vorhandenen Eintrag ab.
*Preis:* was der Admin an einem eigenen Eintrag selbst geändert hat (außer
`aktiv`), überschreibt das nächste Abbild. Wer eigene Fassungen pflegen will,
legt sie als **fremd** an – dann fasst der Abgleich sie nie an. Und die Datei
wirkt nur beim Start: ein laufender Server merkt eine Änderung nicht.

## 5. Zuweisung

```
Zuweisungsquelle ──► Satz ──► Einträge (Version/Kanal) + vorbelegte Werte
```

- **Satz:** benannte Sammlung von Einträgen, z. B. „Microsoft 365 Basis“.
- **Zuweisungsquelle:** ein Trait. Die erste Umsetzung sind **Entra-ID-Gruppen**.
  Später kommen App-Rollen und Azure-Rollen dazu.
- **Festlegung:** Firmenspezifische Abbildungen (welche Firmenrolle welchen
  Satz bekommt) liegen in der Server-Konfiguration des Betreibers, **nicht**
  in diesem Repo.
- Ein User bekommt die Vereinigung aller Sätze seiner Gruppen. Widersprechen
  sich vorbelegte Werte, gewinnt der Satz mit der höheren Priorität (Feld am
  Satz). Gleichstand ist ein Fehler in der Admin-Oberfläche, kein Zufall.
- **Festlegung: Gruppen auch von Hand** (Aufgabe 33). Neben Entra kann der
  Admin eine Gruppe direkt einem Benutzer geben (`benutzer_gruppen`, oid, tid,
  gruppe, von, seit) – beim Benutzer unter *Gruppen* und bei der Gruppe unter
  *Mitglieder*, beides dieselbe Zeile. **Wirksame Gruppen = Entra ∪ von Hand ∪
  am Gerät gesetzt (Altweg).** Die Vereinigung rechnet genau eine Stelle
  (`speicher::wirksame_gruppen`); Soll, Verwaltung und Nachprüfung lesen sie.
  Die Herkunft ist sichtbar; *aus Entra* und *am Gerät* sind hier nicht
  entfernbar, nur *von Hand*. Eine Zuordnung von Hand gehört dem **Benutzer**
  und überlebt Auffrischung, Neuanmeldung und neue Geräte. Eine gelöschte
  Gruppe nimmt ihre Zuordnungen mit; ein gesperrter Benutzer hat keine
  wirksamen Gruppen. Der Root bekommt keine; wer sich selbst die letzte Gruppe
  nimmt, muss bestätigen. Änderungen wirken sofort (Rundruf), Verlust der
  letzten Gruppe heißt „kein Zugriff“ wie bisher. Der Schlüssel ist immer die
  Kennung, der Name nur Anzeige – zwei Entra-Gruppen mit gleichem Namen bleiben
  zwei Gruppen.

  *Preis:* Eine zweite Quelle neben Entra, die jemand pflegen muss; sie kann
  stillschweigend veralten, wenn ein Benutzer das Unternehmen verlässt, ohne
  dass jemand die Zuordnung entfernt. Am Gerät gesetzte Gruppen bleiben eine
  dritte Herkunft und erscheinen nicht in der Mitgliederliste einer Gruppe
  (sie stehen in der Geräteliste).

## 6. Konfiguration in Schichten

```
fest vom Server  →  Wert am Gerät  →  Vorschlag vom Server  →  Standard des Eintrags
```

| Quelle | Wer füllt | Wo gespeichert |
|---|---|---|
| `server` | Admin | Server, wird mitgepusht |
| `client` | User am Gerät | Client-Konfiguration |
| `geheim` | User am Gerät | Tresor-Datei des Clients, verlässt das Gerät nie |

**Festlegung: Vorbelegung durch den Admin (Aufgabe 36).** Jedes Feld außer
Geheimnissen lässt sich im Satz vorbelegen, auch eines mit Quelle `client`
(z. B. die MCP-Adresse von ZEP, die Adresse des Wikis). Je Wert gilt
**Vorschlag** (der User darf ihn am Gerät ändern) oder **fest** (im Client
sichtbar, nicht änderbar, „von deiner Firma vorgegeben“). Geheime Felder nimmt
der Server nicht an (422): Benutzername und Passwort bleiben Sache des Users.
Ein Schalter lässt sich nur auf `aus` festlegen – der Admin kann etwas
verbieten, nicht heimlich freigeben. „Fest“ ohne Wert ist keine Vorgabe und
wird abgelehnt. Gespeichert wird beides je Satz-Eintrag: `werte` wie bisher und
zusätzlich `fest` (die Namen der festen Felder); fehlt `fest`, ist alles ein
Vorschlag (Altdaten).

Ein Pflichtfeld, das vorbelegt ist, gilt als gesetzt; der Dialog zeigt es
ausgefüllt und fragt es nicht ab. Feste Werte und **übernommene** Vorschläge
speichert der Client nicht am Gerät: der Serverwert gilt, und eine Änderung
wirkt beim nächsten Abgleich – ohne neue Anmeldung. Hat der User etwas anderes
eingetragen, gewinnt sein Wert; „Auf Vorschlag zurücksetzen“ nimmt ihn zurück.
Bei mehreren Sätzen gewinnt weiter die höhere Priorität.

*Preis:* Die Firma bekommt Einfluss auf Werte, die bisher am Gerät entstanden
(eine Adresse, ein Pfad) – falsch gepflegt, steht ein Tool still, bis der Admin
sie ändert. Ein fester Wert ist erst nach einem Abgleich wirksam. Und wer einen
Vorschlag bewusst ändert, hat wieder einen Wert am Gerät, den der Admin nicht
mehr sieht.

**Festlegung: Sicherung der Geräte-Angaben.** Export und Import schreiben eine
JSON-Datei (`format: mcp-quiver/settings`, `version: 2`, camelCase; Format 1
`mcp-quiver/einstellungen` wird weiter gelesen) mit den Werten und
Zugangslisten je Eintrag; mit Passwort zusätzlich die Geheimnisse aus dem
Tresor, verschlüsselt mit XChaCha20-Poly1305 unter einem Schlüssel aus Argon2id
(m = 64 MiB, t = 3, p = 1, Salz 16 Byte, Passwort mindestens 8 Zeichen). Die
Datei wird mit den Rechten 0600 geschrieben. Geräte-Token, Agent-Tokens und die
Anmeldungen der Tools selbst sind nie enthalten — sie gehören zum Gerät bzw. zur
Anmeldung. Der Import mischt statt zu ersetzen, überspringt Einträge, die das
Gerät nicht kennt, und startet die betroffenen Einträge neu. Die Wahl „auf
diesem Gerät abgeschaltet“ (`disabledOnDevice`, Abschnitt 9) steht mit in der Datei
und in der Vorschau; ein Import schaltet damit aus, aber nie ein.

*Preis:* eine zusätzliche Abhängigkeit (`argon2`) und ein Dateiformat, das
versioniert bleibt. Wer das Passwort vergisst, kommt an die Geheimnisse der
Sicherung nicht mehr heran; ohne Passwort ist die Datei offen lesbar.

**Festlegung: Namenskonvention.** JSON ist **camelCase** – in der API v2
(`desiredRevision`, `lastSeen`, `signIn`) und in jeder Datei, die der Client
schreibt (`serverUrl`, `localValues`, `disabledOnDevice`, `callTimeouts`,
`durationMs`, `responseSize`), ebenso im Export `mcp-quiver/settings` v2. Ein
Wahrheitswert ist JSON `true`/`false`, nie `"an"`/`"aus"`; an die Tools geht
`true`/`false` als Umgebungsvariable, und alte Textwerte aus 0.7 werden beim
Lesen zu Bool. Deutsche Namen aus 0.7 bleiben als Alias lesbar; die
snake_case-Namen des unveröffentlichten PR #34 brauchen keinen Alias. Die
einzige Ausnahme sind die Richtliniennamen in `policy.json` und in
ADMX/Registry (`ServerUrl`, `Autostart`, `UpdateNotice`, `UpdateOffer`): sie
spiegeln Intune.

*Preis:* eine zweite Schreibweise ist nirgends erlaubt; wer alte Daten liest,
muss die Aliase pflegen, und ein Feld, das versehentlich snake_case schreibt,
wird beim nächsten Lesen nicht gefunden.

**Festlegung: älterer Server.** Der Client spricht nur v2. Ein 404 auf einem
v2-Weg heißt „dieser Server ist älter als der Client“: das Fenster sagt es
(deutsch und englisch) und verlangt mindestens 0.8, laufende Tools laufen
weiter, das Profil bleibt unberührt, und der Client versucht es periodisch
erneut. Ein stiller Rückfall auf v1 ist ausgeschlossen – sonst liefe ein neuer
Client unbemerkt gegen einen alten Vertrag.

*Preis:* ein gemischter Betrieb (neuer Client, alter Server) funktioniert nicht,
bis der Server aktualisiert ist; dafür gibt es nie eine halb übersetzte Antwort.

## 7. Authentifizierung

1. **Agent → Client:** Der Client lauscht nur lokal. Jeder Agent bekommt beim
   Koppeln im Client-Fenster ein eigenes Token. So weiß der Client, welcher
   Agent fragt, und kann Tools pro Agent filtern.
2. **Client → Server, mit Entra:** Der **Server** ist der einzige OIDC-Client
   (eine Anwendung, ein Mandant, Authorization Code + PKCE; Client-Geheimnis
   **oder** Zertifikat nur am Server, Aufgabe 23). Der Client spricht nie mit
   Entra: er öffnet die Anmeldung des Servers im Browser, bekommt über
   `127.0.0.1` einen Einmal-Code und tauscht ihn mit seinem PKCE-Verifier
   gegen ein Geräte-Token. Identität ist `(tid, oid)`; E-Mail und Name sind
   nur Anzeige. Gruppen kommen als Objekt-Ids aus dem ID-Token; jede gesehene
   Id legt **einmal** eine lokale Gruppe an (ohne Sätze), Titel und Sätze
   gehören dem Admin.
3. **Client → Server, ohne Entra:** Einmal-Code aus der Verwaltung **oder**
   eine Anfrage, die der Admin bestätigt (Aufgabe 40). Beim zweiten Weg trägt
   der User am Gerät nur die Adresse ein, der Client fragt eine Anmeldung an
   (fünf Minuten Frist, `POST /api/v2/device/approval-requests`), zeigt einen
   kurzen Bestätigungscode (`K7QM-3XPA`) und fragt den Stand ab
   (`…/poll`, Mindestabstand, `pollToken` nur im Speicher). Der Admin sieht
   die Anfrage unter **Geräte → Anfragen** (Code, Gerätename, System,
   Architektur, Client-Fassung, IP, Zeit), vergleicht den Code und bestätigt
   **mit den Gruppen** – oder lehnt ab. Danach bekommt das Gerät sein Token
   **genau einmal**; alles Weitere läuft wie nach einem Einmal-Code. Diesen
   Weg gibt es **nur ohne Entra**: mit Entra antworten die neuen Endpunkte mit
   404, so wie `/admin/codes`. Der Anfrage-Endpunkt ist offen und deshalb
   gedrosselt (je IP), in der Zahl begrenzt (50 offene Anfragen) und mit
   Größengrenzen je Feld versehen; der `userCode` ist **kein** Geheimnis,
   sondern dient dem Vergleich durch Menschen. Beide Wege enden in derselben
   Gerätebindung; Geräte lassen sich sperren.
   **Client-Anmeldung (Aufgabe 22):** Die Verbindungsseite fragt zuerst nur die
   Adresse (`https`; `http` nur Loopback), merkt sie sich über das Abmelden
   hinaus und fragt hinter „Weiter“ `GET /api/v1/anmeldearten`. Danach zeigt sie
   **entweder** „Mit Microsoft anmelden“ **oder** das Code-Feld, nie beides.
   Der Browser-Lauscher liegt nur auf `127.0.0.1`, Pfad `/quiver`, freier Port,
   fünf Minuten, genau eine Antwort; `zustand` wird in konstanter Zeit
   verglichen, der Code mit dem eigenen PKCE-Verifier getauscht. Ein vorhandenes
   Geräte-Token geht als `altes_token` mit (dasselbe Gerät bleibt).
4. **Verwaltung:** Root (genau einer, E-Mail und Passwort, Argon2id) wird bei
   der **Ersteinrichtung im Browser** angelegt (`POST /auth/einrichten`), sonst
   über die Kommandozeile; Entra-Benutzer mit Rolle `admin`. Sitzung als
   HttpOnly-Cookie, 12 h absolut, 60 min ohne Nutzung. Ändernde Anfragen
   brauchen `Origin` = Basis-URL **und** `X-Quiver: 1`; keine CORS-Freigabe.
   Rechte werden bei jeder Anfrage frisch aus der Datenbank gelesen. Einen
   Admin-Schlüssel gibt es nicht mehr.
5. **Nachprüfen statt einmal glauben:** Das Refresh-Token jedes Benutzers liegt
   verschlüsselt am Server (XChaCha20-Poly1305, Schlüssel `<daten>/schluessel`,
   AAD `(tid, oid)`) und wird stündlich mit Streuung eingelöst, beim Verbinden
   eines Geräts nach mehr als 60 Minuten und auf Knopf. Rotation wird sofort
   gespeichert. `invalid_grant`/`interaction_required`/fehlende Zuweisung →
   neu anmelden; Netz-/5xx-Fehler → letzter Stand, höchstens 24 h.
6. **Tool → Dienst:** Für Microsoft holt der Client Tokens für die Scopes des
   Eintrags (`entra-delegiert`) mit dem Login des Users. Microsoft prüft die
   Rechte, nicht wir. Das Tool bekommt das Token pro Aufruf und speichert es
   nicht.
7. **Ersteinrichtung (Aufgabe 25):** Gibt es keinen Root, zeigt die Verwaltung
   statt der Anmeldung die Ersteinrichtung. `GET /auth/stand` (offen) sagt nur
   `{ eingerichtet, einrichtung, code_noetig, entra }`. `POST /auth/einrichten`
   legt **genau einen** Root an (eine Transaktion mit Prüfung „kein Root“:
   gleichzeitige Aufrufe ergeben einmal 200 und sonst 409), meldet ihn an und
   löscht `<daten>/admin-token`; danach antwortet der Weg mit 404. Das Fenster
   ist **15 Minuten nach dem Start** offen und hängt an der Laufzeit des
   Prozesses, nicht an der Wanduhr. Ist die Basis-URL nicht Loopback, ist ein
   Einmal-Code Pflicht (128 Bit, nur gehasht im Speicher, genau einmal im
   eigenen Log, konstante Zeit, nach zehn Fehlversuchen geschlossen). `Host`
   und `Origin` müssen exakt die Basis-URL sein, dazu `X-Quiver: 1`. Vor der
   Einrichtung ist die Admin-API ganz gesperrt; Geräte laufen weiter. Ohne
   `QUIVER_OEFFENTLICH` gilt `http://localhost:<Port>`.
8. **Sitzungen folgen dem Benutzer (Aufgabe 26):** Die Wachen prüfen bei
   Entra-Benutzern auch `token_stand`; `neu_anmelden`, gesperrt oder gelöscht
   beendet **alle** Sitzungen des Benutzers sofort (löschen, nicht nur
   ablehnen). Ist die letzte Nachprüfung länger als 60 Minuten her, prüft die
   Wache vor dem Durchlassen nach. Die Discovery gilt höchstens 24 Stunden;
   schlägt das Neuholen fehl, gilt der alte Stand weiter (Warnung im Log).
9. **Seiten des Servers (Aufgabe 26):** Bestätigung und Fehler sind eigene
   Seiten mit eigenem Stylesheet (`/auth/stil.css` aus denselben Tokens, dunkel
   als Vorgabe, hell über `prefers-color-scheme`), Logo und Hand-Cursor; Titel
   und Texte deutsch oder englisch nach `Accept-Language`. `Referrer-Policy`
   ist `same-origin` – mit `no-referrer` schickt der Browser beim Formular
   `Origin: null`, und die Bestätigung scheitert. Nur die Bestätigungsseite
   bekommt `form-action 'self' http://127.0.0.1:<Port>` mit genau dem Port des
   Vorgangs, weil Chrome auch die Weiterleitung nach dem Absenden prüft.

10. **Zertifikat statt Geheimnis (Aufgabe 23):** Der Server weist sich bei
    Entra wahlweise mit `private_key_jwt` aus: PS256, Kopf `x5t#S256`, `aud` =
    Token-Endpunkt, `iss` = `sub` = Client-Id, zufällige `jti`, `nbf`/`exp`
    höchstens fünf Minuten; je Anfrage neu, bei Code-Einlösung und Refresh.
    Konfiguriert ist **genau eins** von Schlüssel und Geheimnis; beides oder
    eine Lücke verhindert den Start. Der Unterbefehl `entra-schluessel` erzeugt
    RSA 3072 und ein selbst signiertes Zertifikat (ein Jahr), legt den privaten
    Schlüssel mit 0600 an, überschreibt nie und gibt nur das öffentliche
    Zertifikat, Fingerabdruck und Ablauf aus. `--erneuern` legt einen zweiten
    an, `--umschalten` macht ihn ohne Neustart und ohne Ausfall aktiv. Ab 30
    Tagen vor dem Ablauf wird im Log, in der Verwaltung und in der Prüfspur
    gewarnt (je Tag einmal). Der Schlüssel erscheint nie in Log, Fehler,
    Antwort, Prüfspur oder `Debug`.
11. **Gruppen aus Entra (Aufgabe 23):** Höchstens 200; jede Id einmal, ohne
    Sätze; Titel und Sätze gehören danach dem Admin und werden nie
    überschrieben. Löscht der Admin eine solche Gruppe, bleibt sie gelöscht
    (Id gemerkt), bis er sie wieder aufnimmt. Mitgliedschaften pflegt nur
    Entra: Anmeldung und jede Nachprüfung ersetzen sie, auch das Entfernen,
    und wirken sofort auf verbundene Geräte.
12. **Namen der Entra-Gruppen (Aufgabe 30):** Rechte laufen weiter **nur** über
    die Objekt-Id; der Name ist Anzeige. Nur mit `QUIVER_ENTRA_GRUPPENNAMEN=an`
    (Standard `aus`, jeder andere Wert ist ein Startfehler) kommt
    `https://graph.microsoft.com/GroupMember.Read.All` zu den Bereichen von
    Anmeldung **und** Refresh – ohne Zustimmung des Mandanten scheiterte sonst
    jede Anmeldung. Für die Gruppen aus dem ID-Token, deren Name fehlt oder
    älter als 24 h ist, holt der Server im Hintergrund `displayName`
    (`GET /v1.0/groups/{id}`; höchstens 20 je Lauf, 4 gleichzeitig, 5 s je
    Anfrage, 64 KB, keine Weiterleitungen, Host fest – Loopback nur in Tests
    über `QUIVER_ENTRA_GRAPH`) mit dem Zugriffstoken **dieses** Benutzers. Das
    Zugriffstoken lebt nur in diesem Lauf: nie in der Datenbank, im Log, in
    `Debug` oder in der Prüfspur. Anmeldung und Nachprüfen warten nie darauf,
    ein Fehler ändert nichts (Log höchstens stündlich), ein 403 pausiert einen
    Tag. Der Titel der quiver-Gruppe folgt dem Namen nur, solange er der
    automatische („Entra-Gruppe xxxxxxxx“) oder der zuletzt übernommene ist;
    einen Titel des Admins überschreibt der Server nie, und jede Übernahme
    steht in der Prüfspur. Die Verwaltung zeigt den Titel, klein darunter
    „Entra: <Name>“, wenn beide abweichen; die Id steht nur im Hinweis und in
    den Einzelheiten.

13. **Rollen und Rechte (Aufgabe 24):** `Recht` ist ein Summentyp in
    `quiver-domain` (`eigenes-sehen`, `eigene-geraete`, `verwalten`,
    `benutzer-verwalten`, `rollen-vergeben`, `pruefspur-sehen`), eine `Rolle`
    ist eine **Menge** davon: Root und Admin dürfen alles, Mitarbeiter nur
    `eigenes-sehen` und `eigene-geraete`. Die Prüfung steht an **einer** Stelle
    je Route (`crates/server/src/zugriff.rs`): die Tabelle nennt zu Methode und
    Pfadmuster das Recht, die Wache schlägt nach und entscheidet. Eine Route
    **ohne** Eintrag ist gesperrt, nicht offen – ein Test ruft jede Zeile mit
    Root, Admin, Mitarbeiter, gesperrt und abgemeldet auf. Die Rolle wirkt je
    Benutzer **und** je Gruppe (`Gruppe.rolle`); es gilt die höchste,
    **frisch aus der Datenbank bei jeder Anfrage** – ein Entzug wirkt in der
    laufenden Sitzung. Vorgabe: Mitarbeiter, wenn mindestens eine Gruppe da ist,
    sonst kein Zugang (403 mit verständlichem Text, dieselbe Regel im
    Browser-Anmeldeweg). Was eine Rolle nicht darf, steht auch nicht im Menü;
    eine direkte Adresse zeigt „kein Zugriff“.
    *Preis:* Jede Anfrage liest Gruppen, Zugehörigkeiten und Geräte für die
    wirkende Rolle; bei sehr vielen Gruppen kostet das einen Durchlauf durch
    `gruppen` und `benutzer_gruppen` (JSON in SQLite, ohne Index). Geschützt:
    Root ist nicht löschbar, nicht herabstufbar, nicht sperrbar; eine Rolle an
    einer Gruppe ist nie `root` (`Rolle::als_gruppenrolle`), sie braucht eine
    Rückfrage mit der Zahl der Betroffenen (`PUT /admin/gruppen/{id}/rolle`,
    nicht Teil des normalen Gruppen-PUT) und das Recht `rollen-vergeben`. Der
    Server legt eine Gruppe aus Entra **nie** mit einer Rolle an. Eine
    Migration (Schema 7) entfernt eine `root`-Rolle, die von Hand in die Ablage
    gekommen wäre.

### Mitarbeiter-Sicht (Aufgabe 24)

Wer nur `eigenes-sehen` und `eigene-geraete` hat, bekommt **eigene**
Antworttypen statt der Verwaltungs-Typen mit weggelassenen Feldern:
`MeinProfil` (Profil, eigene Gruppen als Kennung und Titel, Zähler),
`MeinTool` (nur Kennung, Titel, Beschreibung), `MeinGeraet` (Name, Sperre,
Verbindung, zuletzt gesehen, Zahl der laufenden Tools). Es gibt **keine**
Route, die einem Mitarbeiter Befehl, Argumente, Umgebung, Werte, Vorgaben,
Felder oder fremde Benutzer, Geräte und Gruppen zeigt; ein Suchtest prüft
jede Mitarbeiter-Antwort auf eine Marke, die in all dem steht. Fremde
Kennungen antworten wie unbekannte: **404**, ohne Wirkung – auch beim
Umbenennen und Abmelden. *Preis:* ein zweiter Satz Typen im Vertrag, der
mitgepflegt werden muss; dafür kann kein Feld versehentlich mitgehen.

**Festlegung:** Zugangsdaten werden nie als Umgebungsvariable oder Datei
abgelegt, die ein Agent lesen könnte. Fehler an ein Gerät tragen einen
maschinenlesbaren `grund` (`gesperrt`, `neu-anmelden`, `kein-zugriff`);
unbekannte Gründe gelten als `neu-anmelden`. Daraus folgt im Client:
`gesperrt`/`kein-zugriff` → alle Tools aus, Token weg, klare Meldung;
`neu-anmelden`/unbekannt → alle Tools aus, **Geräte-Token und alle Angaben
bleiben**, Knopf „Erneut anmelden“ und Hinweis im Tray; 401 (Token ungültig
oder Gerät entfernt) → wie bisher neu einbinden, lokale Angaben bleiben.
„Abmelden“ löscht das Gerät **am Server** (`POST /api/v1/geraet/abmelden`) und
behält Adresse und Angaben; ist der Server nicht erreichbar, sagt der Client
das, meldet lokal aber trotzdem ab. Jedes Ende des Clients steht mit Ursache im
Log (Tray, Strg+Q/Cmd+Q, Fenster, Strg+C, SIGTERM, zweite Instanz,
Systemabmelden). Das Schließen legt nur in den Tray; beim ersten Mal erklärt ein
Dialog das und bietet Beenden an (#96). Beendet wird über das Tray oder mit
Strg+Q/Cmd+Q — der Weg, den Nutzer unter Linux und Windows erwarten; der Preis
ist, dass ein versehentliches Strg+Q die Agenten vom Endpunkt trennt.
Agenten können keine Anmeldung, kein Abmelden und kein Beenden auslösen.

*Preis:* Die Anmeldung ist ein zusätzlicher Zustand im Client (Adresse,
Anmeldewege, Browser warten, neu anmelden, Fehler), und ein laufender
Browser-Vorgang hält einen Port auf `127.0.0.1` fünf Minuten offen. Der Client
muss den Server nach `neu-anmelden` fragen, bevor er das Token wegwirft — das
kostet einen Weg, verhindert aber, dass eine Gruppe oder ein Zertifikat
versehentlich alle lokalen Angaben mitnimmt. Der Server ist nun auch
Identity-Provider-Abhängigkeit: ohne Entra
gilt der letzte Stand höchstens 24 h. Ein Gruppen-Überlauf im Token wird
abgelehnt statt als „keine Gruppen“ gelesen. Ein selbst signiertes Zertifikat
muss der Betreiber vor dem Ablauf erneuern; der Server warnt 30 Tage vorher,
aber erneuern kann er es nicht von selbst. Ein zweiter Leserecht-Grad
(Graph) ist eine zusätzliche Zustimmung des Mandanten; ohne sie bleibt der
Schalter aus, und in der Verwaltung steht dann nur der automatische Titel. Die
Seiten des Servers sind
schmucklos (kein Inline-Skript, keine Inline-Stile), damit die CSP ohne
Ausnahme gilt; sie tragen dieselben Tokens wie Verwaltung und Client, aber
nicht deren Bausteine. Die Ersteinrichtung ist ein Weg, der nur in den ersten
15 Minuten eines Serverlaufs offen ist – wer sie verpasst, startet neu. Der
Einmal-Code für Nicht-Loopback steht im Log; wer das Log lesen darf, kann den
Server übernehmen, und genau das ist gewollt (Aufgabe 25).

## 8. Laufzeiten im Client

| Laufzeit | Einsatz | Abschottung |
|---|---|---|
| `wasm` | bevorzugt für eigene Tools | wasmtime-Sandbox, nur freigegebene Rechte |
| `nativ` | eigene Tools, die mehr brauchen | Freigabe durch Admin, Signatur geprüft |
| `npx` / `uvx` / `oci` | fremde MCP-Server | Freigabe durch Admin, Node/Python/Container nötig |
| `remote` | entfernte MCP-Server über HTTP | Client fügt Zugangsdaten ein |

Die Programme der eigenen Werkzeuge (`quiver-*`) kommen **vom Server**
(Aufgabe 37): Ablage im Profil `tools/<name>/<sha256>/<programm>`, 0700, geladen
in eine Zwischendatei mit `fsync` und Umbenennen, geprüft gegen Größe und
SHA-256 des Solls – vor jedem Start erneut. Nicht mehr zugewiesene Programme
werden gelöscht, die Konfiguration bleibt. **Gelöscht wird nur, was kein
Eintrag mehr startet:** fehlt dem Server ein Programm, dessen Eintrag weiter
zugewiesen ist (Deploy halb durch, Tools-Ordner leer), übernimmt der Client die
bisherige Fassung ins Soll und lässt sie laufen – geprüft wie jede andere. Die
Revision bleibt die des Servers. Fremde Läufer (`npx`, `uvx`,
`docker`) und feste Pfade laufen wie bisher auf dem Gerät. Der Server liefert
nur, was im Soll des Geräts steht, und nur für dessen System.

**Zweite Quelle.** Die Prüfsumme im Soll sagt nur, *dass* die
Bytes dieselben sind wie im Soll – nicht, *wer* sie gemacht hat. Deshalb prüft
der Client die Herkunft an einer zweiten, unabhängigen Stelle: der
Veröffentlichung auf GitHub. Je Tools-Fassung liest er
`…/releases/download/v{version}/PROGRAMME.json` (ab Tools 0.3.0; ältere
Fassungen über `SHA256SUMS` und das Archiv für dieses System, höchstens
128 MiB, `LISTE.json` daraus). Nur `https`, Weiterleitungen nur zu `github.com`,
`objects.githubusercontent.com` und `release-assets.githubusercontent.com`,
Größen- und Zeitgrenzen, **kein** Geräte-Token und kein anderer Kopf. Das
Ergebnis liegt je Fassung im Profil (0600, atomar); ist GitHub nicht
erreichbar, laufen bereits geprüfte und bestätigte Prüfsummen weiter, ein
neues Programm wartet mit „Wird beim offiziellen Release geprüft …“ (Abstand
wachsend, höchstens alle 30 Minuten, Knopf „Erneut prüfen“) – nie offen
durchgewunken.

Ein verteiltes Programm startet nur, wenn `(name, system, arch, sha256)` in der
Liste der Fassung steht, die das Soll nennt, **oder** der Benutzer im Fenster
genau diese Prüfsumme bestätigt hat (Karte „Nicht aus dem offiziellen
Release“ mit Name, Fassung, den ersten 16 Zeichen der Prüfsumme und
„Diesem Programm vertrauen“ samt Rückfrage). Bestätigungen stehen je
`(name, sha256)` in `<profil>/vertrauen.json` (0600) und sind **nur** über das
Fenster setzbar – Server und MCP-Endpunkt haben keinen Weg dorthin.

**Fremde Befehle** (`npx`, `uvx`, `docker`, feste Pfade, auch Anmelde-,
Einrichtungs- und Testbefehle) starten erst nach einer einmaligen Bestätigung je
Fingerabdruck aus Programm, Argumentliste und den *Namen* der
Umgebungsvariablen. Die Karte zeigt den vollständigen Befehl; ändert der
Server ihn, ist es ein anderer Fingerabdruck und damit eine neue Frage.
Bestätigt wird die Vorlage, nicht der eingesetzte Wert: das Konto wechselt,
der Befehl nicht.

*Preis:* Ohne erreichbaren Server bekommt ein Gerät kein **neues** Programm
(die bereits geladenen laufen weiter). Die zweite Quelle ist eine *andere*
Vertrauensstelle, keine Signatur: wer das GitHub-Repo **und** den Server
übernimmt, kann beides abstimmen. Wer nur den Server übernimmt (oder eine TLS-Stelle
mit eigener CA davor), kommt an kein neues Programm.

**Festlegung: „Verbindung testen“** (Aufgabe 42). Ein Eintrag kann einen
Testbefehl tragen: `connectionTest`, eine Argumentliste für **dasselbe**
Programm mit **derselben** Umgebung und denselben `${feld}`-Ersetzungen wie die
Laufzeit – wie `einrichtung` und die drei Anmelde-Befehle. Das Fenster führt ihn
auf einen Klick aus und zeigt das Ergebnis an der Stelle, an der der Zugang
steht; geprüft werden die Werte **im Formular**, bei Geheimnissen der
eingegebene Wert, sonst der gespeicherte. Bei Einträgen mit mehreren Zugängen
enthält die Umgebung nur den geprüften Zugang (`QUIVER_ZUGAENGE` mit einem
Element). Grenzen: 30 s, höchstens ein Test je Eintrag und Zugang, abbrechbar
mit dem Beenden des Clients. Exit 0 heißt „die Verbindung steht“ – grün mit den
ersten drei Zeilen von stdout; alles andere ist ein Fehler – rot mit den ersten
drei Zeilen von stderr, ersatzweise stdout. Vorher wird **jeder** Wert eines
Geheimfelds im Text durch `••••` ersetzt (Netz; die Tools geben ohnehin nichts
davon aus). Das Ergebnis gilt, bis sich ein Wert ändert oder erneut getestet
wird. Der Test startet den Eintrag **nicht** neu, geht **nie** an den Server und
steht im lokalen Protokoll wie ein Einrichtungsbefehl (ohne Werte). Fehlt
`connectionTest`, gibt es keinen Knopf.

*Preis:* ein zweiter Befehl je Werkzeug, der gepflegt und – wie jeder fremde
Befehl – einmal im Fenster bestätigt werden muss; und ein Ergebnis, das nur so
gut ist wie der Test des Werkzeugs: was es nicht prüft, sieht der User nicht.

### Updates (Aufgabe 34, 39)

Der **Server** fragt höchstens alle sechs Stunden die Veröffentlichung ab
(`QUIVER_UPDATES=an|aus`, ohne Kennung, ohne Nutzdaten) und zeigt in der
Verwaltung: neuere Server-Version, neueste Client-Version, Geräte mit älterem
Client. Der **Client** fragt seinen Server nach verfügbaren Versionen und zeigt
bei einer neueren Fassung einen Hinweis mit dem Text der Firma und einem Link
auf die Änderungen. Nur neuere Versionen, keine Vorabfassungen, nie zurück.

Der Hinweis ist ein **Toast unten rechts über dem Inhalt** (rund 360 px breit,
der Inhalt verschiebt sich nicht) mit einem Kreuz oben rechts. Das Kreuz
schließt ein Angebot **je Version**. Der Client merkt sich die Version als
`dismissedUpdateVersion` im Profil (`ui.json`), außer wenn das Paket noch fehlt. Die Tray-Zeile behält ihren Hinweis. Während des
Tauschs und nach dem Tausch gibt es kein Kreuz; Fortschritt, „Getauscht“ und
ein Fehler stehen im selben Toast.

Gibt es ein Paket für **seine** Installation, bietet der Client **Jetzt
aktualisieren** an (ADR 0005). Der Server holt das Paket des
Releases über `https`, prüft es gegen `SHA256SUMS`, legt es unter
`<daten>/updates/<version>/` ab und liefert es mit dem Geräte-Token aus
(gestreamt, Größe, `ETag`, Drossel). Der Client prüft Größe und SHA-256 aus der
Antwort vor jedem Schritt, beendet die laufenden Werkzeuge, startet die neue
Fassung als `quiver --selbsttest` (Exit 0, ohne Fenster, ohne Profil) und
tauscht erst dann – je Art der Installation, die er selbst erkennt: ZIP und MSI
(je Benutzer) unter Windows, `.app` aus dem `.dmg` unter macOS, AppImage und
`tar.gz` unter Linux; `.deb`/`.rpm` benötigen nach dem Klick eine Systembestätigung.
Ohne passendes Paket oder bei gesperrtem Angebot erklärt der Client den Grund. Beim direkten Dateitausch bleibt die alte Fassung als `<name>.old` liegen. Eine Marke im
Profil holt sie beim zweiten Start ohne Beweis zurück.

Vor dem Selbsttest prüft der Client die Prüfsumme des Pakets **direkt bei
GitHub** (`…/mcp-quiver/releases/download/v{version}/SHA256SUMS`, dieselben
Regeln wie beim Programm-Release). Weicht sie ab oder ist sie nicht
erreichbar, gibt es kein Update. Eine Marke im Profil nennt Ziel und
Sicherung; beide müssen zur eigenen Aufstellung passen, sonst wird die Marke
verworfen und nichts angefasst.

Das **Profil wird nicht angefasst**: Einstellungen, Tresor, Geräte-Token,
Angaben, Zugänge, Anmeldungen der Werkzeuge, Autostart und die geladenen
Programme bleiben. Die Firma schaltet das Angebot per Vorgabe `UpdateAngebot`
ab (Standard: an); dann bleibt es beim Hinweis, und die Geräteverwaltung spielt
ein.

**Desktop.** Automatisch prüfen und vor dem Neustart fragen. Erst „Jetzt
aktualisieren“ startet die Installation. Das Download-Symbol öffnet ein
geschlossenes Angebot erneut. Ein Hinweis ohne Paket darf ein später
verfügbares Paket derselben Version nicht verdecken. So bleiben Nutzer
während ihrer Arbeit vor unerwarteten Neustarts geschützt. Der Preis ist,
dass ein vorgeschlagenes Update liegen bleiben kann.

**Ohne Knopf (Aufgabe 44).** Bei aktiver Automatik spielt der Client das Paket
selbst ein: nach dem Start und bei jeder Nachfrage (alle sechs Stunden), aber
nur, wenn kein Werkzeugaufruf läuft (sonst nach fünf Minuten wieder). Derselbe
Weg wie der Knopf, danach der Neustart, auch ohne Fenster (`--kopflos`). Jede
Version höchstens zweimal (`update-auto.json` im Profil), damit eine Fassung,
die der Rückfall zurückgeholt hat, sie nicht immer wieder einspielt. Vorgabe
`UpdateAutomatic` (Standard nur im kopflosen Betrieb aktiv). Bei `UpdateOffer=false` gibt es nichts
einzuspielen. Ein Bündel unter macOS braucht nur Schreibrecht in sich: ist der
Ordner darüber (`/Applications`) nicht schreibbar, wird `Contents` getauscht,
die Sicherung liegt bis zum ersten Start als `Contents.old` im Bündel. Unter
Intune übergibt ein tägliches Skript das Bündel dem angemeldeten Benutzer
([intune.de.md](docs/intune.de.md)).

*Preis:* Ein Agent, der gerade nicht ruft, findet nach dem Neustart eine neue
Sitzung vor; ein Update der Firma kommt ohne Rückfrage. Der Server legt Pakete
auf die Platte (bis 512 MiB, alte Fassungen bleiben liegen). Der Tausch eines laufenden Programms ist der heikelste Teil
und je Art einzeln geprüft; für das MSI macht es Windows selbst. Kein
Signaturschlüssel, kein fremdes Werkzeug, kein root – dafür bekommen
`deb`/`rpm`-Installationen das Update weiter von Hand, und ohne erreichbares
GitHub gibt es kein Selbst-Update.

### Grenzen im Client (Paket 3)

Ein Eintrag ist fremder Code und ein Agent ist ein fremder Aufrufer. Beides
bekommt im Client feste Grenzen; sie stehen an einer Stelle und sind getestet:

| Was | Grenze |
|---|---|
| ein Werkzeugaufruf | 120 s ohne Lebenszeichen, je Eintrag 1–900 s; Fortschrittsmeldungen verlängern, mehr als 15 min nie |
| Abbruch | bricht der Agent ab, endet auch der Aufruf beim Tool |
| Antwort eines Aufrufs | 8 MB, sonst Fehler mit klarem Text |
| gleichzeitig | 32 Aufrufe insgesamt, 8 je Eintrag, darüber sofort „ausgelastet“ |
| Prozessausgaben | Zeile 8 KB Puffer und 2000 Zeichen, 200 Zeilen je Minute und Eintrag auf die Platte, Tagesdatei 10 MB – geprüft **vor** dem Schreiben |
| Meldung des Tools (stdio) | 16 MB; darüber startet der Eintrag neu (gezählt, mit Pause) |
| Werkzeugliste | 500 Werkzeuge, Name ≤ 128 aus `[A-Za-z0-9_.-]`, Beschreibung ≤ 4000 Zeichen, Schema ≤ 64 KB, ohne Steuer- und Richtungszeichen |
| `list_changed` | höchstens einmal je Sekunde an die Agenten |
| Kennung eines Eintrags | `[a-z0-9-]{1,40}`, kein `__`, nicht `quiver`; sonst startet der Eintrag nicht und das Fenster nennt den Grund |
| Netz | Verbinden 10 s, Antwort 30 s, Strom 60 s ohne Byte, Antwort ≤ 4 MB (Soll 8 MB), Ereigniszeile ≤ 64 KB, keine Weiterleitungen |
| Sitzungen am Endpunkt | höchstens 64, ohne Nutzung nach 10 Minuten abgelaufen („verbunden“ folgt daraus) |
| Herkunft am Endpunkt | mit `Origin` nur von Loopback, `Host` nur der eigene Port, ohne `Origin` erlaubt (CLI-Agent) |
| Programm vom Server | Größe und SHA-256 wie angekündigt, kein Byte mehr; Ablage `0700`, Datei `0700`; vor jedem Start geprüft, kein Verweis; alte Fassungen nach dem ersten erfolgreichen Start weg |
| Herkunft eines Programms | gegen die Programmliste der Tools-Fassung bei GitHub geprüft, vor dem Laden **und** vor jedem Start; sonst nur nach Bestätigung genau dieser Prüfsumme im Fenster; nie offen durchgewunken |
| fremder Befehl | Programm, Argumentliste und Variablennamen bestätigt (Fingerabdruck); Karte zeigt den ganzen Befehl; Änderung ⇒ neue Frage |
| Laden eines Programms | Netzweg außerhalb der Sperre (Sperre nur für das Umbenennen), Frist 120 s, Abbruch nach 30 s ohne Byte; ein Stopp wirkt sofort, ein anderer Eintrag startet weiter |
| Update-Marke | Ziel muss das eigene Programm sein, Sicherung `<programm>.alt`; sonst Marke weg, Warnung, nichts angefasst; Marken 0600 |
| Fehlertext des Servers | 300 Zeichen, ohne Steuer- und Richtungszeichen – in Karte, Protokoll und Zustand |
| Zugangsnamen beim Import | geprüft (`[A-Za-z0-9_-]{1,40}`), Verstöße „übersprungen“; Namen im Fenster ohne Steuerzeichen |
| Dateirechte (Windows) | DACL nur für den aktuellen Benutzer, Vererbung aus (`SetNamedSecurityInfoW`); beim Start geprüft und im Fenster gemeldet |
| Programm-Abruf | nur mit Geräte-Token, nur aus dem Soll des Geräts (sonst 403), nur der Name nach strenger Prüfung, Drossel je Gerät, `ETag`/`If-None-Match`, höchstens 128 MiB |
| Umgebung eines Werkzeugs | Whitelist (PATH, HOME, USER, LANG, LC_*, TZ, TMPDIR, Proxy, Plattform-nötiges) plus die Werte des Eintrags; `QUIVER_*` wird **nicht** geerbt |
| Schlüssel vom Client | ein verteiltes Werkzeug (`ist_verteilt`) ab Fassung 0.4.0 bekommt `QUIVER_TOOL_DATA` (`<daten>/<eintrag_id>`, 0700) und `QUIVER_KEY=stdin`; die erste Zeile auf stdin ist der Schlüssel des Eintrags (64 Hex + `\n`), danach folgt der MCP-Strom. Fremde Befehle und ältere Fassungen bekommen nichts |
| Soll-Abgleich | direkt nach dem Öffnen und am Ende des Ereignis-Stroms, zusätzlich alle 5 Minuten ± Streuung — unabhängig davon, ob ein Ereignis ankommt |
| Hauptschlüssel | 32 Byte aus `OsRng`, im Schlüsselspeicher des Systems (macOS Schlüsselbund, Windows Anmeldeinformationsverwaltung, Linux Secret Service über zbus, rein in Rust); Dienst `mcp-quiver`, Konto `hauptschluessel`. Nur wenn es ihn nicht gibt: Datei `<profil>/tresor/tresor.schluessel` (0600) – mit Warnung im Log und Hinweis im Fenster „nur als Datei geschützt“. Nie in Umgebung, Argumenten, Logs oder neben den Daten |
| Schlüssel je Werkzeug | HKDF-SHA256(Hauptschlüssel, salt = leer, info = `quiver-tool/v1/<eintrag_id>`) – je Eintrag verschieden, deterministisch; der eigene Tresor nimmt info `quiver-client-vault/v1` |
| Tresor des Clients | ein Lesezugriff je Abgleich, in `spawn_blocking`, Sperre mit Frist; verschlüsselt mit dem abgeleiteten Schlüssel, **kein** Schlüssel neben den Daten; ein kaputter Tresor verhindert den Start nicht: liegt `tresor.schluessel` noch da, wird einmal umgezogen (alt lesen → neu schreiben → zurücklesen und vergleichen → erst dann die alte Datei weg), unlesbar → `.unlesbar-<zeit>` und ein Hinweis „Anmeldungen neu nötig“; nie löschen, nie abstürzen |
| gespeicherter Stand | Zwischendatei mit PID und Zufall, `fsync` für Datei und Ordner; unlesbar → `.kaputt-<zeit>` und Hinweis im Fenster; eine Sperrdatei verhindert den zweiten Kern auf demselben Profil |
| zweite Instanz | Sperrdatei im Profil (der Port darin ist nur zum Zeigen, frei gewählt); je Verbindung 500 ms, höchstens 8 |
| Einrichtung | Frist 15 Minuten, „Abbrechen“ beendet den Prozess, beim Beenden wird aufgeräumt |
| Agent koppeln | jeder Schnipsel ist fertig zum Einfügen und trägt das Token (die Agenten speichern es ohnehin im Klartext; es gilt nur auf Loopback); die Zwischenablage wird nach 60 s geleert, solange sie den Wert noch enthält |
| Import | Datei ≤ 8 MB, geprüfte Kennungen und Mengen, der Rest „übersprungen“; die Maße des Schlüssel-Ableiters aus der Datei werden begrenzt |

**Bewusste Grenze:** Ein Tool läuft mit dem Konto des Benutzers. Es bekommt
seinen eigenen Schlüssel (aus dem Hauptschlüssel abgeleitet) und kann damit
seine eigenen Daten lesen – **nicht** den Tresor des Clients, dessen Schlüssel
im Schlüsselspeicher des Systems liegt. Schadsoftware, die als derselbe
Benutzer läuft, kommt unter Windows und Linux trotzdem an den Schlüssel des
Systems; dagegen hilft nur ein Passwort beim Start. Der Schutz der Werkzeuge
sind die Freigabe durch den Admin (Abschnitt 4) und die zweite Quelle für
Programme.

**Ehrlich, was die zweite Quelle nicht schützt:**

- Wer **Repository und Server** übernimmt, kann eine eigene Fassung
  veröffentlichen und sie im selben Zug ins Soll schreiben. Dagegen hilft nur
  eine Signatur mit einem Schlüssel, der nicht im Repo liegt – die gibt es
  noch nicht.
- Ein Angreifer mit **Schreibrecht im Profil** kann Bestätigungen und
  Programmlisten selbst schreiben. Genau dagegen stehen die Dateirechte
  (0700/0600, unter Windows eine DACL) – nicht mehr.
- **Bestätigte** Programme und Befehle laufen weiter, auch wenn das Release
  später etwas anderes sagt: eine Bestätigung ist eine Entscheidung des
  Benutzers.
- Der **Rechner** selbst bleibt außen vor: wer als derselbe Benutzer Code
  ausführen kann, kommt an Profil und Tresor vorbei.

## 9. Oberfläche

- **Client:** egui, Bausteine und Themes wie in crosspoint, wledambilight und
  sprechwerk (`dark`, `light`, `mono`).
- **Admin:** Vue mit `weppelmann-ui`.
- **Festlegung: 1:1 gleiches Aussehen.** Beide Oberflächen erzeugen ihre
  Themes aus **denselben** Token-Dateien (`tokens/*.tokens.json`). Bausteine
  gibt es in beiden Welten mit gleichem Namen und gleichem Maß.
  Bildschirmfotos beider Seiten werden in der CI nebeneinander erzeugt.
- **Festlegung: eine Auswahlliste, die über dem Dialog liegt** (Aufgabe 33).
  In der Verwaltung gibt es dafür genau einen Baustein (`Auswahl.vue`,
  `Mehrfachauswahl.vue`, beide über `bausteine/auswahl-ebene.ts`): die Liste
  wird an den `body` geheamt, liegt in einer eigenen Ebene über dem Dialog, ist
  so breit wie das Feld und höchstens so hoch wie der freie Platz (280 px,
  `logik/liste.ts`). Der Dialog wächst dadurch nicht und scrollt nicht; beim
  Scrollen oder Größenänderung folgt die Liste dem Feld oder schließt sich.
  Tastatur wie WAI-ARIA „combobox with listbox popup“; Escape schließt nur die
  Liste. Im Client legt egui Menüs ohnehin in eine eigene Ebene; dort ist die
  Höhe genauso begrenzt (dieselben 280 px aus den Tokens). *Preis:* ein zweiter
  Satz Bedienlogik in Vue statt der Bausteine aus `weppelmann-ui`, dafür einer
  für alle Listen.
- **Festlegung: Hand-Cursor auf allem Klickbaren.** In egui ist das nicht
  Standard. Darum setzen die Bausteine `CursorIcon::PointingHand` zentral,
  und ein Oberflächentest prüft es. In Vue gilt `cursor: pointer` im Baustein.
- **Festlegung: drei Breitengrenzen als Tokens** (Aufgabe 18). Unter
  `breakpoint.schmal` (760 px) trägt die Seitenleiste nur Zeichen mit Hinweis,
  unter `breakpoint.formular` (700 px) steht die Beschriftung über dem Feld,
  die Kopfzeile legt Farbschema und Sprache in ein Menü und die
  Protokolltabelle lässt *Agent* und *Dauer* weg (beide im Detail). Der Inhalt
  endet bei `size.inhalt-max` (1100 px) und bleibt mittig; Leisten brechen um.
  In einem flachen Fenster (`breakpoint.flach`) ist der Seitenkopf eine Stufe
  kleiner, damit der Inhalt Platz behält. Beide Oberflächen lesen dieselben
  Tokens — egui als Konstanten, Vue über `--wp-*` und `data-breite`.

  *Preis:* Die Grenzen sind fest und nicht einstellbar; zwischen 700 und 760 px
  ist die Seitenleiste breit, obwohl der Inhalt schon knapp ist. Die Stufe einer
  Tool-Log-Zeile wird aus dem Text geraten, weil die Zeile kein Feld dafür hat.
- **Festlegung: Einträge lassen sich am Gerät abschalten** (Aufgabe 19). Jede
  Tools-Karte trägt rechts den Schalter *Auf diesem Gerät aktiv*, Standard an.
  Aus beendet den Prozess, nimmt die Werkzeuge aus `tools/list`, meldet allen
  Agenten `list_changed` und sagt dem nächsten Aufruf, dass der Eintrag
  abgeschaltet ist – nie „unbekannt“. Angaben, Zugänge, Geheimnisse und
  Anmeldung bleiben erhalten; nur *Anmelden*, *Einrichten* und *Verbindung
  testen* sind gesperrt, solange er aus ist.

  Die Wahl steht als Menge von Kennungen in `state.json`
  (`disabledOnDevice`, `serde(default)`) und geht als neuer Zustand
  `EintragZustand::AmGeraetAus` an den Server, der sie neutral zeigt. Eine
  einzige Stelle (`darf_laufen`) entscheidet, ob ein Eintrag starten darf; alle
  Start-Wege gehen hindurch, auch Abgleich, `werte_setzen`, Anmeldung,
  Einrichtung und Import. Gespeichert wird **vor** dem Schalten: scheitert das
  Schreiben, ist nichts geschaltet. *Aus* bleibt aus, auch über Neustart,
  Serveränderung und Import; eine Sicherung nimmt die Wahl mit und hebt sie nie
  auf. Agenten können nicht schalten; ein MCP-Werkzeug dafür gibt es nicht.
  Der Server-Vorrang bleibt: was am Server entfernt oder deaktiviert wird,
  verschwindet; kommt der Eintrag zurück, gilt die alte Wahl.

  *Preis:* Ein zweiter Zustand neben dem Laufzustand — Modell, Meldung und
  Verwaltung müssen beide lesen (unbekannte Zustände gelten als neutral). Wer
  einen Eintrag auf vielen Geräten abschalten will, muss es auf jedem Gerät tun;
  der Admin-Schalter (*Aktiv*) bleibt die einzige zentrale Steuerung.

- **Festlegung: die Ladeanzeige steht nur, wenn es etwas zu tun gibt**
  (Nachtrag zu Aufgabe 37). Solange abgeglichen, geladen oder gestartet wird,
  steht am Kopf der Werkzeugseite ein Satz mit Drehsymbol („Verbinde mit dem
  Server …“, „Tools werden geladen (3 von 12)“, „Wird gestartet …“); am Ende
  kurz „Alles aktuell“ oder „2 Tools aktualisiert“, dann weg. Je Karte
  „Wird geladen … 42 %“ (Anteil, sobald die Größe bekannt ist) oder
  „Aktualisiert“, ebenfalls mit Drehsymbol. Was unter 300 ms dauert, erscheint
  nicht; „Alles aktuell“ steht vier Sekunden. Solange kein Ring dreht und keine
  Frist läuft, zeichnet das Fenster **nicht** neu (`request_repaint_after` nur
  bei laufender Anzeige). Der Knopf **Tools aktualisieren** (Seite und Tray)
  stößt einen Abgleich an, ist währenddessen gesperrt und sagt ohne Verbindung
  einen klaren Satz statt ins Leere zu fragen. Ein Fehler steht je Karte mit
  **Erneut versuchen**; ein Programm, das nicht lädt, hält die anderen nicht
  auf. Vor einem Programmtausch werden laufende Aufrufe bis zu 10 s zu Ende
  geführt.

  *Preis:* Die Fristen (300 ms, 4 s, 10 s) sind fest und nicht einstellbar;
  „weniger Bewegung“ ist über egui genähert (`animation_time` = 0), nicht über
  eine Plattform-Anfrage. Der Fortschritt lebt nur im Modell und überlebt einen
  Neustart nicht — nach einem Absturz beginnt die Anzeige von vorn.

- **Festlegung: der Hintergrundstart zeigt kein Fenster — auch nicht für ein
  Bild.** `--background` legt das Fenster weg, und der Autostart-Eintrag nutzt
  genau dieses Argument. Das Fenster entsteht unsichtbar
  (`ViewportBuilder::with_visible(false)`), und der Client setzt das Verstecken
  in **zwei** Bildern durch: eframe macht ein Fenster nach dem ersten
  gezeichneten Bild von selbst sichtbar (`post_rendering`) und hebt damit den
  Befehl aus dem ersten Bild wieder auf. Der zweite bleibt, danach zeichnet der
  Client nicht weiter. Ein Tray-Klick oder ein zweiter Start holt das Fenster
  zurück; beides läuft über die Anwendungslogik, die eframe auch für ein
  unsichtbares Fenster aufruft (`App::logic`).

  *Preis:* Zwei Bilder statt einem, und die Abhängigkeit davon, dass eframe ein
  unsichtbares Fenster weiter bedient. Ändert eine künftige eframe-Fassung das,
  steht quiver nach dem Anmelden ohne Fenster da — dagegen steht der Rauchtest
  in der CI (`verteilung/windows/rauchtest.ps1`): kein Fenster beim Start,
  Fenster nach dem zweiten Start.

- **Festlegung: unter Windows gehören zwei Registry-Werte zum Autostart.** Der
  Befehl steht unter `HKCU\…\CurrentVersion\Run`; ob Windows ihn beim Anmelden
  ausführt, entscheidet zusätzlich `HKCU\…\Explorer\StartupApproved\Run`
  (REG_BINARY, 12 Bytes, erstes Byte gerade = an). Das ist der Schalter
  *Autostart* in den Windows-Einstellungen und die Spalte *Status* im
  Task-Manager. Der Client liest beides — der Haken zeigt „aus“, wenn Windows
  den Eintrag nicht startet — und schaltet beim Einschalten **nur unseren**
  Wert (`mcp-quiver`) wieder auf „an“; fremde Werte bleiben unangetastet. Ein
  fehlender Freigabewert gilt als „an“ (Windows' Vorgabe; so entsteht er).
  Derselbe Weg ohne Klick: `quiver --autostart-an|--autostart-aus|--autostart-stand`.

  *Preis:* Der Client schreibt in einen zweiten Schlüssel, den Windows selbst
  verwaltet — nur unseren Wert, nur beim Einschalten. Und `aktiv()` kann „aus“
  melden, obwohl der Run-Wert steht; das ist gewollt (der Haken soll nicht
  lügen), kostet aber einen zusätzlichen Lesezugriff je Abfrage.

## 10. Protokoll und Datenschutz

Der Client führt ein Protokoll der Werkzeug-Aufrufe (Aufgabe 17): Zeit, Agent,
Eintrag, Werkzeug, Dauer, Ergebnis, gekürzte Argumente und eine Vorschau der
Antwort. Dazu kommen die stderr-Zeilen jedes stdio-Eintrags, je Eintrag.

Das Protokoll des Clients selbst (Start, Abgleich, Autostart, Tray, Ursache
jedes Endes) geht auf stderr **und** nach `<profil>/quiver.log` (0600, höchstens
4 MB, danach beginnt die Datei beim nächsten Start neu). Der Grund ist der
Autostart: beim Anmelden startet quiver ohne Konsole, im Windows-Release ohne
stderr (`windows_subsystem = "windows"`). Ohne die Datei bliebe ein früher
Abbruch unsichtbar. Dieselbe Maskierung wie unten gilt, weil dieselbe
Protokollierung schreibt.

- **Festlegung: lokal, nicht zentral.** Das Protokoll bleibt auf dem Gerät
  (`<profil>/protokoll/*.jsonl`, Rechte 0600, 7 Tage, höchstens 50 MB). Der
  Server bekommt keine **einzelnen** Aufrufe; er sieht nur den Zustand der
  Einträge (Abschnitt 3) und die anonymen Tageszähler (unten). Eine zentrale
  Auswertung wäre ein eigener Entwurf (Zustimmung, Aufbewahrung, Zugriff).
- **Festlegung: maskiert.** Schlüssel mit `pass`, `token`, `secret`, `key`,
  `pat` (nur als Wort, nicht in `path`), `auth` oder `cookie` im Namen bekommen
  `<verborgen>`; jeder Wert aus dem Tresor wird ersetzt – ab sechs Zeichen auch
  als Teilstring und zusätzlich in Base64- und URL-kodierter Form, kürzere nur
  als ganzes Wort. Kürzen: 200 Zeichen je Wert, 4 KB Argumente, 500 Zeichen
  Vorschau, 2000 Zeichen Fehlertext und Prozesszeile.

*Preis:* Wer die Dateien liest, sieht Tool-Namen, Zeiten und Fehlertexte; nach
7 Tagen ist das meiste weg. Ein Geheimnis, das ein Tool **selbst** in eine
stderr-Zeile schreibt und das nicht im Tresor steht, kann nur über den
Schlüsselnamen erkannt werden.

### Anonyme Nutzungsstatistik (Aufgabe 41)

Der Betreiber soll wissen, **welche Tools genutzt werden und welche nicht**. Der
Client verdichtet seine Zähler deshalb zu anonymen Tageszählern und schickt sie
an `POST /api/v2/device/usage` (v1: `/api/v1/geraet/nutzung`); die Verwaltung
liest die Summen über `GET /api/v2/admin/usage?from=…&to=…` (Recht `verwalten`).

- **Festlegung: nur Summen, nichts über das Gerät.** Der Bericht trägt Tag
  (UTC), Eintrag, Werkzeug, die **Art** des Agenten (`claude-code`,
  `claude-desktop`, `codex`, `pi`, `cursor`, `vscode`, `other` – feste
  Aufzählung), Aufrufe, Fehler und die Anzahl je Dauerklasse (`< 100 ms`,
  `< 1 s`, `< 5 s`, `< 30 s`, `≥ 30 s`; additiv, deshalb Klassen statt Median).
  Keine Geräte-, Benutzer-, Host- oder Sitzungskennung, keine Argumente, keine
  Antworten, keine Fehlertexte, keine frei wählbaren Namen. Der Server
  authentifiziert das Gerät (gegen Spam), speichert und protokolliert aber
  nicht, wer berichtet hat: keine Spalte, keine Zeile der Prüfspur, kein
  `tracing`. Gespeichert werden nur die Summen (`nutzung`, 400 Tage) und die
  Kennung des Berichts für die Idempotenz (`nutzung_berichte`, 10 Tage).
- **Festlegung: grob statt fein.** Nur **abgeschlossene** Tage, einmal am Tag,
  mit zufälligem Versatz (0–6 h). So lässt sich ein Bericht nicht über die
  Uhrzeit einem Gerät zuordnen.
- **Festlegung: abschaltbar.** Firmenvorgabe `UsageReport` (Standard an, wie
  `ServerUrl`) und ein Schalter im Client (Standard an); die Vorgabe geht vor.
  Der Client zeigt, ob und was gesendet wird.
- **Festlegung: ohne Wirkung auf Aufrufe.** Zählen ist ein Zähler im
  Arbeitsspeicher an derselben Stelle wie das Protokoll; ein Fehler dabei lässt
  einen Werkzeugaufruf nie scheitern (wie beim Protokoll).

*Preis:* Der Server hält damit eine – wenn auch anonyme – Kennzahl über
Werkzeugnutzung, und ein Gerät, das sich verhält wie viele, kann die Summen
verzerren. Dagegen stehen die Drossel (20 Berichte je Gerät und Tag, nur im
Speicher), die Obergrenzen des Berichts (2000 Zeilen, 256 KiB) und die
Tatsache, dass unbekannte Einträge wegfallen. Wer gar nichts senden will,
setzt `UsageReport` auf `false`.

### Was Agenten sehen

Zwei eigene Werkzeuge, `quiver__protokoll` und `quiver__tool_log`, sind lesend
und stehen in `tools/list`. Standardmäßig liefern sie **nur Metadaten** (Zeit,
Agent, Werkzeug, Dauer, Status, Fehlertext). Argumente, Antwort-Vorschauen und
Prozesszeilen gibt es erst, wenn der User im Fenster unter „Agenten“
„Agenten dürfen Inhalte im Protokoll sehen“ einschaltet (in `state.json`
gespeichert). Fehlertexte sind auch dann maskiert. Die Aufrufe der beiden
eigenen Werkzeuge landen nicht im Protokoll (keine Rückkopplung).

Ein Agent sieht dabei **nur seine eigenen** Aufrufe (sein Name kommt aus seinem
Token; das Argument `agent` gibt es nicht), und `quiver__tool_log` gibt es nur
für Einträge, die er selbst benutzt hat. Prozesszeilen tragen zusätzlich die
Schlüsselwort-Maske (`token`, `passwort`, …).

### Programme über Quiver

**Festlegung:** Der Endpunkt schickt beim Verbinden `instructions`: Möchte der
Nutzer ein eigenes kleines Programm (Übersicht, Auswertung, Mini-Client,
Skript), kann es Quiver als einzige Schnittstelle nutzen. Das dritte eigene
Werkzeug, `quiver__programm_anleitung` (lesend, ohne Argumente), liefert das
Rezept: MCP über Streamable HTTP, ein **eigenes** Token je Programm aus
„Agent koppeln“, nie das Token des Agenten, Token nie im Browser, nur
Loopback mit Prüfung von `Host` und `Origin`, Inhalte der Tools nur als Text,
nicht lesende Tools nur nach Bestätigung. Der Text liegt in
`crates/client/src/programm_anleitung.md`.

*Begründung:* Die Schnittstelle gibt es schon (Endpunkt und Agent-Tokens).
Was fehlte, war, dass ein Agent davon weiß. Ohne Hinweis baut er Programme
mit eigenen Zugangsdaten am Tresor vorbei.

**Festlegung (Quiver-Apps, ADR 0008):** Für Programme mit Fenster gibt es
Quiver-Apps – eine JSON-Datei mit A2UI-Oberfläche, freigegebenen Tools und
Abläufen. Drei weitere eigene Werkzeuge, alle lesend:
`quiver__app_anleitung` (Format und Gestaltung), `quiver__app_katalog`
(Bausteine, Funktionen, Icons als JSON) und `quiver__app_pruefen` (`app` als
Objekt oder Text; Fehler kommen als `isError`, Tools der App, die der
Endpunkt gerade nicht anbietet, als Hinweis). Die `instructions` nennen sie.
Der Nutzer fügt die Datei auf der Seite *Apps* hinzu; jede App läuft als
eigener Prozess mit eigenem Icon und Startmenü-Eintrag (Linux, Windows,
macOS), den Zugang gibt der Client über stdin.

*Begründung:* Nutzer haben weder Rust noch Node; ein Agent soll eine App
bauen und prüfen können, ohne dass auf dem Gerät mehr läuft als Quiver.

*Preis:* Der Kern von `crates/app` (Format, Prüfung, Katalog) hängt am
Client; die Oberfläche nur am Fenster (Merkmal `fenster`).

*Preis:* Jeder Agent liest die `instructions` bei jeder Verbindung, ein paar
hundert Zeichen. Viele Tools liefern nur Text, den ein Programm zerlegen muss.

**Lokale Rechte.** Agenten haben standardmäßig alle Einträge. Eine explizite
Auswahl gilt auch für offene Sitzungen und schließt später hinzukommende
Einträge aus. Eine leere Auswahl lässt nur die eingebauten Quiver-Hilfen.
Das erhält die Kompatibilität alter Profile, erfordert aber eine bewusste
Einschränkung. Vom Client gestartete Apps erhalten je App-ID einen temporären
Zugang ausschließlich für ihre deklarierten Tool-Namen. Eine Umbenennung
eines Tools erfordert deshalb ein aktualisiertes Paket.

**Übersicht und Diagnose.** Die Startseite nutzt den lokalen Modellstand.
Der Supportbericht enthält Version, Zustandsmerkmale und Zähler. So fehlen
Namen, Adressen und Inhalte, aber auch Details für eine Einzelfehleranalyse.

**Vorschau für Sätze.** Der Server vergleicht den Sollstand für die betroffenen
Geräte mit und ohne Entwurf. Die Berechnung erfordert pro Gerät zwei
Auswertungen und liefert eine Momentaufnahme. Die bestehende Versionsprüfung
beim Speichern bleibt maßgeblich.

**Layout der Quiver-Apps.** Die verfügbare Breite im jeweiligen Container
bestimmt die Spaltenzahl von `Grid`. Gewichtete Zeilen behalten ihre
Proportionen bis zur Mindestbreite. Danach verteilen sie ihre Kinder auf
gleich breite Zellen. Ein App-Gerüst zeigt stattdessen einen Bereich pro
Reiter. Die Auswahl liegt im Datenmodell. So bleiben Eingaben und Navigation
beim Größenwechsel erhalten. Der Preis ist ein zusätzlicher Klick für den
Bereichswechsel. `wrap: false` behält feste Anordnungen bei.

## 11. Härtung im Betrieb

Diese Festlegungen gelten ohne Schalter; wer sie ändern will, ändert Code und
Tests. Werte, Grenzen und Fundstellen: [docs/haertung.md](docs/haertung.md).

- **Festlegung: der `Host` gehört zur Basis-URL.** Jede Antwort außer dem
  Gesundheitsweg über Loopback prüft ihn; passt er nicht, gibt es 421 ohne
  Inhalt. *Preis:* Wer den Server unter zwei Namen erreichen will, braucht einen
  zweiten Server (oder einen Proxy, der den Kopf richtig setzt).
- **Festlegung: Grenzen statt Großzügigkeit.** Rumpf 64 KB (Einträge 256 KB,
  darüber 413), Kopfzeilen 10 s, Rumpf 30 s (danach 408), höchstens 256
  Verbindungen, dazu ein **eigenes** Kontingent von 2 Ereignis-Strömen je Gerät
  und 64 insgesamt (ein Viertel der Verbindungen, darüber 429). Namen 80
  Zeichen, ein Einmal-Code gilt 1 bis 525 600 Minuten, offene Anmeldevorgänge
  50 je Adresse und 2000 insgesamt — bei voller Gesamtzahl weicht der älteste.
  *Preis:* Ein sehr großer `server.json`-Eintrag über 256 KB wird abgewiesen;
  ein Client mit vielen parallelen Strömen bekommt 429 und muss aufräumen; wer
  von einer Adresse aus 50 Vorgänge offen lässt, wartet dort.
- **Festlegung: die Prüfspur entsteht in einer Wache.** Jede ändernde
  Verwaltungsroute schreibt wer/was/Ziel (Methode, Pfadmuster, Aktion, die
  Kennungen aus dem Pfad und bei Rollen die neue Rolle), nie Geheimnisse. Jede
  Zeile trägt den Hash der vorherigen; die Kette wird beim Start und in der
  Verwaltung nachgerechnet. *Preis:* Doppelte Zeilen dort, wo eine Ansicht
  zusätzlich fachlich schreibt; eine fehlgeschlagene Änderung steht nicht in der
  Spur; und wer die Datenbank beschreiben kann, kann die Kette ab der ältesten
  vorhandenen Zeile neu legen — die Spur ist ein Nachweis, kein Beweis.
- **Festlegung: Dateirechte 0700/0600, beim Anlegen und beim Start.** Server:
  Datenordner, Datenbank samt `-wal`/`-shm`, Sicherungen, `entra-*`,
  `schluessel`; Client: Profilordner, Stand, Fenster-Einstellungen, Protokolle,
  Tresor und Sperrdatei. Symlinks werden nicht verfolgt, von den Sicherungen
  bleiben drei. Unter Windows gilt die ACL-Vererbung des Benutzerprofils.
  *Preis:* Ein Betreiber, der Rechte absichtlich weiter öffnet (etwa für ein
  Backup-Werkzeug), findet sie beim nächsten Start wieder zu.
- **Festlegung: die Laufzeit ist das Programm.** Container ohne Shell und ohne
  Paketverwaltung (distroless), Benutzer 10001:999, Basis-Abbilder auf Digests
  festgelegt, `--read-only`, `--cap-drop=ALL`, `no-new-privileges`,
  `--memory`, `--pids-limit`, Log-Rotation. Programme und Oberfläche im Abbild
  gehören `root` und sind nur lesbar; der Datenordner ist keine Programmquelle,
  und ein Programmordner, den der Dienst beschreiben kann, wird nicht
  ausgeliefert. *Preis:* kein `docker exec sh`, kein Debuggen von Hand im
  Container; eigene Programme brauchen ein eigenes, nur lesbar eingebundenes
  Verzeichnis; Hilfe kommt über Unterbefehle (`quiver-server benutzer`,
  `… gesund`).
- **Festlegung: die Lieferkette wird geprüft.** `cargo-deny` (Sicherheitslücken
  auch für eingestellte Kisten, Lizenzen, nur crates.io, keine doppelten
  Krypto-Kisten) und `npm audit` laufen in der CI; jede Ausnahme steht mit Grund
  und Weg im Baum in `deny.toml`. Genau eine RSA-Fassung (0.10), rusqlite mit
  SQLite nicht älter als die behobene Fassung – beides hält ein Test fest.
  *Preis:* Neue Abhängigkeiten und Doppelfassungen kosten eine Zeile Begründung,
  und ein Abbild-Basiswechsel kostet einen neuen Digest.

## 12. Offene Punkte

1. Formate für eigene Tools: nur WASM, oder von Anfang an auch native Binaries?
2. ~~Admin-Rechte: Wer darf die Bibliothek pflegen?~~ Entschieden in Aufgabe 20:
   einzelne Entra-Benutzer mit Rolle `admin`, Root als Notzugang.
3. Datenbank des Servers: SQLite im Volume (wie sprechwerk) oder Postgres?
4. Soll der Client auch ohne Server nutzbar sein (nur lokale Einträge)?
5. pi und Hermes: Schnittstellen der Plugins genau prüfen. pi 1.5 spricht MCP (`pi mcp`), für den MVP reicht das.
6. Erster Umfang des Microsoft-Satzes: Mail, Kalender, Teams, SharePoint/OneDrive, Planner?
7. Gemeinsames UI-Crate: aus den bestehenden Apps herauslösen, bevor der Client entsteht?

## App-Katalog, Sprache und Paketfreigabe

Der Server liefert validierte App-Beschreibungen an zugeordnete Gerätegruppen.
Die Datei im Datenverzeichnis ermöglicht die Pflege mit der vorhandenen
Deployment-Infrastruktur. Installation und Ersatz bleiben lokale Entscheidungen.
Dafür gibt es keine erzwungene Deinstallation und keine automatische Aktualisierung.

Die Verwaltung speichert die Sprache im Browser unter `quiver-lang`. Deutsch
bleibt der Standard. Nur feste Texte werden übersetzt. So bleiben eingegebene
Namen und Protokolldaten erhalten, Meldungen des Servers können aber weiterhin
in einer anderen Sprache erscheinen.

Windows-Builds signieren mit einem optionalen Authenticode-Zertifikat die EXE
und das MSI. Die Pflicht zur Signatur lässt sich für Releases einschalten.
Sie verhindert dann eine Veröffentlichung bei fehlender Konfiguration.
Dafür sind ein gültiges Zertifikat und ein erreichbarer Zeitstempeldienst nötig.
