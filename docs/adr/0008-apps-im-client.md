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
2. **Der Client zeichnet und führt aus.** `crates/app` ist eine Bibliothek
   (Renderer mit den Quiver-Bausteinen, Laufzeit der Abläufe, Ablage), die
   `crates/fenster` einbindet. Jede offene App ist ein egui-Viewport mit
   eigenem Titel, Icon und `app_id` – für das System ein eigenes Programm.
3. **Die Anmeldung übernimmt der Client.** Beim Öffnen holt das Fenster beim
   Kern ein frisches Token für den Agenten „App · <Name>“
   (`Kern::app_zugang`); gespeichert wird wie bei jedem Agenten nur der Hash,
   das Token lebt im Speicher. Die App ruft Tools über den normalen
   MCP-Endpunkt auf – mit Herkunftsprüfung, Protokoll und Fristen.
4. **Start von außen**: `quiver --app <id>` öffnet die App in der laufenden
   Instanz (Zeile `app <id>` am Instanz-Port, Kennung nur `a–z 0–9 -`) oder
   startet quiver weggelegt und öffnet sie. Der Startmenü-Eintrag zeigt dorthin.
5. **Verwaltung** auf der Seite „Apps“: hinzufügen (Datei), öffnen, ins
   Startmenü, Ordner, entfernen.

## Preis

- Ein App-Agent sieht alle Tools des Nutzers; an die Freigabeliste hält sich
  nur die Laufzeit. Der Endpunkt sollte die Liste je Agent prüfen (offen).
- `crates/fenster` hängt an `crates/app` und damit an einem zweiten
  MCP-Client (rmcp, über HTTP zum eigenen Endpunkt). Dafür bleibt der Weg der
  Aufrufe derselbe wie bei jedem Agenten.
- Startmenü nur unter Linux; Windows (`.lnk`) und macOS (`.app`) folgen.
- Die Admin-Oberfläche zeichnet keine Apps; das Gebot „gleiches Aussehen“
  betrifft hier nur den Client.

## Abgelehnt

- **Electron oder eine Webview je App**: groß, JavaScript, fremdes Aussehen.
- **Generierter Code je App** (Python, Rust): braucht Werkzeuge beim Nutzer und
  wäre fremder Code, den man nicht weitergeben möchte.
- **Token-Datei je App**: unnötig, seit der Client selbst öffnet.
