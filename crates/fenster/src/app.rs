// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Die Anwendung: `render(&Sicht) → Vec<Aktion>` (AGENTS.md §2.1). Die
//! Ansichten lesen die Sicht und legen Aktionen ab; ausgeführt werden sie vom
//! Kern — im Betrieb der echte ([`crate::kern::EchterKern`]), im Test eine
//! Attrappe.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use crate::ansichten;
use crate::auftritt::{self, Auftritt, Lage};
use crate::ende::{EndeFahne, EndeGrund};
use crate::modell::{Meldung, Seite, Sicht};
use crate::profil::Einstellungen;
use crate::thema::{self, Thema};
use crate::tray::{self, Befehl, Tray};
use eframe::egui;
use quiver_client::{Modell, UpdateLage};
use quiver_domain::{EintragId, Werte};

/// Wie der Autostart geschaltet wird — im Betrieb [`crate::autostart::setzen`],
/// im Test nichts (`None`), damit kein Test im System herumschreibt.
pub type AutostartSchalter = Box<dyn Fn(bool) -> anyhow::Result<()> + Send + Sync>;

/// Was das Fenster vom Kern verlangt. Nur so kann die Oberfläche ohne Server
/// und ohne Laufzeit geprüft werden.
pub trait KernZugang {
    /// Eine Aktion ausführen. Sie darf nicht blockieren — das Fenster zeichnet
    /// in dieser Zeit weiter.
    fn ausfuehren(&self, aktion: Aktion);
    /// Der aktuelle Stand.
    fn modell(&self) -> Modell;
    /// Was der Kern dem Fenster sonst noch sagen will (frisches Token,
    /// Fehler). Standard: nichts.
    fn meldungen(&self) -> Vec<Meldung> {
        Vec::new()
    }
    /// Alles anhalten (Fenster zu, Strg+C). Standard: nichts zu tun.
    fn beenden(&self) {}
    /// Die Aufrufe im Protokoll, die zum Filter passen (Aufgabe 17).
    /// Standard: keine — die Attrappen der Oberflächentests liefern ihre
    /// eigene Liste.
    fn protokoll(&self, _filter: &quiver_client::protokoll::Filter) -> Vec<quiver_client::Aufruf> {
        Vec::new()
    }
    /// Die Prozesszeilen eines Eintrags.
    fn prozess_log(
        &self,
        _eintrag: &EintragId,
        _filter: &quiver_client::protokoll::LogFilter,
    ) -> Vec<quiver_client::Zeile> {
        Vec::new()
    }
    /// Der Stand des Protokollzählers — ändert er sich, lädt das Fenster neu.
    fn protokoll_stand(&self) -> u64 {
        0
    }
    /// „Tools aktualisieren“ aus dem Tray (Nachtrag zu Aufgabe 37). Standard:
    /// nichts — der Weg über die Seite geht als [`Aktion::ToolsAktualisieren`].
    fn tools_aktualisieren(&self) -> anyhow::Result<()> {
        Ok(())
    }
    /// Den flüchtigen Zugang der beendeten App zurücknehmen.
    fn app_entziehen(&self, _id: &str) {}
    /// Zugang für eine Quiver-App, die das Fenster öffnet: ein frisches Token
    /// für den Agenten „App · <Name>“. Standard: keiner (Attrappen).
    fn app_zugang(
        &self,
        _id: &str,
        _app_name: &str,
        _tools: std::collections::BTreeSet<String>,
    ) -> anyhow::Result<String> {
        anyhow::bail!("kein Kern")
    }
}

