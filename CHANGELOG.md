# Changelog

Alle nennenswerten Änderungen an mcp-quiver. Das Format folgt
[Keep a Changelog](https://keepachangelog.com/de/1.1.0/), die Versionen
[Semantic Versioning](https://semver.org/lang/de/).

Pflegt `release-please` aus den Conventional Commits; von Hand kommt nur der
Eintrag zur ersten Version hierher. Der Tag ist `v<Version>` und muss zur
Version in `[workspace.package]` passen.

## [0.21.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.20.0...v0.21.0) (2027-01-02)


### Neu

* Umzug auf WyrmForge anbieten ([#116](https://github.com/patimweb-labs/mcp-quiver/issues/116)) ([1456a0f](https://github.com/patimweb-labs/mcp-quiver/commit/1456a0f259eca11503c024883962be15bd491870))


### Behoben

* Desktop-Updates vor dem Neustart per Klick bestätigen lassen ([#114](https://github.com/patimweb-labs/mcp-quiver/issues/114)) ([7f7241b](https://github.com/patimweb-labs/mcp-quiver/commit/7f7241bf5cd0108816ad19b5e14abd57d40838d4))

## [0.20.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.19.0...v0.20.0) (2026-12-22)


### Neu

* Quiver-Apps verteilen, Verwaltung übersetzen und Windows-Pakete signieren ([#112](https://github.com/patimweb-labs/mcp-quiver/issues/112)) ([39a8336](https://github.com/patimweb-labs/mcp-quiver/commit/39a8336c324b30bb6f18b26ebb1292cc4529eb1d))

## [0.19.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.18.2...v0.19.0) (2026-12-21)


### Neu

* **app:** Quiver-Apps an schmale Fenster anpassen und Leerzustände ergänzen ([#110](https://github.com/patimweb-labs/mcp-quiver/issues/110)) ([3e7ed7c](https://github.com/patimweb-labs/mcp-quiver/commit/3e7ed7c4da305a9b906889e6131c307007d64d9b))

## [0.18.2](https://github.com/patimweb-labs/mcp-quiver/compare/v0.18.1...v0.18.2) (2026-12-15)


### Behoben

* **client:** quiver__app_pruefen schickt ein gültiges Eingabeschema ([#108](https://github.com/patimweb-labs/mcp-quiver/issues/108)) ([9afc3af](https://github.com/patimweb-labs/mcp-quiver/commit/9afc3af4ee4ea3f09420c311b730f455e143316a))

## [0.18.1](https://github.com/patimweb-labs/mcp-quiver/compare/v0.18.0...v0.18.1) (2026-12-15)


### Behoben

* **client:** ein schiefgegangener Deploy löscht keine Tools mehr ([#106](https://github.com/patimweb-labs/mcp-quiver/issues/106)) ([800901e](https://github.com/patimweb-labs/mcp-quiver/commit/800901eae9df1a2ffcd794eac7e6594dbb930ab2))

## [0.18.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.17.4...v0.18.0) (2026-12-14)


### Neu

* Update mit Passwort, Version im Fenster, Kreuz im Toast ([#104](https://github.com/patimweb-labs/mcp-quiver/issues/104)) ([a390f77](https://github.com/patimweb-labs/mcp-quiver/commit/a390f777bb57f4062cd81e71d19aea7642209c2a))

## [0.17.4](https://github.com/patimweb-labs/mcp-quiver/compare/v0.17.3...v0.17.4) (2026-12-13)


### Behoben

* x-Bit im Datenordner erhalten ([#97](https://github.com/patimweb-labs/mcp-quiver/issues/97)), Strg+Q beendet und erstes Schließen erklärt den Tray ([#96](https://github.com/patimweb-labs/mcp-quiver/issues/96)) ([#98](https://github.com/patimweb-labs/mcp-quiver/issues/98)) ([4890893](https://github.com/patimweb-labs/mcp-quiver/commit/489089389e15a7689b6b934bfd137379a9b61bcb))

## [0.17.3](https://github.com/patimweb-labs/mcp-quiver/compare/v0.17.2...v0.17.3) (2026-12-13)


### Behoben

* **client:** Werkzeuge erben DISPLAY, WAYLAND_DISPLAY und XAUTHORITY ([#99](https://github.com/patimweb-labs/mcp-quiver/issues/99)) ([1e10a3f](https://github.com/patimweb-labs/mcp-quiver/commit/1e10a3f4e27e2a284219d06d2726c6b2df59a45c))

## [0.17.2](https://github.com/patimweb-labs/mcp-quiver/compare/v0.17.1...v0.17.2) (2026-12-12)


### Behoben

* **client:** Schlüsselspeicher unter Linux außerhalb des Tokio-Laufs öffnen ([#94](https://github.com/patimweb-labs/mcp-quiver/issues/94)) ([fec54ec](https://github.com/patimweb-labs/mcp-quiver/commit/fec54ecc5a8d5efc0598790f270da4116bfd0715)), closes [#93](https://github.com/patimweb-labs/mcp-quiver/issues/93)

## [0.17.1](https://github.com/patimweb-labs/mcp-quiver/compare/v0.17.0...v0.17.1) (2026-12-11)


### Behoben

* **client:** resultType in weitergereichten Tool-Antworten setzen ([#91](https://github.com/patimweb-labs/mcp-quiver/issues/91)) ([684663b](https://github.com/patimweb-labs/mcp-quiver/commit/684663b9e04072c46211a4c9952ad67349895e6e))

## [0.17.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.16.0...v0.17.0) (2026-12-11)


### Neu

* **client:** Bündel unter /Applications durch Tausch von Contents aktualisieren ([#89](https://github.com/patimweb-labs/mcp-quiver/issues/89)) ([151ae5d](https://github.com/patimweb-labs/mcp-quiver/commit/151ae5d4396bcd6fa235e19413d775c111639923))

## [0.16.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.15.6...v0.16.0) (2026-12-11)


### Neu

* **client:** Update ohne Knopf einspielen ([#86](https://github.com/patimweb-labs/mcp-quiver/issues/86)) ([b165418](https://github.com/patimweb-labs/mcp-quiver/commit/b165418f45ed743062dea296757a98dc8b58c00e))


### Bau und Pakete

* Werkzeug-Programme nicht mehr im Abbild ([#87](https://github.com/patimweb-labs/mcp-quiver/issues/87)) ([a2e165c](https://github.com/patimweb-labs/mcp-quiver/commit/a2e165ce411a5938e443b80f0a9a8779fbe3b1fa))

## [0.15.6](https://github.com/patimweb-labs/mcp-quiver/compare/v0.15.5...v0.15.6) (2026-12-10)


### Behoben

* Autostart unter Windows legt den Run-Schlüssel an, wenn er fehlt ([22f805d](https://github.com/patimweb-labs/mcp-quiver/commit/22f805deae7134e83e06c2a13b59e1e57ea1d072))
* Autostart unter Windows legt den Run-Schlüssel an, wenn er fehlt ([e6fdec9](https://github.com/patimweb-labs/mcp-quiver/commit/e6fdec94fbae0da952e66babebae67eed13534f6))

## [0.15.5](https://github.com/patimweb-labs/mcp-quiver/compare/v0.15.4...v0.15.5) (2026-12-10)


### Behoben

* ship quiver-tools 0.12.1 ([6d26146](https://github.com/patimweb-labs/mcp-quiver/commit/6d26146db550db56ddb3dd4a66497470867075f5))
* ship quiver-tools 0.12.1 (http-Hinweis im Verbindungstest) ([42a283d](https://github.com/patimweb-labs/mcp-quiver/commit/42a283d9bc8148dc0547ee17638e2a352d688bea))

## [0.15.4](https://github.com/patimweb-labs/mcp-quiver/compare/v0.15.3...v0.15.4) (2026-12-10)


### Behoben

* ship quiver-tools 0.12.0 (Dynamics 365) ([7e7341a](https://github.com/patimweb-labs/mcp-quiver/commit/7e7341a8a59efdb5695a8d6b0cccd5b8a9ba0b2a))
* ship quiver-tools 0.12.0 (Dynamics 365) ([6ca5ea6](https://github.com/patimweb-labs/mcp-quiver/commit/6ca5ea6b1bc9402e52292a06a76d40f647ceb77e))

## [0.15.3](https://github.com/patimweb-labs/mcp-quiver/compare/v0.15.2...v0.15.3) (2026-12-08)


### Behoben

* keep admin-set field defaults when syncing entries ([8c41a3f](https://github.com/patimweb-labs/mcp-quiver/commit/8c41a3fad1d70fb2d52ecfa6c18e5031b20ddb98))
* keep admin-set field defaults when syncing entries ([38473b1](https://github.com/patimweb-labs/mcp-quiver/commit/38473b12fbe6b3b02b6db99d14dd5b82077cb997))

## [0.15.2](https://github.com/patimweb-labs/mcp-quiver/compare/v0.15.1...v0.15.2) (2026-12-08)


### Behoben

* ship quiver-tools 0.11.0 (ABAP package C) ([6613c87](https://github.com/patimweb-labs/mcp-quiver/commit/6613c8783ba20a80b44fd70c1bf1bd39db7a3728))
* ship quiver-tools 0.11.0 (ABAP package C) ([5a362d2](https://github.com/patimweb-labs/mcp-quiver/commit/5a362d21eafb2c93eb93a8cda414cd418f9dd5e3))

## [0.15.1](https://github.com/patimweb-labs/mcp-quiver/compare/v0.15.0...v0.15.1) (2026-12-08)


### Behoben

* **server:** Abgleich liest die Einträge so, wie die Tools sie ausgeben ([50389b2](https://github.com/patimweb-labs/mcp-quiver/commit/50389b2d3e677f423ea0dfe22cee1deaa2f2526b))
* **server:** Abgleich liest die Einträge so, wie die Tools sie ausgeben ([dbadd85](https://github.com/patimweb-labs/mcp-quiver/commit/dbadd85843561ac0a2f0de5a0f6846f1b9503324))

## [0.15.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.14.2...v0.15.0) (2026-12-08)


### Neu

* **abbild:** ENTRIES.json aus dem Release mitliefern ([b495c12](https://github.com/patimweb-labs/mcp-quiver/commit/b495c12f587a3b7434a162fca06faa3dca92ce21))
* **admin:** Pruefspur-Art Abgleich benennen ([80b787e](https://github.com/patimweb-labs/mcp-quiver/commit/80b787efedb62adf267e254766b5312892f5d5dd))
* **server:** Bibliothekseinträge der eigenen Tools beim Start abgleichen ([af4a7b0](https://github.com/patimweb-labs/mcp-quiver/commit/af4a7b019cbc2b8c2b9d32b860f8718168e093b6))
* **server:** eigene Eintraege beim Start mit dem Abbild abgleichen ([b809922](https://github.com/patimweb-labs/mcp-quiver/commit/b809922627f3bd53b3ac38cbd46396508c661911))


### Dokumentation

* Abgleich der Bibliothekseintraege mit dem Abbild ([30bcc7f](https://github.com/patimweb-labs/mcp-quiver/commit/30bcc7fcea6ed4ab13687c86082848cc7b622ded))
* **betrieb:** woher die ENTRIES.json gelesen wird ([2914069](https://github.com/patimweb-labs/mcp-quiver/commit/2914069758d6116161f01c63ac6ed4dd313afd57))

## [0.14.2](https://github.com/patimweb-labs/mcp-quiver/compare/v0.14.1...v0.14.2) (2026-12-07)


### Behoben

* **server:** quiver-tools 0.9.0 im Server-Image ([e3a10b7](https://github.com/patimweb-labs/mcp-quiver/commit/e3a10b78c0c723b71bf611fa06891d6f4bf2c130))
* **server:** quiver-tools 0.9.0 im Server-Image ([6e050ac](https://github.com/patimweb-labs/mcp-quiver/commit/6e050ac4ec861c1a77ae1c8e87a9594d57a25c91))

## [0.14.1](https://github.com/patimweb-labs/mcp-quiver/compare/v0.14.0...v0.14.1) (2026-12-07)


### Behoben

* **verteilung:** Variablen vor Sonderzeichen in Klammern ([c1576b5](https://github.com/patimweb-labs/mcp-quiver/commit/c1576b56acbfb7e27024e363e15574875856350b))
* **verteilung:** Variablen vor Sonderzeichen in Klammern ([7e26ca0](https://github.com/patimweb-labs/mcp-quiver/commit/7e26ca01816a2a759a9a0187dca50b67e18ca15f))

## [0.14.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.13.1...v0.14.0) (2026-12-07)


### Neu

* anonyme Nutzungsstatistik (Aufgabe 41) ([ebcd19a](https://github.com/patimweb-labs/mcp-quiver/commit/ebcd19a1b5a4ee840f64dd6430b3f7715be4608f))
* anonyme Nutzungsstatistik (Aufgabe 41) ([7c15001](https://github.com/patimweb-labs/mcp-quiver/commit/7c15001ebdcc273822cd1926c8193cd428d7dca3))
* **macos:** feste Kennung mit eigenem Zertifikat ([7ecf8a1](https://github.com/patimweb-labs/mcp-quiver/commit/7ecf8a104d77ffe0cb576f3669337878f0cbe866))
* **macos:** feste Kennung mit eigenem Zertifikat ([98e01c7](https://github.com/patimweb-labs/mcp-quiver/commit/98e01c77242801ed98fe055f314e6fce308b980b))
* quiver-tools 0.8.0 (Verbindungstest, ABAP-Erweiterungen) ([9fd1bf0](https://github.com/patimweb-labs/mcp-quiver/commit/9fd1bf04d7f43b77be74de4737d859fdb76a0951))
* quiver-tools 0.8.0 (Verbindungstest, ABAP-Erweiterungen) ([3e602b6](https://github.com/patimweb-labs/mcp-quiver/commit/3e602b68393966b9120393ea5cc61790ffe94ecc))
* Verbindung testen im Fenster (Aufgabe 42) ([2def130](https://github.com/patimweb-labs/mcp-quiver/commit/2def1306757fb722a27aaa3ef5af36608ef8472b))
* Verbindung testen im Fenster (Aufgabe 42) ([b4f26de](https://github.com/patimweb-labs/mcp-quiver/commit/b4f26de545ed2f28810a95e3c47e564f10c851db))


### Behoben

* **ci:** Admin-Job ohne Änderung scheiterte vor dem Auschecken ([f37747f](https://github.com/patimweb-labs/mcp-quiver/commit/f37747f7ef3177159ea977ec6c3441074fd1fbba))
* **deps:** serde_json 1.0.157 (RUSTSEC-2026-0649, RUSTSEC-2026-0650) ([e522e0e](https://github.com/patimweb-labs/mcp-quiver/commit/e522e0e9300b3306f520af77baa745745c7362d0))
* **deps:** serde_json 1.0.157 (RUSTSEC-2026-0649/0650) ([fe83aaa](https://github.com/patimweb-labs/mcp-quiver/commit/fe83aaa8947b08b8574420652f6d4bc0b48f77df))


### Dokumentation

* Aufgabe 41 Nutzungsstatistik ([48a6736](https://github.com/patimweb-labs/mcp-quiver/commit/48a6736849ee0c5c4be330dac53bd53445d5d18b))

## [0.13.1](https://github.com/patimweb-labs/mcp-quiver/compare/v0.13.0...v0.13.1) (2026-12-02)


### Behoben

* **fenster:** Autostart unter Windows startet, und zwar ohne Fenster ([3862edf](https://github.com/patimweb-labs/mcp-quiver/commit/3862edf2dab592b06ea571eba90cecc3cea4ae9d))
* **fenster:** Autostart unter Windows startet, und zwar ohne Fenster ([a063959](https://github.com/patimweb-labs/mcp-quiver/commit/a0639594a75b09a9d00caa8f856057a610b76ef4))
* **verteilung:** MSI-Manifest beim Anlegen der Datei, [@odata](https://github.com/odata).type beim PATCH ([c59c3e8](https://github.com/patimweb-labs/mcp-quiver/commit/c59c3e82d46d5d8355224b50b9797a44c95bc64d))
* **verteilung:** MSI-Manifest beim Anlegen der Datei, [@odata](https://github.com/odata).type beim PATCH ([971cbc3](https://github.com/patimweb-labs/mcp-quiver/commit/971cbc353beb612f3015e4948ef3a07cdbc9f853))


### Dokumentation

* **ci:** Software-OpenGL im Lauf windows-autostart vermerkt ([561d93d](https://github.com/patimweb-labs/mcp-quiver/commit/561d93d355ef04599e9f2987fa8b7db2ec6eb428))

## [0.13.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.12.0...v0.13.0) (2026-12-02)


### Neu

* **verteilung:** Intune-Anmeldung per Workload-Identity-Föderation ([924107e](https://github.com/patimweb-labs/mcp-quiver/commit/924107e3dafbd752d163a4db5acd461877b87819))
* **verteilung:** Intune-Anmeldung per Workload-Identity-Föderation ([badcec3](https://github.com/patimweb-labs/mcp-quiver/commit/badcec342af68d7875a5fecb4707bdff5213c89c))


### Behoben

* **server:** Tools 0.7.1 (Zertifikatsprüfung für jeden Host abschaltbar) ([d79f6fa](https://github.com/patimweb-labs/mcp-quiver/commit/d79f6faeb02dfdc0c9bf05483b307042c7d7e7a8))
* **server:** Tools 0.7.1 (Zertifikatsprüfung für jeden Host abschaltbar) ([4052356](https://github.com/patimweb-labs/mcp-quiver/commit/40523569995ede44c33b039fa62e5748a8e3252a))

## [0.12.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.11.0...v0.12.0) (2026-12-02)


### Neu

* **fenster:** im Hintergrund ohne Dock- und Taskleisten-Symbol ([f8ec0ff](https://github.com/patimweb-labs/mcp-quiver/commit/f8ec0ff34e496202c1e3a57315f87514e31e2ff5))
* **fenster:** im Hintergrund ohne Dock- und Taskleisten-Symbol, Autostart nachziehen ([a12effd](https://github.com/patimweb-labs/mcp-quiver/commit/a12effd6fdce2af550c085fa9d971e2449a81378))
* **fenster:** Update-Hinweis als schließbarer Toast ([f9b4606](https://github.com/patimweb-labs/mcp-quiver/commit/f9b46066595045def45a5a04b8e79c658bcfa672))
* **fenster:** Update-Hinweis als schließbarer Toast ([d9c09fa](https://github.com/patimweb-labs/mcp-quiver/commit/d9c09fa1a17abd9fba372c3b424c4c92eb8446d3))
* **verteilung:** Intune-Apps per Skript aktualisieren ([5071498](https://github.com/patimweb-labs/mcp-quiver/commit/5071498f0572eb27df48a2b1c3ef7cb81ee70d1e))
* **verteilung:** Intune-Apps per Skript aktualisieren ([9c26a5d](https://github.com/patimweb-labs/mcp-quiver/commit/9c26a5d2cc870e59d541ec0800bcaac7859c5772))


### Behoben

* **fenster:** Autostart-Eintrag auf das laufende Programm nachziehen ([8481182](https://github.com/patimweb-labs/mcp-quiver/commit/8481182a12dada459e495dfa968e2014e35c1889))
* **fenster:** verlegten Cargo-Zielordner als Entwickler-Build erkennen ([9dd2919](https://github.com/patimweb-labs/mcp-quiver/commit/9dd2919790a1e4145a12e0ff9366490cce87363e))

## [0.11.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.10.0...v0.11.0) (2026-12-01)


### Neu

* **server:** Tools 0.7.0 im Abbild ([b061f94](https://github.com/patimweb-labs/mcp-quiver/commit/b061f94277523e84f441dcbeb6e19c0554827e1d))
* **server:** Tools 0.7.0 mit quiver-rea, quiver-skills und ZEP-Browseranmeldung ([8260806](https://github.com/patimweb-labs/mcp-quiver/commit/8260806d1e099bbcbe665512b5b0c83d7c8f77ec))

## [0.10.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.9.0...v0.10.0) (2026-12-01)


### Neu

* **server:** Tools 0.6.0 mit quiver-blender im Abbild ([e3d2295](https://github.com/patimweb-labs/mcp-quiver/commit/e3d2295fee66b859f303258990b90ca2f1042808))
* **server:** Tools 0.6.0 mit quiver-blender im Abbild ([af51e2b](https://github.com/patimweb-labs/mcp-quiver/commit/af51e2b9e721c677abba82bdbd8c659acca781c9))

## [0.9.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.8.2...v0.9.0) (2026-12-01)


### Neu

* **admin:** Anfragen bestätigen unter Geräte ([457179e](https://github.com/patimweb-labs/mcp-quiver/commit/457179e2c1b6e5cfbe35e76bd62b9ba72f45dadf))
* **client:** Anmeldung beim Admin anfragen und den Stand zeigen ([2db5a69](https://github.com/patimweb-labs/mcp-quiver/commit/2db5a6933ab124a4e87abfd63de26a2438494166))
* Geräteanmeldung ohne Entra per Bestätigung durch den Admin ([11dc9e4](https://github.com/patimweb-labs/mcp-quiver/commit/11dc9e4d413ef071a05cb012cbfba8abef241ede))
* **server:** Geräteanmeldung per Bestätigung durch den Admin ([effcae5](https://github.com/patimweb-labs/mcp-quiver/commit/effcae5fabca654abddb2a9ff62c0789a5f643fd))


### Behoben

* **server:** Verwaltung sofort über ein bestätigtes Gerät informieren ([af1d649](https://github.com/patimweb-labs/mcp-quiver/commit/af1d6499ced96b10784109c0ae5a61ff63933f5b))


### Dokumentation

* Geräteanmeldung per Bestätigung beschreiben ([9f1269b](https://github.com/patimweb-labs/mcp-quiver/commit/9f1269b91ce7459b509893882918d467c272288c))

## [0.8.2](https://github.com/patimweb-labs/mcp-quiver/compare/v0.8.1...v0.8.2) (2026-12-01)


### Behoben

* **client:** Agent gilt nach 10 Minuten Ruhe beim nächsten Aufruf wieder als verbunden ([7d29f71](https://github.com/patimweb-labs/mcp-quiver/commit/7d29f71bb9de18896e4d9b40820dea508b5a5bc5))
* **client:** Agent nach Ruhepause wieder als verbunden ([a37dd96](https://github.com/patimweb-labs/mcp-quiver/commit/a37dd96a46f025ad231b56d1ec4b9b94cd42faea))
* **client:** Fehlerkörper des MCP-Endpunkts als `error` ([43dafc5](https://github.com/patimweb-labs/mcp-quiver/commit/43dafc53e2de492aa11102639cf272857edb87ca))
* **fenster:** Claude-Code-Befehl mit -s user ([d7d0e17](https://github.com/patimweb-labs/mcp-quiver/commit/d7d0e17221bce525de223c9288915eb3371f5900))
* **fenster:** Hermes-Befehl setzt das Token selbst ([a607594](https://github.com/patimweb-labs/mcp-quiver/commit/a607594fd8ae02dcfbf77393c09afc5310340b4a))

## [0.8.1](https://github.com/patimweb-labs/mcp-quiver/compare/v0.8.0...v0.8.1) (2026-12-01)


### Behoben

* **domain:** Feldart „url“ wieder kleingeschrieben ([0959f2e](https://github.com/patimweb-labs/mcp-quiver/commit/0959f2ed2dcbf93c87ab74ed9cad5eda3a712245))
* **domain:** Feldart „url“ wieder kleingeschrieben ([a5893c5](https://github.com/patimweb-labs/mcp-quiver/commit/a5893c562f023735b3bba77ea6c0c73c5c8ff16a))
* **fenster:** alle Agenten-Schnipsel fertig zum Einfügen ([8dfbb1a](https://github.com/patimweb-labs/mcp-quiver/commit/8dfbb1a335295f940b5e9040258768ddcc8a24f4))
* **fenster:** alle Agenten-Schnipsel fertig zum Einfügen ([08e22bf](https://github.com/patimweb-labs/mcp-quiver/commit/08e22bf22795d8775c45f6da32d05de5c83ffaea))
* **fenster:** pi-Einrichtung als ein Befehl mit Token ([3217fd8](https://github.com/patimweb-labs/mcp-quiver/commit/3217fd8ac889bca5c801ae3e30eb6b7ebc24e4b1))
* **fenster:** pi-Einrichtung als ein Befehl mit Token ([f5c1d40](https://github.com/patimweb-labs/mcp-quiver/commit/f5c1d4035a89f0d837960a95213c4b8e8b652959))

## [0.8.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.7.0...v0.8.0) (2026-12-01)


### Neu

* API v2 mit englischen Namen, Booleans und camelCase ([df519b2](https://github.com/patimweb-labs/mcp-quiver/commit/df519b24ce37cdf5e7767081ecbd14c78943d6ff))
* API v2 mit englischen Wegen, Wahrheitswerte als echte Booleans ([c382269](https://github.com/patimweb-labs/mcp-quiver/commit/c382269bd6a9d9c8f9f156792d14108844eb4d0c))


### Behoben

* das Präfix ist ein Pfadabschnitt, kein Textanfang ([14789a7](https://github.com/patimweb-labs/mcp-quiver/commit/14789a76daaf0e7b86cef6799176a20c6bb83702))
* Gerätestand in der Verwaltung rechnet mit den Programmen des Geräts ([227c9cf](https://github.com/patimweb-labs/mcp-quiver/commit/227c9cf042af62bf8e05de319a7f8a59046833cd))
* Gerätestand in der Verwaltung rechnet mit den Programmen des Geräts ([7da3774](https://github.com/patimweb-labs/mcp-quiver/commit/7da37744a219999bfdfb2ffba6caaa7da10f3332))
* Profil-Umzug fällt auf die alten Namen zurück, statt leer anzufangen ([1a59517](https://github.com/patimweb-labs/mcp-quiver/commit/1a595174c26dc1b825c8e8f5537c910e85980891))


### Umgebaut

* **admin:** Verwaltung auf API v2 mit englischem Vertrag ([1e8da9e](https://github.com/patimweb-labs/mcp-quiver/commit/1e8da9e95123276530d8531b6f1c39db5468cdaf))
* Client und Fenster sprechen v2, Dateien camelCase und Bool ([d1e1778](https://github.com/patimweb-labs/mcp-quiver/commit/d1e1778571d4cce56ac467626ab00b9856445b9b))
* die Art eines Prüfspur-Eintrags heißt in v2 englisch ([c0237de](https://github.com/patimweb-labs/mcp-quiver/commit/c0237deec566af69ba3369a0e3c12a34bf95662d))
* die v2-Wege stehen an einer Stelle im Vertrag ([a29b4c0](https://github.com/patimweb-labs/mcp-quiver/commit/a29b4c0b239d54bd75f319b7b71408beb9cff11f))
* englische JSON-Namen mit deutschem Alias, v1 übersetzt an der Grenze ([ce37a40](https://github.com/patimweb-labs/mcp-quiver/commit/ce37a4096155d492e56c993f5677e1bb4a35fdec))
* englische Namen für Dateien, Formate und Umgebungsvariablen ([aee2b10](https://github.com/patimweb-labs/mcp-quiver/commit/aee2b10a1409bdcbee158d3e10a4b6518752c72a))
* englische Namen für Dateien, Formate und Umgebungsvariablen ([5edcd09](https://github.com/patimweb-labs/mcp-quiver/commit/5edcd09c810efa59481de15bb23ba7a12168e4d3))


### Dokumentation

* Namenskonvention, API v2 und die Dateischlüssel ([4d49f78](https://github.com/patimweb-labs/mcp-quiver/commit/4d49f785f3741302daddc1fa7168515db8f8e066))
* README als Produktseite, Details nach docs/ ([33e6f1e](https://github.com/patimweb-labs/mcp-quiver/commit/33e6f1e3fb351402d300c6924c19cc778e8af789))
* README als Produktseite, Details nach docs/ ([7f5c379](https://github.com/patimweb-labs/mcp-quiver/commit/7f5c37993baf52823ab341bd8480c63cd67b171c))


### Bau und Pakete

* quiver-tools 0.5.1 (Diagramm-Modell wie im Schema) ([4f9502e](https://github.com/patimweb-labs/mcp-quiver/commit/4f9502e3c71206b63731a940febe45d91032a407))
* Server-Abbild mit quiver-tools 0.5.0 ([9c3fd74](https://github.com/patimweb-labs/mcp-quiver/commit/9c3fd74e1a47cf72257081915b1672c34c4f5f54))
* Server-Abbild mit quiver-tools 0.5.1 ([b61c089](https://github.com/patimweb-labs/mcp-quiver/commit/b61c08939f4ce5f6d53f005e386897165501fd0e))

## [0.7.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.6.2...v0.7.0) (2026-11-30)


### Neu

* Schlüssel im Schlüsselspeicher des Systems ([f2dcb3c](https://github.com/patimweb-labs/mcp-quiver/commit/f2dcb3c3efd8bfff510ed8eb0b9bc4a3dbd70c34))
* Schlüssel im Schlüsselspeicher des Systems, Tools bekommen ihren Schlüssel vom Client ([c967750](https://github.com/patimweb-labs/mcp-quiver/commit/c967750ebc899f5146b524ee318eacaf3f0fa025))


### Behoben

* Ordnerrechte unter Windows vererben ([35489d0](https://github.com/patimweb-labs/mcp-quiver/commit/35489d0830078dfafd40e69478c87dd4d967bcd2))


### Bau und Pakete

* Server-Abbild mit Tools 0.4.0 ([fe7280d](https://github.com/patimweb-labs/mcp-quiver/commit/fe7280d8b61487cf0beac688b6fc4d117d5c0ea9))

## [0.6.2](https://github.com/patimweb-labs/mcp-quiver/compare/v0.6.1...v0.6.2) (2026-11-30)


### Behoben

* Programmliste nur einmal zugleich holen ([afae169](https://github.com/patimweb-labs/mcp-quiver/commit/afae16905237d814ab1b5068c419369693a5bfb0))
* Programmliste nur einmal zugleich holen ([21a6a93](https://github.com/patimweb-labs/mcp-quiver/commit/21a6a938015a931278755fd403caeec3d8a90170))
* Server startet wieder auf einer Datenbank von 0.5.0 ([05594ee](https://github.com/patimweb-labs/mcp-quiver/commit/05594ee9b5a0ba5909961d308c5ae5dbc515113c))
* Server startet wieder auf einer Datenbank von 0.5.0 ([ae63c42](https://github.com/patimweb-labs/mcp-quiver/commit/ae63c429311d9eae3772f2f6b01648ce5da98a4d))

## [0.6.1](https://github.com/patimweb-labs/mcp-quiver/compare/v0.6.0...v0.6.1) (2026-11-30)


### Behoben

* Programmliste aus dem Archiv älterer Releases lesen ([1bb14c5](https://github.com/patimweb-labs/mcp-quiver/commit/1bb14c50c5504cb66fb6a479531cd8c6c4120d6e))
* Programmliste aus dem Archiv älterer Releases lesen ([b9608bd](https://github.com/patimweb-labs/mcp-quiver/commit/b9608bdeb7c8f68f4b83ace6f46a209e192c7724))

## [0.6.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.5.0...v0.6.0) (2026-11-30)


### Neu

* Rollen mit Rechten je Route, Mitarbeiter-Sicht, Rolle je Gruppe ([7d822a0](https://github.com/patimweb-labs/mcp-quiver/commit/7d822a0adc022ab2fd7f7c0e09516085883e22b4))
* Rollen mit Rechten je Route, Mitarbeiter-Sicht, Rolle je Gruppe ([3d76d0d](https://github.com/patimweb-labs/mcp-quiver/commit/3d76d0d49f7cf53784d88f57745966dadf811fcb))


### Behoben

* Client gehärtet ([869a491](https://github.com/patimweb-labs/mcp-quiver/commit/869a4914ecab3fa60993b9bedd1fffcc018d7bb3))
* Client gehärtet – Programme nur aus dem offiziellen Release oder bestätigt ([f96adcb](https://github.com/patimweb-labs/mcp-quiver/commit/f96adcb8d9b1becacf1895558e2021fed107a65a))
* curve25519-dalek 5.1.0 (RUSTSEC-2026-0620), eindeutige Testordner ([3e1a84c](https://github.com/patimweb-labs/mcp-quiver/commit/3e1a84c561e1af39bd809d063fc5b9075770bf48))
* frisch gesetztes Geheimnis geht beim Abgleich nicht verloren ([1004110](https://github.com/patimweb-labs/mcp-quiver/commit/1004110c227d857442301280d727dda664eb7fea))
* Geheimnis geht beim Abgleich nicht verloren, Neustart wartet auf Profilsperre ([8a34555](https://github.com/patimweb-labs/mcp-quiver/commit/8a345553f454315d4965586ab3a66fe92d8d681a))
* Server gehärtet ([1d199d6](https://github.com/patimweb-labs/mcp-quiver/commit/1d199d68df1d03e5c5b956650852607cce8b4306))
* Server gehärtet – Ablagen, Grenzen, Prüfspur, Rollen, Adressen ([a8bae73](https://github.com/patimweb-labs/mcp-quiver/commit/a8bae73d9708236dbe421691a41d63e7acc067f1))
* Windows-Rechte übersetzen (Konstante aus SystemServices, Typ der ACE-Art) ([f4d1fb5](https://github.com/patimweb-labs/mcp-quiver/commit/f4d1fb599844dee6a786447231e321570fc82c45))

## [0.5.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.4.1...v0.5.0) (2026-11-26)


### Neu

* Angaben vom Server vorbelegen (Vorschlag oder fest) ([02215a2](https://github.com/patimweb-labs/mcp-quiver/commit/02215a2fc80a2dbce54ac13f98c4ee55cbaa5a97))
* Angaben vom Server vorbelegen (Vorschlag oder fest) ([3934449](https://github.com/patimweb-labs/mcp-quiver/commit/3934449ba1e5e00ce11a0e42f640d38fb07fc716))
* Client bietet Updates an und spielt sie ein ([a791872](https://github.com/patimweb-labs/mcp-quiver/commit/a791872927d0f3894e2b8fbefa777b09f2aed8a1))


### Behoben

* .pkg installiert immer nach /Applications, Import nur unter macOS ([947dde5](https://github.com/patimweb-labs/mcp-quiver/commit/947dde58fb2e9336b8828370d804ea4706a44d5a))
* Auswahllisten und Fenster der Verwaltung bleiben im Bild ([02ab075](https://github.com/patimweb-labs/mcp-quiver/commit/02ab075ccf4b3ed5ef555352de4167214788bb12))
* Auswahllisten und Fenster der Verwaltung bleiben im Bild ([195beb4](https://github.com/patimweb-labs/mcp-quiver/commit/195beb4c9fdb5719583c90896de25c9236fa1b38))
* Installationsart unabhängig vom Pfadtrennzeichen erkennen ([c28e25a](https://github.com/patimweb-labs/mcp-quiver/commit/c28e25a80a95c5d5f0d46cd4efd64363d1363556))


### Bau und Pakete

* Server-Abbild mit quiver-tools 0.2.1 ([2ca0eaf](https://github.com/patimweb-labs/mcp-quiver/commit/2ca0eaf582095ceca56a8c528bf21352c2413237))
* Server-Abbild mit quiver-tools 0.2.1 ([3205322](https://github.com/patimweb-labs/mcp-quiver/commit/3205322fd60fec4f2cdc26416974cdfdab10f9c7))

## [0.4.1](https://github.com/patimweb-labs/mcp-quiver/compare/v0.4.0...v0.4.1) (2026-11-25)


### Behoben

* Eintrag startet neu, wenn sich nur sein Programm ändert ([a6095d9](https://github.com/patimweb-labs/mcp-quiver/commit/a6095d9c8b60d4db5ca98842897b4f744edeee08))
* Eintrag startet neu, wenn sich nur sein Programm ändert ([c86216c](https://github.com/patimweb-labs/mcp-quiver/commit/c86216c385b9ad191b6c9911a503b146615ba8a3))
* Prüfskript mit altem Bash, Neustart-Test auch unter Windows ([2e95a37](https://github.com/patimweb-labs/mcp-quiver/commit/2e95a37e4b654e94fca85cdfcea59d5d66b88fa4))
* Tools vom Server – alte Pfade, Pakete, Löschen unter Windows ([ce3fd87](https://github.com/patimweb-labs/mcp-quiver/commit/ce3fd877209b6f0bbba44cb2a47542f3c1f518b0))
* Tools vom Server fertigstellen ([5d5f883](https://github.com/patimweb-labs/mcp-quiver/commit/5d5f883e62c56581600db36c0382c84ea8edbe4b))

## [0.4.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.3.0...v0.4.0) (2026-11-25)


### Neu

* Tools kommen vom Server ([2ee62d4](https://github.com/patimweb-labs/mcp-quiver/commit/2ee62d4549490b32a612cc3501edc081c0349269))
* Tools neben dem Client, klare Anmeldung und Karten ([d113a24](https://github.com/patimweb-labs/mcp-quiver/commit/d113a24f8a610dc853d1ca3c4aa27341c15d4a0c))
* Tools neben dem Client, klare Anmeldung und Karten ([be5694d](https://github.com/patimweb-labs/mcp-quiver/commit/be5694d50a7579ff5ea6724d4aa01d18d7159000))


### Behoben

* Angaben zum Programm vor dem Ablegen prüfen, Testordner unter Windows ([eced41c](https://github.com/patimweb-labs/mcp-quiver/commit/eced41c0b6dfdc8f5536abe466a07a0fe7460bdd))

## [0.3.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.2.0...v0.3.0) (2026-11-25)


### Neu

* Benutzer und Gruppen von Hand zuordnen, Auswahllisten über dem Dialog ([f2d1815](https://github.com/patimweb-labs/mcp-quiver/commit/f2d181509a58848d06b2e942b9857a83a7c9c168))
* Benutzer und Gruppen von Hand zuordnen, Auswahllisten über dem Dialog ([dde6b9c](https://github.com/patimweb-labs/mcp-quiver/commit/dde6b9c63d67c28a2c327655334417a2f81a9777))


### Behoben

* Autostart-Test fasst die Windows-Registry nicht an, Zeilenenden LF ([0218a30](https://github.com/patimweb-labs/mcp-quiver/commit/0218a30cc2493ac2a5f576c052dbe9b47b9446f7))
* Entzug wirkt sofort ([f052966](https://github.com/patimweb-labs/mcp-quiver/commit/f0529665992e23530839d02f2c672b941a26ad55))
* Entzug wirkt sofort, auch beim Öffnen des Ereignis-Stroms ([65a5b5d](https://github.com/patimweb-labs/mcp-quiver/commit/65a5b5d47a67ff3ee1326671ee9b28f2efad2ad5))

## [0.2.0](https://github.com/patimweb-labs/mcp-quiver/compare/v0.1.0...v0.2.0) (2026-11-25)


### Neu

* **admin:** Admin-Oberfläche in Vue – Bibliothek, Sätze, Gruppen, Geräte, Einmal-Codes ([18c5b52](https://github.com/patimweb-labs/mcp-quiver/commit/18c5b52be8f57aeb3b8f8fc593f5593727796a80))
* Agenten nur einmal koppeln, Token erneuern, Schnipsel je Agent; Einträge im Admin abschalten ([a48789a](https://github.com/patimweb-labs/mcp-quiver/commit/a48789a49f44e11667fb9dace5630ee846cb7c25))
* Anmeldung von Tools im Client-Fenster (Anmelden/Abmelden/Status), Feld im Admin ([dc9110c](https://github.com/patimweb-labs/mcp-quiver/commit/dc9110c8ae42dfcca3606a859a67e60fc8e8a84d))
* **bibliothek:** server.json importieren und exportieren ([d5bef20](https://github.com/patimweb-labs/mcp-quiver/commit/d5bef2083eea15260a5a19a20c44f96022416a3d))
* Client – Anmeldung mit Microsoft über den Server ([814bb6c](https://github.com/patimweb-labs/mcp-quiver/commit/814bb6caf987d22ba27754b170784f78423b9c8d))
* **client:** Client-Kern – Abgleich per SSE, Laufzeiten stdio/remote, MCP-Endpunkt für Agenten ([a7abb2e](https://github.com/patimweb-labs/mcp-quiver/commit/a7abb2e2ff2b48a02380aaa04579fcf5c2055b3c))
* **client:** Demo-MCP, das Aufrufe nur protokolliert; docs: Aufgabe 08 (Tray, Autostart) ([cff9af3](https://github.com/patimweb-labs/mcp-quiver/commit/cff9af3f3a3386dd13ed7a48044a8ce04658dad9))
* **client:** Einstellungen der Tools exportieren und importieren ([92f3675](https://github.com/patimweb-labs/mcp-quiver/commit/92f3675b38a456e1a5338768df3a913efdfd2684))
* Codes ohne Ablauf, Tools erst nach Anmeldung am Server, entferntes Gerät stoppt alles ([6ea5a02](https://github.com/patimweb-labs/mcp-quiver/commit/6ea5a028320c54d9243c2338f6d1420a3a90ab63))
* **domain:** Einträge abschalten – bleiben in Bibliothek und Sätzen, laufen auf keinem Gerät ([af93600](https://github.com/patimweb-labs/mcp-quiver/commit/af93600f28f01c24722b3f447bc643f7b9d62dbb))
* **domain:** Einträge können eine Anmeldung beschreiben (anmelden/status/abmelden) ([d88978a](https://github.com/patimweb-labs/mcp-quiver/commit/d88978a4d1edabac174c4169fee9bf758122458b))
* **domain:** Einträge können eine Einrichtungsseite anbieten; docs: Aufgabe 11 ([901bb88](https://github.com/patimweb-labs/mcp-quiver/commit/901bb8860f8ab00459f1df2941694166587e1f9c))
* **domain:** Felder können einen Hilfe-Link mitbringen (FeldLink, nur http/https); docs: Aufgabe 13 ([eea1192](https://github.com/patimweb-labs/mcp-quiver/commit/eea1192f808a687c63ac077b1dfc963a9da279d6))
* **domain:** mehrere vom User gepflegte Zugänge je Tool (Mehrfach, QUIVER_ZUGAENGE); docs: Aufgabe 14 ([f0696e9](https://github.com/patimweb-labs/mcp-quiver/commit/f0696e9175170f1e4395e8db4f7352047513d9ef))
* egui und Vue 1:1 – gemeinsame Maße aus den Tokens, Musterseite zum Vergleich ([eefff6d](https://github.com/patimweb-labs/mcp-quiver/commit/eefff6d753e8707c12dce9b1c643eafffa6639d5))
* Ersteinrichtung im Browser, Befunde der Abnahme ([842f88a](https://github.com/patimweb-labs/mcp-quiver/commit/842f88adb9bed30579643641acd041b096293189))
* Feldart Ordner mit Ordner-Dialog im Client ([c9b5c22](https://github.com/patimweb-labs/mcp-quiver/commit/c9b5c22c9a0b513286526005134071029fb0b28c))
* Feldarten – Schalter als Checkbox, Titel, sichtbares Scrollen, Sperrgrund ([fc6ce93](https://github.com/patimweb-labs/mcp-quiver/commit/fc6ce93c15a7acb7d8fadc06b5d3127a10c2617c))
* **fenster:** Client-Fenster in egui – Verbindung, Tools, Agenten koppeln ([6e24fb7](https://github.com/patimweb-labs/mcp-quiver/commit/6e24fb7d2ad65bb61da0add24a790160cb628005))
* **fenster:** Hintergrundbetrieb – Tray, Fenster nur auf Wunsch, eine Instanz, Autostart ([0626904](https://github.com/patimweb-labs/mcp-quiver/commit/0626904d7aa0f483457509b4b31844ed6db18785))
* **fenster:** responsives Layout, Protokoll aufgeräumt ([be10c3f](https://github.com/patimweb-labs/mcp-quiver/commit/be10c3f07e347f7bd52b04f9a87ef4f012c598f9))
* Geheimnisse in eigener Tresor-Datei statt im Schlüsselbund ([f217265](https://github.com/patimweb-labs/mcp-quiver/commit/f217265dcccd1b10dedc23a09a96afa67cc1cb57))
* Grundgerüst – Workspace, Datenmodell, Protokoll, Bausatz aus sprechwerk ([b8f367e](https://github.com/patimweb-labs/mcp-quiver/commit/b8f367e2e7ee7c869bd68a6f0d251576b6af21de))
* Hilfe-Link neben Feldern im Angaben-Dialog (öffnet nur den Browser), Link-Felder im Admin ([a955c46](https://github.com/patimweb-labs/mcp-quiver/commit/a955c462ebf0441da1d6e9273a522c3aba6367fc))
* Knopf „Einrichten“ im Client-Fenster, Einrichtung im Client-Kern und im Admin ([6691063](https://github.com/patimweb-labs/mcp-quiver/commit/66910639ef170929c38913a5c5bc5965c3920ddf))
* Logo als App-, Tray- und Favicon ([2e3fc52](https://github.com/patimweb-labs/mcp-quiver/commit/2e3fc5205426848bab08313c49dbe0ad0d9a29dc))
* Logo oben links im Client und in der Verwaltung ([e7806d1](https://github.com/patimweb-labs/mcp-quiver/commit/e7806d120ce005fba6776e3cc8d6ff645ea42c3d))
* mehrere Zugänge je Tool im Client-Fenster pflegen (Liste, Geheimfelder einzeln löschen), Editor im Admin ([efad114](https://github.com/patimweb-labs/mcp-quiver/commit/efad11483dd750c920bd3dafc3d020f8fc7b06ec))
* Namen der Entra-Gruppen über Graph (nur Anzeige) ([3c649d1](https://github.com/patimweb-labs/mcp-quiver/commit/3c649d11f5d2c5952fd11cee3ced1363863e28e3))
* **oberflaeche:** Bausatz für mcp-quiver, Tokens als einzige Quelle für egui und Vue ([bb1c99b](https://github.com/patimweb-labs/mcp-quiver/commit/bb1c99b1dc0a0d98f444904a5001949e4be955d2))
* Protokoll der Tool-Aufrufe und Tool-Prozesse, quiver__protokoll/quiver__tool_log ([ae5df61](https://github.com/patimweb-labs/mcp-quiver/commit/ae5df6197c7e3c2fe50e3e0697cc48bacddf384d))
* Server – Anmeldung über Entra, Root, Sitzungen, Prüfspur ([9fe9205](https://github.com/patimweb-labs/mcp-quiver/commit/9fe92054da077609d4b165a98f193ce54814ad84))
* Server – Entra mit Zertifikat, Gruppen aus Entra ([b87e532](https://github.com/patimweb-labs/mcp-quiver/commit/b87e532b9c33e213d295debb8372d4cea82b80d8))
* **server:** Bibliothek, Zuweisung, Geräte mit Einmal-Code, Soll per SSE, Admin-API ([3fdc7f7](https://github.com/patimweb-labs/mcp-quiver/commit/3fdc7f762a35dbbcece5167551cb18117d551b39))
* Tools am Gerät abschalten ([94b343b](https://github.com/patimweb-labs/mcp-quiver/commit/94b343bea00d3c8cc33eddc13c62e2dfa6ff5aad))
* Verwaltung – Benutzer, Prüfspur und Besitzer der Geräte ([5b0f19a](https://github.com/patimweb-labs/mcp-quiver/commit/5b0f19ac6d1c0267498f485e16628de02e93ecdb))
* Verwaltung – Ersteinrichtung und Anmeldung über Sitzung ([ddb2589](https://github.com/patimweb-labs/mcp-quiver/commit/ddb258972ea5adf873890ab4d69a7919f841b4b8))


### Behoben

* Beenden per Signal auch bei weggelegtem Fenster ([e845a58](https://github.com/patimweb-labs/mcp-quiver/commit/e845a58788d3ca4deea6d624f6075ec639bdd99c))
* Benutzerliste übersichtlich, kleine Merkmale, Aktionen im Menü ([38274dd](https://github.com/patimweb-labs/mcp-quiver/commit/38274dd5c84dd1fefded25a45235fc3e4e9c38f3))
* Client – Grenzen, Fristen, Tresor und Protokoll gehärtet ([add7bf3](https://github.com/patimweb-labs/mcp-quiver/commit/add7bf3eea48eabd075d8a4a6b929ee2b7aa6524))
* Client kompiliert auf Linux und Windows, Port der Instanz in eigener Datei ([80a9bb0](https://github.com/patimweb-labs/mcp-quiver/commit/80a9bb0005da066e6197072288fe19bedb1d44bf))
* **client:** Doppelstart verliert keine Tool-Liste mehr; Einmal-Token und Geheimnisse im Log maskiert ([9697aa6](https://github.com/patimweb-labs/mcp-quiver/commit/9697aa6f6f6f9b31fe93a70d0443015dc8259d91))
* **client:** TLS für entfernte MCP-Server (rmcp-Feature reqwest) ([60b26ae](https://github.com/patimweb-labs/mcp-quiver/commit/60b26ae0ecddaefc286884fe5171534a8071ce11))
* Dock-Icon auf macOS so groß wie andere Apps ([ffcf2ac](https://github.com/patimweb-labs/mcp-quiver/commit/ffcf2ac308a0b2c5a73f0a224ec79cf39f8f9739))
* Eingabeschema immer als Objekt (Hermes lehnte die Tool-Liste ab) ([075f555](https://github.com/patimweb-labs/mcp-quiver/commit/075f5554617d0720540d1f679a57b590ff153489))
* **fenster:** Feldliste der Dialoge scrollt, Dialog bleibt im Fenster ([0d4251e](https://github.com/patimweb-labs/mcp-quiver/commit/0d4251e169d7ee3e4c8c71f8c9019798a3999f4f))
* **fenster:** Hermes über 'hermes mcp add --auth header' koppeln ([927c353](https://github.com/patimweb-labs/mcp-quiver/commit/927c35362675c860b0cf0f6d1d0b3c1ae1b6cfda))
* **fenster:** Hilfe-Link öffnet den Browser (eframe-Merkmal links) ([34827dd](https://github.com/patimweb-labs/mcp-quiver/commit/34827dd28ae1318f41c8c8d44bf5b50c47e06429))
* **oberflaeche:** Kopier-Knopf und Hinweis-Icon vertikal mittig zum Text ([a001dc4](https://github.com/patimweb-labs/mcp-quiver/commit/a001dc49d1d0a25f4bc7e68b0ba8d559c2d388fc))
* Rückstand im Ereignis-Strom, Drossel ohne unterscheidbare Adresse, Einrichtung im Container ([1665ddf](https://github.com/patimweb-labs/mcp-quiver/commit/1665ddfc5bfdbed2f1684a741beb6ffa7d2bf542))
* Schlüsselbund ganz entfernt – kein Umzug, keine Dialoge mehr ([7a05929](https://github.com/patimweb-labs/mcp-quiver/commit/7a05929671444fe8bbe8d12bff506469e1a705d0))
* Server – Grenzen, Drossel, Ereignis-Strom und Einrichtung gehärtet ([4691f5c](https://github.com/patimweb-labs/mcp-quiver/commit/4691f5cd7155a201a33031cda2fd1c05eb40e873))
* Server, Image und Dateirechte gehärtet ([78f0c02](https://github.com/patimweb-labs/mcp-quiver/commit/78f0c02e8c4d1824caa546850634a85ee6e81b22))
* Zugangsnamen mit Großbuchstaben (z. B. SAP-System BL4_900) ([4e460a0](https://github.com/patimweb-labs/mcp-quiver/commit/4e460a0fcc744fcbbd1285ddb0829c72f8251711))


### Dokumentation

* ADR 0002 und Aufgaben 20–22 – Anmeldung über Entra, Root, kein Admin-Schlüssel ([23a91a2](https://github.com/patimweb-labs/mcp-quiver/commit/23a91a2a1ab806bfcb6680b43dd6170444aaa947))
* Aufgabe 07 – egui und Vue angleichen ([eeec61f](https://github.com/patimweb-labs/mcp-quiver/commit/eeec61fc9cfaa5409f6efbb451d37c36cb8f7dfa))
* Aufgabe 09 – Agenten nur einmal koppeln, Schnipsel je Agent, Einträge abschalten ([ab1c6ef](https://github.com/patimweb-labs/mcp-quiver/commit/ab1c6ef8cf49f41283966614ac645f7a5263570d))
* Aufgabe 10 – Anmeldung von Tools im Client-Fenster ([6cba990](https://github.com/patimweb-labs/mcp-quiver/commit/6cba990ed4db1af69eb1ee2f5c163ed4594a2a63))
* Aufgabe 12 – Doppelstart verliert Tool-Liste, Einmal-Token im Log ([2e272c8](https://github.com/patimweb-labs/mcp-quiver/commit/2e272c88e5a6b3d0ca33beea8186dba8ca2998d8))
* Aufgabe 19 – Einträge am Gerät abschalten ([434a05a](https://github.com/patimweb-labs/mcp-quiver/commit/434a05ac7be87c4b903f83c61836fef473b9e1b1))
* Aufgabe 22 – Ende des Clients mit Ursache protokollieren ([2616bf7](https://github.com/patimweb-labs/mcp-quiver/commit/2616bf77269fa36dda9762d2d40217b182629da8))
* Aufgabe 22 – Seite Verbindung mit Entra-Anmeldung ([95cc019](https://github.com/patimweb-labs/mcp-quiver/commit/95cc019b0f4919045679e117f1f4c09327d8d407))
* Aufgabe 23 – Entra-Anmeldung mit Zertifikat ([c2c1982](https://github.com/patimweb-labs/mcp-quiver/commit/c2c198256bef59bc286a41f7a7432cbcc730705c))
* Aufgabe 23 – Entra-Gruppen von selbst anlegen ([1b6dfcf](https://github.com/patimweb-labs/mcp-quiver/commit/1b6dfcf7c3d669f9baeab660caa1b9420c4651fc))
* Aufgabe 24 – Rollen Root, Admin, Mitarbeiter ([fb9625c](https://github.com/patimweb-labs/mcp-quiver/commit/fb9625cc9767f3f2dfc4c100b073d4a4f281a5f4))
* Aufgabe 25 – Ersteinrichtung im Browser ([b146e9e](https://github.com/patimweb-labs/mcp-quiver/commit/b146e9e3203da24aaadcf913c85a3a4e005ceecf))
* Aufgabe 26 – Befunde der Abnahme ([6278263](https://github.com/patimweb-labs/mcp-quiver/commit/6278263adc7c107335bb0fafd29848b0b85c6cd2))
* Aufgabe 27 – Konsolen-Client mit eigenem Setup und Betrieb ([03bbad9](https://github.com/patimweb-labs/mcp-quiver/commit/03bbad9fdc57da1194d9e0d6024fa47be7648820))
* Aufgabe 27 – quiver-cli nur als Docker-Image ([9bf4925](https://github.com/patimweb-labs/mcp-quiver/commit/9bf4925a67b71f1db9a6519061c8e1197ff28b6c))
* Aufgabe 27 – zusätzlicher Konsolen-Client, Fenster bleibt ([25f44ac](https://github.com/patimweb-labs/mcp-quiver/commit/25f44ac1846ac3f77b0f763d1367fd85b8ed2c89))
* Aufgabe 27 (Entwurf) – Client für Konsole und Docker ([3694bf3](https://github.com/patimweb-labs/mcp-quiver/commit/3694bf3a9d6a911c8b7b3f1e98acf201fd87f848))
* Aufgabe 29 – Härtung und Prüfung der Oberfläche nach Entra ([0a71c42](https://github.com/patimweb-labs/mcp-quiver/commit/0a71c42e5ad488fe8336636bc6f9e8d5d260237b))
* Aufgabe 29 – Security-Durchgang als Pflichtteil ([4b6a460](https://github.com/patimweb-labs/mcp-quiver/commit/4b6a46065237478db8bbe21bc08a26b22004e8c2))
* Aufgabe 30 – Namen der Entra-Gruppen über Graph ([7bde785](https://github.com/patimweb-labs/mcp-quiver/commit/7bde785c7a737eae3e17ef0617fc3174c6089ad8))
* Entra einrichten – ausführliche Anleitung de/en, Fehlerhilfe, CLI ([de0c8f0](https://github.com/patimweb-labs/mcp-quiver/commit/de0c8f0ca3aa82b8383e49ddcd695ad46978f018))
* Konzept, Spezifikation und Arbeitsanweisung für mcp-quiver ([3b88648](https://github.com/patimweb-labs/mcp-quiver/commit/3b886486f75c7bc21ba70d71ac3f4369adc98d98))
* MVP-Umfang in der SPEC, Aufgaben 02–06; ci: Prüfen auf drei Systemen ([ccc7b33](https://github.com/patimweb-labs/mcp-quiver/commit/ccc7b33009fde0ecf4039da11e3c295f290c807c))
* Nachtrag zu Aufgabe 05 ([19131aa](https://github.com/patimweb-labs/mcp-quiver/commit/19131aa450335a2b9d47afb560f96e167d32f4d9))
* offene Punkte ergänzt ([0b834d8](https://github.com/patimweb-labs/mcp-quiver/commit/0b834d8af024c00c2eab5c65d9515630a9507a2f))
* Produktseite, release-please und sichere Passworteingabe ([65ba3e4](https://github.com/patimweb-labs/mcp-quiver/commit/65ba3e4a95692c757d58026b2eac4e9c18e8b844))
* Server per Docker starten, Projektstand ([6b1d028](https://github.com/patimweb-labs/mcp-quiver/commit/6b1d02853dcf786a53a100a037a023e76f7549d6))


### Bau und Pakete

* Argon2 und RSA auch in Tests optimiert ([7ad196f](https://github.com/patimweb-labs/mcp-quiver/commit/7ad196f75dc0321ed4b89090655e3608971ea983))
* Container-Image für den Server (Admin-Oberfläche eingebaut) ([90f5cf5](https://github.com/patimweb-labs/mcp-quiver/commit/90f5cf5e9102ec086583f5376924b00bf94802ca))

## 0.1.0 (2026-11-25)

### Neu

- **Server** `quiver-server`: Bibliothek auf Basis des `server.json`-Formats,
  Sätze mit Priorität, Gruppen (lokal und aus Entra ID), Geräteabgleich über
  SSE, Admin-API, Prüfspur, verschlüsselte Refresh-Token. Ein Container, ein
  Port, ein Volume; distroless, ohne Shell, mit Grenzen für Rumpf, Zeit,
  Verbindungen und Anmeldeversuche.
- **Verwaltung** (Vue): Überblick, Bibliothek mit Import, Sätze, Gruppen,
  Benutzer, Geräte und Prüfspur; Ersteinrichtung und Anmeldung über den Root
  oder Microsoft Entra ID; dieselben Tokens und Bausteine wie das
  Client-Fenster.
- **Client** `quiver`: Anmeldung des Geräts über Entra oder Einmal-Code,
  Abgleich des Soll-Zustands, stdio- und entfernte MCP-Tools, ein MCP-Endpunkt
  unter `127.0.0.1:8741/mcp`, Koppeln von pi, Claude Code, OpenCode, GitHub
  Copilot und Hermes, Tresor-Datei für Geheimnisse, Export und Import der
  Angaben, Protokoll lokal mit Maskierung.
- **Client-Fenster** (egui): Verbindung, Tools, Agenten und Protokoll; Tray und
  Autostart; Einrichten und Anmelden je Tool; mehrere Zugänge je Eintrag;
  Abschalten auf einem Gerät; drei Farbschemata, Deutsch und Englisch.
- **Microsoft Entra ID** (optional): Zertifikat (`private_key_jwt`) oder
  Geheimnis, Gruppen aus dem Token, Gruppennamen über Graph auf Wunsch,
  Zertifikatswechsel ohne Ausfallzeit.
- **Pakete** für macOS (arm64 und Intel), Windows (MSI und portables ZIP) und
  Linux (deb, rpm, AppImage, tar.gz), dazu `SHA256SUMS` und
  Herkunftsnachweis je Release; Signieren und Notarisieren, wenn die Geheimnisse
  gesetzt sind.
- **Release-Weg** über release-please: Tag und Bau im selben Workflow, weil ein
  von `GITHUB_TOKEN` erzeugter Tag keine weiteren Workflows auslöst; der Tag
  von Hand und der reine Testbau bleiben möglich.
