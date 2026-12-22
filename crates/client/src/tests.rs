// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Unit-Tests für die Modell-Ableitung und die Agent-Token-Prüfung.

use std::collections::{BTreeMap, BTreeSet};

use quiver_domain::{
    Aktion, Eintrag, EintragId, Feld, FeldArt, Herkunft, Laufzeit, Mehrfach, Quelle, Soll,
    SollEintrag, Werte, Zugang,
};
use quiver_protocol::EintragZustand;
use rmcp::model::{JsonObject, Tool};

use super::*;
use crate::profil::Agent;

fn feld(name: &str, quelle: Quelle, pflicht: bool) -> Feld {
    Feld {
        name: name.into(),
        beschreibung: format!("Beschreibung {name}"),
        quelle,
        pflicht,
        standard: None,
        link: None,
        ..Default::default()
    }
}

fn eintrag(id: &str) -> Eintrag {
    Eintrag {
        id: EintragId::neu(id),
        version: "1.0.0".into(),
        titel: format!("Titel {id}"),
        beschreibung: format!("Beschreibung {id}"),
        aktiv: true,
        anmeldung: None,
        einrichtung: None,
        mehrfach: None,
        verbindungstest: Vec::new(),
        herkunft: Herkunft::Eigen,
        laufzeit: Laufzeit::Stdio {
            befehl: "echo".into(),
            argumente: vec!["${PFAD}".into()],
            umgebung: Werte::new(),
        },
        felder: vec![
            feld("SERVER", Quelle::Server, true),
            feld("PFAD", Quelle::Client, true),
            feld("TOKEN", Quelle::Geheim, true),
        ],
    }
}

/// Was der Client lokal speichert, in einem Bündel – die Tests brauchen meist
/// nur wenige davon.
fn lokales<'a>(
    werte: &'a BTreeMap<EintragId, Werte>,
    geheim_gesetzt: &'a BTreeMap<EintragId, BTreeSet<String>>,
    zugaenge: &'a BTreeMap<EintragId, BTreeMap<String, Werte>>,
    zugang_geheim: &'a BTreeMap<EintragId, BTreeMap<String, Werte>>,
) -> Lokales<'a> {
    Lokales {
        werte,
        geheim_gesetzt,
        zugaenge,
        zugang_geheim,
        am_geraet_aus: laufend_aus(),
        ladezustand: laufend_leer(),
        ladeanteil: laufend_kein_anteil(),
        freigabe: keine_freigabe(),
    }
}

/// Kein Programm wird gerade geladen (Aufgabe 37).
fn laufend_kein_anteil() -> &'static BTreeMap<EintragId, u8> {
    static LEER: std::sync::OnceLock<BTreeMap<EintragId, u8>> = std::sync::OnceLock::new();
    LEER.get_or_init(BTreeMap::new)
}

/// Kein Programm wird gerade geladen (Aufgabe 37).
fn laufend_leer() -> &'static BTreeMap<EintragId, quiver_protocol::EintragZustand> {
    static LEER: std::sync::OnceLock<BTreeMap<EintragId, quiver_protocol::EintragZustand>> =
        std::sync::OnceLock::new();
    LEER.get_or_init(BTreeMap::new)
}

/// Kein Programm und kein Befehl warten auf eine Bestätigung.
fn keine_freigabe() -> &'static BTreeMap<EintragId, FreigabeSicht> {
    static LEER: std::sync::OnceLock<BTreeMap<EintragId, FreigabeSicht>> =
        std::sync::OnceLock::new();
    LEER.get_or_init(BTreeMap::new)
}

/// Keine Einträge sind auf dem Gerät abgeschaltet.
fn laufend_aus() -> &'static BTreeSet<EintragId> {
    static LEER: std::sync::OnceLock<BTreeSet<EintragId>> = std::sync::OnceLock::new();
    LEER.get_or_init(BTreeSet::new)
}

fn werkzeug(name: &str) -> Tool {
    let schema: JsonObject = serde_json::from_value(serde_json::json!({
        "type": "object",
        "properties": { "text": { "type": "string" } }
    }))
    .expect("Schema");
    Tool::new(
        name.to_string(),
        "Ein Testwerkzeug",
        std::sync::Arc::new(schema),
    )
}

