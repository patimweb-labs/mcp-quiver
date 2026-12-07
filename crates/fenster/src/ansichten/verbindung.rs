// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Verbindung: Server-Adresse, Anmeldeweg (Entra oder Einmal-Code), der
//! Browser-Lauscher und das Abmelden.
//!
//! Die Seite folgt dem Modell (AGENTS.md §2.1): erst **nur** die Adresse, nach
//! „Weiter“ **entweder** „Mit Microsoft anmelden“ **oder** das Code-Feld —
//! nie beides. Während der Anmeldung steht „Im Browser fortfahren …“ mit
//! „Browser erneut öffnen“ und „Abbrechen“, danach „Angemeldet als …“.

use eframe::egui;

use crate::ansichten::{abstand, hinweis, seitenkopf, text};
use crate::app::Aktion;
use crate::bausteine::{self, Icon};
use crate::logik;
use crate::modell::{Dialog, Sicht};
use crate::texte::{t, tf};
use crate::thema::{self, Ton};
use quiver_client::{Anmeldewege, Verbindung};

pub fn zeigen(ui: &mut egui::Ui, sicht: &mut Sicht, aktionen: &mut Vec<Aktion>) {
    bausteine::seite(ui, |ui| {
        hinweis(ui, sicht, aktionen);
        seitenkopf(
            ui,
            sicht,
            &t(sicht.sprache, "nav.verbindung"),
            &t(sicht.sprache, "verbindung.sub"),
        );
        match sicht.modell.verbindung.clone() {
            Verbindung::NichtEingebunden => anmelden(ui, sicht, aktionen),
            Verbindung::WartetAufBrowser { server, adresse } => {
                im_browser(ui, sicht, &server, &adresse, aktionen)
            }
            Verbindung::WartetAufFreigabe {
                server,
                code,
                expires_at,
                ..
            } => freigabe(ui, sicht, &server, &code, expires_at, aktionen),
            Verbindung::Verbindet { server } => verbinden(ui, sicht, &server, aktionen),
            Verbindung::Verbunden { .. } | Verbindung::Getrennt { .. } => {
                status(ui, sicht, aktionen)
            }
            Verbindung::NeuAnmelden { server, text } => {
                neu_anmelden(ui, sicht, &server, &text, aktionen)
            }
            Verbindung::AnmeldeFehler { server, text } => {
                anmeldefehler(ui, sicht, &server, &text, aktionen)
            }
        }
        abstand(ui);
        hintergrund(ui, sicht);
        abstand(ui);
        nutzungsstatistik(ui, sicht, aktionen);
        abstand(ui);
        schluessel(ui, sicht);
        abstand(ui);
        let f = *sicht.thema.farben();
        ui.add(
            egui::Label::new(text(&f, t(sicht.sprache, "verbindung.fussnote"), Ton::Blass).small())
                .wrap(),
        );
    });
}

/// Hintergrundbetrieb: was das Schließen des Fensters bedeutet und ob quiver
/// beim Anmelden startet. Der Haken zeigt den Stand des Systems — die eine
/// Wahrheit liegt in der Autostart-Datei, nicht im Fenster.
fn hintergrund(ui: &mut egui::Ui, sicht: &mut Sicht) {
    let f = *sicht.thema.farben();
    let sprache = sicht.sprache;
    let mut an = sicht.autostart;
    bausteine::karte(
        ui,
        &f,
        &t(sprache, "autostart.titel"),
        Some(&t(sprache, "autostart.sub")),
        |ui| {
            ui.add_space(thema::SPACE_3);
            let haken = bausteine::haken(ui, &mut an, &t(sprache, "autostart.haken"));
            if haken.changed() {
                sicht.autostart = an;
            }
            ui.add_space(thema::SPACE_2);
            ui.add(
                egui::Label::new(text(&f, t(sprache, "autostart.hinweis"), Ton::Blass).small())
                    .wrap(),
            );
        },
    );
}

