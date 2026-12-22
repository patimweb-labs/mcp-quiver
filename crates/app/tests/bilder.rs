// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Quiver-Apps ohne Fenster gezeichnet: Galerie und Mini-Mail in allen drei
//! Themes. Mit `QUIVER_IMAGES=<ordner>` entstehen daraus die Bilder für die
//! Doku; ohne prüft der Test nur Rollen und Namen.

use std::path::PathBuf;

use egui_kittest::kittest::Queryable as _;
use egui_kittest::Harness;
use quiver_app::ansicht::Zeichner;
use quiver_app::paket::{self, App};
use quiver_oberflaeche::egui::{self, accesskit::Role};
use quiver_oberflaeche::thema::{self, Thema};
use serde_json::{json, Value};

const GROESSE: (f32, f32) = (1280.0, 800.0);

struct Zustand {
    app: App,
    daten: Value,
    thema: Thema,
    aktionen: Vec<String>,
}

fn harness(app: App, daten: Value, thema: Thema) -> Harness<'static, Zustand> {
    Harness::builder()
        .with_max_steps(64)
        .with_size(egui::vec2(GROESSE.0, GROESSE.1))
        .with_context_setup(quiver_oberflaeche::einrichten)
        .build_ui_state(
            |ui, z: &mut Zustand| {
                thema::anwenden(ui.ctx(), z.thema);
                let f = z.thema.farben();
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(f.bg_canvas)
                            .inner_margin(egui::Margin::same(thema::SPACE_4 as i8)),
                    )
                    .show(ui, |ui| {
                        let mut zeichner = Zeichner {
                            oberflaeche: &z.app.oberflaeche,
                            daten: &mut z.daten,
                            f,
                            ereignisse: Vec::new(),
                        };
                        zeichner.zeichnen(ui);
                        z.aktionen
                            .extend(zeichner.ereignisse.into_iter().map(|e| e.name));
                    });
            },
            Zustand {
                app,
                daten,
                thema,
                aktionen: Vec::new(),
            },
        )
}

fn galerie(reiter: u64) -> (App, Value) {
    let app = paket::lesen(include_str!("../beispiele/galerie.json")).expect("Galerie gültig");
    let mut daten = app.oberflaeche.daten.clone();
    daten["_ui"] = json!({ "reiter": { "tab": reiter } });
    (app, daten)
}

/// Mini-Mail mit Beispieldaten im Format der E-Mail-Tools, eine Nachricht
/// geöffnet.
fn mini_mail() -> (App, Value) {
    let app = paket::lesen(include_str!("../beispiele/mini-mail.json")).expect("Mini-Mail gültig");
    let mut daten = app.oberflaeche.daten.clone();
    daten["mailboxes"] = json!([
        {"name": "INBOX"}, {"name": "Drafts"}, {"name": "Sent"}, {"name": "Archive"},
        {"name": "Rechnungen"}, {"name": "Spam"}, {"name": "Trash"}
    ]);
    daten["messages"] = json!([
        {"uid": 1301, "from": "Anna Berg", "subject": "Angebot Q1 – bitte bis Freitag prüfen", "date": "Fr., 12.12.2026, 16:42", "unread": true},
        {"uid": 1300, "from": "Jonas Weber", "subject": "Re: Lieferung KW 51", "date": "Fr., 12.12.2026, 11:05", "unread": true},
        {"uid": 1299, "from": "Leyla Demir", "subject": "Quartalszahlen sind da", "date": "Do., 11.12.2026, 09:30", "unread": false},
        {"uid": 1298, "from": "IT-Service", "subject": "Wartungsfenster am Samstag", "date": "Mi., 10.12.2026, 18:12", "unread": false},
        {"uid": 1297, "from": "Mara Schulz", "subject": "Fotos vom Team-Event", "date": "Di., 09.12.2026, 14:55", "unread": false}
    ]);
    daten["selected"] = json!(1299);
    daten["message"] = json!({
        "uid": 1299,
        "from": "Leyla Demir <leyla.demir@example.org>",
        "to": "team@example.org",
        "date": "Do., 11.12.2026, 09:30",
        "subject": "Quartalszahlen sind da",
        "body": "Hallo zusammen,\n\ndie Zahlen für das dritte Quartal liegen vor. Der Umsatz liegt 8,7 % über dem Ziel, vor allem dank der Region Nord. Die Details stehen im Dashboard.\n\nLasst uns am Montag kurz darüber sprechen.\n\nViele Grüße\nLeyla"
    });
    (app, daten)
}

