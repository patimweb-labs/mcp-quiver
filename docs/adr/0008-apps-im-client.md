# 0008 – Quiver-Apps laufen im Client, als eigene Fenster

Stand: 2026-12-13 · gilt für mcp-quiver (Client, `crates/app`) · Spike auf dem
Branch `spike/a2ui-mail`

## Kontext

Agenten sollen für Nutzer kleine Programme bauen können – eine Mail-Ansicht,
eine Auswertung aus SAP, ein Formular –, die **nur** über Quiver an Daten
kommen. Nicht jeder Nutzer hat Rust, Node oder Python; ein Agent soll also kein
Programm erzeugen, sondern eine Beschreibung.

Der erste Versuch war ein eigenes Programm `quiver-app` mit Token in einer
Datei im Ordner der App. Das hatte zwei Haken: der Nutzer musste von Hand einen
Agenten koppeln und das Token hinterlegen, und ein Token lag auf der Platte.

## Entscheidung

1. **Eine App ist eine JSON-Datei**: eine A2UI-Oberfläche (1.0), eine
   Freigabeliste von Tools (`read`/`act`) und Abläufe. Kein Code. Agenten lesen
   Format und Gestaltungsregeln aus `crates/app/ANLEITUNG.md` und dem Katalog.
2. **Der Client startet, die App zeichnet.** `crates/app` ist eine Bibliothek
   (Renderer mit den Quiver-Bausteinen, Laufzeit der Abläufe, Ablage), die
   `crates/fenster` einbindet. Jede offene App ist ein **eigener Prozess**
   (`quiver --app-fenster <id>`): nur so hat sie unter Linux, Windows und
   macOS gleichermaßen ein eigenes Symbol in Taskleiste und Dock (`app_id`
   unter Wayland/X11, AppUserModelID unter Windows, eigener Prozess mit
   Laufzeit-Icon unter macOS) und ihr eigenes Strg/Cmd+Q. Ein Fenster im
   Prozess des Clients hinge unter Windows am Quiver-Symbol und verschwände
   unter macOS mit dem weggelegten Client aus Dock und Cmd+Tab.
3. **Die Anmeldung übernimmt der Client.** Beim Öffnen holt das Fenster beim
   Kern ein frisches Token für den Agenten „App · <Name>“
   (`Kern::app_zugang`). Der Hash bleibt nur im Arbeitsspeicher. Die App-ID
   trennt auch gleichnamige Apps. Der Endpunkt prüft die vollständigen
   Tool-Namen beim Auflisten und Aufrufen.
   Der Prozess der App bekommt Adresse und Token über **stdin** – nicht als
   Argument und nicht in der Umgebung, die andere Prozesse lesen können. Die
   App ruft Tools über den normalen MCP-Endpunkt auf – mit Herkunftsprüfung,
   Protokoll und Fristen.
4. **Start von außen**: `quiver --app <id>` bittet die laufende Instanz
   (Zeile `app <id>` am Instanz-Port, Kennung nur `a–z 0–9 -`) oder startet
   quiver weggelegt; der Client startet dann den Prozess der App. Der
   Instanz-Port gibt nie ein Token heraus. Verknüpfungen: Linux `.desktop`,
   Windows `.lnk` im Startmenü (mit `.ico` und AppUserModelID), macOS `.app`
   in `~/Applications/Quiver Apps` (mit `.icns`).
5. **Verwaltung** auf der Seite „Apps“: hinzufügen (Datei), öffnen, ins
   Startmenü, Ordner, entfernen.

## Preis

- Nach jedem Neustart muss der Client einen neuen App-Zugang erzeugen.
  Entfernen oder Ersetzen einer App entzieht dem alten Prozess den Zugang.
- `crates/fenster` hängt an `crates/app` und damit an einem zweiten
  MCP-Client (rmcp, über HTTP zum eigenen Endpunkt). Dafür bleibt der Weg der
  Aufrufe derselbe wie bei jedem Agenten.
- Je offener App ein Prozess (eigenes Fenster, eigener GPU-Kontext).
- Windows und macOS sind gegen die APIs gebaut, aber noch nicht auf Geräten
  ausprobiert.
- Die Admin-Oberfläche zeichnet keine Apps; das Gebot „gleiches Aussehen“
  betrifft hier nur den Client.

## Abgelehnt

- **Electron oder eine Webview je App**: groß, JavaScript, fremdes Aussehen.
- **Generierter Code je App** (Python, Rust): braucht Werkzeuge beim Nutzer und
  wäre fremder Code, den man nicht weitergeben möchte.
- **Token-Datei je App**: unnötig, seit der Client selbst öffnet.