/// Anonyme Nutzungsstatistik (Aufgabe 41).
///
/// Ein Schalter mit einer Zeile, die sagt, **was** gesendet wird und was nicht.
/// Ist die Firma anderer Meinung (`UsageReport`), steht der Haken so, wie sie
/// es will, und lässt sich nicht ändern – die Vorgabe geht vor.
fn nutzungsstatistik(ui: &mut egui::Ui, sicht: &mut Sicht, aktionen: &mut Vec<Aktion>) {
    let f = *sicht.thema.farben();
    let sprache = sicht.sprache;
    let vorgabe = sicht.modell.vorgaben.usage_report;
    let gesperrt = vorgabe.is_some();
    // Was gilt: die Vorgabe, sonst der Schalter.
    let mut an = vorgabe.unwrap_or(sicht.modell.nutzungsstatistik);
    let unter = if gesperrt {
        t(sprache, "nutzung.vorgabe").to_string()
    } else if an {
        t(sprache, "nutzung.sub").to_string()
    } else {
        t(sprache, "nutzung.aus").to_string()
    };
    let mut geschaltet = None;
    bausteine::karte(ui, &f, &t(sprache, "nutzung.titel"), Some(&unter), |ui| {
        ui.add_space(thema::SPACE_3);
        if gesperrt {
            // Gesperrt: der Haken zeigt den Stand, lässt sich aber nicht
            // drücken (die Vorgabe der Firma gilt).
            ui.add_enabled(
                false,
                egui::Checkbox::new(&mut an, t(sprache, "nutzung.haken")),
            );
        } else if bausteine::haken(ui, &mut an, &t(sprache, "nutzung.haken")).changed() {
            geschaltet = Some(an);
        }
        ui.add_space(thema::SPACE_2);
        ui.add(
            egui::Label::new(text(&f, t(sprache, "nutzung.hinweis"), Ton::Blass).small()).wrap(),
        );
    });
    if let Some(an) = geschaltet {
        aktionen.push(Aktion::Nutzungsstatistik { an });
    }
}

/// Wo der Schlüssel des Clients liegt (Vertrag „Schlüssel vom Client“).
///
/// Eine Zeile, mehr nicht: „im Schlüsselbund des Systems“ oder „nur als Datei
/// geschützt“ – mit dem Grund, wenn der Schlüsselbund fehlt. Den Schlüssel
/// selbst zeigt niemand an, und er steht auch in keiner Datei daneben.
///
/// `None` im Modell heißt: es gibt keinen Hauptschlüssel (Tresor im
/// Arbeitsspeicher, etwa zum Ausprobieren) – dann steht hier nichts.
fn schluessel(ui: &mut egui::Ui, sicht: &Sicht) {
    let Some(lage) = &sicht.modell.schluessel else {
        return;
    };
    let f = *sicht.thema.farben();
    let sprache = sicht.sprache;
    let zeile = match lage.art {
        quiver_client::Speicherart::System => t(sprache, "schluessel.system"),
        quiver_client::Speicherart::Datei => t(sprache, "schluessel.datei"),
    };
    ui.add(egui::Label::new(text(&f, zeile, Ton::Blass).small()).wrap());
    if let Some(grund) = &lage.grund {
        let grund = crate::logik::grund_kurz(grund);
        ui.add(
            egui::Label::new(
                text(
                    &f,
                    tf(sprache, "schluessel.datei_grund", &[&grund]),
                    Ton::Blass,
                )
                .small(),
            )
            .wrap(),
        );
    }
}

/// Der eingegebene Server, ohne Leerzeichen und ohne Schrägstrich am Ende.
fn eingabe_server(sicht: &Sicht) -> String {
    sicht
        .eingaben
        .server
        .trim()
        .trim_end_matches('/')
        .to_string()
}

/// Die Wege, die der Server für genau diese Adresse genannt hat.
fn wege_fuer<'a>(sicht: &'a Sicht, server: &str) -> Option<&'a Anmeldewege> {
    sicht
        .modell
        .anmeldewege
        .as_ref()
        .filter(|wege| wege.server == server)
}