fn bilder_ordner() -> Option<PathBuf> {
    let gesetzt = std::env::var_os("QUIVER_IMAGES").map(PathBuf::from)?;
    if gesetzt.as_os_str().is_empty() {
        return None;
    }
    Some(match gesetzt {
        pfad if pfad.is_absolute() => pfad,
        pfad => PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(pfad),
    })
}

#[test]
fn mini_mail_hat_rollen_und_namen() {
    let (app, daten) = mini_mail();
    let mut h = harness(app, daten, Thema::Dunkel);
    h.run();
    for name in ["Neue Nachricht", "Antwort entwerfen", "Aktualisieren"] {
        assert!(
            h.query_by_role_and_label(Role::Button, name).is_some(),
            "Knopf „{name}“ fehlt"
        );
    }
    assert!(
        h.query_all_by_label("Quartalszahlen sind da").count() >= 2,
        "Betreff fehlt in Liste oder Lesebereich"
    );
    assert!(h
        .query_by_role_and_label(Role::CheckBox, "Nur ungelesen")
        .is_some());
}

#[test]
fn aktionsmenue_ueberspringt_gesperrte_befehle() {
    let (mut app, daten) = galerie(0);
    app.oberflaeche = quiver_app::a2ui::erstellen(&json!({
        "surfaceId": "s", "catalogId": quiver_app::a2ui::KATALOG,
        "components": [
            {"id":"root", "component":"ActionMenu", "label":"Mehr", "children":["a","b","c"]},
            {"id":"a","component":"Button","label":"A","action":{"event":{"name":"eins"}}},
            {"id":"b","component":"Button","label":"B","disabled":true,"action":{"event":{"name":"zwei"}}},
            {"id":"c","component":"Button","label":"C","action":{"event":{"name":"drei"}}}
        ]
    })).unwrap();
    let mut h = harness(app, daten, Thema::Dunkel);
    h.run();
    h.get_by_role_and_label(Role::Button, "Mehr").click();
    h.run_steps(4);
    assert!(h.get_by_role_and_label(Role::Button, "A").is_focused());
    h.key_press(egui::Key::ArrowDown);
    h.run_steps(3);
    assert!(h.get_by_role_and_label(Role::Button, "C").is_focused());
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(h.state().aktionen, ["drei"]);
    assert!(h.get_by_role_and_label(Role::Button, "Mehr").is_focused());
}

#[test]
fn combobox_sucht_und_uebernimmt_nur_die_auswahl() {
    let (app, daten) = galerie(3);
    let mut h = harness(app, daten, Thema::Dunkel);
    h.run();
    h.get_by_role_and_label(Role::ComboBox, "Land").click();
    h.run_steps(5);
    h.get_by_role_and_label(Role::TextInput, "Land")
        .type_text("Öst");
    h.run_steps(3);
    assert_ne!(h.state().daten["form"]["land"], "at");
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(h.state().daten["form"]["land"], "at");
}

#[test]
fn galerie_hat_reiter_mit_namen() {
    let (app, daten) = galerie(0);
    let mut h = harness(app, daten, Thema::Hell);
    h.run();
    for name in [
        "Übersicht",
        "Diagramme",
        "Bausteine",
        "Formulare",
        "Inhalte",
    ] {
        assert!(
            h.query_by_role_and_label(Role::Tab, name).is_some(),
            "Reiter „{name}“ fehlt"
        );
    }
}

#[test]
fn mini_mail_wechselt_beim_verkleinern_auf_reiter() {
    for thema in Thema::ALLE {
        let (app, daten) = mini_mail();
        let mut h = harness(app, daten, thema);
        h.run();
        h.set_size(egui::vec2(640., 720.)).run_steps(8);
        assert!(h
            .query_by_role_and_label(Role::Tab, "Nachrichten")
            .is_some());
        for name in ["Neue Nachricht", "Aktualisieren"] {
            let r = h.get_by_role_and_label(Role::Button, name).rect();
            assert!(r.right() <= 640., "{name} liegt außerhalb des Fensters");
        }
        h.get_by_role_and_label(Role::Tab, "Ordner").hover();
        h.run_steps(2);
        assert_eq!(
            h.output().platform_output.cursor_icon,
            egui::CursorIcon::PointingHand
        );
        h.get_by_role_and_label(Role::Tab, "Ordner").click();
        h.run_steps(3);
        assert_eq!(h.state().daten["pane"], 0);
        h.get_by_role_and_label(Role::Tab, "Lesebereich").focus();
        h.run_steps(2);
        h.key_press(egui::Key::Enter);
        h.run_steps(8);
        assert_eq!(h.state().daten["pane"], 2);
        assert!(h
            .query_by_role_and_label(Role::Button, "Antwort entwerfen")
            .is_some());
        h.set_size(egui::vec2(GROESSE.0, GROESSE.1)).run_steps(8);
        assert!(h
            .query_by_role_and_label(Role::Tab, "Lesebereich")
            .is_none());
        assert_eq!(h.state().daten["selected"], 1299);
        assert!(h.query_all_by_label("Quartalszahlen sind da").count() >= 2);
    }
}

