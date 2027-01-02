// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Reine Funktionen der Oberfläche (AGENTS.md §2.4): welche Seite gilt,
//! welche Farbe ein Zustand hat, was in einem Feld steht, welche Schnipsel
//! ein Agent bekommt. Ohne egui, mit Tests — die Ansichten rufen nur hier auf.

use std::time::Duration;

use quiver_client::protokoll::{Status, Zeitraum};
use quiver_client::{
    protokoll, AnmeldeZustand, Aufruf, EinrichtZustand, EintragSicht, Modell, TestZustand,
    Verbindung, VorschauArt, VorschauEintrag, ZugaengeSicht, ZugangSicht, Zusammenfassung,
};
use quiver_domain::{
    link_aufloesen, zugangsname_gueltig, EintragId, Feld, FeldArt, FeldLink, Quelle, Werte,
};
use quiver_protocol::EintragZustand;

use crate::modell::{Eingabewert, Feldeingabe, Feldvorgabe, ProtokollEingaben, Seite};
use crate::texte::{t, tf, Sprache};
use crate::thema::Ton;
use quiver_client::protokoll::Filter as ProtokollFilter;

/// Die Startseite: solange kein Server eingebunden ist, führt der Weg über
/// die Verbindung; danach steht die Arbeit (Tools) vorn.
pub fn startseite(modell: &Modell) -> Seite {
    match modell.verbindung {
        Verbindung::NichtEingebunden
        | Verbindung::WartetAufBrowser { .. }
        | Verbindung::NeuAnmelden { .. }
        | Verbindung::AnmeldeFehler { .. } => Seite::Verbindung,
        _ => Seite::Uebersicht,
    }
}

/// Welche Seite nach einem Wechsel der Verbindung gilt. Fällt die Verbindung
/// auf „nicht eingebunden" zurück, ist die Verbindungsseite die einzige, die
/// noch etwas anbietet; gelingt das Einbinden, geht es zu den Tools.
pub fn seite_nach_wechsel(vorher: &Verbindung, nachher: &Verbindung, aktuell: Seite) -> Seite {
    match nachher {
        Verbindung::NichtEingebunden
        | Verbindung::WartetAufBrowser { .. }
        | Verbindung::NeuAnmelden { .. }
        | Verbindung::AnmeldeFehler { .. } => Seite::Verbindung,
        Verbindung::Verbindet { .. } | Verbindung::Verbunden { .. }
            if matches!(
                vorher,
                Verbindung::NichtEingebunden
                    | Verbindung::WartetAufBrowser { .. }
                    | Verbindung::NeuAnmelden { .. }
                    | Verbindung::AnmeldeFehler { .. }
            ) =>
        {
            if matches!(nachher, Verbindung::Verbunden { .. }) {
                Seite::Tools
            } else {
                Seite::Verbindung
            }
        }
        _ => aktuell,
    }
}

/// Bedeutung des Zustands eines Eintrags (ok, warn, error, leise).
///
/// „Am Gerät abgeschaltet“ ist **kein** Problem: es ist die Wahl des Users.
/// Ein unbekannter Zustand (neuere Gegenseite) bleibt ebenfalls neutral.
pub fn zustand_ton(zustand: &EintragZustand) -> Ton {
    match zustand {
        EintragZustand::Laeuft { .. } => Ton::Gut,
        EintragZustand::WartetAufWerte { .. } => Ton::Warnung,
        EintragZustand::Startet | EintragZustand::WirdGeladen | EintragZustand::Aktualisiert => {
            Ton::Leise
        }
        EintragZustand::AmGeraetAus | EintragZustand::Unbekannt => Ton::Blass,
        EintragZustand::Fehler { .. } => Ton::Fehler,
    }
}

/// Das Abzeichen eines Eintrags. Beim Fehler steht hier nur „Fehler"; den
/// Text zeigt die Karte darunter (er kann lang sein).
pub fn zustand_text(sprache: Sprache, zustand: &EintragZustand) -> String {
    match zustand {
        EintragZustand::Laeuft { tools: 1 } => t(sprache, "tools.eins"),
        EintragZustand::Laeuft { tools } => tf(sprache, "tools.laeuft", &[tools]),
        EintragZustand::WartetAufWerte { felder } if !felder.is_empty() => {
            tf(sprache, "tools.wartet_mit", &[&felder.join(", ")])
        }
        EintragZustand::WartetAufWerte { .. } => t(sprache, "tools.wartet"),
        EintragZustand::Startet => t(sprache, "tools.startet"),
        EintragZustand::WirdGeladen => t(sprache, "tools.wird_geladen"),
        EintragZustand::Aktualisiert => t(sprache, "tools.aktualisiert"),
        EintragZustand::AmGeraetAus => t(sprache, "tools.abgeschaltet"),
        EintragZustand::Unbekannt => t(sprache, "tools.unbekannt"),
        EintragZustand::Fehler { .. } => t(sprache, "tools.fehler"),
    }
}

/// Der Text der Fortschrittsanzeige am Kopf der Werkzeugseite – `None`, wenn
/// nichts zu zeigen ist (Nachtrag zu Aufgabe 37).
///
/// Was kürzer als [`FLACKER`] dauert, wird nicht gezeigt; „Alles aktuell“
/// verschwindet nach [`KURZ`] von selbst.
pub fn fortschritt_text(
    sprache: Sprache,
    fortschritt: &quiver_client::Fortschritt,
    alter: Duration,
) -> Option<String> {
    use quiver_client::Fortschritt;
    match fortschritt {
        Fortschritt::Ruhe => None,
        Fortschritt::Verbindet => {
            (alter >= FLACKER).then(|| t(sprache, "tools.fortschritt_verbindet"))
        }
        Fortschritt::Laedt { fertig, gesamt } => {
            (alter >= FLACKER).then(|| tf(sprache, "tools.fortschritt_laedt", &[fertig, gesamt]))
        }
        Fortschritt::Startet => (alter >= FLACKER).then(|| t(sprache, "tools.fortschritt_startet")),
        Fortschritt::Fertig { geaendert: 0 } => {
            (alter < KURZ).then(|| t(sprache, "tools.fortschritt_aktuell"))
        }
        Fortschritt::Fertig { geaendert } => {
            (alter < KURZ).then(|| tf(sprache, "tools.fortschritt_geaendert", &[geaendert]))
        }
    }
}

/// Dreht sich dabei ein Ring? (Nein bei „Alles aktuell“ und bei Ruhe.)
pub fn fortschritt_dreht(fortschritt: &quiver_client::Fortschritt) -> bool {
    use quiver_client::Fortschritt;
    matches!(
        fortschritt,
        Fortschritt::Verbindet | Fortschritt::Laedt { .. } | Fortschritt::Startet
    )
}

// ------------------------------------------------- Update (Aufgabe 39)

/// Was gerade beim Aktualisieren geschieht – mit Anteil, wenn es einen gibt.
pub fn update_schritt_text(
    sprache: Sprache,
    schritt: quiver_client::update::UpdateSchritt,
    anteil: Option<u8>,
) -> String {
    use quiver_client::update::UpdateSchritt;
    match schritt {
        UpdateSchritt::Laedt => match anteil {
            Some(anteil) => tf(sprache, "update.laedt_anteil", &[&anteil]),
            None => t(sprache, "update.laedt"),
        },
        UpdateSchritt::Prueft => t(sprache, "update.prueft"),
        UpdateSchritt::Tauscht => t(sprache, "update.tauscht"),
    }
}

/// „Neue Version X ist eingespielt – quiver startet neu.“
pub fn update_getauscht_text(sprache: Sprache, version: &str) -> String {
    tf(sprache, "update.getauscht", &[&version])
}

/// Warum es keinen Knopf gibt – als Satz.
pub fn angebot_grund_text(sprache: Sprache, grund: quiver_client::update::AngebotGrund) -> String {
    use quiver_client::update::AngebotGrund;
    match grund {
        AngebotGrund::Vorgabe => t(sprache, "update.grund.vorgabe"),
        AngebotGrund::KeinSchreibrecht => t(sprache, "update.grund.kein_schreibrecht"),
        AngebotGrund::BrauchtRechte => t(sprache, "update.grund.braucht_rechte"),
        AngebotGrund::KeinPaket => t(sprache, "update.grund.kein_paket"),
        AngebotGrund::Unbekannt => t(sprache, "update.grund.unbekannt"),
    }
}

/// Was im Update-Toast steht (Aufgabe 39): Titel, kleiner Text darunter und
/// welche Bedienelemente es gibt.
///
/// Die Ansicht liest das nur ab — sie rechnet nichts und entscheidet nichts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateToast {
    /// Die Überschrift: „Version X ist verfügbar“, der Fortschritt oder der
    /// Fehler.
    pub titel: String,
    /// Der kleine Text darunter: der Hinweis der Firma („kommt über die
    /// Geräteverwaltung“) oder der Grund, warum es keinen Knopf gibt.
    pub text: Option<String>,
    /// Die Bedeutung für Icon und Farbe.
    pub ton: Ton,
    /// Dreht sich an der Stelle des Punktes ein Ring? (Tausch läuft oder ist
    /// gerade durch.)
    pub dreht: bool,
    /// Steht oben rechts das Kreuz? Bei laufendem Tausch und nach dem Tausch
    /// nicht: dort gibt es nichts zu schließen.
    pub schliessen: bool,
    /// Steht „Jetzt aktualisieren“ darunter?
    pub installieren: bool,
    /// Die Aufschrift dieses Knopfs.
    pub knopf: &'static str,
    /// Der Link auf die Änderungen, wenn es einen gibt.
    pub aenderungen: Option<String>,
}

/// Was das Kreuz am Toast wegklickt – die Version oder, bei einem Fehler,
/// der Fehlertext. [`None`] heißt: hier gibt es nichts zu schließen
/// (Fortschritt, „Getauscht“).
pub fn update_toast_kennung(lage: &quiver_client::UpdateLage) -> Option<&str> {
    use quiver_client::UpdateLage;
    match lage {
        UpdateLage::Verfuegbar { version, .. } => Some(version.as_str()),
        // Nicht die Version: die kann gleich lauten wie die letzte von Quiver.
        UpdateLage::Umzug { .. } => Some("wyrmforge"),
        UpdateLage::Fehler { text } => Some(text.as_str()),
        UpdateLage::Unbekannt
        | UpdateLage::Keins
        | UpdateLage::Arbeit { .. }
        | UpdateLage::Getauscht { .. }
        | UpdateLage::Umgezogen { .. } => None,
    }
}

/// Ist der Toast zu sehen?
///
/// Er hängt an zwei Dingen: der Lage und dem, was der Benutzer weggeklickt hat
/// ([`update_toast_kennung`]). Ein geschlossener Hinweis bleibt für **diese**
/// Version weg – sobald eine neuere da ist, steht er wieder da. Fortschritt
/// und „Getauscht“ lassen sich nicht schließen: dort läuft etwas.
pub fn update_toast_sichtbar(lage: &quiver_client::UpdateLage, geschlossen: Option<&str>) -> bool {
    use quiver_client::UpdateLage;
    match lage {
        UpdateLage::Unbekannt | UpdateLage::Keins => false,
        _ => match (update_toast_kennung(lage), geschlossen) {
            (Some(kennung), Some(geschlossen)) => kennung != geschlossen,
            _ => true,
        },
    }
}

/// Der Inhalt des Toasts — [`None`], wenn er nicht zu sehen ist.
pub fn update_toast(
    sprache: Sprache,
    lage: &quiver_client::UpdateLage,
    geschlossen: Option<&str>,
) -> Option<UpdateToast> {
    use quiver_client::update::Angebot;
    use quiver_client::UpdateLage;
    if !update_toast_sichtbar(lage, geschlossen) {
        return None;
    }
    let toast = match lage {
        UpdateLage::Unbekannt | UpdateLage::Keins => return None,
        UpdateLage::Verfuegbar {
            version,
            hinweis,
            aenderungen,
            angebot,
        } => {
            let titel = tf(sprache, "update.titel", &[version]);
            let text = match angebot {
                Angebot::Keins { grund } => Some(angebot_grund_text(sprache, *grund)),
                Angebot::Bereit { .. } | Angebot::MitRechten { .. } => {
                    let mut saetze = vec![tf(sprache, "update.installation", &[version])];
                    if matches!(angebot, Angebot::MitRechten { .. }) {
                        saetze.push(t(sprache, "update.mit_rechten"));
                    }
                    // Der Kern liefert den Standardhinweis auf Deutsch, auch bei englischer Oberfläche.
                    let standard = quiver_domain::updates::hinweis_text(
                        quiver_domain::updates::TEXT_OHNE_VERWALTUNG,
                        version,
                    );
                    if !hinweis.is_empty() && *hinweis != standard && *hinweis != titel {
                        saetze.push(hinweis.clone());
                    }
                    Some(saetze.join(" "))
                }
            };
            UpdateToast {
                titel,
                text,
                ton: Ton::Leise,
                dreht: false,
                schliessen: true,
                installieren: matches!(
                    angebot,
                    Angebot::Bereit { .. } | Angebot::MitRechten { .. }
                ),
                knopf: "update.jetzt",
                aenderungen: aenderungen.clone(),
            }
        }
        UpdateLage::Umzug { version, angebot } => {
            let installieren = !matches!(angebot, Angebot::Keins { .. });
            let text = match angebot {
                Angebot::Keins { grund } => angebot_grund_text(sprache, *grund),
                Angebot::Bereit { .. } => tf(sprache, "umzug.text", &[version]),
                Angebot::MitRechten { .. } => format!(
                    "{} {}",
                    tf(sprache, "umzug.text", &[version]),
                    t(sprache, "update.mit_rechten")
                ),
            };
            UpdateToast {
                titel: t(sprache, "umzug.titel"),
                text: Some(text),
                ton: Ton::Leise,
                dreht: false,
                schliessen: true,
                installieren,
                knopf: "umzug.jetzt",
                aenderungen: None,
            }
        }
        UpdateLage::Umgezogen { version } => UpdateToast {
            titel: tf(sprache, "umzug.fertig", &[version]),
            text: None,
            ton: Ton::Gut,
            dreht: true,
            schliessen: false,
            installieren: false,
            knopf: "umzug.jetzt",
            aenderungen: None,
        },
        UpdateLage::Arbeit { schritt, anteil } => UpdateToast {
            titel: update_schritt_text(sprache, *schritt, *anteil),
            text: None,
            ton: Ton::Leise,
            dreht: true,
            schliessen: false,
            installieren: false,
            knopf: "update.jetzt",
            aenderungen: None,
        },
        UpdateLage::Getauscht { version } => UpdateToast {
            titel: update_getauscht_text(sprache, version),
            text: None,
            ton: Ton::Gut,
            dreht: true,
            schliessen: false,
            installieren: false,
            knopf: "update.jetzt",
            aenderungen: None,
        },
        UpdateLage::Fehler { text } => UpdateToast {
            titel: t(sprache, "update.fehler_titel"),
            text: Some(text.clone()),
            ton: Ton::Fehler,
            dreht: false,
            schliessen: true,
            installieren: false,
            knopf: "update.jetzt",
            aenderungen: None,
        },
    };
    Some(toast)
}

/// So kurz darf etwas dauern, ohne gezeigt zu werden (kein Flackern).
pub const FLACKER: Duration = Duration::from_millis(300);
/// So lange steht „Alles aktuell“ da.
pub const KURZ: Duration = Duration::from_secs(4);

/// Lädt oder aktualisiert dieser Eintrag gerade sein Programm? Dann dreht sich
/// auf der Karte ein Ring (Nachtrag zu Aufgabe 37).
pub fn karte_dreht(zustand: &EintragZustand) -> bool {
    matches!(
        zustand,
        EintragZustand::WirdGeladen | EintragZustand::Aktualisiert
    )
}

/// Der Text auf der Karte während des Ladens – mit Anteil, wenn er bekannt ist.
pub fn laden_text(sprache: Sprache, zustand: &EintragZustand, anteil: Option<u8>) -> String {
    match (zustand, anteil) {
        (EintragZustand::WirdGeladen, Some(prozent)) => {
            tf(sprache, "tools.wird_geladen_anteil", &[&prozent])
        }
        _ => zustand_text(sprache, zustand),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolFilter {
    #[default]
    Alle,
    Hinweis,
    Aus,
    Favoriten,
}

pub fn handlungsbedarf(e: &EintragSicht) -> bool {
    !e.am_geraet_aus
        && (matches!(
            e.zustand,
            EintragZustand::Fehler { .. } | EintragZustand::WartetAufWerte { .. }
        ) || matches!(
            e.anmeldung,
            Some(
                AnmeldeZustand::Abgemeldet
                    | AnmeldeZustand::LaeuftAb { .. }
                    | AnmeldeZustand::Fehler { .. }
            )
        ) || e.freigabe.is_some()
            || e.nicht_installiert.is_some()
            || e.nicht_fuer_system)
}

pub fn filtern(s: &crate::modell::Sicht) -> Vec<EintragSicht> {
    let suche = s.suche.trim().to_lowercase();
    let mut liste = sichtbare_eintraege(&s.modell.eintraege, s.nur_aktive);
    liste.retain(|e| {
        let passt = match s.tool_filter {
            ToolFilter::Alle => true,
            ToolFilter::Aus => e.am_geraet_aus,
            ToolFilter::Hinweis => handlungsbedarf(e),
            ToolFilter::Favoriten => s.favoriten.contains(e.id.als_str()),
        };
        passt
            && (suche.is_empty()
                || [e.id.als_str(), &e.titel, &e.beschreibung]
                    .into_iter()
                    .chain(e.tools.iter().map(String::as_str))
                    .any(|x| x.to_lowercase().contains(&suche)))
    });
    liste.sort_by_key(|e| !s.favoriten.contains(e.id.als_str()));
    liste
}

pub fn kennzahlen(m: &Modell) -> (usize, usize, usize) {
    (
        m.eintraege
            .iter()
            .filter(|e| !e.am_geraet_aus && matches!(e.zustand, EintragZustand::Laeuft { .. }))
            .count(),
        m.eintraege.len(),
        m.agenten.iter().filter(|a| a.verbunden).count(),
    )
}

/// Diagnose enthält nur feste Kategorien und Zähler, keine Meldungen oder Adressen.
pub fn diagnose(m: &Modell) -> String {
    let (aktiv, gesamt, verbunden) = kennzahlen(m);
    let probleme = m.eintraege.iter().filter(|e| handlungsbedarf(e)).count();
    format!(
        "mcp-quiver {}\nserverConnected={}\nendpointConfigured={}\nvaultError={}\nentries={gesamt}\nrunning={aktiv}\nneedsAttention={probleme}\nconnectedAgents={verbunden}",
        quiver_client::CLIENT_VERSION,
        matches!(m.verbindung, Verbindung::Verbunden { .. }),
        !m.endpunkt.is_empty(),
        m.tresor_fehler.is_some()
    )
}

/// Die Einträge, die der Filter „nur aktive“ durchlässt (Aufgabe 19).
pub fn sichtbare_eintraege(eintraege: &[EintragSicht], nur_aktive: bool) -> Vec<EintragSicht> {
    eintraege
        .iter()
        .filter(|eintrag| !nur_aktive || !eintrag.am_geraet_aus)
        .cloned()
        .collect()
}

/// Der Fehlertext eines Eintrags, falls es einen gibt.
pub fn fehlertext(zustand: &EintragZustand) -> Option<&str> {
    match zustand {
        EintragZustand::Fehler { text } => Some(text),
        _ => None,
    }
}

/// Welcher Knopf zur Anmeldung gehört.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnmeldeKnopf {
    /// Nichts zu tun – die Anmeldung läuft oder wird gerade geprüft.
    Keiner,
    /// „Anmelden“: der User löst sie im Fenster aus, nie ein Agent.
    Anmelden,
    /// „Erneut prüfen“ nach einer fehlgeschlagenen Prüfung: derselbe
    /// Status-Befehl noch einmal, ohne Browser.
    Pruefen,
    /// „Abmelden“ – mit Rückfrage.
    Abmelden,
}

/// Was die Karte zur Anmeldung eines Eintrags zeigt: Bedeutung, Text, Knopf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnmeldeZeile {
    pub ton: Ton,
    pub text: String,
    pub knopf: AnmeldeKnopf,
}