/// Schritt 1 und 2: Adresse, dann **entweder** Microsoft **oder** Code.
fn anmelden(ui: &mut egui::Ui, sicht: &mut Sicht, aktionen: &mut Vec<Aktion>) {
    let f = *sicht.thema.farben();
    let sprache = sicht.sprache;
    let server = eingabe_server(sicht);
    let wege = wege_fuer(sicht, &server).cloned();
    let mut weiter = false;
    let mut microsoft = false;
    let mut einbinden = false;
    let mut anfragen = false;
    let mut andere_adresse = false;
    let mut merker = sicht.modell.anmelde_grund;

    bausteine::karte(
        ui,
        &f,
        &t(sprache, "verbindung.anmelden_titel"),
        Some(&t(sprache, "verbindung.anmelden_sub")),
        |ui| {
            ui.add_space(thema::SPACE_2);
            // Die Adresse steht immer da — vorbelegt mit der zuletzt
            // benutzten, auch nach dem Abmelden. Ist sie von der Firma
            // vorgegeben (Aufgabe 34), steht sie fest und ist nicht änderbar.
            let vorgegeben = sicht.modell.vorgaben.server_url.clone();
            let adresse = match vorgegeben {
                Some(url) => bausteine::feld(
                    ui,
                    &f,
                    &t(sprache, "verbindung.server"),
                    Some(&t(sprache, "vorgabe.server_fest")),
                    |ui| {
                        ui.add(
                            egui::Label::new(bausteine::text(&f, &url, Ton::Leise).monospace())
                                .wrap(),
                        )
                    },
                ),
                None => bausteine::feld(
                    ui,
                    &f,
                    &t(sprache, "verbindung.server"),
                    Some(&t(sprache, "verbindung.server_hinweis")),
                    |ui| {
                        ui.add(
                            bausteine::eingabefeld(&mut sicht.eingaben.server)
                                .hint_text("https://quiver.firma.de")
                                .desired_width(bausteine::feldbreite(ui)),
                        )
                    },
                ),
            };
            ui.add_space(thema::SPACE_2);
            match &wege {
                None => {
                    let knopf = bausteine::hauptknopf_mit(
                        ui,
                        &f,
                        Icon::Stecker,
                        &t(sprache, "verbindung.weiter"),
                    )
                    .clicked();
                    let enter =
                        adresse.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    weiter = knopf || enter;
                }
                Some(wege) if wege.entra => {
                    microsoft = bausteine::hauptknopf_mit(
                        ui,
                        &f,
                        Icon::Extern,
                        &t(sprache, "verbindung.mit_microsoft"),
                    )
                    .clicked();
                    ui.add_space(thema::SPACE_2);
                    ui.add(
                        egui::Label::new(
                            text(&f, t(sprache, "verbindung.entra_hinweis"), Ton::Blass).small(),
                        )
                        .wrap(),
                    );
                }
                Some(wege) if wege.code => {
                    let code = bausteine::feld(
                        ui,
                        &f,
                        &t(sprache, "verbindung.code"),
                        Some(&t(sprache, "verbindung.code_hinweis")),
                        |ui| {
                            ui.add(
                                bausteine::eingabefeld(&mut sicht.eingaben.code)
                                    .hint_text("K7QM-3XPA")
                                    .desired_width(bausteine::feldbreite(ui)),
                            )
                        },
                    );
                    ui.add_space(thema::SPACE_2);
                    einbinden = bausteine::hauptknopf_mit(
                        ui,
                        &f,
                        Icon::Stecker,
                        &t(sprache, "verbindung.einbinden"),
                    )
                    .clicked();
                    if code.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        einbinden = true;
                    }
                    // Aufgabe 40: der umgekehrte Weg. Er steht **neben** dem
                    // Code-Feld – beides gibt es nur ohne Entra.
                    if wege.approval {
                        ui.add_space(thema::SPACE_3);
                        anfragen = bausteine::knopf(
                            ui,
                            &f,
                            Icon::Hinweis,
                            &t(sprache, "verbindung.anfrage_knopf"),
                        )
                        .clicked();
                        ui.add_space(thema::SPACE_2);
                        ui.add(
                            egui::Label::new(
                                text(&f, t(sprache, "verbindung.anfrage_hinweis"), Ton::Blass)
                                    .small(),
                            )
                            .wrap(),
                        );
                    }
                }
                Some(_) => {
                    ui.add(
                        egui::Label::new(text(&f, t(sprache, "verbindung.kein_weg"), Ton::Fehler))
                            .wrap(),
                    );
                }
            }
            // Eine vorgegebene Adresse lässt sich nicht ändern.
            if wege.is_some() && sicht.modell.vorgaben.server_url.is_none() {
                ui.add_space(thema::SPACE_3);
                andere_adresse = bausteine::knopf(
                    ui,
                    &f,
                    Icon::Bearbeiten,
                    &t(sprache, "verbindung.adresse_aendern"),
                )
                .clicked();
            }
            // Ein Ablehnungsgrund gehört hierher, nicht in eine allgemeine
            // Zeile oben: der User soll wissen, was zu tun ist.
            if let Some(grund) = merker.take() {
                ui.add_space(thema::SPACE_3);
                ui.add(
                    egui::Label::new(text(&f, logik::grund_text(sprache, grund), Ton::Fehler))
                        .wrap(),
                );
            }
        },
    );

    if andere_adresse {
        sicht.eingaben.server.clear();
        sicht.eingaben.code.clear();
    }
    if weiter && !server.is_empty() {
        aktionen.push(Aktion::Anmeldewege {
            server: server.clone(),
        });
    }
    if microsoft {
        aktionen.push(Aktion::AnmeldenMicrosoft {
            server: server.clone(),
        });
    }
    if einbinden {
        let code = sicht.eingaben.code.trim().to_string();
        if !code.is_empty() {
            aktionen.push(Aktion::Einbinden {
                server: server.clone(),
                code,
            });
            sicht.eingaben.code.clear();
        }
    }
    if anfragen {
        aktionen.push(Aktion::AnfrageStellen {
            server: server.clone(),
        });
    }
}