/// Eine Anweisung des Fensters an den Kern.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aktion {
    Diagnose,
    /// Hinter „Weiter“: welche Anmeldewege bietet dieser Server?
    Anmeldewege {
        server: String,
    },
    /// Mit Microsoft anmelden: der Client öffnet die Seite des Servers und
    /// wartet auf genau eine Antwort auf `127.0.0.1` (Aufgabe 22).
    AnmeldenMicrosoft {
        server: String,
    },
    /// Eine laufende Browser-Anmeldung abbrechen (Knopf „Abbrechen“).
    AnmeldungAbbrechen,
    /// Ohne Entra: eine Anmeldung beim Admin anfragen (Aufgabe 40). Der Client
    /// zeigt danach den Code und wartet auf die Bestätigung.
    AnfrageStellen {
        server: String,
    },
    /// Die laufende Anfrage abbrechen (Knopf „Abbrechen“).
    AnfrageAbbrechen,
    /// Die Anmeldeseite erneut im Standardbrowser öffnen.
    BrowserOeffnen(String),
    /// Gerät mit Server-Adresse und Einmal-Code einbinden.
    Einbinden {
        server: String,
        code: String,
    },
    /// Gerät abmelden (Token weg, nichts läuft mehr).
    Abmelden,
    /// Werte eines Eintrags setzen; leere Geheimnisse bleiben unverändert.
    WerteSetzen {
        eintrag: EintragId,
        lokal: Werte,
        geheim: Werte,
    },
    /// Einen Agenten koppeln; das Token kommt als [`Meldung::Token`] zurück.
    AgentKoppeln {
        name: String,
    },
    /// Ein neues Token für einen gekoppelten Agenten; es kommt wie beim
    /// Koppeln als [`Meldung::Token`] zurück.
    AgentTokenErneuern {
        id: String,
    },
    /// Einem Agenten den Zugang nehmen.
    AgentEntfernen {
        id: String,
    },
    /// Agenten-ID und erlaubte Einträge. None schließt künftige Einträge ein.
    AgentAuswahl(String, Option<std::collections::BTreeSet<EintragId>>),
    /// Die Anmeldung eines Eintrags im Browser starten (nie ein Agent).
    EintragAnmelden {
        eintrag: EintragId,
    },
    /// Die Anmeldung eines Eintrags **erneut prüfen** („Erneut prüfen“,
    /// Aufgabe 35, §5): derselbe Status-Befehl wie beim Nachsehen im
    /// Hintergrund, ohne Browser und ohne Ablauf.
    AnmeldungPruefen {
        eintrag: EintragId,
    },
    /// Die Anmeldung eines Eintrags beenden (nach der Rückfrage im Dialog).
    EintragAbmelden {
        eintrag: EintragId,
    },
    /// Die Einrichtung eines Eintrags im Browser starten (Aufgabe 11): das
    /// Tool öffnet seine Seite selbst, ein Agent löst sie nie aus.
    EintragEinrichten {
        eintrag: EintragId,
    },
    /// **„Verbindung testen“** (Aufgabe 42): den Zugang mit den Werten im
    /// Formular prüfen – dasselbe Programm, dieselbe Umgebung wie beim Start.
    /// `zugang: None` heißt: der Eintrag selbst (ohne Zugangsliste).
    VerbindungTesten {
        eintrag: EintragId,
        zugang: Option<String>,
        lokal: Werte,
        geheim: Werte,
    },
    /// Einen Hilfe-Link neben einem Feld im Standardbrowser öffnen
    /// (Aufgabe 13). Sonst passiert nichts: keine Anmeldung, kein Lauscher.
    LinkOeffnen(String),
    /// Das Fenster in den Tray legen; quiver läuft weiter (#96).
    InDenTray,
    /// quiver beenden: Kern anhalten, Fenster schließen (#96).
    Beenden,
    /// Einen Zugang anlegen oder ändern (Aufgabe 14). Ein leeres Geheimfeld
    /// bleibt unverändert; danach startet der Eintrag neu.
    ZugangSpeichern {
        eintrag: EintragId,
        name: String,
        lokal: Werte,
        geheim: Werte,
    },
    /// Einen Zugang samt seiner Geheimnisse entfernen.
    ZugangLoeschen {
        eintrag: EintragId,
        name: String,
    },
    /// Ein einzelnes Geheimnis eines Zugangs entfernen – etwa das
    /// Anmelde-Passwort, nachdem der Schlüssel eingerichtet ist.
    ZugangGeheimLoeschen {
        eintrag: EintragId,
        name: String,
        feld: String,
    },
    /// Eine Sicherung der Einstellungen schreiben (Aufgabe 15). Ohne Passwort
    /// gehen nur die offenen Werte und Zugänge in die Datei.
    EinstellungenExportieren {
        pfad: PathBuf,
        passwort: Option<String>,
    },
    /// Eine Sicherung prüfen: der Kern antwortet mit
    /// [`Meldung::EinstellungenVorschau`].
    EinstellungenPruefen {
        pfad: PathBuf,
    },
    /// Eine geprüfte Sicherung übernehmen.
    EinstellungenImportieren {
        pfad: PathBuf,
        passwort: Option<String>,
    },
    /// Sofort beim Server nachfragen, ob es neue Programme gibt (Nachtrag zu
    /// Aufgabe 37). Die Anzeige am Kopf der Werkzeugseite zeigt den Fortschritt
    /// und danach „Alles aktuell“ oder wie viele Programme kamen.
    ToolsAktualisieren,
    /// „Erneut versuchen“ auf einer Karte (Nachtrag zu Aufgabe 37): den
    /// Eintrag neu starten; ein Programm, das nicht geladen werden konnte,
    /// wird dabei erneut geholt.
    EintragNeuVersuchen {
        eintrag: EintragId,
    },
    /// Einen Eintrag auf **diesem** Gerät abschalten oder wieder einschalten
    /// (Aufgabe 19). Aus beendet den Prozess, an startet ihn sofort.
    EintragSchalten {
        eintrag: EintragId,
        an: bool,
    },
    /// Das Protokoll leeren — Speicher und Dateien (Aufgabe 17).
    ProtokollLeeren,
    /// Dürfen Agenten Inhalte im Protokoll sehen? Wird in `state.json`
    /// gespeichert (Aufgabe 17).
    ProtokollFuerAgenten {
        an: bool,
    },
    /// Anonyme Nutzungsstatistik senden? Wird in `state.json` gespeichert
    /// (Aufgabe 41); die Vorgabe der Firma geht vor.
    Nutzungsstatistik {
        an: bool,
    },
    /// Der Tresor ist nicht lesbar: mit einem leeren beginnen (Paket 3). Die
    /// alten Dateien bleiben als `.broken-<time>` liegen.
    TresorNeuBeginnen,
    /// Eine laufende Einrichtung abbrechen (Paket 3): der Prozess endet, der
    /// Zustand geht zurück auf „Bereit“.
    EinrichtungAbbrechen {
        eintrag: EintragId,
    },
    /// Beim Server nach einer neuen Version fragen (Aufgabe 34).
    UpdatePruefen,
    /// Das angebotene Update laden, prüfen und einspielen (Aufgabe 39).
    UpdateInstallieren,
    /// „Diesem Programm vertrauen“ nach der Rückfrage: genau diese Prüfsumme
    /// im Profil bestätigen. Nur das Fenster kann das – der Server und der
    /// MCP-Endpunkt haben keinen Weg dorthin.
    ProgrammVertrauen {
        eintrag: EintragId,
    },
    /// „Diesem Befehl vertrauen“ nach der Rückfrage: den Fingerabdruck
    /// bestätigen, der auf der Karte stand.
    BefehlVertrauen {
        eintrag: EintragId,
    },
    /// Eine Quiver-App als eigenes Fenster öffnen. Das Fenster holt dafür
    /// beim Kern ein frisches Token (Agent „App · <Name>“).
    AppOeffnen {
        id: String,
    },
    /// Eine App-Datei wählen (oder `Sicht.datei`) und installieren.
    AppHinzufuegen,
    AppKatalog(u64),
    AppBeziehen(String),
    /// Den Eintrag im Startmenü anlegen (`quiver --app <id>`).
    AppInsStartmenue {
        id: String,
    },
    /// Den Ordner der App im Dateimanager zeigen.
    AppOrdnerOeffnen {
        id: String,
    },
    /// Ablage und Startmenü-Eintrag entfernen.
    AppEntfernen {
        id: String,
    },
}

/// Ein Bild: Kopf, Navigation, Seite, Dialog. Gibt die Aktionen zurück, die
/// aus den Eingaben dieses Bildes folgen.
pub fn render(ui: &mut egui::Ui, sicht: &mut Sicht) -> Vec<Aktion> {
    let mut aktionen = Vec::new();
    if sicht.dialog == crate::modell::Dialog::Keiner
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K))
    {
        sicht.seite = Seite::Tools;
        ui.memory_mut(|m| m.request_focus(egui::Id::unique("tools-suche")));
    }
    ansichten::kopf::zeigen(ui, sicht);
    ansichten::seitenleiste::zeigen(ui, sicht);
    egui::CentralPanel::default()
        // Ohne Rand: den setzt die Seite innen (`bausteine::seite`), damit der
        // Scrollbalken am Fensterrand sitzt.
        .frame(egui::Frame::new().fill(sicht.thema.farben().bg_canvas))
        .show(ui, |ui| match sicht.seite {
            Seite::Verbindung => ansichten::verbindung::zeigen(ui, sicht, &mut aktionen),
            Seite::Uebersicht => ansichten::uebersicht::zeigen(ui, sicht, &mut aktionen),
            Seite::Tools => ansichten::tools::zeigen(ui, sicht, &mut aktionen),
            Seite::Apps => ansichten::apps::zeigen(ui, sicht, &mut aktionen),
            Seite::Agenten => ansichten::agenten::zeigen(ui, sicht, &mut aktionen),
            Seite::Protokoll => ansichten::protokoll::zeigen(ui, sicht, &mut aktionen),
        });
    // Der Update-Hinweis schwebt über dem Inhalt (unten rechts), statt ihn
    // nach unten zu schieben (Aufgabe 39).
    aktionen.extend(ansichten::update::zeigen(ui.ctx(), sicht));
    ansichten::dialog::zeigen(ui.ctx(), sicht, &mut aktionen);
    aktionen
}