/// Die Anmeldezeile eines Eintrags (Aufgabe 10, 35 §5).
///
/// Fünf Zustände, fünf Sätze, und jeder Knopf hat **eine** benannte Wirkung:
/// „nicht angemeldet“ → „Anmelden“, „Prüfung läuft“ → kein Knopf (mit
/// Drehsymbol), „läuft ab“ → „Anmelden“, „angemeldet“ → „Abmelden“,
/// „fehlgeschlagen“ mit dem Grund → „Erneut prüfen“.
pub fn anmeldung_zeile(sprache: Sprache, zustand: &AnmeldeZustand) -> AnmeldeZeile {
    match zustand {
        AnmeldeZustand::Unbekannt | AnmeldeZustand::Abgemeldet => AnmeldeZeile {
            ton: Ton::Warnung,
            text: t(sprache, "anmeldung.noetig"),
            knopf: AnmeldeKnopf::Anmelden,
        },
        // Die Prüfung läuft: Drehsymbol, kein Knopf. Sie hat eine Frist
        // (10 s), danach steht ein Satz und „Erneut prüfen“ da.
        AnmeldeZustand::Pruefe => AnmeldeZeile {
            ton: Ton::Leise,
            text: t(sprache, "anmeldung.pruefe"),
            knopf: AnmeldeKnopf::Keiner,
        },
        AnmeldeZustand::Laeuft => AnmeldeZeile {
            ton: Ton::Leise,
            text: t(sprache, "anmeldung.laeuft"),
            knopf: AnmeldeKnopf::Keiner,
        },
        AnmeldeZustand::Angemeldet { konto } => AnmeldeZeile {
            ton: Ton::Gut,
            text: match konto {
                Some(konto) => tf(sprache, "anmeldung.angemeldet", &[konto]),
                None => t(sprache, "anmeldung.angemeldet_ohne_konto"),
            },
            knopf: AnmeldeKnopf::Abmelden,
        },
        AnmeldeZustand::LaeuftAb { konto } => AnmeldeZeile {
            ton: Ton::Warnung,
            text: match konto {
                Some(konto) => tf(sprache, "anmeldung.laeuft_ab_mit", &[konto]),
                None => t(sprache, "anmeldung.laeuft_ab"),
            },
            knopf: AnmeldeKnopf::Anmelden,
        },
        AnmeldeZustand::Fehler { text } => AnmeldeZeile {
            ton: Ton::Fehler,
            text: text.clone(),
            knopf: AnmeldeKnopf::Pruefen,
        },
    }
}

/// Ist das eine laufende Prüfung? Dann gehört ein Drehsymbol in die Zeile
/// statt eines Punktes.
pub fn dreht_sich(zustand: &AnmeldeZustand) -> bool {
    matches!(zustand, AnmeldeZustand::Pruefe)
}

/// Was zu einem Verbindungstest zu sehen ist (Aufgabe 42).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Testzeile {
    pub ton: Ton,
    pub text: String,
    /// Läuft der Test gerade? Dann steht ein Drehsymbol statt des Knopfs.
    pub laeuft: bool,
}

/// Die Zeile eines Verbindungstests: läuft er, sagt ein Satz das mit
/// Drehsymbol; danach steht das Ergebnis da (bis zu drei Zeilen, geschwärzt).
///
/// Die Sätze kommen aus `texte.json`, das Ergebnis vom Werkzeug – es wird
/// nicht übersetzt.
pub fn verbindungstest_zeile(sprache: Sprache, zustand: &TestZustand) -> Testzeile {
    match zustand {
        TestZustand::Laeuft => Testzeile {
            ton: Ton::Leise,
            text: t(sprache, "verbindungstest.laeuft"),
            laeuft: true,
        },
        TestZustand::Ok { text } => Testzeile {
            ton: Ton::Gut,
            text: text.clone(),
            laeuft: false,
        },
        TestZustand::Fehler { text } => Testzeile {
            ton: Ton::Fehler,
            text: text.clone(),
            laeuft: false,
        },
    }
}

/// Die Beschriftung des Knopfs: vor dem ersten Ergebnis „Verbindung testen“,
/// danach „Erneut testen“ – ein Knopf, eine benannte Wirkung.
pub fn verbindungstest_knopf(sprache: Sprache, zustand: Option<&TestZustand>) -> String {
    match zustand {
        Some(TestZustand::Ok { .. } | TestZustand::Fehler { .. }) => {
            t(sprache, "verbindungstest.erneut")
        }
        _ => t(sprache, "verbindungstest.knopf"),
    }
}

/// Welcher Knopf auf der Karte steht, um Angaben zu bearbeiten (Aufgabe 35,
/// §5): **einer**, nie beide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kartenknopf {
    /// Nichts zu bearbeiten: kein Knopf.
    Keiner,
    /// „Angaben ergänzen“ – Pflichtangaben fehlen; der Stift entfällt.
    AngabenErgaenzen,
    /// Der Stift, Hinweis „Bearbeiten“.
    Bearbeiten,
}

/// Was die Karte anbietet, um Angaben zu ändern.
///
/// Fehlen Pflichtangaben, gibt es nur „Angaben ergänzen“; der Stift öffnete
/// dasselbe und wäre der zweite Weg zum selben Ziel. Sind sie da, gibt es nur
/// den Stift. Gibt es nichts einzutragen (etwa ein Eintrag, der nur eine
/// Zugangsliste führt), gibt es auch keinen Stift: „… hinzufügen“ führt zur
/// Liste.
pub fn kartenknopf(eintrag: &EintragSicht) -> Kartenknopf {
    if matches!(eintrag.zustand, EintragZustand::WartetAufWerte { .. }) {
        return Kartenknopf::AngabenErgaenzen;
    }
    if eintrag.felder.is_empty() {
        return Kartenknopf::Keiner;
    }
    Kartenknopf::Bearbeiten
}

/// Welcher Knopf zur Einrichtung gehört (Aufgabe 11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EinrichtKnopf {
    /// Nichts zu tun – die Einrichtung ist im Browser geöffnet.
    Keiner,
    /// „Einrichten“: ein normaler Knopf, kein Hauptknopf.
    Einrichten,
    /// „Erneut versuchen“ nach einem Fehler.
    Erneut,
    /// „Abbrechen“: die Einrichtung läuft und lässt sich beenden (Paket 3).
    Abbrechen,
}

/// Was die Karte zur Einrichtung eines Eintrags zeigt: Bedeutung, Text, Knopf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EinrichtZeile {
    pub ton: Ton,
    pub text: String,
    pub knopf: EinrichtKnopf,
}

/// Die Einrichtungszeile eines Eintrags (Aufgabe 11): der Knopf „Einrichten“
/// öffnet die Seite im Browser. Während sie offen ist, steht dort nur der
/// leise Hinweis; nach einem Fehler sein Text und „Erneut versuchen“.
pub fn einrichtung_zeile(sprache: Sprache, zustand: &EinrichtZustand) -> EinrichtZeile {
    match zustand {
        EinrichtZustand::Bereit => EinrichtZeile {
            ton: Ton::Leise,
            text: t(sprache, "einrichtung.bereit"),
            knopf: EinrichtKnopf::Einrichten,
        },
        // Läuft: der Knopf „Abbrechen“ beendet den Prozess im Browser
        // (Paket 3) – sonst bliebe eine hängende Einrichtung stehen.
        EinrichtZustand::Laeuft => EinrichtZeile {
            ton: Ton::Leise,
            text: t(sprache, "einrichtung.laeuft"),
            knopf: EinrichtKnopf::Abbrechen,
        },
        EinrichtZustand::Fehler { text } => EinrichtZeile {
            ton: Ton::Fehler,
            text: text.clone(),
            knopf: EinrichtKnopf::Erneut,
        },
    }
}

/// Ein Eintrag des Tray-Menüs. Beide Plattform-Teile (macOS/Windows und Linux)
/// zeichnen dieselbe Liste, deshalb steht sie hier als Daten und nicht dort.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayEintrag {
    /// Zustandszeile, nicht klickbar.
    Zustand(String),
    /// „Fenster öffnen".
    Zeigen(String),
    /// „Tools aktualisieren" (Nachtrag zu Aufgabe 37).
    Aktualisieren(String),
    /// „Beim Anmelden starten" mit Häkchen.
    Autostart {
        text: String,
        an: bool,
    },
    Trenner,
    /// „Beenden".
    Beenden(String),
}

/// Die Zustandszeile des Trays: „Verbunden · 4 Tools · 1 Agent" bzw.
/// „Nicht verbunden". Gezählt wird, was gerade läuft und wer gerade da ist.
pub fn tray_zeile(modell: &Modell, sprache: Sprache) -> String {
    // Ein anstehendes Update steht **vor** dem Zustand (Aufgabe 34). Der Satz
    // kommt aus der Vorgabe der Firma (oder aus dem Standardtext) und nennt
    // schon die Version; hier wird nichts nachgebaut.
    let update = modell
        .update
        .anstehend()
        .map(|(_, hinweis)| format!("{hinweis} · "))
        .unwrap_or_default();
    let zustand = match &modell.verbindung {
        Verbindung::NichtEingebunden => t(sprache, "tray.nicht_verbunden"),
        Verbindung::Verbindet { .. } => t(sprache, "tray.verbindet"),
        Verbindung::WartetAufBrowser { .. } => t(sprache, "tray.im_browser"),
        Verbindung::WartetAufFreigabe { .. } => t(sprache, "verbindung.freigabe_kurz"),
        Verbindung::NeuAnmelden { .. } => t(sprache, "tray.neu_anmelden"),
        Verbindung::AnmeldeFehler { .. } => t(sprache, "tray.anmeldefehler"),
        Verbindung::Getrennt { .. } => t(sprache, "tray.getrennt"),
        Verbindung::Verbunden { .. } => {
            let tools: usize = modell
                .eintraege
                .iter()
                .map(|eintrag| eintrag.tools.len())
                .sum();
            let agenten = modell
                .agenten
                .iter()
                .filter(|agent| agent.verbunden)
                .count();
            let agenten = if agenten == 1 {
                t(sprache, "tray.agent_einer")
            } else {
                tf(sprache, "tray.agenten", &[&agenten])
            };
            let zusatz = tray_fortschritt(modell, sprache);
            let bisher = format!(
                "{} · {} · {agenten}",
                t(sprache, "tray.verbunden"),
                tf(sprache, "tray.tools", &[&tools])
            );
            match zusatz {
                Some(zusatz) => format!("{bisher} · {zusatz}"),
                None => bisher,
            }
        }
    };
    format!("{update}{zustand}")
}

/// Der kurze Text im Tray, solange etwas läuft (Nachtrag zu Aufgabe 37):
/// „Lädt 3 von 12", „Startet …", „Alles aktuell".
pub fn tray_fortschritt(modell: &Modell, sprache: Sprache) -> Option<String> {
    use quiver_client::Fortschritt;
    match &modell.fortschritt {
        Fortschritt::Ruhe | Fortschritt::Verbindet => None,
        Fortschritt::Laedt { fertig, gesamt } => Some(tf(sprache, "tray.laedt", &[fertig, gesamt])),
        Fortschritt::Startet => Some(t(sprache, "tray.startet")),
        Fortschritt::Fertig { geaendert: 0 } => Some(t(sprache, "tray.aktuell")),
        Fortschritt::Fertig { geaendert } => Some(tf(sprache, "tray.aktualisiert", &[geaendert])),
    }
}

/// Das Tray-Menü als Daten — reine Funktion über dem Modell. Die Reihenfolge
/// ist die des Menüs: Zustand, Fenster zeigen, Autostart, Trenner, Beenden.
///
/// Ist der Autostart von der Firma vorgegeben (Aufgabe 34), steht das Häkchen
/// danach und der Eintrag lässt sich nicht umschalten (siehe `app.rs`).
pub fn tray_menu(modell: &Modell, autostart: bool, sprache: Sprache) -> Vec<TrayEintrag> {
    let autostart_an = modell.vorgaben.autostart.unwrap_or(autostart);
    vec![
        TrayEintrag::Zustand(tray_zeile(modell, sprache)),
        TrayEintrag::Zeigen(t(sprache, "tray.fenster")),
        TrayEintrag::Aktualisieren(t(sprache, "tools.aktualisieren")),
        TrayEintrag::Autostart {
            text: t(sprache, "tray.autostart"),
            an: autostart_an,
        },
        TrayEintrag::Trenner,
        TrayEintrag::Beenden(t(sprache, "tray.beenden")),
    ]
}

/// Was auf der Kommandozeile steht.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Argumente {
    /// `--background` (weiter auch `--hintergrund`): nur Tray und Kern, das
    /// Fenster erst auf Wunsch.
    pub hintergrund: bool,
    /// `--headless`: nur der Kern, ohne Fenster und ohne Tray.
    pub kopflos: bool,
    /// `--selbsttest` (Aufgabe 39): nur prüfen, dass diese Fassung startet –
    /// ohne Fenster, ohne Profil. Exit 0 heißt: in Ordnung.
    pub selbsttest: bool,
    /// Den Autostart setzen oder melden und enden, ohne Fenster und ohne Kern
    /// (`--autostart-an`, `--autostart-aus`, `--autostart-stand`).
    pub autostart: Option<Autostart>,
    /// `--app <id>`: eine installierte Quiver-App öffnen – in der laufenden
    /// Instanz, sonst startet quiver im Hintergrund und öffnet sie.
    pub app: Option<String>,
    /// `--app-fenster <id>`: der Prozess einer App (startet nur der Client;
    /// den Zugang liest er aus stdin).
    pub app_fenster: Option<String>,
}

/// Was mit dem Autostart geschehen soll, bevor das Fenster aufgeht.
///
/// Dieselbe Programmlogik wie der Schalter im Fenster und im Tray
/// ([`crate::autostart::setzen`]) — nur ohne Klick. Gedacht für Skripte der
/// Verwaltung, für die Fehlersuche und für die Prüfung in der CI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Autostart {
    /// Einschalten (Eintrag schreiben; ist er unter Windows abgeschaltet,
    /// wird nur unser Wert wieder freigegeben).
    An,
    /// Ausschalten (Eintrag entfernen).
    Aus,
    /// Nur melden, was das System sagt (`an` / `aus`), und enden.
    Stand,
}

/// Die Argumente lesen. Unbekanntes wird nicht bemängelt — eine Anwendung mit
/// Tray darf ein zusätzliches `--flag` nicht am Start hindern.
///
/// `--hintergrund` ist der Name aus 0.11 und bleibt gültig: Autostart-Einträge
/// von damals zeigen darauf und starten unverändert (siehe
/// [`crate::autostart::ARGUMENT`]).
pub fn argumente<S: AsRef<str>>(argumente: impl IntoIterator<Item = S>) -> Argumente {
    let mut werte = Argumente::default();
    let mut liste = argumente.into_iter();
    while let Some(argument) = liste.next() {
        match argument.as_ref() {
            "--app" => werte.app = liste.next().map(|id| id.as_ref().to_string()),
            "--app-fenster" => werte.app_fenster = liste.next().map(|id| id.as_ref().to_string()),
            "--background" | "--hintergrund" => werte.hintergrund = true,
            "--headless" => werte.kopflos = true,
            "--selbsttest" => werte.selbsttest = true,
            "--autostart-an" => werte.autostart = Some(Autostart::An),
            "--autostart-aus" => werte.autostart = Some(Autostart::Aus),
            "--autostart-stand" => werte.autostart = Some(Autostart::Stand),
            _ => {}
        }
    }
    werte
}

/// Bedeutung und Text der Verbindung für Kopf und Statuskarte.
pub fn verbindung_status(sprache: Sprache, verbindung: &Verbindung) -> (Ton, String) {
    match verbindung {
        Verbindung::NichtEingebunden => (Ton::Blass, t(sprache, "verbindung.kein_server")),
        Verbindung::Verbindet { server } => {
            (Ton::Warnung, tf(sprache, "verbindung.verbindet", &[server]))
        }
        Verbindung::WartetAufBrowser { server, .. } => (
            Ton::Warnung,
            tf(sprache, "verbindung.im_browser", &[server]),
        ),
        // Aufgabe 40: der Code steht auf der Seite, hier nur der kurze Stand.
        Verbindung::WartetAufFreigabe { .. } => {
            (Ton::Warnung, t(sprache, "verbindung.freigabe_kurz"))
        }
        Verbindung::Verbunden { server, .. } => {
            (Ton::Gut, tf(sprache, "verbindung.verbunden", &[server]))
        }
        Verbindung::Getrennt { server, .. } => (
            Ton::Fehler,
            tf(sprache, "verbindung.getrennt_von", &[server]),
        ),
        // Kurz halten: die Kopfzeile ist schmal und würde sonst abschneiden.
        Verbindung::NeuAnmelden { .. } => {
            (Ton::Warnung, t(sprache, "verbindung.neu_anmelden_kurz"))
        }
        Verbindung::AnmeldeFehler { .. } => {
            (Ton::Fehler, t(sprache, "verbindung.anmeldefehler_titel"))
        }
    }
}

/// Wie lange eine Freigabe-Anfrage noch gilt: Minuten und Sekunden.
///
/// `None` heißt: abgelaufen. Reine Rechnung, damit der Countdown prüfbar ist
/// (Aufgabe 40).
pub fn freigabe_rest(expires_at: u64, jetzt: u64) -> Option<(u64, u64)> {
    let rest = expires_at.checked_sub(jetzt)?;
    (rest > 0).then_some((rest / 60, rest % 60))
}