/// Der Browser ist offen: warten, erneut öffnen oder abbrechen.
fn im_browser(
    ui: &mut egui::Ui,
    sicht: &mut Sicht,
    server: &str,
    adresse: &str,
    aktionen: &mut Vec<Aktion>,
) {
    let f = *sicht.thema.farben();
    let sprache = sicht.sprache;
    let mut erneut = false;
    let mut abbrechen = false;
    bausteine::karte(ui, &f, &t(sprache, "verbindung.status_titel"), None, |ui| {
        ui.horizontal(|ui| {
            bausteine::status(
                ui,
                &f,
                Ton::Warnung,
                &t(sprache, "verbindung.im_browser_kurz"),
            );
            ui.spinner();
        });
        ui.add_space(thema::SPACE_2);
        ui.add(
            egui::Label::new(text(
                &f,
                crate::texte::tf(sprache, "verbindung.im_browser_text", &[&server]),
                Ton::Leise,
            ))
            .wrap(),
        );
        ui.add_space(thema::SPACE_4);
        ui.horizontal(|ui| {
            erneut = bausteine::knopf(
                ui,
                &f,
                Icon::Extern,
                &t(sprache, "verbindung.browser_erneut"),
            )
            .clicked();
            abbrechen = bausteine::knopf(
                ui,
                &f,
                Icon::Schliessen,
                &t(sprache, "verbindung.abbrechen"),
            )
            .clicked();
        });
    });
    if erneut {
        aktionen.push(Aktion::BrowserOeffnen(adresse.to_string()));
    }
    if abbrechen {
        aktionen.push(Aktion::AnmeldungAbbrechen);
    }
}

/// Aufgabe 40: die Anfrage steht, der Admin muss bestätigen.
///
/// Der Code steht groß und kopierbar da, daneben ein Countdown bis zum Ablauf,
/// der Stand „Wartet auf Bestätigung“ und „Abbrechen“. Mehr nicht: was der
/// Server entscheidet, zeigt danach dieselbe Seite wie nach einer Anmeldung.
fn freigabe(
    ui: &mut egui::Ui,
    sicht: &mut Sicht,
    _server: &str,
    code: &str,
    expires_at: u64,
    aktionen: &mut Vec<Aktion>,
) {
    let f = *sicht.thema.farben();
    let sprache = sicht.sprache;
    let jetzt = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|dauer| dauer.as_secs())
        .unwrap_or(0);
    let rest = logik::freigabe_rest(expires_at, jetzt);
    let mut abbrechen = false;
    bausteine::karte(
        ui,
        &f,
        &t(sprache, "verbindung.freigabe_titel"),
        None,
        |ui| {
            ui.horizontal(|ui| {
                bausteine::status(
                    ui,
                    &f,
                    Ton::Warnung,
                    &t(sprache, "verbindung.freigabe_kurz"),
                );
                ui.spinner();
            });
            ui.add_space(thema::SPACE_2);
            ui.add(
                egui::Label::new(text(&f, t(sprache, "verbindung.freigabe_text"), Ton::Leise))
                    .wrap(),
            );
            ui.add_space(thema::SPACE_4);
            ui.add(
                egui::Label::new(
                    bausteine::text(&f, code, Ton::Normal)
                        .font(egui::FontId::monospace(thema::FONT_SIZE_2XL)),
                )
                .selectable(true),
            );
            ui.add_space(thema::SPACE_1);
            bausteine::kopierbar(ui, &f, code, &t(sprache, "allg.kopieren"));
            ui.add_space(thema::SPACE_3);
            // Der Countdown ist eine Auskunft, keine Bedingung: ist die Zeit
            // um, sagt die nächste Abfrage „abgelaufen“ und das Fenster zeigt
            // es mit „Erneut anfragen“.
            let zeile = match rest {
                Some((minuten, sekunden)) => tf(
                    sprache,
                    "verbindung.freigabe_rest",
                    &[&format!("{minuten}:{sekunden:02}")],
                ),
                None => t(sprache, "verbindung.freigabe_abgelaufen"),
            };
            ui.add(egui::Label::new(text(&f, zeile, Ton::Blass).small()).wrap());
            ui.add_space(thema::SPACE_4);
            abbrechen = bausteine::knopf(
                ui,
                &f,
                Icon::Schliessen,
                &t(sprache, "verbindung.abbrechen"),
            )
            .clicked();
        },
    );
    // Solange gewartet wird, zeichnet das Fenster jede Sekunde neu: sonst
    // stünde der Countdown still.
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_secs(1));
    if abbrechen {
        aktionen.push(Aktion::AnfrageAbbrechen);
    }
}