/// Das Fenster: Kern, Sicht und der Ort, an dem Theme und Sprache liegen.
pub struct Fenster<K: KernZugang> {
    kern: K,
    pub sicht: Sicht,
    /// Ordner für `ui.json`; `None` schreibt nichts (Tests).
    profil: Option<PathBuf>,
    /// Zuletzt angewandtes Theme (egui nur setzen, wenn es sich ändert).
    angewandt: Option<Thema>,
    /// Zuletzt gemerkte Einstellungen (nur dann schreiben).
    gemerkt: Option<Einstellungen>,
    /// Autostart schalten; `None` schreibt nichts (Tests).
    autostart: Option<AutostartSchalter>,
    /// Zuletzt angewandter Autostart (nur bei Änderung schreiben).
    autostart_angewandt: bool,
    /// Das Tray-Symbol, falls die Plattform eines hat.
    tray: Option<Tray>,
    /// Befehle von Tray und zweiter Instanz.
    befehle: Option<Receiver<Befehl>>,
    /// Beenden ist angefordert: dann wird das Fenster nicht mehr festgehalten.
    beenden: bool,
    /// Warum beendet wird (Signal-Faden), damit es im Protokoll steht.
    ende: Option<EndeFahne>,
    /// Wurde die Ursache schon protokolliert (Tray meldet selbst)?
    ende_gemeldet: bool,
    /// Was zuletzt in die Zwischenablage ging – und seit wann (Paket 3).
    zwischenablage: Zwischenablage,
    /// Seit wann der Tausch durch ist (Aufgabe 39): der Hinweis „Neustart“
    /// steht einen Augenblick, dann schließt das Fenster und die neue Fassung
    /// startet.
    getauscht_seit: Option<std::time::Instant>,
    /// Wo das Fenster gerade steht: gezeigt oder weggelegt. Daraus folgt, wie
    /// quiver nach außen auftritt (Dock, Cmd+Tab, Taskleiste oder nur Tray).
    lage: Lage,
    /// Zuletzt angewandter Auftritt — umgeschaltet wird nur bei Wechsel.
    auftritt: Option<Auftritt>,
    /// Wie oft das Weggelegt-Sein beim Start noch durchgesetzt wird. eframe
    /// zeigt ein Fenster nach dem **ersten gezeichneten Bild** von selbst
    /// (siehe [`verstecken_schritte`]), deshalb reicht ein einziges
    /// `Visible(false)` aus dem Anlegen des Fensters nicht.
    verstecken_ausstehend: u8,
    /// Die offenen Quiver-Apps (eigene Fenster).
    apps: crate::apps::Apps,
    /// Muss die Liste der installierten Apps neu gelesen werden?
    apps_veraltet: bool,
}

/// Leert die Zwischenablage nach kurzer Zeit, wenn noch unser Wert darin
/// steht (Paket 3): ein kopiertes Agent-Token soll nicht den ganzen Tag in
/// der Zwischenablage jeder Anwendung liegen.
///
/// Egui kann die Zwischenablage nicht lesen – es kann sie nur beschreiben und
/// über [`egui::ViewportCommand::RequestPaste`] den aktuellen Inhalt als
/// [`egui::Event::Paste`] anfordern. Genau das passiert nach
/// [`ZWISCHENABLAGE_FRIST`]: kommt der eigene Wert zurück, wird sie geleert;
/// steht etwas anderes darin, bleibt es.
#[derive(Debug, Default)]
pub struct Zwischenablage {
    /// Der zuletzt kopierte Wert und der Zeitpunkt (egui-Zeit in Sekunden).
    wert: Option<(String, f64)>,
    /// Wartet auf die Antwort auf `RequestPaste`?
    angefragt: bool,
}

/// So lange bleibt ein kopierter Wert in der Zwischenablage.
pub const ZWISCHENABLAGE_FRIST: f64 = 60.0;
/// So lange wird nach der Anfrage auf die Antwort gewartet.
const ANTWORT_FRIST: f64 = 5.0;

impl Zwischenablage {
    /// Den Inhalt dieses Bildes mitlesen: was kopiert wurde, wird gemerkt.
    fn beobachten(&mut self, ctx: &egui::Context, jetzt: f64) {
        let kopiert: Vec<String> = ctx.output(|ausgabe| {
            ausgabe
                .commands
                .iter()
                .filter_map(|befehl| match befehl {
                    egui::OutputCommand::CopyText(text) => Some(text.clone()),
                    _ => None,
                })
                .collect()
        });
        if let Some(text) = kopiert.last() {
            if !text.is_empty() {
                self.wert = Some((text.clone(), jetzt));
                self.angefragt = false;
            }
        }
    }

    /// Die Antwort auf `RequestPaste` auswerten und nach der Frist leeren.
    fn pflegen(&mut self, ctx: &egui::Context, jetzt: f64) {
        let eingefuegt = ctx.input(|eingabe| {
            eingabe.events.iter().find_map(|ereignis| match ereignis {
                egui::Event::Paste(text) => Some(text.clone()),
                _ => None,
            })
        });
        if let Some(text) = eingefuegt {
            if let Some((wert, _)) = &self.wert {
                if &text == wert {
                    // Noch unser Wert: leeren.
                    ctx.copy_text(String::new());
                    self.wert = None;
                    self.angefragt = false;
                    return;
                }
            }
        }
        let Some((_, seit)) = &self.wert else {
            return;
        };
        let alter = jetzt - seit;
        if !self.angefragt && alter >= ZWISCHENABLAGE_FRIST {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            self.angefragt = true;
        } else if self.angefragt && alter >= ZWISCHENABLAGE_FRIST + ANTWORT_FRIST {
            // Keine Antwort (keine Zwischenablage auf dieser Plattform): dann
            // bleibt es, wie es ist – wir wissen es nicht besser.
            self.wert = None;
            self.angefragt = false;
        }
    }
}

impl<K: KernZugang> Fenster<K> {
    pub fn neu(kern: K, sicht: Sicht, profil: Option<PathBuf>) -> Self {
        Self {
            autostart_angewandt: sicht.autostart,
            kern,
            sicht,
            profil,
            angewandt: None,
            gemerkt: None,
            autostart: None,
            tray: None,
            befehle: None,
            beenden: false,
            ende: None,
            ende_gemeldet: false,
            zwischenablage: Zwischenablage::default(),
            getauscht_seit: None,
            // Von Hand gestartet zeigt quiver sein Fenster; `--background`
            // sagt es anders (siehe [`Fenster::mit_lage`]).
            lage: Lage::Gezeigt,
            auftritt: None,
            verstecken_ausstehend: 0,
            apps: crate::apps::Apps::default(),
            apps_veraltet: true,
        }
    }

