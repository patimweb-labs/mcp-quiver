# CI-Zeiten

Wie lange die Läufe dauern, wo die Zeit hingeht und was dagegen getan wurde.
Die Zahlen sind gemessen, nicht geschätzt; die Spalte „erwartet“ ist eine
Schätzung und als solche gekennzeichnet.

## Wie gemessen

```bash
gh run list --limit 60 --json databaseId,name,event,conclusion,headBranch,createdAt
gh run view <id> --json jobs     # start/end je Job und Schritt
```

Gezählt wurden die letzten zehn Läufe vom 2026-12-02 (Ausgangsstand `924107e`):
sieben `Prüfen`, vier `Release` (davon ein echter Release-Lauf), vier `Abbild`.
Der Lauf eines Pull Requests ist nicht zu verwechseln mit dem Lauf auf `main`:
nach jedem Merge läuft dieselbe Matrix für **denselben Baum** ein zweites Mal.

## Vorher

### Prüfen (Pull Request und `main`)

| Lauf | Ereignis | gesamt | rust Windows | rust macOS | rust Linux | admin | lieferkette |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 46894005418 | PR | **1328 s** | 628 s | 409 s (918 s Warteschlange) | 325 s | 238 s | 68 s |
| 46880901005 | PR | **1275 s** | 1269 s | 821 s | 483 s | 144 s | 58 s |
| 46852309662 | PR | **795 s** | 667 s | 790 s | 339 s | 135 s | 49 s |
| 46884555777 | Push `main` | **1280 s** | 1274 s | 777 s | 491 s | 132 s | 56 s |
| 46884658503 | Push `main` | **1238 s** | 1233 s | 841 s (306 s Warteschlange) | 500 s | 156 s | 54 s |
| 46854569414 | Push `main` | **637 s** | 632 s | 376 s | 353 s | 145 s | 60 s |
| 46898145110 | Push `main` | **597 s** | 593 s | 475 s | 342 s | 148 s | 50 s |

Median **1240 s (≈ 21 min)**; der Lauf ist fertig, wenn **Windows** fertig ist.

### Release

| Lauf | Ereignis | gesamt | teuerster Job |
| --- | --- | --- | --- |
| 46884658533 | Push `main`, echter Release | **1309 s** | `Paket macos-arm64` 311 s — aber erst nach **958 s Warteschlange**; `macos-x86_64` 444 s, `windows-x86_64` 291 s, Linux je ~155 s, Veröffentlichen 26 s |
| 46894005247 | PR | **810 s** | `macos-arm64` 187 s nach 622 s Warteschlange |
| 46880900868 | PR | **508 s** | `macos-x86_64` 359 s |
| 46852309709 | PR | **519 s** | `macos-x86_64` 496 s |

### Abbild

| Lauf | gesamt | Bauen je Architektur |
| --- | --- | --- |
| 46884658675 | 477 s | 195 s / 188 s (249 s Warteschlange) |
| 46888454866 | 253 s | 211 s / 184 s |
| 46854569622 | 242 s | 214 s / 189 s |

### Die drei Zeitfresser

1. **`cargo test --workspace` auf drei Plattformen.** 254–767 s je Plattform,
   in Summe rund 1100–1500 s Läuferzeit pro Lauf; Windows ist fast immer der
   längste Job und damit der Takt des ganzen Laufs.
2. **Warteschlange auf den macOS-Läufern.** 0–958 s, bevor der erste Schritt
   beginnt — in einem von sieben Läufen 918 s. Das ist keine Rechenzeit, sondern
   Warten; es verschiebt den ganzen Lauf.
3. **Derselbe Baum wird dreimal gebaut** (Pull Request, `main`, Release) und
   **jeder Lauf lädt seinen Cache wieder hoch** (`Post Run Swatinem/rust-cache`:
   43–221 s auf Windows, 25–97 s auf macOS).

Dazu die Ausfälle: in 2 von 10 Läufen endete ein macOS-Job nach **902 s
„cancelled“ ohne einen einzigen Schritt** (Läufermangel, kein Fehler im Baum).
Beim Release-Lauf 46614885246 hieß das: keine Pakete, kein Release.
Und die Läufe der Release-Pull-Requests stehen fast immer auf
`action_required` (46898212961, 46854629094, 46850695112) — GitHub startet
Workflows für Pull Requests, die der Bot mit `GITHUB_TOKEN` anlegt, nicht.
Bauen kann dort also nichts.

## Was geändert wurde

