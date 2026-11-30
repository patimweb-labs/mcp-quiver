# Rollen

**English:** [roles.md](roles.md)

Drei Rollen, eine Tabelle: Root (Notzugang, genau einer), Admin und
Mitarbeiter. Was jemand darf, hängt an **Rechten**, nicht am Namen der Rolle.
Serverseitig gilt die höchste Rolle – je Benutzer oder über eine Entra-Gruppe –,
bei jeder Anfrage frisch gelesen; ein Entzug wirkt sofort, auch mitten in der
Sitzung.

| Recht | Root | Admin | Mitarbeiter |
| --- | :-: | :-: | :-: |
| eigenes Profil, eigene Gruppen, eigene Tools (Titel, Beschreibung) | – | ja | ja |
| eigene Geräte sehen, umbenennen, abmelden | – | ja | ja |
| Bibliothek, Sätze, Gruppen, alle Geräte | ja | ja | nein |
| Benutzer sehen, sperren, prüfen, löschen | ja | ja | nein |
| Rollen vergeben und entziehen | ja | ja | nein |
| Prüfspur | ja | ja | nein |

Mitarbeiter sehen in der Verwaltung nur *Übersicht* (Profil, Gruppen, Tools)
und *Meine Geräte*; jede andere Adresse zeigt „kein Zugriff“. Sie sehen nie
Befehle, Umgebung, Werte oder Vorgaben der Einträge und nie andere Benutzer,
Geräte oder Gruppen. Der Kopf zeigt die Rolle und, wenn sie über eine Gruppe
kommt, ihre Herkunft („Admin über Gruppe Betrieb“).

## Gruppen

Gruppen entscheiden, wer welchen Satz bekommt — lokal oder über Microsoft
Entra ID. Eine Gruppe lässt sich auch von Hand zuordnen, von beiden Seiten —
beim Benutzer unter *Gruppen* oder bei der Gruppe unter *Mitglieder*. Woher
eine Zugehörigkeit kommt, ist sichtbar; was aus Entra kommt, ändert man nur
dort.

| Gruppen eines Benutzers | Mitglieder einer Gruppe |
| --- | --- |
| ![Gruppen eines Benutzers: eine aus Entra, eine von Hand, die Auswahlliste liegt über dem Dialog](bilder/admin-dark-benutzer-gruppen.png) | ![Mitglieder einer Gruppe, die Auswahlliste liegt über dem Dialog](bilder/admin-dark-gruppen-mitglieder.png) |