/// Die Anmeldung läuft, aber der Browser ist noch nicht offen.
fn verbinden(ui: &mut egui::Ui, sicht: &mut Sicht, server: &str, aktionen: &mut Vec<Aktion>) {
    let f = *sicht.thema.farben();
    let sprache = sicht.sprache;
    let mut abbrechen = false;
    bausteine::karte(ui, &f, &t(sprache, "verbindung.status_titel"), None, |ui| {
        ui.horizontal(|ui| {
            bausteine::status(
                ui,
                &f,
                Ton::Warnung,
                &t(sprache, "verbindung.verbindet_kurz"),
            );
            ui.spinner();
        });
        ui.add_space(thema::SPACE_2);
        ui.add(
            egui::Label::new(text(
                &f,
                crate::texte::tf(sprache, "verbindung.verbindet", &[&server]),
                Ton::Leise,
            ))
            .wrap(),
        );
        ui.add_space(thema::SPACE_4);
        abbrechen = bausteine::knopf(
            ui,
            &f,
            Icon::Schliessen,
            &t(sprache, "verbindung.abbrechen"),
        )
        .clicked();
    });
    if abbrechen {
        aktionen.push(Aktion::AnmeldungAbbrechen);
    }
}

/// Verbunden oder getrennt: Wer ist angemeldet, welches Gerät, welcher
/// Endpunkt — und „Abmelden“ mit Rückfrage.
fn status(ui: &mut egui::Ui, sicht: &mut Sicht, _aktionen: &mut Vec<Aktion>) {
    let f = *sicht.thema.farben();
    let sprache = sicht.sprache;
    let verbindung = sicht.modell.verbindung.clone();
    let (ton, stand) = logik::verbindung_status(sprache, &verbindung);
    let mut abmelden = false;
    bausteine::karte(ui, &f, &t(sprache, "verbindung.status_titel"), None, |ui| {
        ui.horizontal(|ui| {
            bausteine::status(ui, &f, ton, &stand);
            if matches!(verbindung, Verbindung::Verbindet { .. }) {
                ui.spinner();
            }
        });
        ui.add_space(thema::SPACE_3);
        let mut zeilen: Vec<(String, String, bool)> = Vec::new();
        if let Some(server) = verbindung.server() {
            zeilen.push((t(sprache, "verbindung.server"), server.to_string(), true));
        }
        if let Verbindung::Verbunden { geraet, .. } = &verbindung {
            // „Angemeldet als …“: der Benutzer, sonst wenigstens das Gerät.
            let wer = sicht
                .modell
                .benutzer
                .clone()
                .filter(|wert| !wert.trim().is_empty())
                .unwrap_or_else(|| geraet.clone());
            if !wer.is_empty() {
                zeilen.push((t(sprache, "verbindung.angemeldet_als"), wer, false));
            }
            if !geraet.is_empty() {
                zeilen.push((t(sprache, "verbindung.geraet"), geraet.clone(), false));
            }
        }
        zeilen.push((
            t(sprache, "agenten.endpunkt"),
            sicht.modell.endpunkt.clone(),
            true,
        ));
        bausteine::fakten(ui, &f, &zeilen);

        if let Verbindung::Getrennt { fehler, .. } = &verbindung {
            ui.add_space(thema::SPACE_2);
            ui.add(egui::Label::new(text(&f, fehler, Ton::Fehler)).wrap());
            ui.add(
                egui::Label::new(text(
                    &f,
                    t(sprache, "verbindung.getrennt_hinweis"),
                    Ton::Leise,
                ))
                .wrap(),
            );
        }

        ui.add_space(thema::SPACE_4);
        abmelden =
            bausteine::knopf(ui, &f, Icon::Trennen, &t(sprache, "verbindung.trennen")).clicked();
        ui.add_space(thema::SPACE_1);
        ui.add(
            egui::Label::new(
                text(&f, t(sprache, "verbindung.trennen_hinweis"), Ton::Blass).small(),
            )
            .wrap(),
        );
    });
    if abmelden {
        sicht.dialog = Dialog::Abmelden {
            server: verbindung.server().unwrap_or_default().to_string(),
            benutzer: sicht.modell.benutzer.clone(),
        };
    }
}

