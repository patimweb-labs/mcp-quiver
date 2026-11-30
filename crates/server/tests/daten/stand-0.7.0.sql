-- Der Bestand einer Installation aus 0.7.0: deutsche JSON-Namen in den
-- Tabellen `eintraege`, `saetze`, `gruppen` und `geraete`.
--
-- Die Tabellen selbst legt der Server beim Start an (die SQL-Form ändert sich
-- in diesem Schritt nicht); diese Datei füllt sie mit dem, was 0.7.0
-- geschrieben hat. Der Platzhalter `__TOKEN_HASH__` wird im Test ersetzt.
INSERT INTO eintraege (id, json) VALUES
('wetter', '{
  "id": "wetter",
  "version": "1.0.0",
  "titel": "Wetterdienst",
  "beschreibung": "Wetterdaten über MCP",
  "herkunft": "eigen",
  "laufzeit": {
    "art": "stdio",
    "befehl": "npx",
    "argumente": ["-y", "wetter@1.0.0"],
    "umgebung": {"WETTER_MODUS": "${MODUS}"}
  },
  "felder": [
    {"name": "PFAD", "beschreibung": "Ordner", "quelle": "server", "pflicht": true},
    {"name": "SCHREIBEN", "beschreibung": "Schreiben?", "quelle": "client",
     "pflicht": false, "standard": "an", "art": "schalter"},
    {"name": "MODUS", "beschreibung": "Betriebsart", "quelle": "client",
     "pflicht": false, "standard": "schnell",
     "art": {"auswahl": {"optionen": [{"wert": "schnell", "anzeige": "Schnell"}]}}},
    {"name": "TOKEN", "beschreibung": "Zugang", "quelle": "geheim", "pflicht": true}
  ],
  "aktiv": true,
  "anmeldung": {"anmelden": ["anmelden"], "status": ["status"], "abmelden": ["abmelden"]},
  "einrichtung": {"einrichten": ["einrichten"]},
  "mehrfach": {
    "titel": "Verbindungen",
    "einzahl": "Verbindung",
    "felder": [{"name": "host", "beschreibung": "Rechner", "quelle": "geheim", "pflicht": true}]
  }
}'),
('docs', '{
  "id": "docs",
  "version": "2.0.0",
  "titel": "Wiki",
  "beschreibung": "Dokumente",
  "herkunft": "fremd",
  "laufzeit": {"art": "remote", "url": "https://example.test/mcp",
               "kopfzeilen": {"Authorization": "${Authorization}"}},
  "felder": [{"name": "Authorization", "beschreibung": "Token",
              "quelle": "geheim", "pflicht": true}],
  "aktiv": true
}');

INSERT INTO saetze (id, json) VALUES
('basis', '{
  "id": "basis",
  "titel": "Grundausstattung",
  "prioritaet": 10,
  "eintraege": [
    {"eintrag": "wetter", "werte": {"PFAD": "/srv/wetter", "SCHREIBEN": "an"},
     "fest": ["PFAD"]},
    {"eintrag": "docs", "werte": {}}
  ]
}');

INSERT INTO gruppen (id, json) VALUES
('team', '{
  "id": "team",
  "titel": "Team Betrieb",
  "saetze": ["basis"],
  "entra": ["00000000-0000-0000-0000-000000000001"],
  "rolle": "benutzer"
}');

INSERT INTO geraete (id, json, token_hash, oid, tid, manuell_json, token_erstellt, token_zuletzt)
VALUES ('altgeraet', '{
  "id": "altgeraet",
  "name": "Rechner aus 0.7.0",
  "gruppen": ["team"],
  "gesperrt": false
}', '__TOKEN_HASH__', NULL, NULL, '["team"]', '__JETZT__', '__JETZT__');