    /// Die Ursache für ein Ende aus einem Signal-Faden übernehmen.
    pub fn mit_ende(mut self, fahne: EndeFahne) -> Self {
        self.ende = Some(fahne);
        self
    }

    /// Wie der Autostart geschaltet wird (im Betrieb die Systemdatei).
    pub fn mit_autostart(mut self, schalter: AutostartSchalter) -> Self {
        self.autostart = Some(schalter);
        self
    }

    /// Wo das Fenster beginnt: gezeigt (Doppelklick, `open`) oder weggelegt
    /// (`--background`, Autostart). Der Auftritt ist damit schon gesetzt —
    /// `main` wendet ihn beim Anlegen der Anwendung an; danach wird nur bei
    /// Wechsel umgeschaltet (Accessory → Regular verliert sonst manchmal die
    /// Menüleiste).
    pub fn mit_lage(mut self, lage: Lage) -> Self {
        self.lage = lage;
        self.auftritt = Some(Auftritt::aus_lage(lage));
        // Ein Start im Hintergrund muss das Verstecken zweimal durchsetzen;
        // `with_visible(false)` allein gilt nur bis zum ersten Bild.
        self.verstecken_ausstehend = if lage == Lage::Weggelegt {
            VERSTECKEN_SCHRITTE
        } else {
            0
        };
        self
    }

    /// Der Auftritt nach außen folgt der Lage des Fensters: offen im Dock und
    /// in der Taskleiste, weggelegt nur im Tray (macOS schaltet dafür die
    /// Aktivierungsrichtlinie um, sonst folgt die Taskleiste dem Fenster).
    fn auftritt_pflegen(&mut self) {
        let auftritt = Auftritt::aus_lage(self.lage);
        if self.auftritt == Some(auftritt) {
            return;
        }
        auftritt::anwenden(auftritt);
        self.auftritt = Some(auftritt);
    }

    /// Tray-Symbol und die Befehle, die es (und eine zweite Instanz) schickt.
    pub fn mit_tray(mut self, tray: Option<Tray>, befehle: Receiver<Befehl>) -> Self {
        self.tray = tray;
        self.befehle = Some(befehle);
        self
    }

    /// Das Tray-Menü folgt aus dem Modell (reine Funktion in [`crate::logik`]).
    fn tray_pflegen(&self) {
        let Some(tray) = &self.tray else {
            return;
        };
        tray.setzen(crate::logik::tray_menu(
            &self.sicht.modell,
            self.sicht.autostart,
            self.sicht.sprache,
        ));
        tray.auffrischen();
    }

    /// Das Verstecken beim Start durchsetzen (siehe [`verstecken_schritte`]).
    ///
    /// Läuft **vor** den Befehlen aus Tray und zweiter Instanz: kommt im selben
    /// Bild ein „Fenster zeigen“, gewinnt es.
    fn verstecken_pflegen(&mut self, ctx: &egui::Context) {
        if self.lage != Lage::Weggelegt {
            self.verstecken_ausstehend = 0;
            return;
        }
        let (ausstehend, nochmal) = verstecken_schritte(self.verstecken_ausstehend);
        self.verstecken_ausstehend = ausstehend;
        if ausstehend == 0 && !nochmal {
            return;
        }
        // Nur, wo wirklich versteckt wird: unter Wayland wird minimiert, und
        // ein wiederholtes Minimieren käme dem Benutzer in die Quere.
        if tray::weglegen_befehl() == egui::ViewportCommand::Visible(false) {
            tray::weglegen(ctx);
        }
        if nochmal {
            // Ein Bild mehr, in dem dasselbe noch einmal steht: eframe zeigt
            // das Fenster nach dem ersten gezeichneten Bild (siehe
            // [`VERSTECKEN_SCHRITTE`]).
            ctx.request_repaint();
        }
    }

    /// Befehle ausführen, die nicht aus dem Fenster kommen: Tray und zweite
    /// Instanz. Sie müssen auch dann ankommen, wenn nichts zu sehen ist.
    fn befehle_ausfuehren(&mut self, ctx: &egui::Context) {
        let Some(empfaenger) = &self.befehle else {
            return;
        };
        let befehle: Vec<Befehl> = empfaenger.try_iter().collect();
        for befehl in befehle {
            match befehl {
                Befehl::Zeigen => {
                    // Erst die Richtlinie (`Regular`), dann aktivieren, dann
                    // das Fenster zeigen — in dieser Reihenfolge fehlt nach dem
                    // Wechsel weder Menüleiste noch Fokus.
                    self.lage = Lage::Gezeigt;
                    self.auftritt_pflegen();
                    tray::zeigen(ctx);
                }
                Befehl::AutostartUmschalten => {
                    // Vorgabe der Firma (Aufgabe 34): der Autostart ist gesetzt.
                    if self.sicht.modell.vorgaben.autostart.is_some() {
                        self.sicht.hinweis = Some(crate::texte::t(
                            self.sicht.sprache,
                            "vorgabe.autostart_fest",
                        ));
                    } else {
                        self.sicht.autostart = !self.sicht.autostart;
                    }
                }
                // Nachtrag zu Aufgabe 37: „Tools aktualisieren“ im Tray.
                Befehl::ToolsAktualisieren => {
                    if matches!(
                        self.sicht.modell.verbindung,
                        quiver_client::Verbindung::Verbunden { .. }
                    ) {
                        if let Err(fehler) = self.kern.tools_aktualisieren() {
                            self.sicht.hinweis = Some(format!("{fehler:#}"));
                        }
                    } else {
                        // Ohne Verbindung ein klarer Satz statt einer Anfrage,
                        // die ins Leere ginge.
                        self.sicht.hinweis =
                            Some(crate::texte::t(self.sicht.sprache, "tools.ohne_verbindung"));
                    }
                }
                Befehl::AppOeffnen(id) => self.app_oeffnen(ctx, &id),
                Befehl::Beenden => self.beenden_anfordern(ctx, EndeGrund::Tray),
            }
        }
    }