/// Der Server verlangt eine neue Anmeldung: Token und Angaben bleiben.
fn neu_anmelden(
    ui: &mut egui::Ui,
    sicht: &mut Sicht,
    server: &str,
    meldung: &str,
    aktionen: &mut Vec<Aktion>,
) {
    let f = *sicht.thema.farben();
    let sprache = sicht.sprache;
    let entra = wege_fuer(sicht, server).is_some_and(|wege| wege.entra);
    let mut erneut = false;
    let mut weiter = false;
    bausteine::karte(
        ui,
        &f,
        &t(sprache, "verbindung.neu_anmelden_titel"),
        Some(&t(sprache, "verbindung.neu_anmelden_sub")),
        |ui| {
            ui.add_space(thema::SPACE_2);
            ui.horizontal(|ui| {
                bausteine::status(
                    ui,
                    &f,
                    Ton::Warnung,
                    &t(sprache, "verbindung.neu_anmelden_kurz"),
                );
            });
            ui.add_space(thema::SPACE_2);
            ui.add(egui::Label::new(text(&f, meldung, Ton::Leise)).wrap());
            ui.add_space(thema::SPACE_4);
            erneut = bausteine::hauptknopf_mit(
                ui,
                &f,
                Icon::Stecker,
                &t(sprache, "verbindung.erneut_anmelden"),
            )
            .clicked();
            if !entra {
                weiter = bausteine::knopf(
                    ui,
                    &f,
                    Icon::Bearbeiten,
                    &t(sprache, "verbindung.anmeldeweg_waehlen"),
                )
                .clicked();
            }
        },
    );
    if erneut {
        if entra {
            aktionen.push(Aktion::AnmeldenMicrosoft {
                server: server.to_string(),
            });
        } else {
            aktionen.push(Aktion::Anmeldewege {
                server: server.to_string(),
            });
        }
    }
    if weiter {
        aktionen.push(Aktion::Anmeldewege {
            server: server.to_string(),
        });
    }
}

/// Die Anmeldung ist gescheitert. Der Text sagt, was zu tun ist; die Adresse
/// bleibt vorbelegt und kann geändert werden.
fn anmeldefehler(
    ui: &mut egui::Ui,
    sicht: &mut Sicht,
    server: &str,
    meldung: &str,
    aktionen: &mut Vec<Aktion>,
) {
    let f = *sicht.thema.farben();
    let sprache = sicht.sprache;
    bausteine::karte(
        ui,
        &f,
        &t(sprache, "verbindung.anmeldefehler_titel"),
        None,
        |ui| {
            ui.add_space(thema::SPACE_2);
            ui.horizontal(|ui| {
                bausteine::icon(ui, &f, Icon::Hinweis, Ton::Fehler);
                ui.add(egui::Label::new(text(&f, meldung, Ton::Fehler)).wrap());
            });
            ui.add_space(thema::SPACE_2);
            ui.add(
                egui::Label::new(text(
                    &f,
                    crate::texte::tf(sprache, "verbindung.anmeldefehler_text", &[&server]),
                    Ton::Leise,
                ))
                .wrap(),
            );
        },
    );
    abstand(ui);
    // Eine abgelehnte oder abgelaufene Anfrage lässt sich sofort wiederholen:
    // „Erneut anfragen“ steht über dem Formular, damit niemand suchen muss.
    let server = sicht
        .modell
        .server_url
        .clone()
        .unwrap_or_else(|| server.to_string());
    let wiederholbar = meldung.contains("erneut anfragen")
        && wege_fuer(sicht, &server).is_some_and(|wege| wege.approval);
    if wiederholbar {
        if bausteine::hauptknopf_mit(
            ui,
            &f,
            Icon::Neuladen,
            &t(sprache, "verbindung.anfrage_erneut"),
        )
        .clicked()
        {
            aktionen.push(Aktion::AnfrageStellen {
                server: server.clone(),
            });
        }
        abstand(ui);
    }
    anmelden(ui, sicht, aktionen);
}
