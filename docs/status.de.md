# Stand

**English:** [status.md](status.md)

Was heute läuft und was noch nicht. Die vollständige, laufend gepflegte Liste
bekannter Lücken und bewusster Cheats steht in [offen.md](offen.md).

## Läuft und ist geprüft

- **Server, Verwaltung und Client Ende zu Ende** — Ersteinrichtung, Anmeldung,
  Bibliothek, Sätze, Gruppen, Geräteabgleich, der MCP-Endpunkt, stdio- und
  entfernte Tools, Schalter je Gerät, Export/Import, Protokoll.
- **Entra ID optional** — Zertifikat oder Geheimnis, Gruppen aus dem Token,
  stündliches Auffrischen, Zertifikatswechsel ohne Ausfall. Ohne Entra ist der
  Weg über Einmal-Codes vollständig nutzbar.
- **Tresor-Schlüssel im Schlüsselspeicher des Systems** auf macOS, Windows und
  Linux, mit automatischem Umzug älterer Tresore.
- **Ein Testlauf über den ganzen Arbeitsbereich** (`cargo test --workspace`)
  auf macOS, Windows und Linux in der CI, dazu Browser-Prüfungen gegen den
  echten Server und Oberflächentests, die jede Seite in drei Größen und beiden
  Bild-Farbschemata zeichnen.
- **Pakete für macOS, Windows und Linux** aus denselben Skripten, die die CI
  ausführt; `SHA256SUMS` und Herkunftsnachweise je Release.
- **Ein Container, der geprüft wird**: keine Shell, nicht beschreibbar, keine
  Rechte, und ein Skript, das ihn genau so startet.

## Noch nicht da

- **Die Linux-Pakete haben keinen Feldtest.** `.deb`, `.rpm` und AppImage
  werden in der CI gebaut und geprüft, liefen aber noch auf keinem echten
  Arbeitsplatz.
- **Kein Flatpak, keine Mobil-Apps, keine WASM-Laufzeit.** Das Datenmodell hält
  Platz für WASM; umgesetzt ist es nicht.
- **Agentenrechte gelten je Eintrag.** Einzelne Funktionen eines Eintrags lassen
  sich nur bei vom Client gestarteten Apps getrennt freigeben.
- **Kein Export des Protokolls** — die JSONL-Dateien lassen sich von Hand lesen.
- **Manche Agenten-Schnipsel sind ungeprüft.** Die Texte für OpenCode, GitHub
  Copilot und die Header-Form von Hermes stammen aus deren Dokumentation, nicht
  aus einem Lauf gegen die CLI; pi, Claude Code und die Sitzungsform von Hermes
  sind geprüft.
- **Servermeldungen bleiben in der Originalsprache.** Die Texte der Verwaltung
  lassen sich auf Deutsch und Englisch umstellen.

## Entscheidungen, keine Lücken

- **Keine zentrale Ausführung.** Der Server führt nie ein Tool aus
  ([SPEC.md](../SPEC.md) §2).
- **Paketsignaturen.** Je nach Signatur können Gatekeeper und SmartScreen warnen. Details unter
  [release.de.md](release.de.md#was-unsigniert-bedeutet).
- **Die Tools sind ein eigenes Projekt**
  ([quiver-tools](https://github.com/patimweb-labs/quiver-tools)); dieses
  Repository liefert Server, Client, Verwaltung und das Bibliotheksformat.