/// Der Satz zu einem maschinenlesbaren Ablehnungsgrund (Aufgabe 20/22).
/// Unbekannt heißt: wie `neu-anmelden` — lieber zu vorsichtig als zu spät.
pub fn grund_text(sprache: Sprache, grund: quiver_protocol::AnmeldeGrund) -> String {
    match grund {
        quiver_protocol::AnmeldeGrund::Gesperrt => t(sprache, "verbindung.grund.gesperrt"),
        quiver_protocol::AnmeldeGrund::KeinZugriff => t(sprache, "verbindung.grund.kein_zugriff"),
        quiver_protocol::AnmeldeGrund::NeuAnmelden => t(sprache, "verbindung.grund.neu_anmelden"),
    }
}

/// Die Beschriftung eines Felds: `titel`, sonst der Name (Aufgabe 16).
pub fn feld_anzeige(feld: &Feld) -> String {
    feld.titel
        .as_deref()
        .map(str::trim)
        .filter(|titel| !titel.is_empty())
        .unwrap_or(&feld.name)
        .to_string()
}

/// Die dargestellte Art eines Felds. Ein Geheimnis bleibt ein Geheimnis,
/// egal welche Art gespeichert ist (Aufgabe 16).
pub fn feld_art(feld: &Feld) -> FeldArt {
    if feld.quelle == Quelle::Geheim {
        FeldArt::Passwort
    } else {
        feld.art.clone()
    }
}

/// Ist ein alter Schalterwert „an“? Bis 0.7 waren Schalter Text (`an`/`aus`);
/// ältere oder handgeschriebene Daten dürfen auch `true`, `1` oder `ja` sein.
pub fn schalter_an(wert: &str) -> bool {
    matches!(
        wert.trim().to_ascii_lowercase().as_str(),
        "an" | "true" | "1" | "ja" | "yes"
    )
}

/// Der Wert eines Schalters als **Wahrheitswert**: gespeichert, sonst der
/// Standard, sonst aus. Ein alter Textwert (`an`/`aus`) wird hier zu Bool.
pub fn schalter_wert(gespeichert: &str, standard: Option<&str>) -> bool {
    if !gespeichert.trim().is_empty() {
        schalter_an(gespeichert)
    } else {
        standard.is_some_and(schalter_an)
    }
}

/// Was an einem eingegebenen Wert nicht stimmt (Aufgabe 16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WertFehler {
    Zahl,
    Adresse,
}

/// Prüft einen nicht-leeren Wert gegen seine Art. Leere Werte sind Sache der
/// Pflichtprüfung in [`sperrgrund`].
pub fn wert_fehler(art: &FeldArt, wert: &str) -> Option<WertFehler> {
    match art {
        FeldArt::Zahl if !wert.chars().all(|zeichen| zeichen.is_ascii_digit()) => {
            Some(WertFehler::Zahl)
        }
        FeldArt::Url if !(wert.starts_with("http://") || wert.starts_with("https://")) => {
            Some(WertFehler::Adresse)
        }
        _ => None,
    }
}

/// Warum „Speichern“ gesperrt ist: fehlende Pflichtfelder und ungültige Werte.
/// `None` heißt: alles in Ordnung.
pub fn sperrgrund(sprache: Sprache, eingaben: &[Feldeingabe]) -> Option<String> {
    let mut fehlend = Vec::new();
    let mut zahlen = Vec::new();
    let mut adressen = Vec::new();
    for eingabe in eingaben {
        let wert = eingabe.wert.trim();
        let leer = wert.is_empty() && !(eingabe.geheim && eingabe.gesetzt);
        if eingabe.pflicht && leer {
            fehlend.push(eingabe.anzeige.clone());
            continue;
        }
        if wert.is_empty() {
            continue;
        }
        match wert_fehler(&eingabe.art, wert) {
            Some(WertFehler::Zahl) => zahlen.push(eingabe.anzeige.clone()),
            Some(WertFehler::Adresse) => adressen.push(eingabe.anzeige.clone()),
            None => {}
        }
    }
    let mut teile = Vec::new();
    if !fehlend.is_empty() {
        teile.push(tf(sprache, "tools.es_fehlt", &[&fehlend.join(", ")]));
    }
    if !zahlen.is_empty() {
        teile.push(tf(sprache, "tools.ungueltige_zahl", &[&zahlen.join(", ")]));
    }
    if !adressen.is_empty() {
        teile.push(tf(
            sprache,
            "tools.ungueltige_adresse",
            &[&adressen.join(", ")],
        ));
    }
    (!teile.is_empty()).then(|| teile.join(" · "))
}

/// Die Felder eines Eintrags als Eingaben: lokale Werte vorbelegt, Geheimnisse
/// leer (gesetzte zeigen „••••" nur als Hinweis).
///
/// Vorgaben des Servers (Aufgabe 36) füllen ein leeres Feld; ein **fester**
/// Wert steht da und ist nicht änderbar.
pub fn eingaben(eintrag: &EintragSicht) -> Vec<Feldeingabe> {
    eintrag
        .felder
        .iter()
        .map(|feld| {
            let geheim = feld.quelle == Quelle::Geheim;
            let art = feld_art(feld);
            let gespeichert = eintrag
                .lokale_werte
                .get(&feld.name)
                .map(|wert| wert.as_str())
                .unwrap_or_default();
            let vorgabe = feldvorgabe(eintrag, feld, &art);
            let wert = if geheim {
                Eingabewert::text("")
            } else if art == FeldArt::Schalter {
                // Ein Vorschlag für einen Schalter gilt, solange der User
                // nichts anderes gewählt hat.
                Eingabewert::Schalter(schalter_wert(
                    gespeichert,
                    vorgabe
                        .as_ref()
                        .map(|vorgabe| vorgabe.wert.as_str())
                        .or(feld.standard.as_ref().map(|wert| wert.as_str())),
                ))
            } else if vorgabe.as_ref().is_some_and(|vorgabe| vorgabe.fest) {
                vorgabe
                    .as_ref()
                    .map(|vorgabe| vorgabe.wert.clone())
                    .unwrap_or_default()
            } else if gespeichert.is_empty() {
                vorgabe
                    .as_ref()
                    .map(|vorgabe| vorgabe.wert.clone())
                    .unwrap_or_default()
            } else {
                Eingabewert::Text(gespeichert.to_string())
            };
            Feldeingabe {
                name: feld.name.clone(),
                anzeige: feld_anzeige(feld),
                beschreibung: feld.beschreibung.clone(),
                geheim,
                pflicht: feld.pflicht,
                gesetzt: geheim && eintrag.geheim_gesetzt.contains(&feld.name),
                wert,
                link: feld.link.clone(),
                art,
                vorgabe,
            }
        })
        .collect()
}

/// Die Vorgabe des Servers für ein Feld (Aufgabe 36), sofern es eine gibt.
/// Geheime Felder werden nie vorgegeben; ein Schalterwert wird auf `an`/`aus`
/// gebracht.
fn feldvorgabe(eintrag: &EintragSicht, feld: &Feld, art: &FeldArt) -> Option<Feldvorgabe> {
    if feld.quelle == Quelle::Geheim {
        return None;
    }
    let (fest, wert) = match eintrag.vorgaben.fest.get(&feld.name) {
        Some(wert) => (true, wert),
        None => (false, eintrag.vorgaben.vorschlag.get(&feld.name)?),
    };
    let wert = if *art == FeldArt::Schalter {
        Eingabewert::Schalter(schalter_wert(
            wert.as_str(),
            feld.standard.as_ref().map(|wert| wert.as_str()),
        ))
    } else {
        Eingabewert::Text(wert.as_str().to_string())
    };
    Some(Feldvorgabe { fest, wert })
}

/// Die Werte, die der Dialog nicht hergibt: die Standardwerte der Felder
/// (Aufgabe 13). Was der Server selbst einsetzt, kennt das Fenster nicht —
/// `EintragSicht` führt nur Client- und Geheimfelder.
pub fn link_basis(eintrag: &EintragSicht) -> Werte {
    link_basis_aus_feldern(&eintrag.felder)
}

/// Wie [`link_basis`], aber für eine beliebige Feldliste — etwa die Felder
/// einer Zugangsliste (Aufgabe 14).
pub fn link_basis_aus_feldern(felder: &[quiver_domain::Feld]) -> Werte {
    felder
        .iter()
        .filter_map(|feld| {
            let wert = feld.standard.as_ref()?.trim();
            (!wert.is_empty()).then(|| {
                (
                    feld.name.clone(),
                    quiver_domain::Wert::Text(wert.to_string()),
                )
            })
        })
        .collect()
}

/// Die Werte, mit denen ein Hilfe-Link aufgelöst wird: erst die Basis, dann
/// die **aktuellen** Eingaben des Dialogs — sie gewinnen (Aufgabe 13: „nicht
/// nur die gespeicherten Werte"). Leere Eingaben zählen nicht.
pub fn link_werte(eingaben: &[Feldeingabe], basis: &Werte) -> Werte {
    let mut werte = basis.clone();
    for eingabe in eingaben {
        if !eingabe.wert.ist_leer() {
            werte.insert(eingabe.name.clone(), eingabe.wert.als_wert());
        }
    }
    werte
}

/// Die Adresse des Hilfe-Links oder `None`, solange ein verwendeter
/// Platzhalter ohne Wert ist (dann bleibt der Knopf gesperrt).
pub fn link_adresse(link: &FeldLink, eingaben: &[Feldeingabe], basis: &Werte) -> Option<String> {
    link_aufloesen(link, &link_werte(eingaben, basis))
}

/// Welche Felder noch fehlen, damit der Link aufgeht: die Platzhalter in
/// `link.url`, für die kein Wert da ist. Leer heißt: der Link ist fertig.
pub fn link_fehlende(link: &FeldLink, eingaben: &[Feldeingabe], basis: &Werte) -> Vec<String> {
    let werte = link_werte(eingaben, basis);
    platzhalter(&link.url)
        .into_iter()
        .filter(|name| !werte.contains_key(name))
        .collect()
}

/// Der Tooltip des gesperrten Knopfs: „Erst <Feld> eintragen".
pub fn link_hinweis(fehlende: &[String], sprache: Sprache) -> String {
    tf(sprache, "tools.link_erst", &[&fehlende.join(", ")])
}

/// Die Namen in `${...}` einer Vorlage, in der Reihenfolge des Auftretens und
/// ohne Doppelte.
fn platzhalter(text: &str) -> Vec<String> {
    let mut namen: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        let nach = &rest[start + 2..];
        let Some(ende) = nach.find('}') else {
            break;
        };
        let name = &nach[..ende];
        if !namen.iter().any(|vorhanden| vorhanden == name) {
            namen.push(name.to_string());
        }
        rest = &nach[ende + 1..];
    }
    namen
}

/// Die Eingaben aufteilen in lokale und geheime Werte. Ein leeres Geheimnis
/// heißt „unverändert" und wird nicht geschickt; ein leerer lokaler Wert
/// löscht das Feld am Gerät.
///
/// Feste Vorgaben des Servers (Aufgabe 36) werden nicht gespeichert – sie
/// gelten ohnehin. Ein Wert, der dem Vorschlag entspricht, wird ebenfalls
/// nicht gespeichert: so wirkt eine spätere Änderung der Vorgabe beim
/// nächsten Abgleich, ohne dass jemand etwas tun muss.
pub fn werte_splitten(eingaben: &[Feldeingabe]) -> (Werte, Werte) {
    let mut lokal = Werte::new();
    let mut geheim = Werte::new();
    for eingabe in eingaben {
        if eingabe.geheim {
            let wert = eingabe.wert.trim().to_string();
            if !wert.is_empty() {
                geheim.insert(eingabe.name.clone(), quiver_domain::Wert::Text(wert));
            }
            continue;
        }
        match &eingabe.vorgabe {
            Some(vorgabe) if vorgabe.fest => {}
            Some(vorgabe) if vorgabe.wert.trim() == eingabe.wert.trim() => {
                lokal.insert(
                    eingabe.name.clone(),
                    quiver_domain::Wert::Text(String::new()),
                );
            }
            _ => {
                let wert = match &eingabe.wert {
                    Eingabewert::Text(text) => quiver_domain::Wert::Text(text.trim().to_string()),
                    Eingabewert::Schalter(an) => quiver_domain::Wert::Bool(*an),
                };
                lokal.insert(eingabe.name.clone(), wert);
            }
        }
    }
    (lokal, geheim)
}

/// Die Eingaben eines Zugangs (Aufgabe 14): die Felder der Zugangsliste,
/// vorbelegt mit den nicht-geheimen Werten. Geheimes wird nie angezeigt,
/// nur „gesetzt“.
pub fn zugang_eingaben(zugaenge: &ZugaengeSicht, name: Option<&str>) -> Vec<Feldeingabe> {
    let zugang = name.and_then(|name| zugaenge.liste.iter().find(|zugang| zugang.name == name));
    zugaenge
        .felder
        .iter()
        .map(|feld| {
            let geheim = feld.quelle == Quelle::Geheim;
            let art = feld_art(feld);
            let gespeichert = zugang
                .and_then(|zugang| zugang.werte.get(&feld.name))
                .map(|wert| wert.as_str())
                .unwrap_or_default();
            let wert = if geheim {
                Eingabewert::text("")
            } else if art == FeldArt::Schalter {
                Eingabewert::Schalter(schalter_wert(
                    gespeichert,
                    feld.standard.as_ref().map(|wert| wert.as_str()),
                ))
            } else {
                Eingabewert::Text(gespeichert.to_string())
            };
            Feldeingabe {
                name: feld.name.clone(),
                anzeige: feld_anzeige(feld),
                beschreibung: feld.beschreibung.clone(),
                geheim,
                pflicht: feld.pflicht,
                gesetzt: geheim
                    && zugang.is_some_and(|zugang| zugang.geheim_gesetzt.contains(&feld.name)),
                wert,
                link: feld.link.clone(),
                art,
                // Eine Zugangsliste gehört dem User: hier gibt es keine
                // Vorgaben des Servers (Aufgabe 36).
                vorgabe: None,
            }
        })
        .collect()
}

/// Die Überschrift einer Zugangsliste: „Verbindungen (2)“.
pub fn zugang_beschriftung(sprache: Sprache, zugaenge: &ZugaengeSicht) -> String {
    tf(
        sprache,
        "zugaenge.kopf",
        &[&zugaenge.titel, &zugaenge.liste.len()],
    )
}

/// Der Knopf, der einen Zugang anlegt: „Verbindung hinzufügen“.
pub fn zugang_hinzufuegen(sprache: Sprache, zugaenge: &ZugaengeSicht) -> String {
    tf(sprache, "zugaenge.hinzufuegen", &[&zugaenge.einzahl])
}

/// Die Überschrift des Zugangs-Dialogs: anlegen oder bearbeiten.
pub fn zugang_titel(sprache: Sprache, einzahl: &str, neu: bool) -> String {
    let schluessel = if neu {
        "zugaenge.anlegen_titel"
    } else {
        "zugaenge.bearbeiten_titel"
    };
    tf(sprache, schluessel, &[&einzahl])
}

/// Eine Zeile unter dem Namen eines Zugangs: ein bis zwei nicht-geheime
/// Werte in der Reihenfolge der Felder (z. B. `benutzer@host`).
pub fn zugang_werte_zeile(felder: &[quiver_domain::Feld], zugang: &ZugangSicht) -> String {
    felder
        .iter()
        .filter(|feld| feld.quelle != Quelle::Geheim)
        .filter_map(|feld| zugang.werte.get(&feld.name))
        .map(|wert| wert.trim())
        .filter(|wert| !wert.is_empty())
        .take(2)
        .collect::<Vec<_>>()
        .join("@")
}

/// Warum dieser Name für einen Zugang nicht geht – `None` heißt: in Ordnung.
/// Dieselbe Regel wie [`quiver_domain::zugangsname_gueltig`], zusätzlich
/// eindeutig: `vorhandene` sind die Namen der schon gespeicherten Zugänge.
pub fn zugang_name_fehler(name: &str, vorhandene: &[String]) -> Option<&'static str> {
    let name = name.trim();
    if name.is_empty() {
        return Some("zugaenge.name_fehlt");
    }
    if !zugangsname_gueltig(name) {
        return Some("zugaenge.name_ungueltig");
    }
    if vorhandene
        .iter()
        .any(|vorhanden| quiver_domain::zugangsname_gleich(vorhanden, name))
    {
        return Some("zugaenge.name_doppelt");
    }
    None
}

/// Warum das Passwort nicht reicht – `None` heißt: es geht (Aufgabe 15).
///
/// Die Regel steht an einer Stelle: mindestens `PASSWORT_MIN` Zeichen, sonst
/// lässt sich die Sicherung später nicht mehr öffnen.
pub fn export_passwort_fehler(passwort: &str, wiederholung: &str) -> Option<&'static str> {
    let passwort = passwort.trim();
    if passwort.is_empty() {
        return Some("einstellungen.passwort_fehlt");
    }
    if passwort.chars().count() < quiver_client::einstellungen::PASSWORT_MIN {
        return Some("einstellungen.passwort_kurz");
    }
    if passwort != wiederholung.trim() {
        return Some("einstellungen.passwort_ungleich");
    }
    None
}

/// Wie [`export_passwort_fehler`], aber ohne Wiederholung: beim Import gibt es
/// nur ein Feld.
pub fn import_passwort_fehler(passwort: &str) -> Option<&'static str> {
    let passwort = passwort.trim();
    if passwort.is_empty() {
        return Some("einstellungen.passwort_fehlt");
    }
    if passwort.chars().count() < quiver_client::einstellungen::PASSWORT_MIN {
        return Some("einstellungen.passwort_kurz");
    }
    None
}

/// Eine Zeile der Import-Vorschau: was neu ist, was sich ändert, was
/// übersprungen wird (Aufgabe 15).
pub fn vorschau_detail(sprache: Sprache, eintrag: &VorschauEintrag) -> String {
    if eintrag.art == VorschauArt::Uebersprungen {
        return t(sprache, "einstellungen.vorschau_uebersprungen");
    }
    let mut teile = vec![t(
        sprache,
        match eintrag.art {
            VorschauArt::Neu => "einstellungen.vorschau_neu",
            _ => "einstellungen.vorschau_aendert",
        },
    )];
    if eintrag.neue > 0 {
        teile.push(tf(sprache, "einstellungen.neue_werte", &[&eintrag.neue]));
    }
    if eintrag.geaenderte > 0 {
        teile.push(tf(
            sprache,
            "einstellungen.geaenderte_werte",
            &[&eintrag.geaenderte],
        ));
    }
    if eintrag.zugaenge > 0 {
        teile.push(tf(
            sprache,
            "einstellungen.zugaenge_anzahl",
            &[&eintrag.zugaenge],
        ));
    }
    // Die Wahl „abgeschaltet“ geht mit (Aufgabe 19) – aus bleibt aus.
    if eintrag.am_geraet_aus {
        teile.push(t(sprache, "einstellungen.vorschau_aus"));
    }
    teile.join(" · ")
}