| Änderung | Wo | Erwartete Wirkung |
| --- | --- | --- |
| `umfang`: Doku-Änderungen starten keine Matrix | `pruefen.yml` | Doku-PR statt ~21 min: **~30 s**. Die Jobs laufen und enden grün, es fehlt also kein Pflicht-Check. |
| `concurrency` mit `cancel-in-progress` für Pull Requests | `pruefen.yml`, `release.yml` | Ein neuer Stand bricht den alten ab. Spart einen ganzen Lauf, wenn schnell nachgeschoben wird — und damit auch macOS-Warteschlange für alle anderen. |
| `cargo nextest` statt `cargo test`, Doktortests getrennt | `pruefen.yml` | Auf diesem Rechner (Apple Silicon, warmer Baum, dieselben 999 Tests): `cargo test --workspace` **132 s**, `cargo nextest run --workspace` **77,7 s** — Faktor 1,7. Die Läufer sind langsamer als dieser Rechner; auf den gemessenen 254–767 s je Plattform gerechnet heißt das rund **30–40 % weniger Testzeit**, am meisten auf Windows (dem Takt des Laufs). |
| `save-if: main` beim Rust-Cache | `pruefen.yml` | Kein Cache-Upload mehr auf Pull Requests: **40–220 s** weniger am Laufende, und der 10-GB-Vorrat wird nicht von Zweigen überschrieben. |
| Rust-Cache für `cargo build -p quiver-server` in `admin` | `pruefen.yml` | 57–76 s Bauzeit, davon künftig ein Teil aus dem Vorrat. |
| Vorrat: Release übernimmt fertige Pakete desselben Baums | `release.yml` (neu: `vorrat`) | Ein zweiter Anlauf (nach Läufermangel) baut nur, was fehlt: **bis zu ~700 s** weniger, statt fünf Plattformen neu. |
| `overwrite: true` beim Artefakt-Upload | `release.yml` | Ein zweiter Anlauf scheitert nicht mehr am gleichen Artefaktnamen. |
| `Wiederholen`: Lauf ohne einen Schritt einmal neu starten | `wiederholen.yml` (neu) | Die 902-s-Ausfälle heilen ohne Handarbeit (Ausnahme: Release aus einem Push auf `main`, siehe unten). |
| `windows-autostart`: Rauchtest des Autostarts auf dem Läufer | `pruefen.yml` (neu), `verteilung/windows/rauchtest.ps1` (neu) | Prüft, was nur Windows zeigt: `--background` läuft ohne Fenster, ein zweiter Start zeigt es, der Run-Wert und `StartupApproved` stehen, wie Windows sie liest. Kostet einen zusätzlichen `windows-latest`-Läufer, der **Release** baut (eigener Cache-Schlüssel, weil die Matrix `dev` baut) und danach gut 40 s prüft. Er läuft nur bei Rust-relevanten Änderungen. |
| Software-OpenGL für `windows-autostart` | `pruefen.yml` | Der Läufer hat keine Grafikkarte (nur GDI, OpenGL 1.1), eframe braucht 2.0. Mesa 26.3.1 liegt deshalb vor dem Rauchtest neben `quiver.exe`: 66 MB aus `pal1000/mesa-dist-win`, SHA-256-geprüft, entpackt werden zwei DLLs. Kostet wenige Sekunden je Lauf und spart den Job ganz — ohne sie bricht er nach 10 s mit Exitcode 1 ab. |

## Nachher (erwartet)

| Fall | vorher | erwartet |
| --- | --- | --- |
| Doku-Pull-Request | ~1240 s | **~30 s** |
| Code-Pull-Request | ~1240 s | **~800–1000 s** (Windows bleibt der Takt; nextest und der gesparte Cache-Upload wirken dort am meisten) |
| Push auf `main` mit Code | ~1240 s | **~800–1000 s** |
| Release, zweiter Anlauf nach Läufermangel | 1309 s (und ohne Release) | **~300–500 s** (nur fehlende Pakete werden gebaut) |
| Release, erster Anlauf | 1309 s | unverändert — auf demselben Baum liegt noch nichts |
| Abbild | 240–480 s | unverändert |

Die Warteschlange auf macOS lässt sich von hier aus nicht verkürzen; sie
verschwindet nur, wenn weniger macOS-Jobs angefragt werden (Doku-Filter,
Abbruch des alten PR-Laufs) — beides ist oben drin.

## Bewusst nicht gemacht

* **`main` erbt die Prüfung des Pull Requests nicht.** Der Push auf `main` baut
  und testet denselben Baum noch einmal (~21 min). Das wäre der nächste große
  Schritt, ändert aber die Zusage „auf `main` läuft alles noch einmal“ und
  braucht einen eigenen Beschluss.
* **Die Release-Pull-Requests bauen weiterhin nichts.** GitHub startet
  Workflows für Pull Requests, die mit `GITHUB_TOKEN` angelegt wurden, nicht;
  daran ändert kein Workflow etwas. Ein eigener Token (PAT oder GitHub-App)
  wäre ein neues Geheimnis — nicht in diesem Auftrag.