#[test]
fn sicht_reicht_art_und_titel_durch() {
    let mut eintrag = eintrag("echo");
    eintrag.felder[1].art = FeldArt::Schalter;
    eintrag.felder[1].titel = Some("Pfad prüfen".into());
    let soll = Soll::neu(vec![SollEintrag {
        eintrag,
        werte: Werte::new(),
        fest: Default::default(),
    }]);
    let sicht = eintraege_sicht(
        &soll,
        &lokales(
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        ),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    let feld = sicht[0]
        .felder
        .iter()
        .find(|feld| feld.name == "PFAD")
        .expect("PFAD");
    assert_eq!(feld.art, FeldArt::Schalter);
    assert_eq!(feld.titel.as_deref(), Some("Pfad prüfen"));
}

#[test]
fn sicht_zeigt_nur_client_und_geheim_felder() {
    let soll = Soll::neu(vec![SollEintrag {
        eintrag: eintrag("echo"),
        werte: quiver_domain::werte(&[("SERVER", "vom-server")]),
        fest: Default::default(),
    }]);
    let id = EintragId::neu("echo");
    let lokal = BTreeMap::from([(id.clone(), quiver_domain::werte(&[("PFAD", "/tmp/echo")]))]);
    let geheim = BTreeMap::from([(id.clone(), BTreeSet::from(["TOKEN".to_string()]))]);
    let laeufer = BTreeMap::from([(
        id.clone(),
        Laeufer {
            generation: 1,
            fingerabdruck: "abc".into(),
            stand: LaeuferStand {
                zustand: EintragZustand::Laeuft { tools: 2 },
                fehlende: Vec::new(),
                tools: vec![werkzeug("echo"), werkzeug("echo_zwei")],
            },
            peer: None,
            abbruch: Abbruch::neu(),
        },
    )]);

    let sicht = eintraege_sicht(
        &soll,
        &lokales(&lokal, &geheim, &BTreeMap::new(), &BTreeMap::new()),
        &laeufer,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    assert_eq!(sicht.len(), 1);
    let eintrag = &sicht[0];
    assert_eq!(eintrag.id, id);
    assert_eq!(eintrag.titel, "Titel echo");
    assert_eq!(
        eintrag
            .felder
            .iter()
            .map(|feld| feld.name.as_str())
            .collect::<Vec<_>>(),
        vec!["PFAD", "TOKEN"],
        "Server-Felder werden am Gerät nicht bearbeitet"
    );
    assert_eq!(
        eintrag.lokale_werte.get("PFAD").map(|wert| wert.as_str()),
        Some("/tmp/echo")
    );
    assert!(
        !eintrag.lokale_werte.contains_key("TOKEN"),
        "Geheimes steht nie im Modell"
    );
    assert_eq!(eintrag.geheim_gesetzt, vec!["TOKEN".to_string()]);
    assert_eq!(
        eintrag.tools,
        vec!["echo".to_string(), "echo_zwei".to_string()],
        "Werkzeugnamen ohne Präfix"
    );
    assert_eq!(eintrag.zustand, EintragZustand::Laeuft { tools: 2 });
}

/// Ein Eintrag mit Zugangsliste (Aufgabe 14).
fn eintrag_mit_zugaengen(id: &str) -> Eintrag {
    let mut eintrag = eintrag(id);
    eintrag.mehrfach = Some(Mehrfach {
        titel: "Verbindungen".into(),
        einzahl: "Verbindung".into(),
        felder: vec![
            feld("benutzer", Quelle::Client, true),
            feld("host", Quelle::Client, true),
            feld("passwort", Quelle::Geheim, false),
        ],
    });
    eintrag
}

#[test]
fn zugaenge_stehen_in_der_sicht_ohne_geheimes() {
    let soll = Soll::neu(vec![SollEintrag {
        eintrag: eintrag_mit_zugaengen("ssh"),
        werte: Werte::new(),
        fest: Default::default(),
    }]);
    let id = EintragId::neu("ssh");
    let zugaenge = BTreeMap::from([(
        id.clone(),
        BTreeMap::from([
            (
                "web-01".to_string(),
                quiver_domain::werte(&[("benutzer", "root"), ("host", "web-01.example")]),
            ),
            ("db-01".to_string(), Werte::new()),
        ]),
    )]);
    let zugang_geheim = BTreeMap::from([(
        id.clone(),
        BTreeMap::from([(
            "web-01".to_string(),
            quiver_domain::werte(&[("passwort", "geheim")]),
        )]),
    )]);

    let sicht = eintraege_sicht(
        &soll,
        &lokales(
            &BTreeMap::new(),
            &BTreeMap::new(),
            &zugaenge,
            &zugang_geheim,
        ),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    let zugaenge = sicht[0].zugaenge.as_ref().expect("Zugangsliste");
    assert_eq!(zugaenge.titel, "Verbindungen");
    assert_eq!(zugaenge.einzahl, "Verbindung");
    assert_eq!(zugaenge.felder.len(), 3, "alle Felder der Liste");
    assert_eq!(
        zugaenge
            .liste
            .iter()
            .map(|zugang| zugang.name.as_str())
            .collect::<Vec<_>>(),
        vec!["db-01", "web-01"],
        "nach Namen sortiert"
    );
    let web = &zugaenge.liste[1];
    assert_eq!(
        web.werte.get("host").map(|wert| wert.as_str()),
        Some("web-01.example")
    );
    assert!(
        !web.werte.contains_key("passwort"),
        "Geheimes steht nie im Modell"
    );
    assert_eq!(web.geheim_gesetzt, vec!["passwort".to_string()]);
    assert!(zugaenge.liste[0].geheim_gesetzt.is_empty());
    // Ein Eintrag ohne `mehrfach` hat keine Zugangsliste.
    let ohne = Soll::neu(vec![SollEintrag {
        eintrag: eintrag("echo"),
        werte: Werte::new(),
        fest: Default::default(),
    }]);
    assert!(eintraege_sicht(
        &ohne,
        &lokales(
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new()
        ),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    )[0]
    .zugaenge
    .is_none());
}

#[test]
fn zugaenge_gehen_als_json_in_die_umgebung() {
    let mehrfach = Mehrfach {
        titel: "Verbindungen".into(),
        einzahl: "Verbindung".into(),
        felder: vec![
            feld("benutzer", Quelle::Client, true),
            feld("host", Quelle::Client, true),
            feld("passwort", Quelle::Geheim, false),
        ],
    };
    let zugaenge = BTreeMap::from([
        (
            "web-01".to_string(),
            quiver_domain::werte(&[
                ("benutzer", "root"),
                ("host", "web-01.example"),
                // Ein Wert zu einem Feld, das die Liste nicht kennt, zählt nicht.
                ("fremd", "weg"),
            ]),
        ),
        ("db-01".to_string(), Werte::new()),
    ]);
    let geheim = BTreeMap::from([(
        "web-01".to_string(),
        quiver_domain::werte(&[("passwort", "geheim")]),
    )]);
    let json = zugaenge_json(&mehrfach, &zugaenge, &geheim);
    let liste: Vec<Zugang> = serde_json::from_str(&json).expect("JSON");
    assert_eq!(liste.len(), 2);
    assert_eq!(liste[0].name, "db-01");
    assert!(
        liste[0].werte.is_empty(),
        "ein Zugang ohne Werte bleibt leer"
    );
    assert_eq!(
        liste[1].werte,
        quiver_domain::werte(&[
            ("benutzer", "root"),
            ("host", "web-01.example"),
            ("passwort", "geheim"),
        ]),
        "Geheimes ist beim Start eingesetzt, fremde Felder fallen weg"
    );
    // Ohne Zugang eine leere Liste – der Eintrag läuft trotzdem.
    assert_eq!(
        zugaenge_json(&mehrfach, &BTreeMap::new(), &BTreeMap::new()),
        "[]"
    );
}

#[test]
fn sicht_ohne_laeufer_wartet() {
    let soll = Soll::neu(vec![SollEintrag {
        eintrag: eintrag("echo"),
        werte: Werte::new(),
        fest: Default::default(),
    }]);
    let sicht = eintraege_sicht(
        &soll,
        &lokales(
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        ),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    assert_eq!(sicht.len(), 1);
    assert_eq!(sicht[0].zustand, EintragZustand::Startet);
    assert!(sicht[0].tools.is_empty());
    assert!(sicht[0].lokale_werte.is_empty());
    assert!(sicht[0].geheim_gesetzt.is_empty());
}

#[test]
fn fehlende_werte_stehen_in_der_sicht() {
    let soll = Soll::neu(vec![SollEintrag {
        eintrag: eintrag("echo"),
        werte: Werte::new(),
        fest: Default::default(),
    }]);
    let id = EintragId::neu("echo");
    let laeufer = BTreeMap::from([(
        id.clone(),
        Laeufer {
            generation: 1,
            fingerabdruck: "abc".into(),
            stand: LaeuferStand {
                zustand: EintragZustand::WartetAufWerte {
                    felder: vec!["TOKEN".into()],
                },
                fehlende: vec![FehlendesFeld {
                    name: "TOKEN".into(),
                    beschreibung: "Zugangstoken".into(),
                    quelle: Quelle::Geheim,
                }],
                tools: Vec::new(),
            },
            peer: None,
            abbruch: Abbruch::neu(),
        },
    )]);
    let sicht = eintraege_sicht(
        &soll,
        &lokales(
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        ),
        &laeufer,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    assert_eq!(
        sicht[0].fehlende,
        vec![FehlendesFeld {
            name: "TOKEN".into(),
            beschreibung: "Zugangstoken".into(),
            quelle: Quelle::Geheim,
        }]
    );
}

#[test]
fn agent_wird_ueber_den_token_hash_gefunden() {
    let token = hilfen::token_erzeugen();
    let agenten = vec![
        Agent {
            id: "a1".into(),
            name: "pi".into(),
            zugriff: Default::default(),
            token_hash: hilfen::hash("anderes-token"),
        },
        Agent {
            id: "a2".into(),
            name: "hermes".into(),
            zugriff: Default::default(),
            token_hash: hilfen::hash(&token),
        },
    ];
    assert_eq!(agent_fuer(&agenten, &token), Some("a2".into()));
    assert_eq!(agent_fuer(&agenten, "falsch"), None);
    assert_eq!(agent_fuer(&[], &token), None);
}

#[test]
fn jeder_agent_nur_einmal() {
    let agenten = vec![
        Agent {
            id: "a1".into(),
            name: "pi".into(),
            zugriff: Default::default(),
            token_hash: "00".into(),
        },
        Agent {
            id: "a2".into(),
            name: "Claude Code".into(),
            zugriff: Default::default(),
            token_hash: "01".into(),
        },
    ];
    assert!(name_vergeben(&agenten, "pi"), "gleicher Name");
    assert!(name_vergeben(&agenten, "  PI  "), "Groß und Leerzeichen");
    assert!(name_vergeben(&agenten, "claude code"), "ohne Groß/Klein");
    assert!(!name_vergeben(&agenten, "hermes"), "neuer Name");
    assert!(
        !name_vergeben(&agenten, "   "),
        "der leere Name wird vorher abgefangen"
    );
    assert!(!name_vergeben(&[], "pi"), "noch keiner gekoppelt");
}

#[test]
fn anmeldung_steht_nur_bei_eintraegen_die_eine_brauchen() {
    let mut mit = eintrag("postfach");
    mit.anmeldung = Some(quiver_domain::Anmeldung {
        anmelden: vec!["anmelden".into()],
        status: vec!["status".into()],
        abmelden: vec!["abmelden".into()],
    });
    let soll = Soll::neu(vec![
        SollEintrag {
            eintrag: mit,
            werte: Werte::new(),
            fest: Default::default(),
        },
        SollEintrag {
            eintrag: eintrag("echo"),
            werte: Werte::new(),
            fest: Default::default(),
        },
    ]);
    let id = EintragId::neu("postfach");
    let anmeldung = BTreeMap::from([(
        id.clone(),
        AnmeldeZustand::Angemeldet {
            konto: Some("test@beispiel.de".into()),
        },
    )]);
    let sicht = eintraege_sicht(
        &soll,
        &lokales(
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        ),
        &BTreeMap::new(),
        &anmeldung,
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    let postfach = sicht.iter().find(|e| e.id == id).expect("postfach");
    assert_eq!(
        postfach.anmeldung,
        Some(AnmeldeZustand::Angemeldet {
            konto: Some("test@beispiel.de".into())
        })
    );
    let echo = sicht
        .iter()
        .find(|e| e.id == EintragId::neu("echo"))
        .expect("echo");
    assert_eq!(
        echo.anmeldung, None,
        "ohne Anmeldung im Eintrag bleibt das Feld leer"
    );

    // Noch nicht geprüft heißt „unbekannt" – nicht „abgemeldet".
    let sicht = eintraege_sicht(
        &soll,
        &lokales(
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        ),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    let postfach = sicht.iter().find(|e| e.id == id).expect("postfach");
    assert_eq!(postfach.anmeldung, Some(AnmeldeZustand::Unbekannt));
}

#[test]
fn einrichtung_steht_nur_bei_eintraegen_die_eine_anbieten() {
    let mut mit = eintrag("outline");
    mit.einrichtung = Some(quiver_domain::Einrichtung {
        einrichten: vec!["einrichten".into()],
    });
    let soll = Soll::neu(vec![
        SollEintrag {
            eintrag: mit,
            werte: Werte::new(),
            fest: Default::default(),
        },
        SollEintrag {
            eintrag: eintrag("echo"),
            werte: Werte::new(),
            fest: Default::default(),
        },
    ]);
    let id = EintragId::neu("outline");

    // Ohne eigenen Zustand ist die Einrichtung bereit – nicht „läuft“.
    let sicht = eintraege_sicht(
        &soll,
        &lokales(
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        ),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    let outline = sicht.iter().find(|e| e.id == id).expect("outline");
    assert_eq!(outline.einrichtung, Some(EinrichtZustand::Bereit));
    let echo = sicht
        .iter()
        .find(|e| e.id == EintragId::neu("echo"))
        .expect("echo");
    assert_eq!(
        echo.einrichtung, None,
        "ohne Einrichtung im Eintrag bleibt das Feld leer"
    );

    // Ein gemeldeter Zustand steht genau so in der Sicht.
    let zustaende = BTreeMap::from([(
        id.clone(),
        EinrichtZustand::Fehler {
            text: "Die Einrichtung endet mit Code 3".into(),
        },
    )]);
    let sicht = eintraege_sicht(
        &soll,
        &lokales(
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        ),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &zustaende,
        &BTreeMap::new(),
    );
    let outline = sicht.iter().find(|e| e.id == id).expect("outline");
    assert_eq!(
        outline.einrichtung,
        Some(EinrichtZustand::Fehler {
            text: "Die Einrichtung endet mit Code 3".into()
        })
    );
}

#[test]
fn ein_zweiter_abgleich_startet_denselben_eintrag_nicht_noch_einmal() {
    let soll = Soll::neu(vec![SollEintrag {
        eintrag: eintrag("echo"),
        werte: Werte::new(),
        fest: Default::default(),
    }]);
    let id = EintragId::neu("echo");
    let gleich = BTreeMap::from([(id.clone(), soll.eintraege[0].fingerabdruck())]);
    let anders = BTreeMap::from([(id.clone(), "aelterer-fingerabdruck".to_string())]);

    // Starten: läuft der Eintrag schon (egal mit welchem Fingerabdruck), gibt
    // es keine zweite Start-Aufgabe.
    assert!(
        !ueberholt(&Aktion::Starten(id.clone()), &BTreeMap::new(), &soll),
        "noch nicht gestartet: der Start ist nötig"
    );
    assert!(
        ueberholt(&Aktion::Starten(id.clone()), &anders, &soll),
        "läuft schon: kein zweiter Start"
    );

    // Neustarten: gleicher Fingerabdruck wie der laufende heißt „nichts zu tun“.
    assert!(
        ueberholt(&Aktion::Neustarten(id.clone()), &gleich, &soll),
        "gleicher Fingerabdruck: nicht neu starten"
    );
    assert!(
        !ueberholt(&Aktion::Neustarten(id.clone()), &anders, &soll),
        "anderer Fingerabdruck: neu starten"
    );

    // Stoppen: was schon weg ist, muss nicht gestoppt werden.
    assert!(ueberholt(
        &Aktion::Stoppen(id.clone()),
        &BTreeMap::new(),
        &soll
    ));
    assert!(!ueberholt(&Aktion::Stoppen(id.clone()), &gleich, &soll));
}

#[test]
fn ein_schema_ohne_typ_wird_zum_objekt() {
    let leer = std::sync::Arc::new(JsonObject::new());
    let neu = crate::schema_mit_typ(&leer);
    assert_eq!(neu.get("type"), Some(&serde_json::json!("object")));
    assert_eq!(neu.get("properties"), Some(&serde_json::json!({})));

    // Vorhandene Schemas bleiben, wie sie sind.
    let werkzeug = werkzeug("lesen");
    let gleich = crate::schema_mit_typ(&werkzeug.input_schema);
    assert_eq!(*gleich, *werkzeug.input_schema);
}

/// Ein abgeschalteter Eintrag zeigt den eigenen Zustand, keine Werkzeuge und
/// die Wahl am Gerät (Aufgabe 19).
#[test]
fn ein_abgeschalteter_eintrag_zeigt_abgeschaltet() {
    let soll = Soll::neu(vec![SollEintrag {
        eintrag: eintrag("echo"),
        werte: Werte::new(),
        fest: Default::default(),
    }]);
    let id = EintragId::neu("echo");
    let laeufer = BTreeMap::from([(
        id.clone(),
        Laeufer {
            generation: 1,
            fingerabdruck: "abc".into(),
            stand: LaeuferStand {
                zustand: EintragZustand::Laeuft { tools: 1 },
                fehlende: Vec::new(),
                tools: vec![werkzeug("echo")],
            },
            peer: None,
            abbruch: Abbruch::neu(),
        },
    )]);
    let aus = BTreeSet::from([id.clone()]);
    let sicht = eintraege_sicht(
        &soll,
        &Lokales {
            werte: &BTreeMap::new(),
            geheim_gesetzt: &BTreeMap::new(),
            zugaenge: &BTreeMap::new(),
            zugang_geheim: &BTreeMap::new(),
            am_geraet_aus: &aus,
            ladezustand: laufend_leer(),
            ladeanteil: laufend_kein_anteil(),
            freigabe: keine_freigabe(),
        },
        &laeufer,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    assert_eq!(sicht.len(), 1);
    assert!(sicht[0].am_geraet_aus, "die Wahl steht im Modell");
    assert_eq!(sicht[0].zustand, EintragZustand::AmGeraetAus);
    assert!(
        sicht[0].tools.is_empty(),
        "abgeschaltet bietet keine Werkzeuge an: {:?}",
        sicht[0].tools
    );
}

/// Die Sicherung nimmt die Wahl „abgeschaltet“ mit (Aufgabe 19).
#[test]
fn die_sicherung_nimmt_die_abschaltung_mit() {
    let id = EintragId::neu("echo");
    let stand = Stand {
        schluessel: None,
        abgelehnt: false,
        server_zu_alt: false,
        anmelde_grund: None,
        server_url: None,
        geraet: None,
        token: None,
        benutzer: None,
        anmeldewege: None,
        anmeldung_abbruch: None,
        freigabe_anfrage: None,
        lokale_werte: BTreeMap::new(),
        geheim: BTreeMap::new(),
        geheim_stand: 0,
        zugaenge: BTreeMap::new(),
        zugang_geheim: BTreeMap::new(),
        agenten: Vec::new(),
        soll: Soll::neu(Vec::new()),
        laeufer: BTreeMap::new(),
        ladezustand: BTreeMap::new(),
        ladeanteil: BTreeMap::new(),
        freigabe: BTreeMap::new(),
        fortschritt: Fortschritt::Ruhe,
        anmeldung: BTreeMap::new(),
        einrichtung: BTreeMap::new(),
        einrichtung_laufend: BTreeSet::new(),
        einrichtung_abbruch: BTreeMap::new(),
        verbindungstest: BTreeMap::new(),
        verbindungstest_laufend: BTreeSet::new(),
        verbindungstest_abbruch: BTreeMap::new(),
        aufruf_fristen: BTreeMap::new(),
        tresor_fehler: None,
        profil_hinweis: None,
        am_geraet_aus: BTreeSet::from([id.clone()]),
        angenommen: false,
        protokoll_fuer_agenten: false,
        nutzungsstatistik: true,
        verbindung: Verbindung::NichtEingebunden,
        endpunkt: String::new(),
        update: UpdateLage::Unbekannt,
    };
    let (eintraege, geheim) = export_daten(&stand, false);
    assert!(geheim.is_none());
    let teil = eintraege
        .get("echo")
        .expect("der Eintrag steht in der Datei");
    assert!(teil.am_geraet_aus, "die Wahl gehört in die Sicherung");
    // Aus bleibt aus – auch gegen eine Datei, die „an“ sagt.
    assert!(einstellungen::aus_mischen(true, false));
    assert!(einstellungen::aus_mischen(false, true));
    assert!(!einstellungen::aus_mischen(false, false));
}

/// `https` überall, `http` nur auf Loopback (ADR 0002). Ein Pfad, eine
/// Abfrage und ein Benutzer in der Adresse sind Fehler.
#[test]
fn server_adresse_nur_https_oder_loopback() {
    assert_eq!(
        server_adresse(" https://quiver.example/ ").expect("https"),
        "https://quiver.example"
    );
    assert_eq!(
        server_adresse("http://127.0.0.1:8080").expect("Loopback"),
        "http://127.0.0.1:8080"
    );
    assert_eq!(
        server_adresse("http://localhost:8080").expect("localhost"),
        "http://localhost:8080"
    );
    assert!(server_adresse("http://[::1]:8080").is_ok(), "IPv6-Loopback");
    for falsch in [
        "",
        "http://quiver.example",
        "ftp://quiver.example",
        "https://user:geheim@quiver.example",
        "https://quiver.example/pfad",
        "https://quiver.example?frage=1",
        "https://quiver.example#fragment",
    ] {
        assert!(
            server_adresse(falsch).is_err(),
            "„{falsch}“ muss abgelehnt werden"
        );
    }
}

/// Ein unbekannter Grund wird wie `neu-anmelden` behandelt: vorsichtig.
#[test]
fn grund_text_ist_verstaendlich() {
    assert!(grund_text(Some(AnmeldeGrund::Gesperrt), "technisch").contains("gesperrt"));
    assert!(grund_text(Some(AnmeldeGrund::KeinZugriff), "technisch").contains("Gruppe"));
    assert!(grund_text(Some(AnmeldeGrund::NeuAnmelden), "technisch").contains("erneut"));
    assert_eq!(grund_text(None, "technisch"), "technisch");
}

/// Eine Kennung, die nicht als Präfix taugt, steht in der Sicht mit Grund –
/// der Eintrag startet nicht (Paket 3).
#[test]
fn eine_unbrauchbare_kennung_steht_mit_grund_in_der_sicht() {
    let soll = Soll::neu(vec![
        SollEintrag {
            eintrag: eintrag("quiver"),
            werte: Werte::new(),
            fest: Default::default(),
        },
        SollEintrag {
            eintrag: eintrag("echo"),
            werte: Werte::new(),
            fest: Default::default(),
        },
    ]);
    let werte = BTreeMap::new();
    let geheim = BTreeMap::new();
    let zugaenge = BTreeMap::new();
    let leer = BTreeSet::new();
    let sicht = eintraege_sicht(
        &soll,
        &Lokales {
            werte: &werte,
            geheim_gesetzt: &geheim,
            zugaenge: &zugaenge,
            zugang_geheim: &zugaenge,
            am_geraet_aus: &leer,
            ladezustand: laufend_leer(),
            ladeanteil: laufend_kein_anteil(),
            freigabe: keine_freigabe(),
        },
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    let kaputt = sicht
        .iter()
        .find(|eintrag| eintrag.id == EintragId::neu("quiver"))
        .expect("der Eintrag steht in der Sicht");
    let grund = kaputt.unzulaessig.clone().expect("Grund");
    assert!(grund.contains("reserviert"), "{grund}");
    let gut = sicht
        .iter()
        .find(|eintrag| eintrag.id == EintragId::neu("echo"))
        .expect("echo");
    assert_eq!(gut.unzulaessig, None);
    // Ein unbrauchbarer Eintrag läuft nie – auch nicht, wenn er an wäre.
    let stand = stand_mit(&soll, &leer);
    assert!(!darf_laufen(&stand, &EintragId::neu("quiver")));
    assert!(darf_laufen(&stand, &EintragId::neu("echo")));
}

/// Ein Gerüst für Prüfungen an [`darf_laufen`].
fn stand_mit(soll: &Soll, aus: &BTreeSet<EintragId>) -> Stand {
    Stand {
        schluessel: None,
        abgelehnt: false,
        server_zu_alt: false,
        anmelde_grund: None,
        server_url: None,
        geraet: None,
        token: None,
        benutzer: None,
        anmeldewege: None,
        anmeldung_abbruch: None,
        freigabe_anfrage: None,
        lokale_werte: BTreeMap::new(),
        geheim: BTreeMap::new(),
        geheim_stand: 0,
        zugaenge: BTreeMap::new(),
        zugang_geheim: BTreeMap::new(),
        agenten: Vec::new(),
        soll: soll.clone(),
        laeufer: BTreeMap::new(),
        ladezustand: BTreeMap::new(),
        ladeanteil: BTreeMap::new(),
        freigabe: BTreeMap::new(),
        fortschritt: Fortschritt::Ruhe,
        anmeldung: BTreeMap::new(),
        einrichtung: BTreeMap::new(),
        einrichtung_laufend: BTreeSet::new(),
        einrichtung_abbruch: BTreeMap::new(),
        verbindungstest: BTreeMap::new(),
        verbindungstest_laufend: BTreeSet::new(),
        verbindungstest_abbruch: BTreeMap::new(),
        aufruf_fristen: BTreeMap::new(),
        tresor_fehler: None,
        profil_hinweis: None,
        am_geraet_aus: aus.clone(),
        angenommen: false,
        protokoll_fuer_agenten: false,
        nutzungsstatistik: true,
        verbindung: Verbindung::NichtEingebunden,
        endpunkt: String::new(),
        update: UpdateLage::Unbekannt,
    }
}

/// „Verbunden“ eines Agenten folgt allein aus den offenen Sitzungen
/// (Paket 3): ohne Sitzung ist er es nicht, mit Sitzung schon.
#[test]
fn verbunden_folgt_aus_den_offenen_sitzungen() {
    let soll = Soll::neu(Vec::new());
    let aus = BTreeSet::new();
    let stand = Stand {
        agenten: vec![profil::Agent {
            id: "a1".into(),
            name: "pi".into(),
            zugriff: Default::default(),
            token_hash: "00".into(),
        }],
        ..stand_mit(&soll, &aus)
    };
    let ohne = stand.modell(&BTreeSet::new());
    assert!(!ohne.agenten[0].verbunden, "ohne Sitzung nicht verbunden");
    let mit = stand.modell(&BTreeSet::from(["a1".to_string()]));
    assert!(mit.agenten[0].verbunden, "mit Sitzung verbunden");
}

/// Sitzungen werden abgeräumt: abgelaufene zuerst, sonst die älteste, und
/// höchstens 64 (Paket 3).
#[test]
fn sitzungen_laufen_ab_und_bleiben_bei_64() {
    let jetzt = std::time::Instant::now();
    let mut zeiten: BTreeMap<u64, std::time::Instant> = BTreeMap::new();
    assert_eq!(sitzung_weicht(&zeiten, jetzt), None, "Platz für die erste");

    // Eine abgelaufene Sitzung weicht zuerst – auch wenn noch Platz wäre.
    zeiten.insert(1, jetzt - SITZUNG_FRIST - Duration::from_secs(1));
    zeiten.insert(2, jetzt);
    assert_eq!(sitzung_weicht(&zeiten, jetzt), Some(1));
    zeiten.remove(&1);

    // Volle Liste ohne abgelaufene: die älteste weicht.
    let mut voll: BTreeMap<u64, std::time::Instant> = BTreeMap::new();
    for nummer in 0..SITZUNGEN_MAX as u64 {
        voll.insert(
            nummer,
            jetzt - Duration::from_secs(SITZUNGEN_MAX as u64 + 10 - nummer),
        );
    }
    let weicht = sitzung_weicht(&voll, jetzt).expect("die älteste weicht");
    assert_eq!(weicht, 0, "die älteste ist die erste");
    // Unter der Grenze bleibt alles.
    voll.remove(&0);
    assert_eq!(sitzung_weicht(&voll, jetzt), None);
}

/// Der zusätzliche Soll-Abgleich läuft alle fünf Minuten (± Streuung).
#[test]
fn die_zusaetzliche_nachfrage_hat_streuung() {
    let abstand = abgleich::nachfrage_abstand_fuer_test();
    assert!(
        abstand >= Duration::from_secs(5 * 60),
        "mindestens fünf Minuten: {abstand:?}"
    );
    assert!(
        abstand <= Duration::from_secs(5 * 60 + 30),
        "höchstens fünf Minuten und die Streuung: {abstand:?}"
    );
}

/// Die Auslastung zählt insgesamt und je Eintrag mit (Paket 3): 8 je Eintrag,
/// 32 insgesamt.
#[test]
fn die_auslastung_zaehlt_gesamt_und_je_eintrag() {
    let mut auslastung = Auslastung::default();
    let eins = EintragId::neu("eins");
    let zwei = EintragId::neu("zwei");
    for _ in 0..Auslastung::EINTRAG_MAX {
        assert!(auslastung.belegen(&eins));
    }
    assert!(
        !auslastung.belegen(&eins),
        "der neunte Aufruf desselben Eintrags ist zu viel"
    );
    // Andere Einträge haben ihren eigenen Anteil.
    assert!(auslastung.belegen(&zwei));

    // Insgesamt höchstens 32: mit 8 + 1 sind noch 23 übrig.
    let mut weitere = 0;
    for nummer in 0..30 {
        if auslastung.belegen(&EintragId::neu(format!("eintrag-{nummer}"))) {
            weitere += 1;
        }
    }
    assert_eq!(
        weitere,
        Auslastung::GESAMT_MAX - Auslastung::EINTRAG_MAX - 1,
        "die Gesamtgrenze greift"
    );
    for _ in 0..Auslastung::EINTRAG_MAX {
        auslastung.freigeben(&eins);
    }
    assert!(auslastung.belegen(&eins), "nach dem Freigeben wieder frei");
}

/// Die Größe einer Antwort wird gezählt, ohne die Antwort zusammenzukleben.
#[test]
fn die_antwortgroesse_zaehlt_ohne_kopie() {
    let ergebnis = rmcp::model::CallToolResult::success(vec![
        rmcp::model::ContentBlock::text("hallo"),
        rmcp::model::ContentBlock::text("welt"),
    ]);
    assert_eq!(endpunkt::antwort_groesse(&ergebnis), 9, "5 + 4 Zeichen");
}

/// Ein Tausch darf nie mitten in einem Werkzeugaufruf beginnen (Aufgabe 34).
#[test]
fn ein_laufender_aufruf_haelt_den_tausch_auf() {
    let mut auslastung = Auslastung::default();
    let id = EintragId::neu("echo");
    assert!(auslastung.ist_muessig());
    assert!(auslastung.belegen(&id));
    assert!(!auslastung.ist_muessig());
    auslastung.freigeben(&id);
    assert!(auslastung.ist_muessig());
}

// ------------------------------------------- Werkzeuge (Aufgabe 37)

/// Ein Eintrag mit einem fremden Programm, das hier nicht liegt, steht mit
/// `nicht_installiert` in der Sicht — die Karte sagt das dann einmal und bietet
/// keine Anmeldung an. Ein fester Pfad, den es gibt, ist kein solcher Fall.
#[test]
fn ein_fehlendes_programm_steht_in_der_sicht() {
    let mut fehlt = eintrag("fehlt");
    fehlt.laufzeit = Laufzeit::Stdio {
        befehl: "gibtsnicht-4711".into(),
        argumente: Vec::new(),
        umgebung: Werte::new(),
    };
    let mut fest = eintrag("fest");
    fest.laufzeit = Laufzeit::Stdio {
        befehl: std::env::current_exe()
            .expect("eigenes Programm")
            .to_string_lossy()
            .to_string(),
        argumente: Vec::new(),
        umgebung: Werte::new(),
    };
    // Ein entfernter Eintrag startet nichts: kein Programm, kein Befund.
    let mut entfernt = eintrag("entfernt");
    entfernt.laufzeit = Laufzeit::Remote {
        url: "https://example.org/mcp".into(),
        kopfzeilen: Werte::new(),
    };

    let soll = Soll::neu(vec![
        SollEintrag {
            eintrag: fehlt,
            werte: Werte::new(),
            fest: Default::default(),
        },
        SollEintrag {
            eintrag: fest,
            werte: Werte::new(),
            fest: Default::default(),
        },
        SollEintrag {
            eintrag: entfernt,
            werte: Werte::new(),
            fest: Default::default(),
        },
    ]);
    let werte = BTreeMap::new();
    let geheim = BTreeMap::new();
    let zugaenge = BTreeMap::new();
    let leer = BTreeSet::new();
    let sicht = eintraege_sicht(
        &soll,
        &Lokales {
            werte: &werte,
            geheim_gesetzt: &geheim,
            zugaenge: &zugaenge,
            zugang_geheim: &zugaenge,
            am_geraet_aus: &leer,
            ladezustand: laufend_leer(),
            ladeanteil: laufend_kein_anteil(),
            freigabe: keine_freigabe(),
        },
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    let finde = |id: &str| {
        sicht
            .iter()
            .find(|eintrag| eintrag.id == EintragId::neu(id))
            .expect("der Eintrag steht in der Sicht")
            .clone()
    };
    assert_eq!(
        finde("fehlt").nicht_installiert.as_deref(),
        Some("gibtsnicht-4711"),
        "der Programmname steht im Befund – kein Pfad"
    );
    assert!(!finde("fehlt").nicht_fuer_system);
    assert_eq!(finde("fest").nicht_installiert, None);
    assert_eq!(finde("entfernt").nicht_installiert, None);
    assert!(!finde("entfernt").nicht_fuer_system);
}

/// Ein verteiltes Programm, das der Server für dieses System **nicht** hat,
/// ist kein Fehler: die Karte sagt „Für dieses System gibt es das Tool nicht.“
/// (Aufgabe 37). Hat der Server es, ist die Karte still.
#[test]
fn ein_verteiltes_programm_haengt_am_system() {
    let mut verteilt = eintrag("verteilt");
    verteilt.laufzeit = Laufzeit::Stdio {
        befehl: "quiver-devops".into(),
        argumente: Vec::new(),
        umgebung: Werte::new(),
    };
    let eintrag = SollEintrag {
        eintrag: verteilt,
        werte: Werte::new(),
        fest: Default::default(),
    };
    let ohne = Soll::neu(vec![eintrag.clone()]);
    let mit = ohne.clone().mit_programmen(vec![quiver_domain::Programm {
        name: "quiver-devops".into(),
        version: "1.0.0".into(),
        groesse: 10,
        sha256: "a".repeat(64),
        system: "linux".into(),
        arch: "x64".into(),
    }]);
    let werte: BTreeMap<EintragId, Werte> = BTreeMap::new();
    let geheim: BTreeMap<EintragId, BTreeSet<String>> = BTreeMap::new();
    let zugaenge = BTreeMap::new();
    let leer = BTreeSet::new();
    let sicht = |soll: &Soll| {
        eintraege_sicht(
            soll,
            &Lokales {
                werte: &werte,
                geheim_gesetzt: &geheim,
                zugaenge: &zugaenge,
                zugang_geheim: &zugaenge,
                am_geraet_aus: &leer,
                ladezustand: laufend_leer(),
                ladeanteil: laufend_kein_anteil(),
                freigabe: keine_freigabe(),
            },
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        )
        .remove(0)
    };
    let fehlt = sicht(&ohne);
    assert!(fehlt.nicht_fuer_system, "ohne Programm für dieses System");
    assert_eq!(fehlt.nicht_installiert, None);
    let da = sicht(&mit);
    assert!(!da.nicht_fuer_system);
    assert_eq!(da.nicht_installiert, None);
}

/// Der Kartenzustand „Wird vom Server geladen …“ hat Vorrang vor dem, was der
/// Läufer zuletzt sagte (Aufgabe 37).
#[test]
fn der_ladezustand_steht_vor_dem_laeufer() {
    let mut eintrag = eintrag("echo");
    eintrag.laufzeit = Laufzeit::Stdio {
        befehl: "quiver-devops".into(),
        argumente: Vec::new(),
        umgebung: Werte::new(),
    };
    let soll = Soll::neu(vec![SollEintrag {
        eintrag: eintrag.clone(),
        werte: Werte::new(),
        fest: Default::default(),
    }]);
    let id = eintrag.id.clone();
    let mut laeufer = BTreeMap::new();
    laeufer.insert(
        id.clone(),
        Laeufer {
            generation: 1,
            fingerabdruck: String::new(),
            stand: LaeuferStand {
                zustand: EintragZustand::Laeuft { tools: 1 },
                fehlende: Vec::new(),
                tools: vec![werkzeug("echo")],
            },
            peer: None,
            abbruch: Abbruch::neu(),
        },
    );
    let ladezustand = BTreeMap::from([(id.clone(), EintragZustand::Aktualisiert)]);
    let werte: BTreeMap<EintragId, Werte> = BTreeMap::new();
    let geheim: BTreeMap<EintragId, BTreeSet<String>> = BTreeMap::new();
    let zugaenge = BTreeMap::new();
    let leer = BTreeSet::new();
    let sicht = eintraege_sicht(
        &soll,
        &Lokales {
            werte: &werte,
            geheim_gesetzt: &geheim,
            zugaenge: &zugaenge,
            zugang_geheim: &zugaenge,
            am_geraet_aus: &leer,
            ladezustand: &ladezustand,
            ladeanteil: laufend_kein_anteil(),
            freigabe: keine_freigabe(),
        },
        &laeufer,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    assert_eq!(sicht[0].zustand, EintragZustand::Aktualisiert);
    // Ohne Ladezustand gilt wieder der Läufer.
    let ohne = eintraege_sicht(
        &soll,
        &Lokales {
            werte: &werte,
            geheim_gesetzt: &geheim,
            zugaenge: &zugaenge,
            zugang_geheim: &zugaenge,
            am_geraet_aus: &leer,
            ladezustand: laufend_leer(),
            ladeanteil: laufend_kein_anteil(),
            freigabe: keine_freigabe(),
        },
        &laeufer,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    assert_eq!(ohne[0].zustand, EintragZustand::Laeuft { tools: 1 });
}

/// Aufgabe 36: Was der Server vorgibt, steht in der Sicht – getrennt in fest
/// und Vorschlag, ohne Geheimes.
#[test]
fn sicht_traegt_die_vorgaben_des_servers() {
    let mut eintrag = eintrag("echo");
    eintrag.felder.push(Feld {
        name: "ADRESSE".into(),
        quelle: Quelle::Client,
        pflicht: true,
        ..Feld::default()
    });
    let soll = Soll::neu(vec![SollEintrag {
        eintrag,
        werte: quiver_domain::werte_aus_strings([
            ("PFAD".to_string(), "/vom-server".to_string()),
            (
                "ADRESSE".to_string(),
                "https://post.example.test/mcp".to_string(),
            ),
        ]),
        fest: BTreeSet::from(["ADRESSE".to_string()]),
    }]);
    let sicht = eintraege_sicht(
        &soll,
        &lokales(
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        ),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    let vorgaben = &sicht[0].vorgaben;
    assert_eq!(vorgaben.fest["ADRESSE"], "https://post.example.test/mcp");
    assert_eq!(vorgaben.vorschlag["PFAD"], "/vom-server");
    assert!(!vorgaben.hat("TOKEN"));
}

/// Ältere Profile ohne `vorgaben` bleiben lesbar.
#[test]
fn sicht_ohne_vorgaben_ist_lesbar() {
    let soll = Soll::neu(vec![SollEintrag {
        eintrag: eintrag("echo"),
        werte: Werte::new(),
        fest: Default::default(),
    }]);
    let sicht = eintraege_sicht(
        &soll,
        &lokales(
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        ),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
    );
    let alt = serde_json::to_string(&sicht[0]).expect("JSON");
    let ohne = alt.replace("\"vorgaben\":{}", "");
    let wieder: EintragSicht = serde_json::from_str(&ohne).expect("ohne vorgaben lesbar");
    assert!(wieder.vorgaben.ist_leer());
}

/// Ein Tresor, der beim gesammelten Lesen nach dem Lesen anhält – so lässt
/// sich zwischen „gelesen“ und „übernommen“ etwas am Gerät ändern.
struct HaltenderTresor {
    innen: crate::tresor::SpeicherTresor,
    halten: std::sync::atomic::AtomicBool,
    gelesen: std::sync::Mutex<Option<std::sync::mpsc::Sender<()>>>,
    weiter: std::sync::Mutex<Option<std::sync::mpsc::Receiver<()>>>,
}

impl crate::tresor::Tresor for HaltenderTresor {
    fn lesen(&self, schluessel: &str) -> anyhow::Result<Option<String>> {
        self.innen.lesen(schluessel)
    }
    fn schreiben(&self, schluessel: &str, wert: &str) -> anyhow::Result<()> {
        self.innen.schreiben(schluessel, wert)
    }
    fn loeschen(&self, schluessel: &str) -> anyhow::Result<()> {
        self.innen.loeschen(schluessel)
    }
    fn werte_laden(&self, schluessel: &[String]) -> anyhow::Result<BTreeMap<String, String>> {
        let werte = self.innen.werte_laden(schluessel)?;
        if self.halten.swap(false, std::sync::atomic::Ordering::SeqCst) {
            if let Some(melder) = self.gelesen.lock().unwrap().take() {
                let _ = melder.send(());
            }
            if let Some(warten) = self.weiter.lock().unwrap().take() {
                let _ = warten.recv_timeout(std::time::Duration::from_secs(10));
            }
        }
        Ok(werte)
    }
}

/// Ein Geheimnis, das am Gerät gesetzt wird, während der Abgleich den Tresor
/// liest, geht nicht verloren: der Abgleich übernimmt seinen älteren Stand
/// nicht, sondern liest neu.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn ein_neues_geheimnis_geht_beim_abgleich_nicht_verloren() {
    static ZAEHLER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let nummer = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let ordner = std::env::temp_dir().join(format!(
        "quiver-client-geheim-{}-{nummer}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&ordner);
    let (melder, gelesen) = std::sync::mpsc::channel();
    let (freigeben, weiter) = std::sync::mpsc::channel();
    let tresor = Arc::new(HaltenderTresor {
        innen: crate::tresor::SpeicherTresor::neu(),
        halten: std::sync::atomic::AtomicBool::new(false),
        gelesen: std::sync::Mutex::new(Some(melder)),
        weiter: std::sync::Mutex::new(Some(weiter)),
    });
    let mut konfig = KernKonfig::standard();
    konfig.profil = ordner.join("profil");
    // Programme und Werkzeug-Daten im Testordner: kein echter Profil- oder
    // Datenordner des Geräts wird angefasst.
    konfig.datenorte = crate::werkzeuge::Datenorte::unter(&ordner);
    konfig.mcp_adresse = "127.0.0.1:0".parse().expect("Adresse");
    konfig.tresor = tresor.clone();
    let kern = Kern::starten(konfig).await.expect("Kern startet");

    let id = EintragId::neu("echo");
    let mut e = eintrag("echo");
    e.felder = vec![feld("TOKEN", Quelle::Geheim, true)];
    let soll = Soll::neu(vec![SollEintrag::neu(e)]);

    // Erst jetzt anhalten: der Start des Kerns liest selbst.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    tresor
        .halten
        .store(true, std::sync::atomic::Ordering::SeqCst);
    // Der Abgleich liest (noch ohne TOKEN) und hält an.
    let innen = kern.innen.clone();
    let abgleich = tokio::spawn(async move { innen.geheim_laden(&soll).await });
    tokio::task::spawn_blocking(move || gelesen.recv_timeout(std::time::Duration::from_secs(10)))
        .await
        .expect("Faden")
        .expect("der Abgleich hat gelesen");

    // Jetzt setzt der Benutzer das Geheimnis.
    kern.werte_setzen(
        &id,
        Werte::new(),
        quiver_domain::werte(&[("TOKEN", "neu-4711")]),
    )
    .await
    .expect("gesetzt");

    // Der Abgleich läuft weiter – und darf den neuen Wert nicht verlieren.
    freigeben.send(()).expect("weiter");
    abgleich.await.expect("Abgleich");
    let gesetzt = kern
        .innen
        .stand()
        .geheim
        .get(&id)
        .and_then(|w| w.get("TOKEN").cloned());
    assert_eq!(
        gesetzt.map(|wert| wert.as_str().to_string()).as_deref(),
        Some("neu-4711")
    );
    kern.beenden().await;
    let _ = std::fs::remove_dir_all(&ordner);
}