/// Der Hinweis nach Export oder Import, z. B.
/// „6 Einträge exportiert (mit Geheimnissen)“.
pub fn ergebnis_text(
    sprache: Sprache,
    importiert: bool,
    zusammenfassung: &Zusammenfassung,
) -> String {
    let mut text = match (importiert, zusammenfassung.eintraege) {
        (false, 1) => t(sprache, "einstellungen.exportiert_einer"),
        (false, anzahl) => tf(sprache, "einstellungen.exportiert", &[&anzahl]),
        (true, 1) => t(sprache, "einstellungen.importiert_einer"),
        (true, anzahl) => tf(sprache, "einstellungen.importiert", &[&anzahl]),
    };
    if !importiert && zusammenfassung.mit_geheimnissen() {
        text.push(' ');
        text.push_str(&t(sprache, "einstellungen.mit_geheimnissen"));
    }
    if !zusammenfassung.uebersprungen.is_empty() {
        text.push_str(" · ");
        text.push_str(&tf(
            sprache,
            "einstellungen.uebersprungen",
            &[&zusammenfassung.uebersprungen.len()],
        ));
    }
    text
}

/// Der Befehl für pi 1.5 (`pi mcp add --help`: `--url <url>`, `--header <KEY=VALUE>`).
///
/// Alle Schnipsel tragen das Token als Wert (Wunsch des Users): ein Befehl
/// bzw. ein JSON-Block, fertig zum Einfügen. Die Agenten legen es ohnehin im
/// Klartext in ihrer Konfiguration ab, und es gilt nur für den Client auf
/// Loopback. Es ist hexadezimal, braucht also kein Quoting.
pub fn schnipsel_pi(endpunkt: &str, token: &str) -> String {
    format!("pi mcp add quiver --url {endpunkt} --header \"Authorization=Bearer {token}\"")
}

/// Der Befehl für Claude Code (`claude mcp add --help`: `-s user`,
/// `--transport http`, `--header <header>`). `-s user`, weil der Eintrag sonst
/// nur für den Ordner gilt, in dem der Befehl lief.
pub fn schnipsel_claude(endpunkt: &str, token: &str) -> String {
    format!(
        "claude mcp add -s user --transport http quiver {endpunkt} --header \"Authorization: Bearer {token}\""
    )
}

/// Ein JSON-Block `{ <wurzel>: { "quiver": { … } } }` zum Eintragen.
fn schnipsel_block(wurzel: &str, art: &str, endpunkt: &str, token: &str) -> String {
    let wert = serde_json::json!({
        wurzel: {
            "quiver": {
                "type": art,
                "url": endpunkt,
                "headers": { "Authorization": format!("Bearer {token}") },
            }
        }
    });
    serde_json::to_string_pretty(&wert).unwrap_or_default()
}

/// Die Einstellung für OpenCode (`opencode.json`, Schlüssel `mcp`).
pub fn schnipsel_opencode(endpunkt: &str, token: &str) -> String {
    schnipsel_block("mcp", "remote", endpunkt, token)
}

/// Die Einstellung für GitHub Copilot in VS Code (`.vscode/mcp.json` bzw. die
/// Benutzer-`mcp.json`, Schlüssel `servers`).
pub fn schnipsel_copilot(endpunkt: &str, token: &str) -> String {
    schnipsel_block("servers", "http", endpunkt, token)
}

/// Der Befehl für Hermes. `--auth header` nimmt ein Token, das schon in
/// `~/.hermes/.env` (`MCP_QUIVER_API_KEY`) steht, ohne zu fragen – auch ein
/// altes, ungültiges. Darum setzt `hermes config set` es vorher; das schreibt
/// Schlüssel auf `_API_KEY` in die `.env` (geprüft im Quelltext von Hermes
/// 0.21, `config.py`/`mcp_config.py`). In `config.yaml` steht nur der Verweis.
pub fn schnipsel_hermes(endpunkt: &str, token: &str) -> String {
    format!(
        "hermes config set MCP_QUIVER_API_KEY {token} && \
         hermes mcp add quiver --url {endpunkt} --auth header"
    )
}

/// Dasselbe als JSON für andere MCP-Clients – zum Einfügen in die eigene
/// Konfiguration (Schlüssel `mcpServers`).
pub fn schnipsel_json(endpunkt: &str, token: &str) -> String {
    schnipsel_block("mcpServers", "http", endpunkt, token)
}

/// Ein Schnipsel zum Einrichten: wohin er gehört und was zu kopieren ist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schnipsel {
    /// Die Zeile, die sagt, wo man ihn einfügt.
    pub ort: String,
    /// Der Text, der kopiert wird.
    pub text: String,
}

/// Die Schnipsel für eine Agent-Art. Hermes bekommt drei: den Befehl, das
/// Token für seine Rückfrage und den Prüfbefehl danach. „Andere" bekommt das
/// allgemeine JSON.
///
/// Jeder Schnipsel ist fertig zum Einfügen und trägt das Token als Wert. Hermes
/// bekommt dazu den Prüfbefehl.
pub fn schnipsel(sprache: Sprache, art: &AgentArt, endpunkt: &str, token: &str) -> Vec<Schnipsel> {
    let ort = |schluessel: &str| t(sprache, schluessel);
    match art {
        AgentArt::Pi => vec![Schnipsel {
            ort: ort("agenten.ort.shell"),
            text: schnipsel_pi(endpunkt, token),
        }],
        AgentArt::ClaudeCode => vec![Schnipsel {
            ort: ort("agenten.ort.shell"),
            text: schnipsel_claude(endpunkt, token),
        }],
        AgentArt::OpenCode => vec![Schnipsel {
            ort: ort("agenten.ort.opencode"),
            text: schnipsel_opencode(endpunkt, token),
        }],
        AgentArt::Copilot => vec![Schnipsel {
            ort: ort("agenten.ort.copilot"),
            text: schnipsel_copilot(endpunkt, token),
        }],
        AgentArt::Hermes => vec![
            Schnipsel {
                ort: ort("agenten.ort.hermes"),
                text: schnipsel_hermes(endpunkt, token),
            },
            Schnipsel {
                ort: ort("agenten.ort.hermes_test"),
                text: "hermes mcp test quiver".to_string(),
            },
        ],
        AgentArt::Andere(_) => vec![Schnipsel {
            ort: ort("agenten.ort.andere"),
            text: schnipsel_json(endpunkt, token),
        }],
    }
}

/// Die Art eines Agenten (Summentyp). Bekannte Arten haben einen festen Namen,
/// unter dem sie gekoppelt werden; „Andere" trägt seinen Namen selbst.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentArt {
    Pi,
    ClaudeCode,
    OpenCode,
    Copilot,
    Hermes,
    Andere(String),
}

impl AgentArt {
    /// Die wählbaren Arten in der Reihenfolge der Auswahl.
    pub fn alle() -> Vec<AgentArt> {
        vec![
            AgentArt::Pi,
            AgentArt::ClaudeCode,
            AgentArt::OpenCode,
            AgentArt::Copilot,
            AgentArt::Hermes,
            AgentArt::Andere(String::new()),
        ]
    }

    /// Der Name, unter dem der Agent gekoppelt wird.
    pub fn name(&self) -> String {
        match self {
            AgentArt::Pi => "pi".to_string(),
            AgentArt::ClaudeCode => "claude-code".to_string(),
            AgentArt::OpenCode => "opencode".to_string(),
            AgentArt::Copilot => "copilot".to_string(),
            AgentArt::Hermes => "hermes".to_string(),
            AgentArt::Andere(name) => name.trim().to_string(),
        }
    }

    /// Anzeigename in der Auswahl. Markennamen bleiben, wie sie heißen; nur
    /// „Andere" wird übersetzt.
    pub fn anzeige(&self, sprache: Sprache) -> String {
        match self {
            AgentArt::Pi => "pi".to_string(),
            AgentArt::ClaudeCode => "Claude Code".to_string(),
            AgentArt::OpenCode => "OpenCode".to_string(),
            AgentArt::Copilot => "GitHub Copilot".to_string(),
            AgentArt::Hermes => "Hermes".to_string(),
            AgentArt::Andere(_) => t(sprache, "agenten.art_andere"),
        }
    }

    /// Bekannte Art: der Name steht fest.
    pub fn ist_fest(&self) -> bool {
        !matches!(self, AgentArt::Andere(_))
    }

    /// Gleiche Art? „Andere" zählt als eine Art, egal welcher Name darin steht.
    pub fn gleich(&self, andere: &AgentArt) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(andere)
    }

    /// Aus einem gekoppelten Namen die Art erkennen (ohne Groß-/
    /// Kleinschreibung). Unbekanntes wird zu „Andere".
    pub fn aus_name(name: &str) -> AgentArt {
        match name.trim().to_lowercase().as_str() {
            "pi" => AgentArt::Pi,
            "claude-code" | "claude" => AgentArt::ClaudeCode,
            "opencode" => AgentArt::OpenCode,
            "copilot" | "github-copilot" => AgentArt::Copilot,
            "hermes" => AgentArt::Hermes,
            _ => AgentArt::Andere(name.trim().to_string()),
        }
    }

    /// Der einzutragende Name: fest bei bekannter Art, sonst die Eingabe.
    pub fn einzutragen(&self, eingabe: &str) -> String {
        match self {
            AgentArt::Andere(_) => eingabe.trim().to_string(),
            fest => fest.name(),
        }
    }
}

/// Eine Zeile der Art-Auswahl.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtZeile {
    pub art: AgentArt,
    /// Schon gekoppelt: dann nicht mehr wählbar.
    pub gekoppelt: bool,
}

/// Die Art-Auswahl über den schon gekoppelten Namen: bekannte Arten, die es
/// bereits gibt, sind ausgegraut; „Andere" bleibt immer wählbar.
pub fn arten_auswahl(gekoppelte: &[String]) -> Vec<ArtZeile> {
    AgentArt::alle()
        .into_iter()
        .map(|art| {
            let gekoppelt = art.ist_fest() && name_vergeben(&art.name(), gekoppelte);
            ArtZeile { art, gekoppelt }
        })
        .collect()
}

/// Die erste noch freie Art — damit ein Dialog nicht mit einer ausgegrauten
/// Zeile beginnt. Ist alles Bekannte gekoppelt, ist es „Andere".
pub fn erste_freie(gekoppelte: &[String]) -> AgentArt {
    arten_auswahl(gekoppelte)
        .into_iter()
        .find(|zeile| !zeile.gekoppelt)
        .map(|zeile| zeile.art)
        .unwrap_or_else(|| AgentArt::Andere(String::new()))
}

/// Ist dieser Name schon vergeben? Ohne Groß-/Kleinschreibung und ohne
/// Leerzeichen am Rand – dieselbe Regel wie in [`quiver_client::Kern::agent_koppeln`].
pub fn name_vergeben(name: &str, gekoppelte: &[String]) -> bool {
    let gesucht = name.trim().to_lowercase();
    !gesucht.is_empty()
        && gekoppelte
            .iter()
            .any(|vorhanden| vorhanden.trim().to_lowercase() == gesucht)
}

/// Name, unter dem sich das Gerät beim Server vorstellt. Ohne
/// Plattformabfrage (AGENTS.md §2.10): erst eine eigene Umgebungsvariable,
/// dann, was die Umgebung ohnehin mitbringt.
pub fn geraetename() -> String {
    geraetename_aus(|name| std::env::var(name).ok())
}

/// Wie [`geraetename`], aber mit einer nachschlagbaren Umgebung (Test).
pub fn geraetename_aus(lesen: impl Fn(&str) -> Option<String>) -> String {
    for name in ["MCP_QUIVER_GERAET", "HOSTNAME", "COMPUTERNAME"] {
        if let Some(wert) = lesen(name) {
            let wert = wert.trim();
            if !wert.is_empty() {
                return wert.to_string();
            }
        }
    }
    "quiver".to_string()
}

// ------------------------------------------------- Protokoll (Aufgabe 17)

/// Was die Filterleiste einstellt, als Abfrage für den Kern. Leere Namen
/// heißen „alle“.
pub fn protokoll_filter(eingaben: &ProtokollEingaben) -> ProtokollFilter {
    ProtokollFilter {
        eintrag: (!eingaben.eintrag.trim().is_empty())
            .then(|| EintragId::neu(eingaben.eintrag.trim())),
        tool: nicht_leer(&eingaben.tool),
        agent: nicht_leer(&eingaben.agent),
        nur_fehler: eingaben.nur_fehler,
        seit: Some(protokoll::seit(eingaben.zeitraum)),
        anzahl: None,
    }
}

/// Der Freitext des Reiters „Tool-Logs“ als Abfrage.
pub fn log_filter(suche: &str) -> quiver_client::protokoll::LogFilter {
    quiver_client::protokoll::LogFilter {
        enthaelt: nicht_leer(suche),
        seit: None,
        anzahl: None,
    }
}

fn nicht_leer(wert: &str) -> Option<String> {
    let wert = wert.trim();
    (!wert.is_empty()).then(|| wert.to_string())
}

/// Die Bedeutung eines Ergebnisses: gut, Fehler, Warnung.
pub fn status_ton(status: Status) -> Ton {
    match status {
        Status::Ok => Ton::Gut,
        Status::Fehler => Ton::Fehler,
        Status::Abgelehnt => Ton::Warnung,
    }
}

/// Das Abzeichen eines Aufrufs.
pub fn status_text(sprache: Sprache, status: Status) -> String {
    match status {
        Status::Ok => t(sprache, "protokoll.status.ok"),
        Status::Fehler => t(sprache, "protokoll.status.fehler"),
        Status::Abgelehnt => t(sprache, "protokoll.status.abgelehnt"),
    }
}

/// Die Uhrzeit eines Aufrufs (`2026-01-02T03:04:05Z` → `03:04:05`).
pub fn zeit_text(zeit: &str) -> String {
    let rest = zeit.split_once('T').map(|(_, rest)| rest).unwrap_or(zeit);
    rest.chars().take(8).collect()
}

/// Das Datum eines Aufrufs (`2026-01-02T03:04:05Z` → `2026-01-02`) — steht
/// in der Protokollzeile im Hinweis, nicht in der Spalte (Aufgabe 18).
pub fn datum_text(zeit: &str) -> String {
    zeit.split_once('T')
        .map_or(zeit, |(datum, _)| datum)
        .to_string()
}

/// Das Werkzeug einer Zeile: `eintrag › tool` — der Eintrag steht einmal,
/// nicht doppelt im Werkzeugnamen (Aufgabe 18).
pub fn tool_text(aufruf: &Aufruf) -> String {
    let eintrag = aufruf.eintrag.als_str();
    // Nur das eigene Präfix abtrennen – keine Zerlegung am `__` (Paket 3).
    let praefix = format!("{eintrag}__");
    let kurz = aufruf
        .tool
        .strip_prefix(&praefix)
        .filter(|kurz| !kurz.is_empty())
        .unwrap_or(&aufruf.tool);
    format!("{eintrag} › {kurz}")
}

/// Der Name einer Protokollzeile — der zugängliche Name des Knopfs, der das
/// Detail öffnet. Eine Wahrheit für Ansicht und Test.
pub fn aufruf_zeile(sprache: Sprache, aufruf: &Aufruf) -> String {
    format!(
        "{} {} {} {}",
        zeit_text(&aufruf.zeit),
        status_text(sprache, aufruf.status),
        tool_text(aufruf),
        aufruf.agent
    )
}

/// Welche Spalten die Protokolltabelle zeigt. Unter `breakpoint.formular`
/// fallen Agent und Dauer weg; sie stehen dann im Detail (Aufgabe 18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProtokollSpalten {
    pub agent: bool,
    pub dauer: bool,
}

/// Die Spalten der Protokolltabelle bei dieser Fensterbreite.
pub fn protokoll_spalten(fenster_breite: f32) -> ProtokollSpalten {
    let breit = fenster_breite >= crate::thema::BREAKPOINT_FORMULAR;
    ProtokollSpalten {
        agent: breit,
        dauer: breit,
    }
}

/// Die Stufe, die eine Prozesszeile selbst nennt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogStufe {
    Fehler,
    Warnung,
    Info,
}

/// Die Stufe aus dem Text einer Prozesszeile — viele Tools schreiben sie ins
/// stderr, ein eigenes Feld gibt es nicht (Aufgabe 18).
pub fn log_stufe_art(text: &str) -> Option<LogStufe> {
    let oben = text.to_uppercase();
    if ["ERROR", "FATAL", "PANIC", "FEHLER"]
        .iter()
        .any(|wort| oben.contains(wort))
    {
        Some(LogStufe::Fehler)
    } else if oben.contains("WARN") {
        Some(LogStufe::Warnung)
    } else if oben.contains("INFO") {
        Some(LogStufe::Info)
    } else {
        None
    }
}

/// Die Stufe als kurzes Wort für die Spalte.
pub fn log_stufe(sprache: Sprache, text: &str) -> Option<String> {
    log_stufe_art(text).map(|stufe| {
        t(
            sprache,
            match stufe {
                LogStufe::Fehler => "protokoll.stufe.fehler",
                LogStufe::Warnung => "protokoll.stufe.warnung",
                LogStufe::Info => "protokoll.stufe.info",
            },
        )
    })
}

/// Die Bedeutung einer Prozesszeile: Fehlerzeilen stehen in der Fehlerfarbe,
/// Warnungen als Warnung, alles andere normal (Aufgabe 18).
pub fn log_ton(text: &str) -> Ton {
    match log_stufe_art(text) {
        Some(LogStufe::Fehler) => Ton::Fehler,
        Some(LogStufe::Warnung) => Ton::Warnung,
        Some(LogStufe::Info) | None => Ton::Normal,
    }
}

/// Wie lange ein Aufruf gedauert hat.
pub fn dauer_text(sprache: Sprache, millisekunden: u64) -> String {
    tf(sprache, "protokoll.dauer", &[&millisekunden])
}

/// Der Name eines Zeitraums in der Filterleiste.
pub fn zeitraum_text(sprache: Sprache, zeitraum: Zeitraum) -> String {
    match zeitraum {
        Zeitraum::Stunde => t(sprache, "protokoll.zeitraum.stunde"),
        Zeitraum::Heute => t(sprache, "protokoll.zeitraum.heute"),
        Zeitraum::Tage => t(sprache, "protokoll.zeitraum.tage"),
    }
}

/// Was „Kopieren“ im Detail-Dialog in die Zwischenablage legt: eine Zeile
/// je Angabe, ohne Geheimes (die Argumente sind schon maskiert).
/// Einen Grund aus dem Schlüsselspeicher kurz und einzeilig machen.
///
/// Die Meldung eines Systems kann lang und mehrzeilig sein (etwa ein
/// D-Bus-Fehler); im Fenster steht eine Zeile, die den Grund nennt. Reine
/// Funktion, damit sie prüfbar ist.
pub fn grund_kurz(grund: &str) -> String {
    /// So viele Zeichen passen in die Zeile unter „nur als Datei geschützt“.
    const GRUND_MAX: usize = 160;
    let einzeilig: String = grund
        .chars()
        .map(|zeichen| if zeichen.is_control() { ' ' } else { zeichen })
        .collect();
    let gefasst = einzeilig.split_whitespace().collect::<Vec<_>>().join(" ");
    if gefasst.chars().count() <= GRUND_MAX {
        return gefasst;
    }
    let mut aus: String = gefasst.chars().take(GRUND_MAX).collect();
    aus.push('…');
    aus
}