* **Kein automatischer Neuversuch für einen Release-Lauf aus einem Push auf
  `main`.** Dort legt release-please den Tag im **ersten** Anlauf an; im
  zweiten meldet die Aktion `release_created=false`, der Lauf würde bauen, aber
  nichts veröffentlichen. Dann von Hand neu starten — die Pakete des ersten
  Anlaufs werden dabei übernommen. `wiederholen.yml` sagt das im Protokoll.
* **`sccache`.** Nicht eingebaut: es hilft nur über Läufer hinweg, wenn die
  Übersetzungseinheiten gleich bleiben, und kostet einen Dienst im Lauf.
  `Swatinem/rust-cache` deckt den Fall ab.
* **Kein Cache für den Docker-Bau** (`abbild.yml`): die Layer sind bei jeder
  Änderung an `Cargo.lock` neu, und der Cache würde denselben 10-GB-Vorrat
  belegen wie der Rust-Cache. Das Abbild bleibt unverändert.
* **Kein `paths`-Filter am Workflow selbst.** Dann fehlten bei einem
  Doku-Pull-Request sämtliche Checks; taucht später ein Branch-Schutz mit
  Pflicht-Checks auf, wäre der Pull Request blockiert. Deshalb prüft `umfang`
  und die Jobs bleiben grün stehen.
  Geprüft am 2026-12-02 (nur lesend): `branches/main/protection` antwortet mit
  404, `rulesets` ist leer — es gibt heute **keine** Pflicht-Checks. Die
  grünen Plätze sind die Versicherung für den Tag, an dem welche dazukommen.
* **`wiederholen.yml` greift erst nach dem Merge.** `workflow_run` wird nur für
  Workflows ausgelöst, die auf dem Standardzweig liegen; vorher tut der
  Wächter nichts (er kann es auch nicht, siehe oben).

## Risiken

* **`umfang` kann irren.** Ein Pfad, der einen Bereich auslöst, fehlt im Muster
  → dieser Bereich wird nicht geprüft. Deshalb ist der Ausgangspunkt „alles
  prüfen“: nur wenn der Vergleich gelingt **und** kein Muster passt, wird
  gespart. Läuft `umfang` selbst nicht, scheitern die anderen Jobs
  ausdrücklich (`Umfang bekannt?`) und enden nicht still grün.
* **Übernommene Pakete tragen den Herkunftsnachweis dieses Laufs.** Sie kommen
  aus einem Lauf auf **demselben Baum** (gleicher Quellstand), aber ein anderer
  Lauf hat sie übersetzt. Der Release-Text nennt den Lauf, aus dem sie stammen;
  `SHA256SUMS` und `gh attestation verify` beziehen sich wie bisher auf genau
  die veröffentlichten Dateien.
* **Signatur:** ein Lauf, der signiert, übernimmt keine macOS-Pakete aus einem
  Pull-Request-Lauf (dort wird bewusst unsigniert gebaut). Die Prüfung steht in
  `vorrat`.
* **`wiederholen.yml` greift nur bei `failure` und nur im ersten Anlauf.** Ein
  von Hand abgebrochener Lauf bleibt abgebrochen; ein roter Test hat Schritte
  und wird nie wiederholt.
* **`nextest` ist ein zusätzliches Werkzeug** (`taiki-e/install-action`, per
  Commit-SHA gepinnt, `nextest@0.9.152` fest). Es läuft hier sauber durch (999
  Tests); die Tests, die einen Root-Benutzer brauchen, serialisieren sich
  selbst über einen Mutex, das trägt auch mit `nextest`.

## Wie man die Wiederverwendung prüft

Im nächsten Release (oder bei einem „Run workflow“ auf einem Tag):

1. Im Lauf steht beim Job `Paket <name>` der Schritt **Vorrat prüfen** mit
   `»paket-…« liegt in Lauf <id> und wird übernommen.` — oder eben
   `… dieses Paket wird gebaut.`
2. Der Job `Früheren Bau suchen` schreibt
   `::notice::Lauf <id> hat denselben Baum gebaut (n Paket-Artefakte)`.
   Passt nichts, steht dort `Kein früherer Lauf auf diesem Baum …`.
3. Der Release-Text hat dann den Abschnitt **Gebaut** mit dem Link auf den Lauf,
   aus dem die Pakete stammen. Fehlt der Abschnitt, wurde alles neu gebaut.
4. Gegenprobe am Baum:
   ```bash
   git rev-parse HEAD^{tree}                     # Merge-Commit des Release-PR
   git rev-parse <kopf-des-release-pr>^{tree}    # muss derselbe Hash sein
   ```
   Gleicher Hash = die Pakete des einen Laufs sind die des anderen.