#[test]
fn raster_behaelt_datenbindung_und_blendet_leere_zellen_aus() {
    let (mut app, _) = galerie(0);
    app.oberflaeche = quiver_app::a2ui::erstellen(&json!({
        "surfaceId": "s", "catalogId": quiver_app::a2ui::KATALOG,
        "components": [
            {"id":"root", "component":"Grid", "columns":3, "children":{"path":"/liste","componentId":"feld"}},
            {"id":"feld","component":"CheckBox","label":{"@path":"name"},"value":{"@path":"an"},"visible":{"@path":"zeigen"}}
        ]
    })).unwrap();
    let daten = json!({"liste":[{"name":"A","zeigen":true,"an":false},{"name":"B","zeigen":false},{"name":"C","zeigen":true,"an":false}]});
    let mut h = harness(app, daten, Thema::Hell);
    h.run_steps(5);
    let feld = |name| h.get_by_role_and_label(Role::CheckBox, name).rect();
    assert_eq!(feld("A").top(), feld("C").top());
    assert!(feld("A").left() < feld("C").left());
    assert!(h.query_by_role_and_label(Role::CheckBox, "B").is_none());
    h.set_size(egui::vec2(540., 640.)).run_steps(5);
    let c = h.get_by_role_and_label(Role::CheckBox, "C");
    assert!(c.rect().top() > h.get_by_role_and_label(Role::CheckBox, "A").rect().top());
    c.click();
    h.run_steps(3);
    assert_eq!(h.state().daten["liste"][2]["an"], true);
}

#[test]
fn leerzustand_zeigt_nur_ohne_nachricht_eine_aktion() {
    let (app, mut daten) = mini_mail();
    daten["message"] = Value::Null;
    let mut h = harness(app, daten, Thema::Dunkel);
    h.run_steps(8);
    assert!(h.query_by_label("Keine Nachricht gewählt").is_some());
    h.get_by_role_and_label(Role::Button, "Nachricht verfassen")
        .hover();
    h.run_steps(3);
    assert_eq!(
        h.output().platform_output.cursor_icon,
        egui::CursorIcon::PointingHand
    );
    h.state_mut().daten["message"] = json!({"subject": "Hallo"});
    h.run_steps(4);
    assert!(h
        .query_by_role_and_label(Role::Button, "Nachricht verfassen")
        .is_none());
}

#[test]
fn bilder_fuer_die_doku() {
    let Some(ziel) = bilder_ordner() else {
        return;
    };
    std::fs::create_dir_all(&ziel).expect("Bilderordner");
    for thema in Thema::ALLE {
        let mut faelle = vec![("mini-mail".to_string(), mini_mail())];
        for (i, name) in [
            "uebersicht",
            "diagramme",
            "bausteine",
            "formulare",
            "inhalte",
        ]
        .iter()
        .enumerate()
        {
            faelle.push((format!("galerie-{name}"), galerie(i as u64)));
        }
        for (name, (app, daten)) in faelle {
            let mut h = harness(app, daten, thema);
            // Fortschritt ohne Wert animiert endlos: feste Zahl Durchläufe.
            h.run_steps(8);
            let bild = h.render().expect("zeichnen (wgpu)");
            bild.save(ziel.join(format!("app-{name}-{}.png", thema.name())))
                .expect("Bild schreibbar");
            h.set_size(egui::vec2(640., 800.)).run_steps(8);
            h.render()
                .expect("schmal zeichnen")
                .save(ziel.join(format!("app-{name}-{}-640.png", thema.name())))
                .expect("Bild schreibbar");
        }
    }
}