    /// quiver wirklich beenden: Ursache ins Protokoll, Kern anhalten, Fenster
    /// schließen. Ein zweiter Aufruf tut nichts.
    fn beenden_anfordern(&mut self, ctx: &egui::Context, grund: EndeGrund) {
        if self.beenden {
            return;
        }
        grund.protokollieren();
        self.ende_gemeldet = true;
        self.kern.beenden();
        self.beenden = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// Das Fenster in den Tray legen; quiver läuft weiter.
    fn weglegen(&mut self, ctx: &egui::Context) {
        EndeGrund::FensterWeggelegt.protokollieren();
        tray::weglegen(ctx);
        self.lage = Lage::Weggelegt;
    }

    /// Den Autostart im System nachziehen. Der Haken zeigt, was dort steht:
    /// scheitert das Schreiben, springt er zurück.
    fn autostart_pflegen(&mut self) {
        if self.sicht.autostart == self.autostart_angewandt {
            return;
        }
        let Some(schalter) = &self.autostart else {
            self.autostart_angewandt = self.sicht.autostart;
            return;
        };
        match schalter(self.sicht.autostart) {
            Ok(()) => self.autostart_angewandt = self.sicht.autostart,
            Err(fehler) => {
                self.sicht.autostart = self.autostart_angewandt;
                self.sicht.hinweis = Some(format!("Autostart nicht änderbar: {fehler:#}"));
            }
        }
    }

    /// Die Protokollseite holt ihre Zeilen beim Kern (Aufgabe 17) — nur dort,
    /// nur wenn sie offen ist und nur, wenn sich Zähler oder Filter geändert
    /// haben. Hat der User gescrollt, bleibt die Liste stehen.
    fn protokoll_nachladen(&mut self) {
        if self.sicht.seite == Seite::Uebersicht {
            let stand = self.kern.protokoll_stand();
            if self.sicht.letzte_version != Some(stand) {
                self.sicht.letzte = self.kern.protokoll(&quiver_client::protokoll::Filter {
                    anzahl: Some(3),
                    ..Default::default()
                });
                self.sicht.letzte_version = Some(stand);
            }
        }
        if self.sicht.seite != Seite::Protokoll {
            return;
        }
        let filter = crate::logik::protokoll_filter(&self.sicht.protokoll_eingaben);
        let stand = self.kern.protokoll_stand();
        let filter_neu = self.sicht.protokoll_gefiltert.as_ref() != Some(&filter);
        let daten_neu = stand != self.sicht.protokoll_stand;
        if filter_neu {
            // Ein neuer Filter beginnt oben — die alte Scrollposition gilt nicht.
            self.sicht.protokoll_gescrollt = false;
        }
        if filter_neu || (daten_neu && !self.sicht.protokoll_gescrollt) {
            self.sicht.aufrufe = self.kern.protokoll(&filter);
            self.sicht.protokoll_stand = stand;
            self.sicht.protokoll_gefiltert = Some(filter);
        }

        // Die Prozesszeilen: nur im Reiter „Tool-Logs“ und nur für den
        // gewählten Eintrag.
        if self.sicht.protokoll_reiter != crate::modell::ProtokollReiter::ToolLogs {
            return;
        }
        let log_filter = crate::logik::log_filter(&self.sicht.protokoll_eingaben.suche);
        let paar = (self.sicht.log_eintrag.clone(), log_filter);
        if self.sicht.log_gefiltert.as_ref() == Some(&paar) && self.sicht.log_stand == stand {
            return;
        }
        self.sicht.log_zeilen = match &paar.0 {
            Some(eintrag) => self.kern.prozess_log(eintrag, &paar.1),
            None => Vec::new(),
        };
        self.sicht.log_gefiltert = Some(paar);
        self.sicht.log_stand = stand;
    }

    /// Ein Bild: Modell holen, Meldungen einsammeln, zeichnen, Aktionen abgeben.
    pub fn bild(&mut self, ui: &mut egui::Ui) {
        let zeit = ui.input(|eingabe| eingabe.time);
        self.zwischenablage.pflegen(ui.ctx(), zeit);
        self.sicht.modell_setzen(self.kern.modell());
        for meldung in self.kern.meldungen() {
            self.sicht.melden(meldung);
        }
        self.protokoll_nachladen();
        // Theme und Sprache gehören ins Profil, nicht nur in den Speicher.
        let einstellungen = self.sicht.einstellungen();
        if self.gemerkt.as_ref() != Some(&einstellungen) {
            if self.angewandt != Some(einstellungen.thema()) {
                thema::anwenden(ui.ctx(), einstellungen.thema());
                self.angewandt = Some(einstellungen.thema());
            }
            if let Some(ordner) = &self.profil {
                if let Err(fehler) = einstellungen.speichern(ordner) {
                    tracing::warn!("Oberflächen-Einstellungen nicht speicherbar: {fehler}");
                }
            }
            self.gemerkt = Some(einstellungen);
        }

        for aktion in render(ui, &mut self.sicht) {
            // Ein neuer Versuch räumt den alten Fehler weg: er ist nicht mehr
            // der Stand der Dinge. Ein Ergebnis gilt genauso nur bis zur
            // nächsten Aktion.
            self.sicht.hinweis = None;
            self.sicht.ergebnis = None;
            // Einen Hilfe-Link oder die Anmeldeseite öffnet das Fenster
            // selbst: der Standardbrowser hängt am Fenster (egui-winit führt
            // `OpenUrl` aus), nicht am Kern. Damit braucht es keine weitere
            // Abhängigkeit.
            match &aktion {
                Aktion::Diagnose => {
                    if let Some(pfad) = self.sicht.datei.take().or_else(|| {
                        rfd::FileDialog::new()
                            .set_file_name("quiver-diagnose.txt")
                            .save_file()
                    }) {
                        match quiver_client::rechte::schreiben_atomar(
                            &pfad,
                            crate::logik::diagnose(&self.sicht.modell).as_bytes(),
                        ) {
                            Ok(()) => {
                                self.sicht.ergebnis =
                                    Some(crate::texte::t(self.sicht.sprache, "start.gespeichert"))
                            }
                            Err(e) => self.sicht.hinweis = Some(e.to_string()),
                        }
                    }
                    continue;
                }
                // Weglegen und Beenden gehören dem Fenster, nicht dem Kern (#96).
                Aktion::InDenTray => {
                    self.weglegen(ui.ctx());
                    continue;
                }
                Aktion::Beenden => {
                    self.beenden_anfordern(ui.ctx(), EndeGrund::ModQ);
                    continue;
                }
                Aktion::LinkOeffnen(url) | Aktion::BrowserOeffnen(url) => {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    continue;
                }
                // Apps verwaltet das Fenster selbst: Ablage und Fenster
                // gehören zu diesem Gerät, nicht zum Kern.
                Aktion::AppOeffnen { .. }
                | Aktion::AppBeziehen(_)
                | Aktion::AppHinzufuegen
                | Aktion::AppInsStartmenue { .. }
                | Aktion::AppOrdnerOeffnen { .. }
                | Aktion::AppEntfernen { .. }
                    if self.profil.is_some() =>
                {
                    self.app_aktion(ui.ctx(), aktion);
                    continue;
                }
                _ => {}
            }
            self.kern.ausfuehren(aktion);
        }
        self.apps_lesen();
        self.autostart_pflegen();
        self.zwischenablage.beobachten(ui.ctx(), zeit);
        self.neustart_pflegen(ui.ctx(), zeit);
    }

    /// Die Liste der installierten Apps nachziehen – nur auf der Seite Apps
    /// und nur, wenn sich etwas geändert haben kann. „Offen“ stimmt immer.
    fn apps_lesen(&mut self) {
        // Ohne Profil (Tests) liest das Fenster nichts vom Datenträger: die
        // Liste steht dann schon in der Sicht.
        if self.profil.is_none() {
            return;
        }
        for id in self.apps.beendete() {
            self.kern.app_entziehen(&id);
        }
        if !matches!(self.sicht.seite, Seite::Apps | Seite::Uebersicht) {
            self.apps_veraltet = true;
            return;
        }
        if self.apps_veraltet {
            self.apps_veraltet = false;
            self.sicht.apps = quiver_app::verknuepfung::liste()
                .into_iter()
                .map(|eintrag| {
                    let d = &eintrag.app.datei;
                    crate::modell::AppKarte {
                        id: d.id.clone(),
                        name: d.name.clone(),
                        beschreibung: d.description.clone(),
                        icon: d.icon.clone(),
                        tools: d.tools.iter().map(|w| w.name.clone()).collect(),
                        ordner: eintrag.ordner,
                        im_startmenue: eintrag.im_startmenue,
                        offen: false,
                    }
                })
                .collect();
        }
        for karte in &mut self.sicht.apps {
            karte.offen = self.apps.ist_offen(&karte.id);
        }
    }

    /// Eine installierte App öffnen: lesen, Zugang beim Kern holen (frisches
    /// Token), eigenen Prozess starten und ihm den Zugang über stdin geben.
    fn app_oeffnen(&mut self, _ctx: &egui::Context, id: &str) {
        if self.apps.ist_offen(id) {
            return;
        }
        let ergebnis = quiver_app::verknuepfung::lesen(id).and_then(|app| {
            let token = if app.datei.tools.is_empty() {
                None
            } else {
                Some(
                    self.kern
                        .app_zugang(
                            id,
                            &app.datei.name,
                            app.datei.tools.iter().map(|w| w.name.clone()).collect(),
                        )
                        .map_err(|e| format!("{e:#}"))?,
                )
            };
            self.apps
                .starten(id, &self.sicht.modell.endpunkt, token.as_deref())
                .inspect_err(|_| self.kern.app_entziehen(id))
        });
        if let Err(fehler) = ergebnis {
            self.sicht.hinweis = Some(fehler);
        }
        self.apps_veraltet = true;
    }

    /// Was die Seite Apps anstößt.
    fn app_aktion(&mut self, ctx: &egui::Context, aktion: Aktion) {
        use quiver_app::verknuepfung;
        let sprache = self.sicht.sprache;
        let name_von = |id: &str| {
            verknuepfung::lesen(id)
                .map(|app| app.datei.name)
                .unwrap_or_else(|_| id.to_string())
        };
        let ergebnis: Result<Option<String>, String> = match aktion {
            Aktion::AppOeffnen { id } => {
                self.app_oeffnen(ctx, &id);
                Ok(None)
            }
            Aktion::AppBeziehen(id) => {
                let crate::modell::AppKatalog::Fertig(liste) = &self.sicht.katalog else {
                    return;
                };
                let Some(angebot) = liste.iter().find(|a| a.id == id) else {
                    return;
                };
                if self.apps.ist_offen(&id) {
                    return;
                }
                if crate::apps::lokales_paket(&id).as_ref() != Ok(&angebot.lokal) {
                    Err(crate::texte::t(sprache, "apps.katalog_geaendert"))
                } else {
                    verknuepfung::installieren(
                        &angebot.paket,
                        None,
                        verknuepfung::Start::UeberClient,
                    )
                    .map(|_| {
                        self.kern.app_entziehen(&id);
                        Some(crate::texte::tf(
                            sprache,
                            "apps.hinzugefuegt",
                            &[&angebot.name],
                        ))
                    })
                }
            }
            Aktion::AppHinzufuegen => {
                let pfad = self.sicht.datei.take().or_else(|| {
                    rfd::FileDialog::new()
                        .set_title(crate::texte::t(sprache, "apps.datei_waehlen"))
                        .add_filter("Quiver-App", &["json"])
                        .pick_file()
                });
                match pfad {
                    None => Ok(None),
                    Some(pfad) => std::fs::read_to_string(&pfad)
                        .map_err(|e| format!("{}: {e}", pfad.display()))
                        .and_then(|roh| {
                            let app = quiver_app::paket::lesen(&roh)?;
                            verknuepfung::installieren(
                                &roh,
                                None,
                                verknuepfung::Start::UeberClient,
                            )?;
                            self.kern.app_entziehen(&app.datei.id);
                            Ok(Some(crate::texte::tf(
                                sprache,
                                "apps.hinzugefuegt",
                                &[&app.datei.name],
                            )))
                        }),
                }
            }
            Aktion::AppInsStartmenue { id } => verknuepfung::ordner(&id)
                .ok_or_else(|| "kein Datenordner".to_string())
                .and_then(|ordner| {
                    std::fs::read_to_string(ordner.join("app.json")).map_err(|e| e.to_string())
                })
                .and_then(|roh| {
                    verknuepfung::installieren(&roh, None, verknuepfung::Start::UeberClient)?;
                    Ok(Some(crate::texte::tf(
                        sprache,
                        "apps.verknuepft",
                        &[&name_von(&id)],
                    )))
                }),
            Aktion::AppOrdnerOeffnen { id } => {
                if let Some(ordner) = verknuepfung::ordner(&id) {
                    ctx.open_url(egui::OpenUrl::new_tab(format!(
                        "file://{}",
                        ordner.display()
                    )));
                }
                Ok(None)
            }
            Aktion::AppEntfernen { id } => {
                let name = name_von(&id);
                self.kern.app_entziehen(&id);
                verknuepfung::entfernen(&id)
                    .map(|()| Some(crate::texte::tf(sprache, "apps.entfernt", &[&name])))
            }
            _ => Ok(None),
        };
        if matches!(ergebnis, Ok(Some(_))) {
            self.sicht.katalog = crate::modell::AppKatalog::Leer;
            self.sicht.katalog_anfrage += 1;
        }
        match ergebnis {
            Ok(Some(text)) => self.sicht.ergebnis = Some(text),
            Ok(None) => {}
            Err(fehler) => self.sicht.hinweis = Some(fehler),
        }
        self.apps_veraltet = true;
    }

    /// Nach dem Tausch: den Hinweis kurz stehen lassen, dann schließen.
    ///
    /// Das Schließen hält den Kern an (`on_exit`) und gibt das Profil frei;
    /// erst danach startet [`crate::main`] die neue Fassung. Vorher wäre es
    /// eine zweite Instanz, die sich sofort wieder beendet.
    fn neustart_pflegen(&mut self, ctx: &egui::Context, zeit: f64) {
        let getauscht = matches!(self.sicht.modell.update, UpdateLage::Getauscht { .. });
        if !getauscht {
            self.getauscht_seit = None;
            return;
        }
        let seit = *self
            .getauscht_seit
            .get_or_insert_with(std::time::Instant::now);
        if seit.elapsed() < NEUSTART_ANZEIGE {
            ctx.request_repaint_after(NEUSTART_ANZEIGE - seit.elapsed());
            return;
        }
        let _ = zeit;
        if !self.beenden {
            self.beenden = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

/// So lange steht „Quiver startet neu“ da, bevor das Fenster schließt.
pub const NEUSTART_ANZEIGE: std::time::Duration = std::time::Duration::from_millis(1200);

/// So oft setzt quiver das Verstecken beim Start durch.
///
/// eframe macht ein Fenster nach dem **ersten gezeichneten Bild** von selbst
/// sichtbar (`epi_integration::post_rendering`: „We keep hidden until we've
/// painted something“) — `ViewportBuilder::with_visible(false)` gilt also nur
/// bis dahin. In eframe 0.37 werden die Befehle eines Bildes **nach** dem
/// Zeichnen angewandt, ein `Visible(false)` aus dem ersten Bild genügt deshalb
/// schon. Verlassen wollen wir uns darauf nicht: die Reihenfolge ist eframes
/// Sache und kann sich mit der nächsten Fassung ändern. Deshalb steht das
/// Verstecken in **zwei** Bildern, und das zweite wird dafür angestoßen. Ein
/// drittes braucht es nicht — `post_rendering` läuft nur einmal.
pub const VERSTECKEN_SCHRITTE: u8 = 2;

/// Ein Schritt davon: `(was noch aussteht, ob ein weiteres Bild nötig ist)`.
///
/// Reine Funktion, damit die Reihenfolge ohne Fenster prüfbar ist.
pub fn verstecken_schritte(ausstehend: u8) -> (u8, bool) {
    match ausstehend {
        0 => (0, false),
        1 => (0, false),
        rest => (rest - 1, true),
    }
}

impl<K: KernZugang> eframe::App for Fenster<K> {
    /// Läuft auch, wenn das Fenster weggelegt ist (Tray, zweite Instanz).
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.verstecken_pflegen(ctx);
        self.befehle_ausfuehren(ctx);
        self.auftritt_pflegen();
        self.tray_pflegen();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.befehle_ausfuehren(&ctx);
        // Strg+Q/Cmd+Q beendet (#96). Es kommt vor dem Schließen dran: meldet
        // das System im selben Bild ein Schließen, hält es niemand mehr fest.
        if mod_q_gedrueckt(&ctx) {
            self.beenden_anfordern(&ctx, EndeGrund::ModQ);
        }
        // Schließen legt das Fenster weg — dann verschwindet quiver auch aus
        // Dock und Taskleiste und bleibt nur im Tray. Beim ersten Mal erklärt
        // ein Dialog das, und das Fenster bleibt stehen.
        if schliessen_abfangen(&ctx, self.beenden) && self.sicht.schliessen_anfragen() {
            self.weglegen(&ctx);
        }
        self.auftritt_pflegen();
        self.bild(ui);
        self.tray_pflegen();
    }

    /// Letzter Halt: Kern sauber anhalten (Fenster zu, Beenden aus dem Tray).
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if !self.ende_gemeldet {
            match self.ende.as_ref().and_then(EndeFahne::grund) {
                Some(grund) => grund.protokollieren(),
                None => EndeGrund::FensterBeendet.protokollieren(),
            }
        }
        self.kern.beenden();
    }
}

/// Fenster schließen heißt nicht Programm beenden: der Kern läuft im Tray
/// weiter (Aufgabe 08). Das Schließen wird abgefangen; ob das Fenster dann
/// weggelegt wird oder erst der Dialog kommt (#96), entscheidet der Aufrufer.
/// Nur wenn das Beenden schon angefordert ist (Tray-Menü, Strg+Q/Cmd+Q),
/// bleibt es beim Schließen — sonst käme das Programm nie zum Ende.
///
/// Gibt zurück, ob abgefangen wurde.
pub fn schliessen_abfangen(ctx: &egui::Context, beenden: bool) -> bool {
    if beenden || !ctx.input(|i| i.viewport().close_requested()) {
        return false;
    }
    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
    true
}

/// Wurde in diesem Bild Strg+Q (Cmd+Q auf dem Mac) gedrückt? Das beendet
/// quiver (#96) – wie „Beenden“ im Tray-Menü.
pub fn mod_q_gedrueckt(ctx: &egui::Context) -> bool {
    // Die Modifikatoren stehen am Tastenereignis; `InputState::modifiers`
    // allein ist bei einer Attrappe (und beim ersten Bild) nicht gesetzt.
    ctx.input(|i| {
        i.events.iter().any(|ereignis| {
            matches!(
                ereignis,
                egui::Event::Key {
                    key: egui::Key::Q,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.command
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Der Hintergrundstart versteckt das Fenster in zwei Bildern: eframe zeigt
    /// es nach dem ersten gezeichneten Bild von selbst (siehe
    /// [`VERSTECKEN_SCHRITTE`]). Geprüft wird die Reihenfolge der Schritte.
    #[test]
    fn der_hintergrundstart_versteckt_in_zwei_bildern() {
        assert_eq!(VERSTECKEN_SCHRITTE, 2);
        // Erstes Bild: verstecken und das nächste anstoßen.
        assert_eq!(verstecken_schritte(VERSTECKEN_SCHRITTE), (1, true));
        // Zweites Bild: verstecken, danach ist Ruhe.
        assert_eq!(verstecken_schritte(1), (0, false));
        // Und danach wird nichts mehr angefasst (kein Dauerzeichnen).
        assert_eq!(verstecken_schritte(0), (0, false));
    }

    #[test]
    fn aktionen_sind_vergleichbar() {
        // Der Test vergleicht Aktionen mit dem, was die Attrappe bekommen hat.
        let a = Aktion::AgentKoppeln { name: "pi".into() };
        assert_eq!(a.clone(), a);
        assert_ne!(a, Aktion::Abmelden);
        assert_ne!(
            Aktion::EintragAnmelden {
                eintrag: EintragId::neu("postfach")
            },
            Aktion::EintragAbmelden {
                eintrag: EintragId::neu("postfach")
            },
            "anmelden und abmelden sind zwei Aktionen"
        );
        assert_ne!(
            Aktion::EintragAnmelden {
                eintrag: EintragId::neu("postfach")
            },
            Aktion::EintragEinrichten {
                eintrag: EintragId::neu("postfach")
            },
            "anmelden und einrichten sind zwei Aktionen"
        );
        assert_ne!(
            Aktion::LinkOeffnen("https://wiki.example".into()),
            Aktion::LinkOeffnen("https://wiki.example/zwei".into()),
            "die Adresse gehört zur Aktion"
        );
        assert_ne!(
            Aktion::ZugangLoeschen {
                eintrag: EintragId::neu("ssh"),
                name: "web-01".into(),
            },
            Aktion::ZugangGeheimLoeschen {
                eintrag: EintragId::neu("ssh"),
                name: "web-01".into(),
                feld: "anmelde_passwort".into(),
            },
            "ein Geheimnis löschen ist nicht den Zugang löschen"
        );
    }

    /// Ein Bild mit „das Fenster will schließen" — wie es der Fensterrahmen
    /// meldet. Geprüft wird, welche Befehle daraus folgen.
    fn schliessen(beenden: bool) -> Vec<egui::ViewportCommand> {
        let ctx = egui::Context::default();
        quiver_oberflaeche::einrichten(&ctx);
        let mut eingabe = egui::RawInput::default();
        eingabe
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .expect("Wurzel-Fenster")
            .events
            .push(egui::ViewportEvent::Close);
        let mut ausgabe = ctx.run_ui(eingabe, |ui| {
            schliessen_abfangen(ui.ctx(), beenden);
        });
        let befehle = ausgabe.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .clone();
        // Ohne Zeichner nimmt niemand die Texturen ab.
        ausgabe.textures_delta.clear();
        befehle
    }

    #[test]
    fn fenster_schliessen_wird_abgefangen() {
        let befehle = schliessen(false);
        assert!(
            befehle.contains(&egui::ViewportCommand::CancelClose),
            "das Schließen wird abgefangen: {befehle:?}"
        );
    }

    /// Ein Bild mit einem Tastendruck Q und den gegebenen Modifikatoren.
    fn q_gedrueckt(modifiers: egui::Modifiers) -> bool {
        let ctx = egui::Context::default();
        quiver_oberflaeche::einrichten(&ctx);
        let mut eingabe = egui::RawInput::default();
        eingabe.events.push(egui::Event::Key {
            key: egui::Key::Q,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        });
        let mut gedrueckt = false;
        let mut ausgabe = ctx.run_ui(eingabe, |ui| {
            gedrueckt = mod_q_gedrueckt(ui.ctx());
        });
        ausgabe.textures_delta.clear();
        gedrueckt
    }

    /// Strg+Q/Cmd+Q beendet quiver (#96); ein Q allein ist Text.
    #[test]
    fn mod_q_wird_erkannt_q_allein_nicht() {
        assert!(q_gedrueckt(egui::Modifiers::COMMAND));
        assert!(!q_gedrueckt(egui::Modifiers::NONE));
        assert!(!q_gedrueckt(egui::Modifiers::SHIFT));
    }

    #[test]
    fn beenden_schliesst_wirklich() {
        let befehle = schliessen(true);
        assert!(
            !befehle.contains(&egui::ViewportCommand::CancelClose),
            "beim Beenden darf nichts abgefangen werden: {befehle:?}"
        );
    }

    /// Nach `ZWISCHENABLAGE_FRIST` wird die Zwischenablage geleert – aber nur,
    /// wenn noch unser Wert darin steht (Paket 3).
    #[test]
    fn die_zwischenablage_wird_nach_einer_minute_geleert() {
        let ctx = egui::Context::default();
        quiver_oberflaeche::einrichten(&ctx);
        let mut zwischenablage = Zwischenablage {
            wert: Some(("qvr_token".to_string(), 0.0)),
            angefragt: false,
        };

        // Vor der Frist passiert nichts.
        let mut ausgabe = ctx.run_ui(egui::RawInput::default(), |_ui| {
            zwischenablage.pflegen(&ctx, ZWISCHENABLAGE_FRIST - 1.0);
        });
        assert!(
            !ausgabe.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .contains(&egui::ViewportCommand::RequestPaste),
            "vor der Frist wird nichts angefragt"
        );
        ausgabe.textures_delta.clear();

        // Nach der Frist wird der Inhalt angefragt.
        let mut ausgabe = ctx.run_ui(egui::RawInput::default(), |_ui| {
            zwischenablage.pflegen(&ctx, ZWISCHENABLAGE_FRIST + 1.0);
        });
        assert!(
            ausgabe.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .contains(&egui::ViewportCommand::RequestPaste),
            "der Inhalt wird angefragt"
        );
        ausgabe.textures_delta.clear();
        assert!(zwischenablage.angefragt);

        // Noch unser Wert: die Zwischenablage wird geleert.
        let mut eingabe = egui::RawInput::default();
        eingabe
            .events
            .push(egui::Event::Paste("qvr_token".to_string()));
        let mut ausgabe = ctx.run_ui(eingabe, |_ui| {
            zwischenablage.pflegen(&ctx, ZWISCHENABLAGE_FRIST + 2.0);
        });
        let geleert =
            ausgabe.platform_output.commands.iter().any(
                |befehl| matches!(befehl, egui::OutputCommand::CopyText(text) if text.is_empty()),
            );
        assert!(geleert, "die Zwischenablage ist geleert");
        assert_eq!(zwischenablage.wert, None);
        ausgabe.textures_delta.clear();
    }

    /// Steht etwas anderes in der Zwischenablage, bleibt es.
    #[test]
    fn ein_fremder_wert_in_der_zwischenablage_bleibt() {
        let ctx = egui::Context::default();
        quiver_oberflaeche::einrichten(&ctx);
        let mut zwischenablage = Zwischenablage {
            wert: Some(("qvr_token".to_string(), 0.0)),
            angefragt: true,
        };
        let mut eingabe = egui::RawInput::default();
        eingabe
            .events
            .push(egui::Event::Paste("etwas anderes".to_string()));
        let mut ausgabe = ctx.run_ui(eingabe, |_ui| {
            zwischenablage.pflegen(&ctx, ZWISCHENABLAGE_FRIST + 2.0);
        });
        let geleert =
            ausgabe.platform_output.commands.iter().any(
                |befehl| matches!(befehl, egui::OutputCommand::CopyText(text) if text.is_empty()),
            );
        assert!(!geleert, "ein fremder Wert bleibt stehen");
        ausgabe.textures_delta.clear();
    }
}