pub fn aufruf_text(sprache: Sprache, aufruf: &Aufruf) -> String {
    let mut zeilen = vec![
        format!("{}: {}", t(sprache, "protokoll.spalte.zeit"), aufruf.zeit),
        format!("{}: {}", t(sprache, "protokoll.spalte.agent"), aufruf.agent),
        format!(
            "{}: {}",
            t(sprache, "protokoll.spalte.eintrag"),
            aufruf.eintrag
        ),
        format!("{}: {}", t(sprache, "protokoll.spalte.tool"), aufruf.tool),
        format!(
            "{}: {}",
            t(sprache, "protokoll.spalte.dauer"),
            dauer_text(sprache, aufruf.dauer_ms)
        ),
        format!(
            "{}: {}",
            t(sprache, "protokoll.spalte.status"),
            status_text(sprache, aufruf.status)
        ),
    ];
    if !aufruf.argumente.is_empty() {
        zeilen.push(format!(
            "{}: {}",
            t(sprache, "protokoll.argumente"),
            aufruf.argumente
        ));
    }
    if let Some(fehler) = &aufruf.fehler {
        zeilen.push(format!("{}: {fehler}", t(sprache, "protokoll.fehlertext")));
    }
    if !aufruf.vorschau.is_empty() {
        zeilen.push(format!(
            "{}: {}",
            t(sprache, "protokoll.vorschau"),
            aufruf.vorschau
        ));
    }
    zeilen.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use quiver_client::{AgentSicht, UpdateLage};
    use quiver_domain::{EintragId, Feld};

    fn modell(verbindung: Verbindung) -> Modell {
        Modell {
            verbindung,
            eintraege: Vec::new(),
            agenten: vec![AgentSicht {
                id: "a1".into(),
                name: "pi".into(),
                zugriff: Default::default(),
                verbunden: true,
            }],
            endpunkt: "http://127.0.0.1:8741/mcp".into(),
            abgelehnt: false,
            server_zu_alt: false,
            anmelde_grund: None,
            benutzer: None,
            server_url: None,
            anmeldewege: None,
            protokoll_fuer_agenten: false,
            nutzungsstatistik: true,
            tresor_fehler: None,
            schluessel: None,
            profil_hinweis: None,
            update: quiver_client::UpdateLage::Unbekannt,
            vorgaben: quiver_client::Vorgaben::default(),
            fortschritt: quiver_client::Fortschritt::Ruhe,
        }
    }

    fn verbunden() -> Verbindung {
        Verbindung::Verbunden {
            server: "http://quiver.example".into(),
            geraet: "rechner".into(),
        }
    }

    fn eintrag() -> EintragSicht {
        EintragSicht {
            id: EintragId::neu("echo"),
            titel: "Echo".into(),
            beschreibung: "Werkzeuge zum Ausprobieren.".into(),
            zustand: EintragZustand::WartetAufWerte {
                felder: vec!["PFAD".into()],
            },
            fehlende: Vec::new(),
            felder: vec![
                Feld {
                    name: "PFAD".into(),
                    beschreibung: "Ordner".into(),
                    quelle: Quelle::Client,
                    pflicht: true,
                    standard: None,
                    link: None,
                    ..Default::default()
                },
                Feld {
                    name: "SCHLUESSEL".into(),
                    beschreibung: "Geheimnis".into(),
                    quelle: Quelle::Geheim,
                    pflicht: false,
                    standard: None,
                    link: None,
                    ..Default::default()
                },
            ],
            lokale_werte: quiver_domain::werte(&[("PFAD", "/tmp")]),
            geheim_gesetzt: vec!["SCHLUESSEL".into()],
            tools: vec!["echo".into()],
            anmeldung: None,
            einrichtung: None,
            zugaenge: None,
            verbindungstest: None,
            am_geraet_aus: false,
            unzulaessig: None,
            nicht_installiert: None,
            nicht_fuer_system: false,
            freigabe: None,
            ladeanteil: None,
            vorgaben: Default::default(),
        }
    }

    #[test]
    fn startseite_ohne_server_ist_die_verbindung() {
        assert_eq!(
            startseite(&modell(Verbindung::NichtEingebunden)),
            Seite::Verbindung
        );
        assert_eq!(startseite(&modell(verbunden())), Seite::Uebersicht);
        assert_eq!(
            startseite(&modell(Verbindung::Getrennt {
                server: "http://x".into(),
                fehler: "weg".into(),
            })),
            Seite::Uebersicht,
            "getrennt heißt nicht ungebunden"
        );
    }

    #[test]
    fn seite_folgt_der_verbindung() {
        let zu = verbunden();
        // Gerade eingebunden: ab zu den Tools.
        assert_eq!(
            seite_nach_wechsel(&Verbindung::NichtEingebunden, &zu, Seite::Verbindung),
            Seite::Tools
        );
        // Abgemeldet: zurück zur Verbindung, egal wo man war.
        assert_eq!(
            seite_nach_wechsel(&zu, &Verbindung::NichtEingebunden, Seite::Agenten),
            Seite::Verbindung
        );
        // Sonst bleibt die gewählte Seite.
        assert_eq!(seite_nach_wechsel(&zu, &zu, Seite::Agenten), Seite::Agenten);
        // Während der Browser-Anmeldung und bei „neu anmelden“ bleibt die
        // Verbindungsseite vorn, auch wenn man woanders war (Aufgabe 22).
        let browser = Verbindung::WartetAufBrowser {
            server: "https://quiver.example".into(),
            adresse: "https://quiver.example/auth/geraet/start".into(),
        };
        assert_eq!(
            seite_nach_wechsel(&zu, &browser, Seite::Tools),
            Seite::Verbindung
        );
        let neu = Verbindung::NeuAnmelden {
            server: "https://quiver.example".into(),
            text: "neu".into(),
        };
        assert_eq!(
            seite_nach_wechsel(&browser, &neu, Seite::Verbindung),
            Seite::Verbindung
        );
        // Danach wieder zu den Tools.
        assert_eq!(
            seite_nach_wechsel(&neu, &zu, Seite::Verbindung),
            Seite::Tools
        );
    }

    #[test]
    fn drei_zustaende_drei_bedeutungen() {
        let sprache = Sprache::De;
        let laeuft = EintragZustand::Laeuft { tools: 3 };
        let wartet = EintragZustand::WartetAufWerte {
            felder: vec!["PFAD".into(), "KEY".into()],
        };
        let fehler = EintragZustand::Fehler {
            text: "kaputt".into(),
        };
        assert_eq!(zustand_ton(&laeuft), Ton::Gut);
        assert_eq!(zustand_ton(&wartet), Ton::Warnung);
        assert_eq!(zustand_ton(&fehler), Ton::Fehler);
        assert_eq!(zustand_ton(&EintragZustand::Startet), Ton::Leise);
        assert_eq!(zustand_text(sprache, &laeuft), "Läuft · 3 Tools");
        assert_eq!(zustand_text(sprache, &wartet), "Braucht Angaben: PFAD, KEY");
        assert_eq!(zustand_text(sprache, &fehler), "Fehler");
        assert_eq!(fehlertext(&fehler), Some("kaputt"));
        assert_eq!(fehlertext(&laeuft), None);
        // Eine leere Feldliste bleibt beim kurzen Text.
        assert_eq!(
            zustand_text(
                sprache,
                &EintragZustand::WartetAufWerte { felder: Vec::new() }
            ),
            "Braucht Angaben"
        );
    }

    /// Am Gerät abgeschaltet und unbekannt sind neutral – kein Fehler
    /// (Aufgabe 19).
    #[test]
    fn abgeschaltet_und_unbekannt_sind_neutral() {
        for zustand in [EintragZustand::AmGeraetAus, EintragZustand::Unbekannt] {
            assert_eq!(zustand_ton(&zustand), Ton::Blass);
            assert_eq!(fehlertext(&zustand), None);
        }
        assert_eq!(
            zustand_text(Sprache::De, &EintragZustand::AmGeraetAus),
            "Abgeschaltet"
        );
        assert_eq!(
            zustand_text(Sprache::En, &EintragZustand::AmGeraetAus),
            "Switched off"
        );
        assert_eq!(
            zustand_text(Sprache::De, &EintragZustand::Unbekannt),
            "Unbekannt"
        );
    }

    /// Der Filter „nur aktive“ lässt abgeschaltete Karten weg (Aufgabe 19).
    #[test]
    fn suche_findet_werkzeuge_und_diagnose_bleibt_anonym() {
        let mut m = modell(verbunden());
        m.eintraege = vec![eintrag()];
        m.eintraege[0].tools = vec!["MeinWerkzeug".into()];
        let mut s = crate::modell::Sicht::neu(m, &Default::default());
        s.suche = "  werkZEug ".into();
        assert_eq!(filtern(&s).len(), 1);
        s.tool_filter = ToolFilter::Favoriten;
        assert!(filtern(&s).is_empty());
        s.favoriten.insert("echo".into());
        assert_eq!(filtern(&s).len(), 1);
        let d = diagnose(&s.modell);
        assert!(!d.contains("MeinWerkzeug") && !d.contains("http") && !d.contains("echo"));
    }

    #[test]
    fn der_filter_nur_aktive_laesst_abgeschaltete_weg() {
        let mut aus = eintrag();
        aus.id = EintragId::neu("aus");
        aus.am_geraet_aus = true;
        aus.zustand = EintragZustand::AmGeraetAus;
        aus.tools.clear();
        let liste = vec![eintrag(), aus];

        let alle = sichtbare_eintraege(&liste, false);
        assert_eq!(alle.len(), 2, "ohne Filter steht alles da");
        let aktive = sichtbare_eintraege(&liste, true);
        assert_eq!(aktive.len(), 1, "mit Filter nur das Aktive");
        assert_eq!(aktive[0].id.als_str(), "echo");
    }

    #[test]
    fn anmeldung_hat_fuenf_zustaende_und_je_einen_knopf() {
        let sprache = Sprache::De;
        // Abgemeldet und unbekannt: derselbe Satz, „Anmelden“.
        for zustand in [AnmeldeZustand::Abgemeldet, AnmeldeZustand::Unbekannt] {
            let zeile = anmeldung_zeile(sprache, &zustand);
            assert_eq!(zeile.ton, Ton::Warnung);
            assert_eq!(zeile.text, "Nicht angemeldet");
            assert_eq!(zeile.knopf, AnmeldeKnopf::Anmelden);
        }
        // Läuft: leise, kein Knopf.
        let laeuft = anmeldung_zeile(sprache, &AnmeldeZustand::Laeuft);
        assert_eq!(laeuft.ton, Ton::Leise);
        assert_eq!(laeuft.text, "Anmeldung im Browser läuft …");
        assert_eq!(laeuft.knopf, AnmeldeKnopf::Keiner);
        // Geprüft wird gerade: Drehsymbol, kein Knopf.
        let pruefe = anmeldung_zeile(sprache, &AnmeldeZustand::Pruefe);
        assert_eq!(pruefe.ton, Ton::Leise);
        assert_eq!(pruefe.text, "Prüfe Anmeldung …");
        assert_eq!(pruefe.knopf, AnmeldeKnopf::Keiner);
        assert!(dreht_sich(&AnmeldeZustand::Pruefe));
        assert!(!dreht_sich(&AnmeldeZustand::Laeuft));
        // Angemeldet: Konto und „Abmelden“; ohne Konto bleibt der Name weg.
        let angemeldet = anmeldung_zeile(
            sprache,
            &AnmeldeZustand::Angemeldet {
                konto: Some("test@beispiel.de".into()),
            },
        );
        assert_eq!(angemeldet.ton, Ton::Gut);
        assert_eq!(angemeldet.text, "Angemeldet als test@beispiel.de");
        assert_eq!(angemeldet.knopf, AnmeldeKnopf::Abmelden);
        let ohne = anmeldung_zeile(sprache, &AnmeldeZustand::Angemeldet { konto: None });
        assert_eq!(ohne.text, "Angemeldet");
        // Läuft ab: Warnung, „Anmelden“ (nicht „Abmelden“).
        let ab = anmeldung_zeile(
            sprache,
            &AnmeldeZustand::LaeuftAb {
                konto: Some("test@beispiel.de".into()),
            },
        );
        assert_eq!(ab.ton, Ton::Warnung);
        assert_eq!(
            ab.text,
            "Angemeldet als test@beispiel.de – die Anmeldung läuft bald ab"
        );
        assert_eq!(ab.knopf, AnmeldeKnopf::Anmelden);
        let ab = anmeldung_zeile(sprache, &AnmeldeZustand::LaeuftAb { konto: None });
        assert_eq!(ab.text, "Die Anmeldung läuft bald ab");
        // Fehler: der Text des Fehlers, „Erneut prüfen“.
        let fehler = anmeldung_zeile(
            sprache,
            &AnmeldeZustand::Fehler {
                text: "Der Status endet mit Code 7".into(),
            },
        );
        assert_eq!(fehler.ton, Ton::Fehler);
        assert_eq!(fehler.text, "Der Status endet mit Code 7");
        assert_eq!(fehler.knopf, AnmeldeKnopf::Pruefen);

        // Englisch ist übersetzt, nicht kopiert.
        let en = anmeldung_zeile(Sprache::En, &AnmeldeZustand::Abgemeldet);
        assert_eq!(en.text, "Not signed in");
        let en = anmeldung_zeile(Sprache::En, &AnmeldeZustand::Pruefe);
        assert_eq!(en.text, "Checking sign-in …");
        let en = anmeldung_zeile(Sprache::En, &AnmeldeZustand::LaeuftAb { konto: None });
        assert_eq!(en.text, "The sign-in expires soon");
        let en = anmeldung_zeile(Sprache::En, &AnmeldeZustand::Fehler { text: "x".into() });
        assert_eq!(en.knopf, AnmeldeKnopf::Pruefen);
        let en = anmeldung_zeile(
            Sprache::En,
            &AnmeldeZustand::Angemeldet {
                konto: Some("test@beispiel.de".into()),
            },
        );
        assert_eq!(en.text, "Signed in as test@beispiel.de");
    }

    /// Je Karte ein Knopf für die Angaben, nie zwei (Aufgabe 35, §5).
    #[test]
    fn eine_karte_hat_einen_knopf_fuer_die_angaben() {
        // Fehlen Pflichtangaben, gibt es nur „Angaben ergänzen“.
        let wartet = eintrag();
        assert_eq!(
            zustand_text(Sprache::De, &wartet.zustand),
            "Braucht Angaben: PFAD"
        );
        assert_eq!(kartenknopf(&wartet), Kartenknopf::AngabenErgaenzen);

        // Sind sie da, gibt es nur den Stift.
        let mut fertig = wartet.clone();
        fertig.zustand = EintragZustand::Laeuft { tools: 1 };
        assert_eq!(kartenknopf(&fertig), Kartenknopf::Bearbeiten);

        // Nichts einzutragen, keine Zugangsliste: kein Knopf.
        let mut leer = fertig.clone();
        leer.felder.clear();
        assert_eq!(kartenknopf(&leer), Kartenknopf::Keiner);
    }

    #[test]
    fn einrichtung_hat_drei_zustaende_und_je_einen_knopf() {
        let sprache = Sprache::De;
        // Bereit: der Knopf „Einrichten“, leise erklärt.
        let bereit = einrichtung_zeile(sprache, &EinrichtZustand::Bereit);
        assert_eq!(bereit.ton, Ton::Leise);
        assert_eq!(bereit.text, "Einrichtung im Browser");
        assert_eq!(bereit.knopf, EinrichtKnopf::Einrichten);
        // Läuft: derselbe leise Ton und „Abbrechen“ – eine hängende
        // Einrichtung lässt sich beenden (Paket 3).
        let laeuft = einrichtung_zeile(sprache, &EinrichtZustand::Laeuft);
        assert_eq!(laeuft.ton, Ton::Leise);
        assert_eq!(laeuft.text, "Einrichtung im Browser geöffnet …");
        assert_eq!(laeuft.knopf, EinrichtKnopf::Abbrechen);
        // Fehler: sein Text und „Erneut versuchen“.
        let fehler = einrichtung_zeile(
            sprache,
            &EinrichtZustand::Fehler {
                text: "Die Einrichtung endet mit Code 3".into(),
            },
        );
        assert_eq!(fehler.ton, Ton::Fehler);
        assert_eq!(fehler.text, "Die Einrichtung endet mit Code 3");
        assert_eq!(fehler.knopf, EinrichtKnopf::Erneut);
        // Englisch ist übersetzt, nicht kopiert.
        let en = einrichtung_zeile(Sprache::En, &EinrichtZustand::Bereit);
        assert_eq!(en.text, "Setup in the browser");
        let en = einrichtung_zeile(Sprache::En, &EinrichtZustand::Laeuft);
        assert_eq!(en.text, "Setup opened in the browser …");
    }

    #[test]
    fn verbindung_in_worten() {
        let (ton, text) = verbindung_status(Sprache::De, &verbunden());
        assert_eq!(ton, Ton::Gut);
        assert_eq!(text, "Verbunden mit http://quiver.example");
        let (ton, _) = verbindung_status(
            Sprache::De,
            &Verbindung::Getrennt {
                server: "http://x".into(),
                fehler: "weg".into(),
            },
        );
        assert_eq!(ton, Ton::Fehler);
        // Neue Zustände der Server-Anmeldung (Aufgabe 22) sind kurz genug
        // für die Kopfzeile.
        let neu = Verbindung::NeuAnmelden {
            server: "https://quiver.example".into(),
            text: "neu".into(),
        };
        assert_eq!(
            verbindung_status(Sprache::De, &neu).1,
            "Neu anmelden",
            "kurz, sonst schneidet die Kopfzeile ab"
        );
        assert_eq!(tray_zeile(&modell(neu), Sprache::De), "Neu anmelden nötig");
        assert_eq!(
            tray_zeile(
                &modell(Verbindung::WartetAufBrowser {
                    server: "https://quiver.example".into(),
                    adresse: "https://quiver.example/auth/geraet/start".into(),
                }),
                Sprache::En
            ),
            "Signing in via browser …"
        );
    }

    /// Ein Eintrag mit Vorgaben des Servers (Aufgabe 36).
    fn eintrag_mit_vorgaben() -> EintragSicht {
        let mut eintrag = eintrag();
        eintrag.vorgaben = quiver_domain::Vorgaben {
            fest: quiver_domain::werte(&[("PFAD", "/vom-server")]),
            vorschlag: quiver_domain::werte(&[("SCHLUESSEL", "/vorschlag")]),
        };
        eintrag
    }

    /// Fest steht im Feld und ist nicht änderbar; ein Vorschlag füllt nur, was
    /// am Gerät leer ist – und Geheimes wird nie vorgegeben (Aufgabe 36).
    #[test]
    fn vorgaben_fuellen_leere_felder() {
        let liste = eingaben(&eintrag_mit_vorgaben());
        let pfad = &liste[0];
        assert_eq!(pfad.wert, "/vom-server", "fest schlägt den Gerätewert");
        assert_eq!(
            pfad.vorgabe,
            Some(Feldvorgabe {
                fest: true,
                wert: "/vom-server".into()
            })
        );
        let schluessel = &liste[1];
        assert_eq!(schluessel.wert, "", "Geheimes bleibt leer");
        assert_eq!(
            schluessel.vorgabe, None,
            "ein Geheimnis lässt sich nicht vorbelegen"
        );
    }

    /// Die gespeicherten Werte gewinnen gegen einen Vorschlag, ein leerer Wert
    /// bekommt den Vorschlag gezeigt.
    #[test]
    fn vorschlag_fuellt_nur_leere_geraetewerte() {
        let mut eintrag = selbst_gebauter_eintrag();
        eintrag.vorgaben = quiver_domain::Vorgaben {
            fest: Werte::new(),
            vorschlag: quiver_domain::werte(&[("PFAD", "/opt/post")]),
        };
        let liste = eingaben(&eintrag);
        assert_eq!(liste[0].wert, "/tmp", "der Gerätewert gewinnt");
        assert_eq!(
            liste[0].vorgabe,
            Some(Feldvorgabe {
                fest: false,
                wert: "/opt/post".into()
            })
        );

        eintrag.lokale_werte.clear();
        let liste = eingaben(&eintrag);
        assert_eq!(liste[0].wert, "/opt/post", "der Vorschlag füllt");
    }

    /// Feste Werte und übernommene Vorschläge werden nicht am Gerät
    /// gespeichert; ein eigener Wert schon (Aufgabe 36).
    #[test]
    fn feste_und_uebernommene_vorgaben_werden_nicht_gespeichert() {
        let liste = eingaben(&eintrag_mit_vorgaben());
        let (lokal, geheim) = werte_splitten(&liste);
        assert!(
            lokal.get("PFAD").is_none_or(|wert| wert.is_empty()),
            "fest gehört nicht ans Gerät: {lokal:?}"
        );
        assert!(
            geheim.is_empty(),
            "ein leeres Geheimnis wird nicht geschickt"
        );

        // Ein Vorschlag, dem der User folgt, wird ebenfalls nicht gespeichert.
        let mut uebernommen = liste.clone();
        uebernommen[0].vorgabe = Some(Feldvorgabe {
            fest: false,
            wert: "/opt/post".into(),
        });
        uebernommen[0].wert = "/opt/post".into();
        let (lokal, _) = werte_splitten(&uebernommen);
        assert_eq!(lokal["PFAD"], "", "der Vorschlag bleibt beim Server");

        // Ein eigener Wert und ein Geheimnis gehen ans Gerät.
        let mut eigene = uebernommen.clone();
        eigene[0].wert = "/tmp/selbst".into();
        eigene[1].wert = "geheim".into();
        let (lokal, geheim) = werte_splitten(&eigene);
        assert_eq!(lokal["PFAD"], "/tmp/selbst");
        assert_eq!(geheim["SCHLUESSEL"], "geheim");
    }

    /// Ein kleiner Eintrag mit einem Feld `PFAD` (Client, angelegt am Gerät).
    fn selbst_gebauter_eintrag() -> EintragSicht {
        let mut eintrag = eintrag();
        eintrag.felder.truncate(1);
        eintrag.lokale_werte = quiver_domain::werte(&[("PFAD", "/tmp")]);
        eintrag
    }

    #[test]
    fn eingaben_vorbelegt_und_geheim_leer() {
        let eingaben = eingaben(&eintrag());
        assert_eq!(eingaben.len(), 2);
        assert_eq!(eingaben[0].name, "PFAD");
        assert_eq!(eingaben[0].wert, "/tmp");
        assert!(!eingaben[0].geheim);
        assert_eq!(eingaben[1].name, "SCHLUESSEL");
        assert!(eingaben[1].geheim);
        assert_eq!(eingaben[1].wert, "", "Geheimes wird nie angezeigt");
        assert!(eingaben[1].gesetzt);
    }

    #[test]
    fn leeres_geheimnis_bleibt_unveraendert() {
        let mut eingaben = eingaben(&eintrag());
        eingaben[0].wert = " /var/lib ".into();
        eingaben[1].wert = crate::modell::Eingabewert::text("");
        let (lokal, geheim) = werte_splitten(&eingaben);
        assert_eq!(
            lokal.get("PFAD").map(|wert| wert.as_str()),
            Some("/var/lib")
        );
        assert!(geheim.is_empty(), "nichts überschreiben");
        // Mit Wert wird es geschickt — und ein leerer lokaler Wert löscht.
        eingaben[1].wert = "s3cret".into();
        eingaben[0].wert = crate::modell::Eingabewert::text("");
        let (lokal, geheim) = werte_splitten(&eingaben);
        assert_eq!(lokal.get("PFAD").map(|wert| wert.as_str()), Some(""));
        assert_eq!(
            geheim.get("SCHLUESSEL").map(|wert| wert.as_str()),
            Some("s3cret")
        );
    }

    /// Outline aus der Aufgabe: `url` trägt die Adresse, `api_key` den Link.
    fn eintrag_mit_link() -> EintragSicht {
        let mut eintrag = eintrag();
        eintrag.felder = vec![
            Feld {
                name: "url".into(),
                beschreibung: "Adresse der Wiki".into(),
                quelle: Quelle::Client,
                pflicht: true,
                standard: None,
                link: None,
                ..Default::default()
            },
            Feld {
                name: "api_key".into(),
                beschreibung: "Token".into(),
                quelle: Quelle::Geheim,
                pflicht: true,
                standard: None,
                link: Some(FeldLink {
                    text: "Token in Outline erstellen".into(),
                    url: "${url}/settings/api-and-access".into(),
                }),
                ..Default::default()
            },
        ];
        eintrag.lokale_werte = Werte::new();
        eintrag.geheim_gesetzt = Vec::new();
        eintrag
    }

    #[test]
    fn link_knopf_folgt_den_aktuellen_eingaben() {
        let eintrag = eintrag_mit_link();
        let mut eingaben = eingaben(&eintrag);
        let link = eingaben[1].link.clone().expect("Link am zweiten Feld");
        assert!(eingaben[0].link.is_none(), "url ohne Link");
        let basis = link_basis(&eintrag);

        // Ohne Adresse bleibt der Knopf gesperrt — und sagt, was fehlt.
        assert_eq!(link_adresse(&link, &eingaben, &basis), None);
        assert_eq!(link_fehlende(&link, &eingaben, &basis), vec!["url"]);
        assert_eq!(
            link_hinweis(&link_fehlende(&link, &eingaben, &basis), Sprache::De),
            "Erst url eintragen"
        );

        // Die Eingabe im Dialog zählt, nicht nur der gespeicherte Wert (der
        // hier leer ist). Ein Schrägstrich am Ende stört nicht.
        eingaben[0].wert = " https://wiki.example.de/ ".into();
        assert_eq!(
            link_adresse(&link, &eingaben, &basis).as_deref(),
            Some("https://wiki.example.de/settings/api-and-access")
        );
        assert!(link_fehlende(&link, &eingaben, &basis).is_empty());

        // Nur http(s) kommt durch — auch wenn alles ausgefüllt ist.
        eingaben[0].wert = "javascript:alert(1)".into();
        assert_eq!(link_adresse(&link, &eingaben, &basis), None);
    }

    #[test]
    fn link_basis_sind_die_standardwerte() {
        let mut eintrag = eintrag_mit_link();
        eintrag.felder[0].standard = Some(" https://wiki.example.de ".into());
        let basis = link_basis(&eintrag);
        assert_eq!(
            basis.get("url").map(|wert| wert.as_str()),
            Some("https://wiki.example.de")
        );
        assert!(
            !basis.contains_key("api_key"),
            "leere Standards zählen nicht"
        );

        // Standard füllt die Lücke, die Eingabe gewinnt.
        let mut eingaben = eingaben(&eintrag);
        let link = eingaben[1].link.clone().expect("Link am zweiten Feld");
        assert_eq!(
            link_adresse(&link, &eingaben, &basis).as_deref(),
            Some("https://wiki.example.de/settings/api-and-access")
        );
        eingaben[0].wert = "https://anderes.example".into();
        assert_eq!(
            link_adresse(&link, &eingaben, &basis).as_deref(),
            Some("https://anderes.example/settings/api-and-access")
        );
    }

    #[test]
    fn platzhalter_kommen_in_reihenfolge_und_einmal() {
        assert_eq!(
            platzhalter("${b}/x/${a}/${b}"),
            vec!["b".to_string(), "a".to_string()]
        );
        assert!(platzhalter("ohne").is_empty(), "nichts zu ersetzen");
        assert!(platzhalter("${offen").is_empty(), "unvollständig");
    }

    #[test]
    fn schnipsel_sind_fertig_mit_token() {
        let e = "http://127.0.0.1:8741/mcp";
        assert_eq!(
            schnipsel_pi(e, "ab12"),
            "pi mcp add quiver --url http://127.0.0.1:8741/mcp \
             --header \"Authorization=Bearer ab12\""
        );
        assert_eq!(
            schnipsel_claude(e, "ab12"),
            "claude mcp add -s user --transport http quiver http://127.0.0.1:8741/mcp \
             --header \"Authorization: Bearer ab12\""
        );
        for (wurzel, art, text) in [
            ("mcp", "remote", schnipsel_opencode(e, "ab12")),
            ("servers", "http", schnipsel_copilot(e, "ab12")),
            ("mcpServers", "http", schnipsel_json(e, "ab12")),
        ] {
            let wert: serde_json::Value = serde_json::from_str(&text).expect("gültiges JSON");
            assert_eq!(
                wert,
                serde_json::json!({ wurzel: { "quiver": {
                    "type": art,
                    "url": e,
                    "headers": { "Authorization": "Bearer ab12" },
                }}}),
                "{text}"
            );
        }
    }

    #[test]
    fn jeder_agent_nur_einmal() {
        let gekoppelt = vec!["pi".to_string(), "Claude Code".to_string()];
        assert!(name_vergeben("PI", &gekoppelt), "ohne Groß/Klein");
        assert!(name_vergeben("  claude code ", &gekoppelt), "am Rand");
        assert!(!name_vergeben("hermes", &gekoppelt));
        assert!(!name_vergeben("  ", &gekoppelt), "leer ist kein Name");
        assert!(!name_vergeben("pi", &[]));
    }

    #[test]
    fn arten_haben_feste_namen() {
        assert_eq!(AgentArt::Pi.name(), "pi");
        assert_eq!(AgentArt::ClaudeCode.name(), "claude-code");
        assert_eq!(AgentArt::OpenCode.name(), "opencode");
        assert_eq!(AgentArt::Copilot.name(), "copilot");
        assert_eq!(AgentArt::Hermes.name(), "hermes");
        let andere = AgentArt::Andere("  mein-agent ".into());
        assert_eq!(andere.name(), "mein-agent");
        assert!(!andere.ist_fest());
        assert!(AgentArt::Pi.ist_fest());

        // Hin und zurück: bekannte Namen werden erkannt, fremde bleiben.
        for art in [
            AgentArt::Pi,
            AgentArt::ClaudeCode,
            AgentArt::OpenCode,
            AgentArt::Copilot,
            AgentArt::Hermes,
        ] {
            assert!(AgentArt::aus_name(&art.name()).gleich(&art));
        }
        assert!(AgentArt::aus_name("PI").gleich(&AgentArt::Pi));
        assert!(AgentArt::aus_name("claude").gleich(&AgentArt::ClaudeCode));
        assert_eq!(
            AgentArt::aus_name(" mein-agent "),
            AgentArt::Andere("mein-agent".into())
        );
        // Andere bleibt Andere, egal welcher Name darin steht.
        assert!(AgentArt::Andere("x".into()).gleich(&AgentArt::Andere("y".into())));

        // Der einzutragende Name: fest bei bekannter Art, sonst die Eingabe.
        assert_eq!(AgentArt::Hermes.einzutragen("egal"), "hermes");
        assert_eq!(
            AgentArt::Andere(String::new()).einzutragen("  mein-agent "),
            "mein-agent"
        );
    }

    #[test]
    fn gekoppelte_arten_sind_ausgegraut() {
        let zeilen = arten_auswahl(&["pi".into(), "Hermes".into(), "x".into()]);
        assert_eq!(zeilen.len(), 6, "fünf bekannte Arten und Andere");
        let gekoppelt = |art: &AgentArt| {
            zeilen
                .iter()
                .find(|zeile| zeile.art.gleich(art))
                .map(|zeile| zeile.gekoppelt)
                .expect("Art steht in der Auswahl")
        };
        assert!(gekoppelt(&AgentArt::Pi));
        assert!(gekoppelt(&AgentArt::Hermes), "ohne Groß/Klein");
        assert!(!gekoppelt(&AgentArt::OpenCode));
        assert!(
            !gekoppelt(&AgentArt::Andere(String::new())),
            "Andere bleibt immer wählbar"
        );

        // Doppelte Namen aus alten Profilen bleiben erhalten und stören nicht:
        // „pi" ist trotzdem nur eine ausgegraute Zeile.
        let mit_doppelten = arten_auswahl(&["pi".into(), "PI".into()]);
        assert_eq!(mit_doppelten.len(), 6);
        assert_eq!(
            mit_doppelten.iter().filter(|zeile| zeile.gekoppelt).count(),
            1
        );

        // Der Dialog beginnt bei der ersten freien Art …
        assert!(erste_freie(&["pi".into()]).gleich(&AgentArt::ClaudeCode));
        assert!(erste_freie(&[]).gleich(&AgentArt::Pi));
        // … und bei „Andere", wenn alles Bekannte vergeben ist.
        let alle = ["pi", "claude-code", "opencode", "copilot", "hermes"].map(String::from);
        assert!(erste_freie(&alle).gleich(&AgentArt::Andere(String::new())));
    }

    /// Ein Eintrag mit Zugangsliste wie bei quiver-ssh (Aufgabe 14).
    fn zugang_eintrag() -> EintragSicht {
        let mut port = Feld {
            name: "port".into(),
            beschreibung: "Port".into(),
            quelle: Quelle::Client,
            pflicht: false,
            standard: None,
            link: None,
            ..Default::default()
        };
        port.standard = Some("22".into());
        let mut eintrag = eintrag();
        eintrag.zugaenge = Some(ZugaengeSicht {
            titel: "Verbindungen".into(),
            einzahl: "Verbindung".into(),
            felder: vec![
                Feld {
                    name: "benutzer".into(),
                    beschreibung: "Benutzer".into(),
                    quelle: Quelle::Client,
                    pflicht: true,
                    standard: None,
                    link: None,
                    ..Default::default()
                },
                Feld {
                    name: "host".into(),
                    beschreibung: "Host".into(),
                    quelle: Quelle::Client,
                    pflicht: true,
                    standard: None,
                    link: None,
                    ..Default::default()
                },
                port,
                Feld {
                    name: "passwort".into(),
                    beschreibung: "Passwort".into(),
                    quelle: Quelle::Geheim,
                    pflicht: false,
                    standard: None,
                    link: None,
                    ..Default::default()
                },
            ],
            liste: vec![
                ZugangSicht {
                    name: "db-01".into(),
                    werte: quiver_domain::werte(&[
                        ("benutzer", "admin"),
                        ("host", "db-01.example"),
                    ]),
                    geheim_gesetzt: vec!["passwort".into()],
                },
                ZugangSicht {
                    name: "web-01".into(),
                    werte: quiver_domain::werte(&[
                        ("benutzer", "root"),
                        ("host", "web-01.example"),
                        ("port", "2222"),
                    ]),
                    geheim_gesetzt: Vec::new(),
                },
            ],
        });
        eintrag
    }

    #[test]
    fn zugangsliste_hat_ueberschrift_anzahl_und_knopf() {
        let eintrag = zugang_eintrag();
        let zugaenge = eintrag.zugaenge.clone().expect("Liste");
        assert_eq!(
            zugang_beschriftung(Sprache::De, &zugaenge),
            "Verbindungen (2)"
        );
        assert_eq!(
            zugang_hinzufuegen(Sprache::De, &zugaenge),
            "Verbindung hinzufügen"
        );
        assert_eq!(
            zugang_hinzufuegen(Sprache::En, &zugaenge),
            "Add Verbindung",
            "der Name des Elements kommt aus den Daten"
        );
        assert_eq!(
            zugang_titel(Sprache::De, &zugaenge.einzahl, true),
            "Verbindung anlegen"
        );
        assert_eq!(
            zugang_titel(Sprache::De, &zugaenge.einzahl, false),
            "Verbindung bearbeiten"
        );
    }

    #[test]
    fn zugangszeile_zeigt_zwei_werte_ohne_geheimes() {
        let eintrag = zugang_eintrag();
        let zugaenge = eintrag.zugaenge.clone().expect("Liste");
        let db = &zugaenge.liste[0];
        assert_eq!(
            zugang_werte_zeile(&zugaenge.felder, db),
            "admin@db-01.example",
            "Name und die ersten zwei Werte, Geheimes bleibt weg"
        );
        // Ein Zugang ohne Werte ergibt eine leere Zeile, keine „@“-Kette.
        let leer = ZugangSicht {
            name: "neu".into(),
            werte: Werte::new(),
            geheim_gesetzt: Vec::new(),
        };
        assert_eq!(zugang_werte_zeile(&zugaenge.felder, &leer), "");
    }

    #[test]
    fn zugang_eingaben_vorbelegt_und_geheim_leer() {
        let eintrag = zugang_eintrag();
        let zugaenge = eintrag.zugaenge.clone().expect("Liste");
        // Bearbeiten: die Werte stehen da, das Geheimnis nur als „gesetzt“.
        let eingaben = zugang_eingaben(&zugaenge, Some("db-01"));
        assert_eq!(eingaben.len(), 4);
        assert_eq!(eingaben[0].name, "benutzer");
        assert_eq!(eingaben[0].wert, "admin");
        assert_eq!(eingaben[1].wert, "db-01.example");
        assert_eq!(eingaben[2].wert, "", "port ist bei db-01 nicht gesetzt");
        assert!(eingaben[3].geheim);
        assert!(eingaben[3].gesetzt);
        assert_eq!(eingaben[3].wert, "", "Geheimes wird nie angezeigt");
        // Der Standard des Felds füllt den Port bei einem leeren Zugang.
        let neu = zugang_eingaben(&zugaenge, None);
        assert_eq!(neu[2].wert, "", "Standard steht nicht im Feld");
        assert!(!neu[3].gesetzt, "ein neuer Zugang hat keine Geheimnisse");
        assert!(!neu[0].gesetzt);
        // Der Hilfe-Link eines Zugangsfelds nutzt dessen Standardwerte.
        let basis = link_basis_aus_feldern(&zugaenge.felder);
        assert_eq!(basis.get("port").map(|wert| wert.as_str()), Some("22"));
    }

    #[test]
    fn zugangsname_folgt_der_regel_und_ist_eindeutig() {
        let vorhanden = vec!["web-01".to_string()];
        assert_eq!(
            zugang_name_fehler("", &vorhanden),
            Some("zugaenge.name_fehlt")
        );
        assert_eq!(
            zugang_name_fehler("  ", &vorhanden),
            Some("zugaenge.name_fehlt"),
            "Leerzeichen sind kein Name"
        );
        // Großschreibung zählt nicht: „Web-01“ ist derselbe Zugang wie „web-01“.
        assert_eq!(
            zugang_name_fehler("Web-01", &vorhanden),
            Some("zugaenge.name_doppelt")
        );
        assert_eq!(zugang_name_fehler("BL4_900", &vorhanden), None);
        for name in ["web 01", "web/01", "ä"] {
            assert_eq!(
                zugang_name_fehler(name, &vorhanden),
                Some("zugaenge.name_ungueltig"),
                "{name}"
            );
        }
        assert_eq!(
            zugang_name_fehler(&"a".repeat(41), &vorhanden),
            Some("zugaenge.name_ungueltig"),
            "41 Zeichen sind zu lang"
        );
        assert_eq!(
            zugang_name_fehler(&"a".repeat(40), &vorhanden),
            None,
            "40 Zeichen gehen"
        );
        assert_eq!(
            zugang_name_fehler("web-01", &vorhanden),
            Some("zugaenge.name_doppelt")
        );
        assert_eq!(zugang_name_fehler(" web-02 ", &vorhanden), None);
        // Die Texte gibt es in beiden Sprachen.
        for schluessel in [
            "zugaenge.name_fehlt",
            "zugaenge.name_ungueltig",
            "zugaenge.name_doppelt",
        ] {
            for sprache in Sprache::ALLE {
                assert_ne!(t(sprache, schluessel), schluessel, "{schluessel}");
            }
        }
    }

    #[test]
    fn passwortregeln_fuer_die_sicherung() {
        // Leer, zu kurz und nicht gleich sind eigene Meldungen – Export und
        // Import teilen sich die Mindestlänge (Aufgabe 15).
        assert_eq!(
            export_passwort_fehler("", ""),
            Some("einstellungen.passwort_fehlt")
        );
        assert_eq!(
            export_passwort_fehler("   ", "   "),
            Some("einstellungen.passwort_fehlt")
        );
        assert_eq!(
            export_passwort_fehler("kurz", "kurz"),
            Some("einstellungen.passwort_kurz")
        );
        assert_eq!(
            export_passwort_fehler("ein-langes-passwort", "etwas-anderes"),
            Some("einstellungen.passwort_ungleich")
        );
        // Leerzeichen am Rand zählen nicht; acht Zeichen genügen.
        assert_eq!(
            export_passwort_fehler(" ein-langes-passwort ", "ein-langes-passwort"),
            None
        );
        assert_eq!(export_passwort_fehler("12345678", "12345678"), None);

        assert_eq!(
            import_passwort_fehler(""),
            Some("einstellungen.passwort_fehlt")
        );
        assert_eq!(
            import_passwort_fehler("1234567"),
            Some("einstellungen.passwort_kurz")
        );
        assert_eq!(import_passwort_fehler("12345678"), None);

        // Die Meldungen gibt es in beiden Sprachen.
        for schluessel in [
            "einstellungen.passwort_fehlt",
            "einstellungen.passwort_kurz",
            "einstellungen.passwort_ungleich",
        ] {
            for sprache in Sprache::ALLE {
                assert_ne!(t(sprache, schluessel), schluessel, "{schluessel}");
            }
        }
    }

    #[test]
    fn das_ergebnis_zaehlt_und_uebersetzt() {
        let alle = Zusammenfassung {
            eintraege: 6,
            werte: 9,
            zugaenge: 2,
            geheimnisse: 3,
            uebersprungen: vec!["weg".to_string()],
        };
        assert_eq!(
            ergebnis_text(Sprache::De, false, &alle),
            "6 Einträge exportiert (mit Geheimnissen) · 1 übersprungen"
        );
        // Ohne Geheimnisse steht der Zusatz nicht da.
        let offen = Zusammenfassung {
            geheimnisse: 0,
            uebersprungen: Vec::new(),
            ..alle
        };
        assert_eq!(
            ergebnis_text(Sprache::De, false, &offen),
            "6 Einträge exportiert"
        );
        // Einzahl und Import.
        let eins = Zusammenfassung {
            eintraege: 1,
            ..Zusammenfassung::default()
        };
        assert_eq!(
            ergebnis_text(Sprache::De, false, &eins),
            "1 Eintrag exportiert"
        );
        assert_eq!(
            ergebnis_text(Sprache::De, true, &eins),
            "1 Eintrag importiert"
        );
        assert_eq!(ergebnis_text(Sprache::En, true, &eins), "1 entry imported");
        assert_eq!(
            ergebnis_text(Sprache::En, false, &offen),
            "6 entries exported"
        );
    }

    #[test]
    fn die_vorschau_zeile_nennt_was_sich_aendert() {
        let zeile =
            |art: VorschauArt, neue: usize, geaenderte: usize, zugaenge: usize| VorschauEintrag {
                id: "echo".into(),
                titel: "Echo".into(),
                art,
                neue,
                geaenderte,
                zugaenge,
                am_geraet_aus: false,
            };
        assert_eq!(
            vorschau_detail(Sprache::De, &zeile(VorschauArt::Neu, 2, 0, 0)),
            "neu · 2 neu"
        );
        assert_eq!(
            vorschau_detail(Sprache::De, &zeile(VorschauArt::Aendert, 1, 2, 1)),
            "ändert · 1 neu · 2 geändert · 1 Zugänge"
        );
        assert_eq!(
            vorschau_detail(Sprache::De, &zeile(VorschauArt::Uebersprungen, 0, 0, 0)),
            "übersprungen – auf diesem Gerät nicht vorhanden"
        );
        assert_eq!(
            vorschau_detail(Sprache::En, &zeile(VorschauArt::Neu, 2, 0, 0)),
            "new · 2 new"
        );
    }

    #[test]
    fn schnipsel_je_art() {
        let e = "http://127.0.0.1:8741/mcp";
        let t = "abc123";
        let schnipsel = |art: AgentArt| {
            let liste = schnipsel(Sprache::De, &art, e, t);
            assert!(!liste.is_empty(), "{art:?} ohne Schnipsel");
            for s in &liste {
                assert!(!s.ort.is_empty(), "{art:?} ohne Ort");
                assert!(!s.text.contains("read -rs"), "{art:?} liest ein");
                assert!(!s.text.contains("QUIVER_TOKEN"), "{art:?} mit Variable");
            }
            // Hermes bekommt dazu den Prüfbefehl.
            let anzahl = if matches!(art, AgentArt::Hermes) {
                2
            } else {
                1
            };
            assert_eq!(liste.len(), anzahl, "{art:?}");
            assert!(liste[0].text.contains(e), "{art:?} ohne Endpunkt");
            assert!(liste[0].text.contains(t), "{art:?} ohne Token");
            liste
        };
        assert_eq!(schnipsel(AgentArt::Pi)[0].text, schnipsel_pi(e, t));
        assert_eq!(
            schnipsel(AgentArt::ClaudeCode)[0].text,
            schnipsel_claude(e, t)
        );
        assert_eq!(
            schnipsel(AgentArt::OpenCode)[0].text,
            schnipsel_opencode(e, t)
        );
        assert_eq!(
            schnipsel(AgentArt::Copilot)[0].text,
            schnipsel_copilot(e, t)
        );
        assert_eq!(
            schnipsel(AgentArt::Andere(String::new()))[0].text,
            schnipsel_json(e, t)
        );
        let hermes = schnipsel(AgentArt::Hermes);
        assert_eq!(
            hermes[0].text,
            "hermes config set MCP_QUIVER_API_KEY abc123 && \
             hermes mcp add quiver --url http://127.0.0.1:8741/mcp --auth header"
        );
        assert_eq!(hermes[1].text, "hermes mcp test quiver");
    }

    #[test]
    fn geraetename_kommt_aus_der_umgebung() {
        let leer = |_: &str| None;
        assert_eq!(geraetename_aus(leer), "quiver");
        let mit = |name: &str| (name == "HOSTNAME").then(|| "  rechner ".to_string());
        assert_eq!(geraetename_aus(mit), "rechner");
        let eigen = |name: &str| match name {
            "MCP_QUIVER_GERAET" => Some("labor".to_string()),
            "HOSTNAME" => Some("rechner".to_string()),
            _ => None,
        };
        assert_eq!(geraetename_aus(eigen), "labor", "die eigene gilt zuerst");
    }

    #[test]
    fn tray_zeile_zaehlt_was_laeuft() {
        let mut m = modell(verbunden());
        m.eintraege = vec![
            EintragSicht {
                tools: vec!["echo".into(), "ping".into()],
                ..eintrag()
            },
            EintragSicht {
                tools: vec!["lesen".into(), "schreiben".into()],
                ..eintrag()
            },
        ];
        assert_eq!(tray_zeile(&m, Sprache::De), "Verbunden · 4 Tools · 1 Agent");
        assert_eq!(tray_zeile(&m, Sprache::En), "Connected · 4 tools · 1 agent");
        // Zwei Agenten und einer davon weg: gezählt wird, wer da ist.
        m.agenten.push(AgentSicht {
            id: "a2".into(),
            name: "hermes".into(),
            zugriff: Default::default(),
            verbunden: false,
        });
        assert_eq!(
            tray_zeile(&m, Sprache::De),
            "Verbunden · 4 Tools · 1 Agent",
            "getrennte Agenten zählen nicht"
        );
        m.agenten.push(AgentSicht {
            id: "a3".into(),
            name: "claude".into(),
            zugriff: Default::default(),
            verbunden: true,
        });
        assert!(
            tray_zeile(&m, Sprache::De).ends_with("2 Agenten"),
            "Mehrzahl"
        );
        // Am Gerät abgeschaltete Einträge zählen nicht: sie bieten keine
        // Werkzeuge an (Aufgabe 19).
        m.eintraege.push(EintragSicht {
            am_geraet_aus: true,
            zustand: EintragZustand::AmGeraetAus,
            tools: Vec::new(),
            ..eintrag()
        });
        assert_eq!(
            tray_zeile(&m, Sprache::De),
            "Verbunden · 4 Tools · 2 Agenten",
            "abgeschaltete Einträge zählen nicht"
        );
    }

    #[test]
    fn tray_zeile_kennt_die_anderen_zustaende() {
        let ohne = modell(Verbindung::NichtEingebunden);
        assert_eq!(tray_zeile(&ohne, Sprache::De), "Nicht verbunden");
        let getrennt = modell(Verbindung::Getrennt {
            server: "http://x".into(),
            fehler: "weg".into(),
        });
        assert_eq!(
            tray_zeile(&getrennt, Sprache::De),
            "Getrennt · läuft weiter"
        );
        let verbindet = modell(Verbindung::Verbindet {
            server: "http://x".into(),
        });
        assert_eq!(tray_zeile(&verbindet, Sprache::De), "Verbinde …");
    }

    fn aufruf() -> Aufruf {
        Aufruf {
            zeit: "2026-01-02T03:04:05Z".into(),
            agent: "pi".into(),
            eintrag: EintragId::neu("echo"),
            tool: "echo__echo".into(),
            dauer_ms: 12,
            status: Status::Ok,
            fehler: None,
            argumente: r#"{"text":"hallo"}"#.into(),
            antwort_groesse: 5,
            vorschau: "hallo".into(),
        }
    }

    #[test]
    fn protokoll_filter_deckt_die_leiste_ab() {
        let eingaben = ProtokollEingaben::default();
        let filter = protokoll_filter(&eingaben);
        assert_eq!(filter.eintrag, None, "leer heißt alle");
        assert_eq!(filter.tool, None);
        assert_eq!(filter.agent, None);
        assert!(!filter.nur_fehler);
        let seit = filter.seit.clone().expect("Zeitraum");
        assert!(seit.ends_with('Z'), "RFC 3339: {seit}");

        let eingaben = ProtokollEingaben {
            eintrag: " echo ".into(),
            tool: "echo__echo".into(),
            agent: "pi".into(),
            nur_fehler: true,
            zeitraum: Zeitraum::Tage,
            suche: String::new(),
        };
        let filter = protokoll_filter(&eingaben);
        assert_eq!(filter.eintrag, Some(EintragId::neu("echo")), "getrimmt");
        assert_eq!(filter.tool.as_deref(), Some("echo__echo"));
        assert_eq!(filter.agent.as_deref(), Some("pi"));
        assert!(filter.nur_fehler);
        assert_eq!(filter.anzahl, None, "das Fenster will alles im Zeitraum");
        assert!(
            filter.seit < protokoll_filter(&ProtokollEingaben::default()).seit,
            "7 Tage reichen weiter zurück als eine Stunde"
        );

        // Der Freitext wird zum Enthält-Filter; leer heißt kein Filter.
        assert_eq!(log_filter("  ").enthaelt, None);
        assert_eq!(log_filter(" Fehler ").enthaelt.as_deref(), Some("Fehler"));
    }

    /// Die Zeile der Protokolltabelle nennt Eintrag und Werkzeug einmal, die
    /// Spalten folgen der Fensterbreite (Aufgabe 18).
    #[test]
    fn protokollzeile_und_spalten() {
        use crate::thema::BREAKPOINT_FORMULAR;

        let aufruf = aufruf();
        assert_eq!(tool_text(&aufruf), "echo › echo");
        assert_eq!(
            aufruf_zeile(Sprache::De, &aufruf),
            "03:04:05 OK echo › echo pi"
        );

        let schmal = protokoll_spalten(BREAKPOINT_FORMULAR - 1.0);
        assert!(!schmal.agent && !schmal.dauer, "unter 700 px ohne Agent");
        let breit = protokoll_spalten(BREAKPOINT_FORMULAR);
        assert!(breit.agent && breit.dauer);

        // Die Stufe kommt aus dem Text; Fehler färben die Zeile.
        assert_eq!(log_stufe_art("ERROR: weg"), Some(LogStufe::Fehler));
        assert_eq!(log_stufe_art("warning: spät"), Some(LogStufe::Warnung));
        assert_eq!(log_stufe_art("info: da"), Some(LogStufe::Info));
        assert_eq!(log_stufe_art("nur so"), None);
        assert_eq!(log_ton("ERROR: weg"), Ton::Fehler);
        assert_eq!(log_ton("warnung"), Ton::Warnung);
        assert_eq!(log_ton("nur so"), Ton::Normal);
        assert_eq!(
            log_stufe(Sprache::En, "panic: kaputt"),
            Some("ERROR".to_string())
        );
    }

    #[test]
    fn status_zeit_dauer_und_kopiertext() {
        assert_eq!(status_ton(Status::Ok), Ton::Gut);
        assert_eq!(status_ton(Status::Fehler), Ton::Fehler);
        assert_eq!(status_ton(Status::Abgelehnt), Ton::Warnung);
        for (status, de, en) in [
            (Status::Ok, "OK", "OK"),
            (Status::Fehler, "Fehler", "Error"),
            (Status::Abgelehnt, "Abgelehnt", "Rejected"),
        ] {
            assert_eq!(status_text(Sprache::De, status), de);
            assert_eq!(status_text(Sprache::En, status), en);
        }
        assert_eq!(zeit_text("2026-01-02T03:04:05Z"), "03:04:05");
        assert_eq!(zeit_text("ohne-t"), "ohne-t");
        assert_eq!(datum_text("2026-01-02T03:04:05Z"), "2026-01-02");
        assert_eq!(dauer_text(Sprache::De, 12), "12 ms");
        assert_eq!(zeitraum_text(Sprache::De, Zeitraum::Heute), "Heute");
        assert_eq!(zeitraum_text(Sprache::En, Zeitraum::Tage), "7 days");

        // Der Kopiertext nennt die Angaben und lässt Leeres weg.
        let text = aufruf_text(Sprache::De, &aufruf());
        for erwartet in [
            "Zeit: 2026-01-02T03:04:05Z",
            "Agent: pi",
            "Tool: echo__echo",
            "Dauer: 12 ms",
            "Status: OK",
            r#"Argumente: {"text":"hallo"}"#,
            "Vorschau der Antwort: hallo",
        ] {
            assert!(text.contains(erwartet), "{erwartet} fehlt in {text}");
        }
        assert!(!text.contains("Fehlertext"), "kein Fehler, kein Text");
        let mut mit_fehler = aufruf();
        mit_fehler.fehler = Some("kaputt".into());
        mit_fehler.vorschau.clear();
        let text = aufruf_text(Sprache::En, &mit_fehler);
        assert!(text.contains("Error text: kaputt"), "{text}");
        assert!(!text.contains("Response preview"), "leer heißt weg");
    }

    #[test]
    fn tray_menu_hat_die_vereinbarte_reihenfolge() {
        let menu = tray_menu(&modell(verbunden()), true, Sprache::De);
        assert_eq!(menu.len(), 6);
        assert!(
            matches!(&menu[0], TrayEintrag::Zustand(text) if text == "Verbunden · 0 Tools · 1 Agent")
        );
        assert!(matches!(&menu[1], TrayEintrag::Zeigen(text) if text == "Fenster öffnen"));
        // Nachtrag zu Aufgabe 37: ohne Fenster erreichbar.
        assert!(
            matches!(&menu[2], TrayEintrag::Aktualisieren(text) if text == "Tools aktualisieren")
        );
        assert!(matches!(
            &menu[3],
            TrayEintrag::Autostart { text, an: true } if text == "Beim Anmelden starten"
        ));
        assert_eq!(menu[4], TrayEintrag::Trenner);
        assert!(matches!(&menu[5], TrayEintrag::Beenden(text) if text == "Beenden"));
        // Englisch, Autostart aus.
        let menu = tray_menu(&modell(verbunden()), false, Sprache::En);
        assert!(
            matches!(&menu[3], TrayEintrag::Autostart { text, an: false } if text == "Start at login")
        );
        assert!(matches!(&menu[5], TrayEintrag::Beenden(text) if text == "Quit"));
    }

    /// Der kurze Text im Tray sagt, was gerade läuft (Nachtrag zu Aufgabe 37).
    #[test]
    fn tray_zeigt_den_fortschritt_kurz() {
        use quiver_client::Fortschritt;
        let mut m = modell(verbunden());
        assert_eq!(tray_fortschritt(&m, Sprache::De), None);
        m.fortschritt = Fortschritt::Verbindet;
        assert_eq!(
            tray_fortschritt(&m, Sprache::De),
            None,
            "die Verbindung steht schon da"
        );
        m.fortschritt = Fortschritt::Laedt {
            fertig: 3,
            gesamt: 12,
        };
        assert_eq!(
            tray_fortschritt(&m, Sprache::De).as_deref(),
            Some("Lädt 3 von 12")
        );
        assert!(tray_zeile(&m, Sprache::De).ends_with("Lädt 3 von 12"));
        m.fortschritt = Fortschritt::Startet;
        assert_eq!(
            tray_fortschritt(&m, Sprache::En).as_deref(),
            Some("Starting …")
        );
        m.fortschritt = Fortschritt::Fertig { geaendert: 0 };
        assert_eq!(
            tray_fortschritt(&m, Sprache::De).as_deref(),
            Some("Alles aktuell")
        );
        m.fortschritt = Fortschritt::Fertig { geaendert: 2 };
        assert_eq!(
            tray_fortschritt(&m, Sprache::En).as_deref(),
            Some("2 updated")
        );
    }

    /// Die Anzeige am Kopf: kein Flackern, „Alles aktuell“ nur kurz
    /// (Nachtrag zu Aufgabe 37).
    #[test]
    fn fortschritt_verschwindet_wieder() {
        use quiver_client::Fortschritt;
        let sofort = std::time::Duration::ZERO;
        let spaeter = FLACKER + std::time::Duration::from_millis(1);
        assert_eq!(
            fortschritt_text(Sprache::De, &Fortschritt::Ruhe, spaeter),
            None
        );
        assert_eq!(
            fortschritt_text(Sprache::De, &Fortschritt::Verbindet, sofort),
            None,
            "unter 300 ms wird nichts gezeigt"
        );
        assert_eq!(
            fortschritt_text(Sprache::De, &Fortschritt::Verbindet, spaeter).as_deref(),
            Some("Verbinde mit dem Server …")
        );
        assert_eq!(
            fortschritt_text(
                Sprache::De,
                &Fortschritt::Laedt {
                    fertig: 3,
                    gesamt: 12
                },
                spaeter
            )
            .as_deref(),
            Some("Tools werden geladen (3 von 12)")
        );
        assert_eq!(
            fortschritt_text(Sprache::En, &Fortschritt::Startet, spaeter).as_deref(),
            Some("Starting …")
        );
        assert_eq!(
            fortschritt_text(Sprache::De, &Fortschritt::Fertig { geaendert: 0 }, spaeter)
                .as_deref(),
            Some("Alles aktuell")
        );
        assert_eq!(
            fortschritt_text(Sprache::En, &Fortschritt::Fertig { geaendert: 2 }, spaeter)
                .as_deref(),
            Some("2 tools updated")
        );
        assert_eq!(
            fortschritt_text(Sprache::De, &Fortschritt::Fertig { geaendert: 0 }, KURZ),
            None,
            "„Alles aktuell“ steht nur kurz"
        );
        assert!(fortschritt_dreht(&Fortschritt::Laedt {
            fertig: 0,
            gesamt: 1
        }));
        assert!(!fortschritt_dreht(&Fortschritt::Fertig { geaendert: 0 }));
    }

    /// Die Karte sagt beim Laden „Wird geladen …“ und mit bekanntem Anteil den
    /// Prozentsatz (Nachtrag zu Aufgabe 37).
    #[test]
    fn die_karte_nennt_den_anteil() {
        assert!(karte_dreht(&EintragZustand::WirdGeladen));
        assert!(karte_dreht(&EintragZustand::Aktualisiert));
        assert!(!karte_dreht(&EintragZustand::Startet));
        assert_eq!(
            laden_text(Sprache::De, &EintragZustand::WirdGeladen, Some(42)),
            "Wird geladen … 42 %"
        );
        assert_eq!(
            laden_text(Sprache::De, &EintragZustand::WirdGeladen, None),
            "Wird vom Server geladen …"
        );
        assert_eq!(
            laden_text(Sprache::En, &EintragZustand::Aktualisiert, Some(10)),
            "Updated"
        );
    }

    /// Ein anstehendes Update steht vorn in der Tray-Zeile (Aufgabe 34) – der
    /// Satz kommt aus der Vorgabe der Firma und nennt die Version schon.
    #[test]
    fn ein_update_steht_vorn_in_der_tray_zeile() {
        let mut m = modell(verbunden());
        assert_eq!(tray_zeile(&m, Sprache::De), "Verbunden · 0 Tools · 1 Agent");
        m.update = quiver_client::UpdateLage::Verfuegbar {
            version: String::from("0.3.0"),
            hinweis: String::from("Version 0.3.0 ist verfügbar."),
            aenderungen: None,
            angebot: quiver_client::update::Angebot::Keins {
                grund: quiver_client::update::AngebotGrund::KeinPaket,
            },
        };
        assert_eq!(
            tray_zeile(&m, Sprache::De),
            "Version 0.3.0 ist verfügbar. · Verbunden · 0 Tools · 1 Agent"
        );
        // Ohne Angebot bleibt die Zeile, wie sie war.
        m.update = quiver_client::UpdateLage::Keins;
        assert_eq!(tray_zeile(&m, Sprache::De), "Verbunden · 0 Tools · 1 Agent");
    }

    /// Der Fortschritt und die Gründe des Angebots stehen in beiden Sprachen
    /// bereit (Aufgabe 39).
    #[test]
    fn update_texte_stehen_in_beiden_sprachen() {
        use quiver_client::update::{AngebotGrund, UpdateSchritt};
        assert_eq!(
            update_schritt_text(Sprache::De, UpdateSchritt::Laedt, Some(42)),
            "Update wird geladen … 42 %"
        );
        assert_eq!(
            update_schritt_text(Sprache::En, UpdateSchritt::Laedt, Some(42)),
            "Downloading the update … 42 %"
        );
        assert_eq!(
            update_schritt_text(Sprache::De, UpdateSchritt::Laedt, None),
            "Update wird geladen …"
        );
        assert_eq!(
            update_schritt_text(Sprache::De, UpdateSchritt::Prueft, None),
            "Update wird geprüft …"
        );
        assert_eq!(
            update_schritt_text(Sprache::De, UpdateSchritt::Tauscht, None),
            "Update wird eingespielt …"
        );
        assert_eq!(
            update_getauscht_text(Sprache::De, "0.5.0"),
            "Neue Version 0.5.0 ist eingespielt – quiver startet neu."
        );
        for (grund, de) in [
            (AngebotGrund::Vorgabe, "abgeschaltet"),
            (AngebotGrund::KeinSchreibrecht, "Programmordner"),
            (AngebotGrund::BrauchtRechte, "Administratorrechte"),
            (AngebotGrund::KeinPaket, "Erneut prüfen"),
            (AngebotGrund::Unbekannt, "nicht selbst"),
        ] {
            assert!(
                angebot_grund_text(Sprache::De, grund).contains(de),
                "{grund:?}"
            );
            // Auch die englische Fassung ist ein Satz und kein Schlüssel.
            let englisch = angebot_grund_text(Sprache::En, grund);
            assert!(!englisch.starts_with("update."), "{englisch}");
            assert_ne!(englisch, angebot_grund_text(Sprache::De, grund));
        }
    }

    /// Der Umzug hat eigene Worte, und ein weggeklicktes Quiver-Update mit
    /// derselben Versionsnummer verdeckt ihn nicht.
    #[test]
    fn der_umzug_steht_da_und_laesst_sich_einklappen() {
        use quiver_client::update::{Angebot, AngebotGrund};
        let lage = UpdateLage::Umzug {
            version: "0.21.0".into(),
            angebot: Angebot::MitRechten {
                paket: quiver_protocol::UpdatePaket {
                    name: "wyrmforge_0.21.0_amd64.deb".into(),
                    groesse: 1,
                    sha256: "0".repeat(64),
                    art: "deb".into(),
                },
            },
        };
        let toast = update_toast(Sprache::De, &lage, Some("0.21.0")).expect("sichtbar");
        assert_eq!(toast.titel, "Quiver heißt jetzt WyrmForge");
        assert!(toast.installieren && toast.schliessen);
        assert_eq!(t(Sprache::De, toast.knopf), "Jetzt umziehen");
        assert!(toast.text.unwrap().contains("WyrmForge 0.21.0"));
        assert!(update_toast(Sprache::De, &lage, update_toast_kennung(&lage)).is_none());

        let ohne = UpdateLage::Umzug {
            version: "0.21.0".into(),
            angebot: Angebot::Keins {
                grund: AngebotGrund::Vorgabe,
            },
        };
        assert!(!update_toast(Sprache::De, &ohne, None).unwrap().installieren);
        let fertig = UpdateLage::Umgezogen {
            version: "0.21.0".into(),
        };
        assert!(fertig.endet());
        let toast = update_toast(Sprache::En, &fertig, None).unwrap();
        assert!(toast.dreht && !toast.schliessen);
    }

    /// Eine verfügbare Version als Lage – mit oder ohne Paket.
    fn verfuegbar(version: &str, angebot: quiver_client::update::Angebot) -> UpdateLage {
        UpdateLage::Verfuegbar {
            version: version.to_string(),
            hinweis: format!("Version {version} ist verfügbar"),
            aenderungen: None,
            angebot,
        }
    }

    /// Wann steht der Toast? Die Lage allein entscheidet, und bei einer
    /// verfügbaren Version die, die der Benutzer weggeklickt hat (Aufgabe 39).
    #[test]
    fn der_toast_haengt_an_lage_und_geschlossener_version() {
        let bereit = quiver_client::update::Angebot::Bereit {
            paket: quiver_protocol::UpdatePaket {
                name: "quiver-0.12.0-linux-x86_64.zip".into(),
                groesse: 6,
                sha256: "0".repeat(64),
                art: "zip".into(),
            },
        };
        assert!(!update_toast_sichtbar(&UpdateLage::Unbekannt, None));
        assert!(!update_toast_sichtbar(&UpdateLage::Keins, None));
        assert!(update_toast_sichtbar(
            &verfuegbar("0.11.0", bereit.clone()),
            None
        ));

        // Geschlossen bei 0.11.0: bei 0.11.0 weg, bei 0.12.0 wieder da.
        let elf = verfuegbar("0.11.0", bereit.clone());
        assert!(!update_toast_sichtbar(&elf, Some("0.11.0")));
        assert!(update_toast_sichtbar(
            &verfuegbar("0.12.0", bereit),
            Some("0.11.0")
        ));

        // Fortschritt und „Getauscht“ lassen sich nicht schließen.
        let arbeit = UpdateLage::Arbeit {
            schritt: quiver_client::update::UpdateSchritt::Tauscht,
            anteil: None,
        };
        assert!(update_toast_sichtbar(&arbeit, Some("0.11.0")));
        assert!(update_toast_sichtbar(
            &UpdateLage::Getauscht {
                version: "0.12.0".into()
            },
            Some("0.12.0")
        ));
        // Ein Fehler verschwindet mit dem Kreuz – aber nur dieser eine.
        let fehler = UpdateLage::Fehler {
            text: "Prüfsumme falsch".into(),
        };
        assert!(update_toast_sichtbar(&fehler, None));
        assert!(!update_toast_sichtbar(&fehler, Some("Prüfsumme falsch")));
    }

    /// Das Kreuz steht nur dort, wo es etwas zu schließen gibt.
    #[test]
    fn bei_arbeit_und_getauscht_gibt_es_kein_kreuz() {
        for lage in [
            UpdateLage::Arbeit {
                schritt: quiver_client::update::UpdateSchritt::Laedt,
                anteil: Some(10),
            },
            UpdateLage::Arbeit {
                schritt: quiver_client::update::UpdateSchritt::Prueft,
                anteil: None,
            },
            UpdateLage::Getauscht {
                version: "0.12.0".into(),
            },
        ] {
            let toast = update_toast(Sprache::De, &lage, None).expect("sichtbar");
            assert!(!toast.schliessen, "kein Kreuz bei {lage:?}");
            assert!(!toast.installieren, "kein Knopf bei {lage:?}");
            assert!(toast.dreht, "Ring bei {lage:?}");
        }
        let bereit = update_toast(
            Sprache::De,
            &verfuegbar(
                "0.12.0",
                quiver_client::update::Angebot::Bereit {
                    paket: quiver_protocol::UpdatePaket {
                        name: "quiver-0.12.0-linux-x86_64.zip".into(),
                        groesse: 6,
                        sha256: "0".repeat(64),
                        art: "zip".into(),
                    },
                },
            ),
            None,
        )
        .expect("sichtbar");
        assert!(bereit.schliessen, "das Kreuz ist immer da");
        assert!(bereit.installieren, "mit Paket gibt es den Knopf");
    }

    /// Was im Toast steht: Überschrift, der Grund ohne Knopf und der Hinweis
    /// der Firma, wenn er etwas anderes sagt (Aufgabe 39).
    #[test]
    fn der_toast_nennt_version_und_grund() {
        use quiver_client::update::{Angebot, AngebotGrund};
        let ohne = update_toast(
            Sprache::De,
            &verfuegbar(
                "0.12.0",
                Angebot::Keins {
                    grund: AngebotGrund::Vorgabe,
                },
            ),
            None,
        )
        .expect("sichtbar");
        assert_eq!(ohne.titel, "Version 0.12.0 ist verfügbar");
        assert_eq!(
            ohne.text.as_deref(),
            Some("Updates sind von deiner Firma abgeschaltet."),
            "ohne Knopf steht der Grund darunter"
        );
        assert!(!ohne.installieren);

        // Sagt der Hinweis der Firma etwas anderes, steht er klein darunter.
        let verwaltet = UpdateLage::Verfuegbar {
            version: "0.12.0".into(),
            hinweis: "Version 0.12.0 kommt über die Geräteverwaltung".into(),
            aenderungen: Some("https://example.test/releases".into()),
            angebot: Angebot::Keins {
                grund: AngebotGrund::Vorgabe,
            },
        };
        let toast = update_toast(Sprache::De, &verwaltet, None).expect("sichtbar");
        assert_eq!(toast.titel, "Version 0.12.0 ist verfügbar");
        assert_eq!(
            toast.text.as_deref(),
            Some("Updates sind von deiner Firma abgeschaltet.")
        );

        // Auch ohne Sondertext ist die Auswirkung des Klicks klar.
        let schlicht = verfuegbar(
            "0.12.0",
            Angebot::Bereit {
                paket: quiver_protocol::UpdatePaket {
                    name: "quiver-0.12.0-linux-x86_64.zip".into(),
                    groesse: 6,
                    sha256: "0".repeat(64),
                    art: "zip".into(),
                },
            },
        );
        let toast = update_toast(Sprache::De, &schlicht, None).expect("sichtbar");
        assert_eq!(toast.titel, "Version 0.12.0 ist verfügbar");
        assert!(toast.text.unwrap().contains("Quiver startet danach neu"));
        let en = update_toast(Sprache::En, &schlicht, None)
            .unwrap()
            .text
            .unwrap();
        assert!(en.contains("Install version 0.12.0 now?"));
        assert!(!en.contains("ist verfügbar"));
        assert_eq!(toast.ton, Ton::Leise);

        // Der Fehler nennt sich selbst und trägt den Text darunter.
        let fehler = update_toast(
            Sprache::De,
            &UpdateLage::Fehler {
                text: "die Prüfsumme stimmt nicht".into(),
            },
            None,
        )
        .expect("sichtbar");
        assert_eq!(fehler.titel, "Update fehlgeschlagen");
        assert_eq!(fehler.text.as_deref(), Some("die Prüfsumme stimmt nicht"));
        assert_eq!(fehler.ton, Ton::Fehler);
        assert!(fehler.schliessen);

        // Und das Ganze auf Englisch.
        let englisch = update_toast(
            Sprache::En,
            &verfuegbar(
                "0.12.0",
                Angebot::Keins {
                    grund: AngebotGrund::KeinPaket,
                },
            ),
            None,
        )
        .expect("sichtbar");
        assert_eq!(englisch.titel, "Version 0.12.0 is available");
        assert!(englisch.text.is_some_and(|t| !t.starts_with("update.")));
    }

    /// Ist der Autostart vorgegeben, zeigt das Tray die Vorgabe (Aufgabe 34).
    #[test]
    fn eine_autostart_vorgabe_steht_im_tray() {
        let mut m = modell(verbunden());
        let menu = tray_menu(&m, false, Sprache::De);
        assert!(matches!(&menu[3], TrayEintrag::Autostart { an: false, .. }));
        m.vorgaben.autostart = Some(true);
        let menu = tray_menu(&m, false, Sprache::De);
        assert!(
            matches!(&menu[3], TrayEintrag::Autostart { an: true, .. }),
            "die Vorgabe gewinnt"
        );
    }

    #[test]
    fn ein_grund_wird_kurz_und_einzeilig() {
        assert_eq!(grund_kurz("kein Secret Service"), "kein Secret Service");
        assert_eq!(
            grund_kurz("erste Zeile\nzweite\tZeile"),
            "erste Zeile zweite Zeile",
            "kein Umbruch, kein Tabulator"
        );
        assert_eq!(grund_kurz("  viel   Platz  "), "viel Platz");
        let lang = "x".repeat(400);
        let kurz = grund_kurz(&lang);
        assert_eq!(kurz.chars().count(), 161, "gekürzt und mit Zeichen");
        assert!(kurz.ends_with('…'));
    }

    #[test]
    fn argumente_lesen_hintergrund_und_kopflos() {
        assert_eq!(argumente(Vec::<&str>::new()), Argumente::default());
        // Beide Namen legen dasselbe um; `--hintergrund` ist der aus 0.11 und
        // bleibt gültig, `--background` ist der englische Name.
        for name in ["--background", "--hintergrund"] {
            let hintergrund = argumente([name]);
            assert!(hintergrund.hintergrund, "{name} startet im Hintergrund");
            assert!(
                !hintergrund.kopflos,
                "ein Argument schaltet nicht das andere"
            );
        }
        let kopflos = argumente(["--headless"]);
        assert!(kopflos.kopflos);
        assert!(!kopflos.hintergrund);
        // Reihenfolge und Unbekanntes sind egal.
        let beide = argumente(["--unbekannt", "--hintergrund", "--headless"]);
        assert!(beide.hintergrund && beide.kopflos);
        // Der Selbsttest (Aufgabe 39) ist ein eigener Schalter.
        let pruefung = argumente(["--selbsttest"]);
        assert!(pruefung.selbsttest && !pruefung.kopflos && !pruefung.hintergrund);
    }

    /// Der Autostart lässt sich auch ohne Fenster schalten und abfragen.
    #[test]
    fn argumente_lesen_die_app() {
        assert_eq!(
            argumente(["--app", "mini-mail"]).app.as_deref(),
            Some("mini-mail")
        );
        assert_eq!(argumente(["--app"]).app, None);
        let beides = argumente(["--background", "--app", "x"]);
        assert!(beides.hintergrund);
        assert_eq!(beides.app.as_deref(), Some("x"));
        assert_eq!(
            argumente(["--app-fenster", "x"]).app_fenster.as_deref(),
            Some("x")
        );
    }

    #[test]
    fn argumente_lesen_den_autostart() {
        use Autostart;
        assert_eq!(argumente(Vec::<&str>::new()).autostart, None);
        assert_eq!(argumente(["--autostart-an"]).autostart, Some(Autostart::An));
        assert_eq!(
            argumente(["--autostart-aus"]).autostart,
            Some(Autostart::Aus)
        );
        assert_eq!(
            argumente(["--autostart-stand"]).autostart,
            Some(Autostart::Stand)
        );
        // Eine solche Anfrage startet kein Fenster und keinen Kern.
        let nur_autostart = argumente(["--autostart-stand"]);
        assert!(!nur_autostart.hintergrund && !nur_autostart.kopflos);
    }
}
