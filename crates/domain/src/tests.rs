use super::*;

/// `["k".to_string(), "v".to_string()]` als Wertkarte – die Kurzform, die es
/// vor dem Wertetyp gab.
trait InWerte {
    fn in_werte(self) -> Werte;
}

impl<const N: usize> InWerte for [(String, String); N] {
    fn in_werte(self) -> Werte {
        self.into_iter()
            .map(|(name, wert)| (name, Wert::Text(wert)))
            .collect()
    }
}

fn feld(name: &str, quelle: Quelle) -> Feld {
    Feld {
        name: name.into(),
        beschreibung: String::new(),
        quelle,
        pflicht: true,
        standard: None,
        link: None,
        ..Default::default()
    }
}

fn eintrag(id: &str) -> Eintrag {
    Eintrag {
        id: EintragId::neu(id),
        version: "1.0.0".into(),
        titel: id.into(),
        beschreibung: String::new(),
        herkunft: Herkunft::Eigen,
        laufzeit: Laufzeit::Stdio {
            befehl: "${pfad}/tool".into(),
            argumente: vec!["--tenant".into(), "${tenant}".into()],
            umgebung: [("TOKEN".to_string(), "${token}".to_string())].in_werte(),
        },
        felder: vec![
            feld("tenant", Quelle::Server),
            feld("pfad", Quelle::Client),
            feld("token", Quelle::Geheim),
        ],
        aktiv: true,
        anmeldung: None,
        einrichtung: None,
        mehrfach: None,
        verbindungstest: Vec::new(),
    }
}

fn satz(id: &str, prio: i32, werte: &[(&str, &str)]) -> Satz {
    Satz {
        id: SatzId::neu(id),
        titel: id.into(),
        prioritaet: prio,
        eintraege: vec![SatzEintrag {
            eintrag: EintragId::neu("mail"),
            werte: werte
                .iter()
                .map(|(k, v)| (k.to_string(), Wert::Text(v.to_string())))
                .collect(),
            fest: Default::default(),
        }],
    }
}

fn welt(saetze: Vec<Satz>) -> (Geraet, Vec<Gruppe>, Vec<Satz>, Vec<Eintrag>) {
    let gruppe = Gruppe {
        id: GruppeId::neu("team"),
        titel: "Team".into(),
        saetze: saetze.iter().map(|s| s.id.clone()).collect(),
        entra: Vec::new(),
        rolle: None,
    };
    let geraet = Geraet {
        id: GeraetId::neu("g1"),
        name: "Laptop".into(),
        gruppen: vec![gruppe.id.clone()],
        gesperrt: false,
    };
    (geraet, vec![gruppe], saetze, vec![eintrag("mail")])
}

#[test]
fn soll_nimmt_nur_server_felder() {
    let (g, gr, s, e) = welt(vec![satz("a", 0, &[("tenant", "x"), ("token", "leck")])]);
    let soll = soll_berechnen(&g, &gr, &s, &e).unwrap();
    assert_eq!(soll.eintraege.len(), 1);
    assert_eq!(soll.eintraege[0].werte.get("tenant").unwrap(), "x");
    assert!(
        !soll.eintraege[0].werte.contains_key("token"),
        "Geheimes nie vom Server"
    );
}

#[test]
fn hoehere_prioritaet_gewinnt() {
    let (g, gr, s, e) = welt(vec![
        satz("a", 1, &[("tenant", "x")]),
        satz("b", 5, &[("tenant", "y")]),
    ]);
    let soll = soll_berechnen(&g, &gr, &s, &e).unwrap();
    assert_eq!(soll.eintraege[0].werte["tenant"], "y");
}

#[test]
fn gleichstand_mit_verschiedenen_werten_ist_fehler() {
    let (g, gr, s, e) = welt(vec![
        satz("a", 1, &[("tenant", "x")]),
        satz("b", 1, &[("tenant", "y")]),
    ]);
    assert!(matches!(
        soll_berechnen(&g, &gr, &s, &e),
        Err(SollFehler::Widerspruch { .. })
    ));
}

#[test]
fn gesperrtes_geraet_bekommt_nichts() {
    let (mut g, gr, s, e) = welt(vec![satz("a", 0, &[("tenant", "x")])]);
    g.gesperrt = true;
    assert!(soll_berechnen(&g, &gr, &s, &e)
        .unwrap()
        .eintraege
        .is_empty());
}

#[test]
fn fremde_gruppe_bekommt_nichts() {
    let (mut g, gr, s, e) = welt(vec![satz("a", 0, &[])]);
    g.gruppen.clear();
    assert!(soll_berechnen(&g, &gr, &s, &e)
        .unwrap()
        .eintraege
        .is_empty());
}

#[test]
fn unbekannter_eintrag_ist_fehler() {
    let (g, gr, s, _) = welt(vec![satz("a", 0, &[])]);
    assert!(matches!(
        soll_berechnen(&g, &gr, &s, &[]),
        Err(SollFehler::UnbekannterEintrag { .. })
    ));
}

#[test]
fn konfig_meldet_fehlende_felder() {
    let (g, gr, s, e) = welt(vec![satz("a", 0, &[("tenant", "x")])]);
    let soll = soll_berechnen(&g, &gr, &s, &e).unwrap();
    let fehlt =
        konfig_zusammensetzen(&soll.eintraege[0], &Werte::new(), &Werte::new()).unwrap_err();
    let namen: Vec<_> = fehlt.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(namen, ["pfad", "token"]);
}

#[test]
fn konfig_ersetzt_platzhalter() {
    let (g, gr, s, e) = welt(vec![satz("a", 0, &[("tenant", "x")])]);
    let soll = soll_berechnen(&g, &gr, &s, &e).unwrap();
    let lokal = [("pfad".to_string(), "/opt".to_string())].in_werte();
    let geheim = [("token".to_string(), "t0p".to_string())].in_werte();
    let lz = konfig_zusammensetzen(&soll.eintraege[0], &lokal, &geheim).unwrap();
    assert_eq!(
        lz,
        Laufzeit::Stdio {
            befehl: "/opt/tool".into(),
            argumente: vec!["--tenant".into(), "x".into()],
            umgebung: [("TOKEN".to_string(), "t0p".to_string())].in_werte(),
        }
    );
}

#[test]
fn ersetzen_laesst_unbekanntes_stehen() {
    let w = [("a".to_string(), "1".to_string())].in_werte();
    assert_eq!(ersetzen("${a}-${b}-${", &w), "1-${b}-${");
}

#[test]
fn abgleich_reihenfolge() {
    let (g, gr, s, e) = welt(vec![satz("a", 0, &[("tenant", "x")])]);
    let soll = soll_berechnen(&g, &gr, &s, &e).unwrap();
    let mail = EintragId::neu("mail");
    let alt = EintragId::neu("alt");

    assert_eq!(
        abgleichen(&soll, &BTreeMap::new()),
        [Aktion::Starten(mail.clone())]
    );
    let fa = soll.eintraege[0].fingerabdruck();
    let ist: BTreeMap<_, _> = [(mail.clone(), fa), (alt.clone(), "x".into())].into();
    assert_eq!(abgleichen(&soll, &ist), [Aktion::Stoppen(alt.clone())]);
    let ist: BTreeMap<_, _> = [(mail.clone(), "veraltet".into())].into();
    assert_eq!(abgleichen(&soll, &ist), [Aktion::Neustarten(mail)]);
}

/// Kommt ein Programm dazu, ändert es sich oder fällt es weg, startet der
/// Eintrag neu – auch wenn seine Konfiguration gleich bleibt.
#[test]
fn ein_anderes_programm_ist_ein_neustart() {
    let (g, gr, s, e) = welt(vec![satz("a", 0, &[("tenant", "x")])]);
    let mut soll = soll_berechnen(&g, &gr, &s, &e).unwrap();
    soll.eintraege[0].eintrag.laufzeit = Laufzeit::Stdio {
        befehl: "quiver-mail".into(),
        argumente: Vec::new(),
        umgebung: Werte::new(),
    };
    let id = soll.eintraege[0].eintrag.id.clone();
    let mit = |sha: &str| {
        soll.clone().mit_programmen(vec![Programm {
            name: "quiver-mail".into(),
            version: "1".into(),
            groesse: 1,
            sha256: sha.repeat(64),
            system: "linux".into(),
            arch: "x64".into(),
        }])
    };
    let laeuft =
        |soll: &Soll| BTreeMap::from([(id.clone(), soll.fingerabdruck(&soll.eintraege[0]))]);
    let neu = [Aktion::Neustarten(id.clone())];
    assert_eq!(abgleichen(&mit("a"), &laeuft(&soll)), neu, "kommt dazu");
    assert_eq!(
        abgleichen(&mit("b"), &laeuft(&mit("a"))),
        neu,
        "ändert sich"
    );
    assert_eq!(abgleichen(&soll, &laeuft(&mit("a"))), neu, "fällt weg");
    assert_eq!(abgleichen(&mit("a"), &laeuft(&mit("a"))), []);
}

#[test]
fn revision_ist_stabil_und_aendert_sich() {
    let (g, gr, s, e) = welt(vec![satz("a", 0, &[("tenant", "x")])]);
    let r1 = soll_berechnen(&g, &gr, &s, &e).unwrap().revision;
    let r2 = soll_berechnen(&g, &gr, &s, &e).unwrap().revision;
    assert_eq!(r1, r2);
    let (g, gr, s, e) = welt(vec![satz("a", 0, &[("tenant", "y")])]);
    assert_ne!(r1, soll_berechnen(&g, &gr, &s, &e).unwrap().revision);
}

#[test]
fn tool_namen_rundlauf() {
    let id = EintragId::neu("microsoft-mail");
    let n = tool_name(&id, "send_mail");
    assert_eq!(n, "microsoft-mail__send_mail");
    // Die Umkehrung ist keine Zerlegung mehr (Paket 3): der Client ordnet
    // über eine Tabelle zu und trennt nur das eigene Präfix ab.
    assert_eq!(n.strip_prefix("microsoft-mail__"), Some("send_mail"));
}

#[test]
fn laufzeit_json_form() {
    let lz: Laufzeit = serde_json::from_str(r#"{"art":"remote","url":"https://x/mcp"}"#).unwrap();
    assert_eq!(
        lz,
        Laufzeit::Remote {
            url: "https://x/mcp".into(),
            kopfzeilen: Werte::new()
        }
    );
}

#[test]
fn abgeschalteter_eintrag_laeuft_nirgends() {
    let (g, gr, s, mut e) = welt(vec![satz("a", 0, &[("tenant", "x")])]);
    e[0].aktiv = false;
    assert!(soll_berechnen(&g, &gr, &s, &e)
        .unwrap()
        .eintraege
        .is_empty());
}

#[test]
fn aktiv_fehlt_in_alten_daten_gilt_als_an() {
    let json = r#"{"id":"x","version":"1","titel":"X","herkunft":"eigen","laufzeit":{"art":"remote","url":"u"}}"#;
    let e: Eintrag = serde_json::from_str(json).unwrap();
    assert!(e.aktiv);
}

#[test]
fn link_wird_aus_feldern_gebaut() {
    let link = FeldLink {
        text: "Token in Outline erstellen".into(),
        url: "${url}/settings/api-and-access".into(),
    };
    let leer = Werte::new();
    assert_eq!(link_aufloesen(&link, &leer), None, "ohne URL kein Knopf");
    let w: Werte = [("url".to_string(), " https://wiki.example.de/ ".to_string())].in_werte();
    assert_eq!(
        link_aufloesen(&link, &w).as_deref(),
        Some("https://wiki.example.de/settings/api-and-access")
    );
    let boese: Werte = [("url".to_string(), "javascript:alert(1)".to_string())].in_werte();
    assert_eq!(link_aufloesen(&link, &boese), None, "nur http(s)");
}

#[test]
fn zugangsnamen() {
    assert!(zugangsname_gueltig("web-01"));
    assert!(!zugangsname_gueltig(""));
    assert!(!zugangsname_gueltig("Web 01"));
    // SAP-Systeme heißen groß: erlaubt, und gleich zur kleinen Schreibweise.
    assert!(zugangsname_gueltig("BL4_900"));
    assert!(zugangsname_gleich("BL4_900", "bl4_900"));
    assert!(!zugangsname_gleich("bl4_900", "bl4_901"));
    assert!(!zugangsname_gueltig("wäb"));
    assert!(!zugangsname_gueltig(&"a".repeat(41)));
}

/// **Tool-Vertrag**: die Zugänge stehen in `QUIVER_ZUGAENGE` als
/// `[{"name": …, "werte": {…}}]` mit Zeichenketten. Daran hängen die Werkzeuge
/// in quiver-tools; der Abzug ist fest.
#[test]
fn zugaenge_json_form_ist_tool_vertrag() {
    let z = vec![Zugang {
        name: "web-01".into(),
        werte: [("host".to_string(), "10.0.0.1".to_string())].in_werte(),
    }];
    assert_eq!(
        serde_json::to_string(&z).unwrap(),
        r#"[{"name":"web-01","werte":{"host":"10.0.0.1"}}]"#
    );

    // Auch ein Wahrheitswert geht als Zeichenkette hinaus – ein Werkzeug liest
    // `BTreeMap<String, String>`.
    let mit_schalter = vec![Zugang {
        name: "web-02".into(),
        werte: [("schreiben".to_string(), "true".to_string())].in_werte(),
    }];
    assert_eq!(
        serde_json::to_string(&mit_schalter).unwrap(),
        r#"[{"name":"web-02","werte":{"schreiben":"true"}}]"#
    );
    // Und die alte Schreibweise `values` wird weiter gelesen.
    let gelesen: Vec<Zugang> =
        serde_json::from_str(r#"[{"name":"web-01","values":{"host":"10.0.0.1"}}]"#).unwrap();
    assert_eq!(gelesen[0].name, "web-01");
}

#[test]
fn feldart_und_titel_gehen_durch_json() {
    let mut schalter = feld("pruefen", Quelle::Client);
    schalter.art = FeldArt::Schalter;
    schalter.titel = Some("Zertifikat prüfen".into());
    let json = serde_json::to_string(&schalter).unwrap();
    assert_eq!(serde_json::from_str::<Feld>(&json).unwrap(), schalter);

    let auswahl = Feld {
        name: "farbe".into(),
        art: FeldArt::Auswahl {
            optionen: vec![FeldOption {
                wert: "rot".into(),
                anzeige: "Rot".into(),
            }],
        },
        ..Default::default()
    };
    let json = serde_json::to_string(&auswahl).unwrap();
    assert!(json.contains(r#""choice""#), "{json}");
    assert_eq!(serde_json::from_str::<Feld>(&json).unwrap(), auswahl);
}

#[test]
fn altes_feld_ohne_art_und_titel_ist_text() {
    let json = r#"{"name":"pfad","description":"Ordner","source":"client","required":true}"#;
    let feld: Feld = serde_json::from_str(json).unwrap();
    assert_eq!(feld.art, FeldArt::Text);
    assert_eq!(feld.titel, None);
}

/// Kennungen werden Teil jedes Werkzeugnamens (`<kennung>__<werkzeug>`) und
/// müssen deshalb eng bleiben (Paket 3).
#[test]
fn kennungen_sind_eng_und_reserviert() {
    for gut in ["echo", "microsoft-mail", "a", "m365", &"a".repeat(40)] {
        assert!(kennung_gueltig(gut), "{gut}");
        assert_eq!(kennung_fehler(gut), None, "{gut}");
    }
    for schlecht in [
        "",
        "Echo",
        "mit leerzeichen",
        "mit__trenner",
        "quiver",
        "unter_strich",
        &"a".repeat(41),
        "größer",
    ] {
        assert!(!kennung_gueltig(schlecht), "{schlecht}");
        assert!(kennung_fehler(schlecht).is_some(), "{schlecht}");
    }
    // Die Begründungen sind für das Fenster gedacht.
    assert!(kennung_fehler("quiver")
        .unwrap_or_default()
        .contains("reserviert"));
    assert!(kennung_fehler("mit__trenner")
        .unwrap_or_default()
        .contains("__"));
}

/// Aufgabe 37: Nur die eigenen Programme werden verteilt – fremde Läufer
/// (`npx`, `uvx`, `docker`) und Pfade laufen auf dem Gerät wie bisher.
#[test]
fn nur_eigene_namen_werden_verteilt() {
    for verteilt in ["quiver-devops", "quiver-m365", "quiver-ssh_x"] {
        assert!(ist_verteilt(verteilt), "{verteilt}");
    }
    for fremd in [
        "npx",
        "uvx",
        "docker",
        "quiver.devops",
        "/usr/lib/mcp-quiver/tools/quiver-devops",
        "C:\\Programme\\quiver-devops.exe",
        "quiver-",
        "",
    ] {
        assert!(!ist_verteilt(fremd), "{fremd}");
    }
}

/// Aufgabe 37: Der **Name** eines verteilten Programms kommt aus dem Befehl –
/// als bloßer Name oder als Dateiname eines Pfades, ohne `.exe`. So bekommt
/// auch ein Altbestand mit festem Pfad sein Programm, und Server und Client
/// urteilen gleich.
#[test]
fn der_programmname_kommt_aus_dem_befehl() {
    for (befehl, name) in [
        ("quiver-devops", "quiver-devops"),
        ("  quiver-devops  ", "quiver-devops"),
        ("quiver-devops.exe", "quiver-devops"),
        ("/pfad/auf/anderem/rechner/quiver-devops", "quiver-devops"),
        ("/usr/lib/mcp-quiver/tools/quiver-m365", "quiver-m365"),
        (r"C:\Programme\mcp-quiver\quiver-m365.exe", "quiver-m365"),
        ("relativ/quiver-ssh", "quiver-ssh"),
    ] {
        assert_eq!(
            verteiltes_programm(befehl).as_deref(),
            Some(name),
            "{befehl}"
        );
    }
    // Fremde Programme bleiben fremd – auch als Pfad.
    for fremd in [
        "npx",
        "uvx",
        "docker",
        "/opt/eigenes-programm",
        "/pfad/zu/quiver-tools/npx",
        "quiver-",
        "",
        "   ",
        // Ein Name mit Leerzeichen am Rand ist **kein** Programmname (er wird
        // Teil eines Ordners). Im Befehl eines Eintrags sind Leerzeichen
        // dagegen harmlos und werden abgeschnitten.
    ] {
        assert_eq!(verteiltes_programm(fremd), None, "{fremd}");
    }
    for mit_rand in ["quiver-devops ", " quiver-devops"] {
        assert!(!ist_verteilt(mit_rand), "{mit_rand}");
    }
}

/// Aufgabe 37: Ein Programm gehört in die Revision. Ändert sich seine
/// Prüfsumme, ist das eine neue Revision – sonst fragte kein Client nach.
#[test]
fn programme_aendern_die_revision() {
    let geraet = Geraet {
        id: GeraetId::neu("d1"),
        name: "Rechner".into(),
        gruppen: vec![GruppeId::neu("team")],
        gesperrt: false,
    };
    let e = eintrag("echo");
    let gruppen = vec![Gruppe {
        id: GruppeId::neu("team"),
        titel: "Team".into(),
        saetze: vec![SatzId::neu("basis")],
        entra: Vec::new(),
        rolle: None,
    }];
    let saetze = vec![Satz {
        id: SatzId::neu("basis"),
        titel: "Basis".into(),
        prioritaet: 0,
        eintraege: vec![SatzEintrag {
            eintrag: e.id.clone(),
            werte: [("tenant".to_string(), "acme".to_string())].in_werte(),
            fest: Default::default(),
        }],
    }];
    let soll = soll_berechnen(&geraet, &gruppen, &saetze, &[e]).expect("Soll");
    let programm = |sha: &str| Programm {
        name: "quiver-devops".into(),
        version: "1.0.0".into(),
        groesse: 10,
        sha256: sha.into(),
        system: "linux".into(),
        arch: "x64".into(),
    };
    let ohne = soll.clone().mit_programmen(Vec::new());
    let mit = soll.clone().mit_programmen(vec![programm("aa")]);
    let anders = soll.clone().mit_programmen(vec![programm("bb")]);
    assert_ne!(soll.revision, mit.revision);
    assert_ne!(mit.revision, anders.revision);
    assert_eq!(ohne.programme.len(), 0);
    assert!(mit.programm("quiver-devops").is_some());
    assert!(mit.programm("quiver-gibtsnicht").is_none());
    // Ein Soll ohne Programme ist lesbar (älterer Server).
    let alt: Soll = serde_json::from_str(r#"{"revision":"r","eintraege":[]}"#).unwrap();
    assert!(alt.programme.is_empty());
}

/// Aufgabe 37: System und Architektur kommen geprüft aus der Abfrage – kein
/// Wert aus dem Netz wird je ein Ordnername.
#[test]
fn system_und_architektur_sind_eng() {
    let dieses = System::dieses();
    assert!(!dieses.system.is_empty());
    assert!(!dieses.arch.is_empty());
    assert_eq!(
        System::aus_teilen(" Linux ", "X64"),
        Some(System {
            system: "linux".into(),
            arch: "x64".into()
        })
    );
    assert_eq!(
        System::aus_teilen("macos", "arm64").map(|s| s.arch),
        Some("arm64".into())
    );
    for schlecht in [
        ("linux", "x86"),
        ("../../etc", "x64"),
        ("linux/../..", "x64"),
        ("", ""),
        ("windows", "amd64"),
    ] {
        assert_eq!(System::aus_teilen(schlecht.0, schlecht.1), None);
    }
}

// ---------------------------------------------------------------- Aufgabe 36

fn werte(paare: &[(&str, &str)]) -> Werte {
    paare
        .iter()
        .map(|(k, v)| (k.to_string(), Wert::Text(v.to_string())))
        .collect()
}

fn satz_vorbelegt(id: &str, prio: i32, paare: &[(&str, &str)], fest: &[&str]) -> Satz {
    Satz {
        id: SatzId::neu(id),
        titel: id.into(),
        prioritaet: prio,
        eintraege: vec![SatzEintrag {
            eintrag: EintragId::neu("mail"),
            werte: werte(paare),
            fest: fest.iter().map(|name| name.to_string()).collect(),
        }],
    }
}

/// Ein Vorschlag füllt ein Feld mit Quelle „Gerät“, das am Gerät leer ist.
#[test]
fn vorschlag_fuellt_ein_leeres_geraetefeld() {
    let (g, gr, s, e) = welt(vec![satz_vorbelegt(
        "a",
        0,
        &[("tenant", "x"), ("pfad", "/opt")],
        &[],
    )]);
    let soll = soll_berechnen(&g, &gr, &s, &e).unwrap();
    assert_eq!(
        soll.eintraege[0].vorgabe("pfad"),
        Some((Vorgabe::Vorschlag, "/opt"))
    );
    let geheim = werte(&[("token", "t0p")]);
    let lz = konfig_zusammensetzen(&soll.eintraege[0], &Werte::new(), &geheim).unwrap();
    match lz {
        Laufzeit::Stdio { befehl, .. } => assert_eq!(befehl, "/opt/tool"),
        _ => panic!("Stdio erwartet"),
    }
}

/// Reihenfolge (Aufgabe 36): fest vom Server → Gerät → Vorschlag → Standard.
#[test]
fn geraet_schlaegt_vorschlag_und_fest_schlaegt_geraet() {
    let (g, gr, s, e) = welt(vec![satz_vorbelegt(
        "a",
        0,
        &[("tenant", "x"), ("pfad", "/opt")],
        &[],
    )]);
    let soll = soll_berechnen(&g, &gr, &s, &e).unwrap();
    let geheim = werte(&[("token", "t0p")]);
    let lokal = werte(&[("pfad", "/usr/local")]);
    let befehl = |soll: &SollEintrag| match konfig_zusammensetzen(soll, &lokal, &geheim).unwrap() {
        Laufzeit::Stdio { befehl, .. } => befehl,
        _ => panic!("Stdio erwartet"),
    };
    assert_eq!(
        befehl(&soll.eintraege[0]),
        "/usr/local/tool",
        "Gerät gewinnt"
    );

    let (g, gr, s, e) = welt(vec![satz_vorbelegt(
        "a",
        0,
        &[("tenant", "x"), ("pfad", "/opt")],
        &["pfad"],
    )]);
    let fest = soll_berechnen(&g, &gr, &s, &e).unwrap();
    assert_eq!(
        fest.eintraege[0].vorgabe("pfad"),
        Some((Vorgabe::Fest, "/opt"))
    );
    assert_eq!(befehl(&fest.eintraege[0]), "/opt/tool", "fest gewinnt");
}

/// Ein vorbelegtes Pflichtfeld gilt als gesetzt: der Dialog fragt es nicht ab.
#[test]
fn vorbelegtes_pflichtfeld_fehlt_nicht() {
    let (g, gr, s, e) = welt(vec![satz_vorbelegt(
        "a",
        0,
        &[("tenant", "x"), ("pfad", "/opt")],
        &[],
    )]);
    let soll = soll_berechnen(&g, &gr, &s, &e).unwrap();
    let fehlt =
        konfig_zusammensetzen(&soll.eintraege[0], &Werte::new(), &Werte::new()).unwrap_err();
    let namen: Vec<_> = fehlt.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(namen, ["token"], "nur das Geheimnis fehlt");
}

/// Geheimes kommt nie vom Server (Aufgabe 36), auch wenn es in alten Daten steht.
#[test]
fn geheimes_wird_nie_vorbelegt() {
    let (g, gr, s, e) = welt(vec![satz_vorbelegt(
        "a",
        0,
        &[("tenant", "x"), ("token", "leck")],
        &["token"],
    )]);
    let soll = soll_berechnen(&g, &gr, &s, &e).unwrap();
    assert!(!soll.eintraege[0].werte.contains_key("token"));
    assert!(soll.eintraege[0].fest.is_empty());
    let lokal = werte(&[("pfad", "/opt")]);
    let lz =
        konfig_zusammensetzen(&soll.eintraege[0], &lokal, &werte(&[("token", "t0p")])).unwrap();
    match lz {
        Laufzeit::Stdio { umgebung, .. } => assert_eq!(umgebung["TOKEN"], "t0p"),
        _ => panic!("Stdio erwartet"),
    }
}

/// Eine Änderung der Vorgabe ist ein neuer Fingerabdruck – der Client startet
/// neu, ohne dass sich jemand anmeldet.
#[test]
fn geaenderte_vorgabe_aendert_den_fingerabdruck() {
    let (g, gr, s, e) = welt(vec![satz_vorbelegt(
        "a",
        0,
        &[("tenant", "x"), ("pfad", "/opt")],
        &[],
    )]);
    let alt = soll_berechnen(&g, &gr, &s, &e).unwrap();
    let (g, gr, s, e) = welt(vec![satz_vorbelegt(
        "a",
        0,
        &[("tenant", "x"), ("pfad", "/opt")],
        &["pfad"],
    )]);
    let neu = soll_berechnen(&g, &gr, &s, &e).unwrap();
    assert_ne!(alt.revision, neu.revision);
    assert_ne!(
        alt.eintraege[0].fingerabdruck(),
        neu.eintraege[0].fingerabdruck()
    );
    assert_eq!(
        abgleichen(
            &neu,
            &BTreeMap::from([(EintragId::neu("mail"), alt.eintraege[0].fingerabdruck())])
        ),
        [Aktion::Neustarten(EintragId::neu("mail"))]
    );
}

/// Die Vorgaben getrennt nach Art – so zeigt sie das Fenster.
#[test]
fn vorgaben_trennen_fest_und_vorschlag() {
    let (g, gr, s, e) = welt(vec![satz_vorbelegt(
        "a",
        0,
        &[("tenant", "x"), ("pfad", "/opt")],
        &["pfad"],
    )]);
    let soll = soll_berechnen(&g, &gr, &s, &e).unwrap();
    let vorgaben = soll.eintraege[0].vorgaben();
    assert_eq!(vorgaben.fest["pfad"], "/opt");
    assert_eq!(vorgaben.vorschlag["tenant"], "x");
    assert!(!vorgaben.hat("token"));
}

fn eintrag_mit_schalter() -> Eintrag {
    let mut e = eintrag("mail");
    e.felder = vec![
        feld("schreiben", Quelle::Client),
        feld("pfad", Quelle::Client),
        feld("token", Quelle::Geheim),
    ];
    e.felder[0].art = FeldArt::Schalter;
    e
}

fn satz_eintrag(werte: &[(&str, &str)], fest: &[&str]) -> SatzEintrag {
    SatzEintrag {
        eintrag: EintragId::neu("mail"),
        werte: self::werte(werte),
        fest: fest.iter().map(|name| name.to_string()).collect(),
    }
}

/// Der Server lehnt Geheimes, feste Schalter auf „an“ und „fest“ ohne Wert ab.
#[test]
fn vorgaben_werden_geprueft() {
    let e = eintrag_mit_schalter();
    assert_eq!(
        vorgaben_pruefen(&e, &satz_eintrag(&[("pfad", "/opt")], &["pfad"])),
        Ok(())
    );
    assert_eq!(
        vorgaben_pruefen(&e, &satz_eintrag(&[("schreiben", "aus")], &["schreiben"])),
        Ok(())
    );
    let geheimnis = vorgaben_pruefen(&e, &satz_eintrag(&[("token", "t0p")], &[])).unwrap_err();
    assert!(geheimnis.contains("geheim"), "{geheimnis}");
    let freigabe =
        vorgaben_pruefen(&e, &satz_eintrag(&[("schreiben", "an")], &["schreiben"])).unwrap_err();
    assert!(freigabe.contains("nur auf „aus“"), "{freigabe}");
    let ohne_wert = vorgaben_pruefen(&e, &satz_eintrag(&[], &["pfad"])).unwrap_err();
    assert!(ohne_wert.contains("keinen Wert"), "{ohne_wert}");
    // Auch als Vorschlag nicht: wer das Feld nie anfasst, hätte sonst still
    // freigegeben. Freigeben tut nur der User.
    assert!(vorgaben_pruefen(&e, &satz_eintrag(&[("schreiben", "an")], &[])).is_err());
    // Ein Schalter, dessen Standard „an“ ist (etwa „Zertifikat prüfen“), lässt
    // sich nicht auf „aus“ vorbelegen – das schwächte die Sicherheit.
    let mut pruefen = eintrag_mit_schalter();
    pruefen.felder[0].standard = Some(Wert::Text("an".into()));
    assert!(vorgaben_pruefen(&pruefen, &satz_eintrag(&[("schreiben", "aus")], &[])).is_err());
    assert_eq!(
        vorgaben_pruefen(
            &pruefen,
            &satz_eintrag(&[("schreiben", "an")], &["schreiben"])
        ),
        Ok(())
    );
    // Unbekannte Felder (ältere Daten) stören nicht.
    assert_eq!(
        vorgaben_pruefen(&e, &satz_eintrag(&[("gibtsnicht", "x")], &["gibtsnicht"])),
        Ok(())
    );
}

/// Ältere Daten ohne `fest` gelten als Vorschlag; ältere Clients lesen ein
/// Soll mit Vorgaben unverändert.
#[test]
fn alte_daten_ohne_fest_sind_vorschlaege() {
    let satz: Satz = serde_json::from_str(
        r#"{"id":"a","titel":"A","eintraege":[{"eintrag":"mail","werte":{"pfad":"/opt"}}]}"#,
    )
    .unwrap();
    assert!(satz.eintraege[0].fest.is_empty());

    let soll: Soll = serde_json::from_str(
        r#"{"revision":"r","eintraege":[{"eintrag":{"id":"mail","version":"1","titel":"M",
            "herkunft":"eigen","laufzeit":{"art":"stdio","befehl":"echo"}},
            "werte":{"pfad":"/opt"}}]}"#,
    )
    .unwrap();
    assert_eq!(
        soll.eintraege[0].vorgabe("pfad"),
        Some((Vorgabe::Vorschlag, "/opt"))
    );
    // Ein Soll ohne Vorgaben bleibt lesbar.
    let schlicht: SollEintrag = serde_json::from_str(
        r#"{"eintrag":{"id":"mail","version":"1","titel":"M","herkunft":"eigen",
            "laufzeit":{"art":"stdio","befehl":"echo"}},"werte":{}}"#,
    )
    .unwrap();
    assert!(schlicht.vorgaben().fest.is_empty());
}

// --------------------------------------------------------- Werkzeug-Fassung

/// Der Vertrag „Schlüssel vom Client“ gilt ab genau `0.4.0` – nicht für
/// `0.3.9`, nicht für eine Vorabfassung und nicht für Unsinn.
#[test]
fn die_werkzeug_fassung_wird_zahl_fuer_zahl_verglichen() {
    for (version, erwartet) in [
        ("0.4.0", true),
        ("0.4", true),
        ("0.4.1", true),
        ("0.5.0", true),
        ("1.0.0", true),
        ("0.3.9", false),
        ("0.3", false),
        ("0.0.1", false),
        // Eine Vorabfassung ist kleiner als ihre Fassung.
        ("0.4.0-beta.1", false),
        ("0.4.0-rc.1", false),
        // Verglichen wird Zahl für Zahl, nicht als Text.
        ("0.10.0", true),
        ("0.4.10", true),
        // Was keine Fassung ist, gilt als zu alt.
        ("", false),
        ("neu", false),
        ("0.4.x", false),
        ("0.4.0.1", false),
        ("-1.0.0", false),
    ] {
        assert_eq!(fassung_mindestens(version, "0.4.0"), erwartet, "{version}");
    }
    // Der Bau-Zusatz zählt nicht.
    assert!(fassung_mindestens("0.4.0+45", "0.4.0"));
    // Auch eine andere Untergrenze funktioniert.
    assert!(fassung_mindestens("2.0.0", "1.2.3"));
    assert!(!fassung_mindestens("1.2.2", "1.2.3"));
}

/// Jede Feldart hat einen kleingeschriebenen englischen Namen und liest ihren
/// alten Namen. 0.8.0 hat `Url` großgeschrieben und damit `"url"` abgelehnt.
#[test]
fn feldarten_haben_kleingeschriebene_namen_und_lesen_alte() {
    let faelle = [
        (FeldArt::Text, "text", &["text"][..]),
        (FeldArt::Passwort, "password", &["passwort"][..]),
        (FeldArt::Zahl, "number", &["zahl"][..]),
        (FeldArt::Schalter, "switch", &["schalter"][..]),
        (FeldArt::Url, "url", &["Url"][..]),
        (FeldArt::Ordner, "folder", &["ordner"][..]),
    ];
    for (art, neu, alte) in faelle {
        assert_eq!(serde_json::to_value(&art).unwrap(), serde_json::json!(neu));
        for name in std::iter::once(&neu).chain(alte) {
            let gelesen: FeldArt = serde_json::from_value(serde_json::json!(name)).unwrap();
            assert_eq!(gelesen, art, "{name}");
        }
    }
    let auswahl = FeldArt::Auswahl {
        optionen: vec![FeldOption {
            wert: "a".into(),
            anzeige: "A".into(),
        }],
    };
    assert_eq!(
        serde_json::to_value(&auswahl).unwrap(),
        serde_json::json!({"choice": {"options": [{"value": "a", "label": "A"}]}})
    );
}

/// Aufgabe 42: `connectionTest` ist der Befehl „Verbindung testen“. Er geht
/// als `connectionTest` in die Datei, wird als `verbindungstest` auch gelesen
/// und fehlt ganz, wenn es ihn nicht gibt (ältere Server, ältere Tools).
#[test]
fn verbindungstest_geht_hin_und_zurueck_und_fehlt_wenn_leer() {
    let mut mit = eintrag("outline");
    mit.verbindungstest = vec!["testen".into()];
    let json = serde_json::to_value(&mit).unwrap();
    assert_eq!(json["connectionTest"], serde_json::json!(["testen"]));
    let gelesen: Eintrag = serde_json::from_value(json).unwrap();
    assert_eq!(gelesen, mit);

    // Der deutsche Name ist ein Alias, kein zweiter Vertrag.
    let json = serde_json::json!({
        "id": "outline",
        "version": "1.0.0",
        "title": "Outline",
        "origin": "own",
        "runtime": {
            "kind": "stdio",
            "command": "quiver-outline",
            "arguments": [],
            "environment": {}
        },
        "verbindungstest": ["testen"],
    });
    let gelesen: Eintrag = serde_json::from_value(json).unwrap();
    assert_eq!(gelesen.verbindungstest, vec!["testen".to_string()]);

    // Ohne den Befehl steht das Feld nicht in der Datei – so bleiben ältere
    // Antworten byte-gleich, und ältere Clients sehen nichts Neues.
    let ohne = serde_json::to_value(eintrag("outline")).unwrap();
    assert!(ohne.get("connectionTest").is_none());
    let gelesen: Eintrag = serde_json::from_value(ohne).unwrap();
    assert!(gelesen.verbindungstest.is_empty(), "fehlt = kein Knopf");

    // Eine leere Liste ist dasselbe wie „fehlt“.
    let mut leer = eintrag("outline");
    leer.verbindungstest = Vec::new();
    assert!(serde_json::to_value(&leer)
        .unwrap()
        .get("connectionTest")
        .is_none());
}

/// Ein Eintrag **mit** `connectionTest` ist für einen älteren Client lesbar:
/// `Eintrag` lehnt unbekannte Felder nicht ab (kein `deny_unknown_fields`),
/// weder in der Domäne noch in den Typen, die ihn umschließen (Soll, Satz).
/// Der Test hält das fest, damit es nicht unbemerkt verloren geht.
#[test]
fn ein_eintrag_mit_fremden_feldern_bleibt_lesbar() {
    let json = serde_json::json!({
        "id": "outline",
        "version": "1.0.0",
        "title": "Outline",
        "origin": "own",
        "runtime": {
            "kind": "stdio",
            "command": "quiver-outline",
            "arguments": [],
            "environment": {}
        },
        // Ein Feld, das dieser Stand nicht kennt: es wird übergangen.
        "somethingNewer": {"x": 1},
    });
    let gelesen: Eintrag = serde_json::from_value(json).expect("unbekannte Felder sind erlaubt");
    assert_eq!(gelesen.id.als_str(), "outline");

    // Dasselbe für die umschließenden Typen: SollEintrag und Soll.
    let mut soll = SollEintrag::neu(eintrag("outline"));
    soll.eintrag.verbindungstest = vec!["testen".into()];
    let mut wert = serde_json::to_value(&soll).unwrap();
    wert["unknownField"] = serde_json::json!(true);
    let wieder: SollEintrag = serde_json::from_value(wert.clone()).expect("SollEintrag liest");
    assert_eq!(wieder, soll);
    let soll_neu = Soll::neu(vec![soll.clone()]);
    let mut wert = serde_json::to_value(&soll_neu).unwrap();
    wert["unknownField"] = serde_json::json!(true);
    let wieder: Soll = serde_json::from_value(wert).expect("Soll liest");
    assert_eq!(wieder, soll_neu);
}

/// Fehlt dem Server ein Programm, das ein zugewiesener Eintrag startet (Deploy
/// halb durch, Tools-Ordner leer), bleibt die bisherige Fassung – samt
/// Fingerabdruck, also ohne Neustart. Fällt der Eintrag weg, geht auch das
/// Programm. Die Revision bleibt die des Servers.
#[test]
fn fehlendes_programm_eines_zugewiesenen_eintrags_bleibt() {
    let (g, gr, s, e) = welt(vec![satz("a", 0, &[("tenant", "x")])]);
    let mut ohne = soll_berechnen(&g, &gr, &s, &e).unwrap();
    ohne.eintraege[0].eintrag.laufzeit = Laufzeit::Stdio {
        befehl: "quiver-mail".into(),
        argumente: Vec::new(),
        umgebung: Werte::new(),
    };
    let programm = Programm {
        name: "quiver-mail".into(),
        version: "1".into(),
        groesse: 1,
        sha256: "a".repeat(64),
        system: "windows".into(),
        arch: "x64".into(),
    };
    let bisher = ohne.clone().mit_programmen(vec![programm.clone()]);

    let mut neu = ohne.clone();
    let revision = neu.revision.clone();
    assert_eq!(neu.fehlende_programme_behalten(&bisher), ["quiver-mail"]);
    assert_eq!(neu.programm("quiver-mail"), Some(&programm));
    assert_eq!(neu.revision, revision, "Revision bleibt die des Servers");
    let id = neu.eintraege[0].eintrag.id.clone();
    let laeuft = BTreeMap::from([(id, bisher.fingerabdruck(&bisher.eintraege[0]))]);
    assert_eq!(abgleichen(&neu, &laeuft), [], "kein Neustart, kein Stopp");

    // Liefert der Server das Programm, gilt seine Fassung.
    let mut geliefert = ohne.clone().mit_programmen(vec![Programm {
        sha256: "b".repeat(64),
        ..programm.clone()
    }]);
    assert!(geliefert.fehlende_programme_behalten(&bisher).is_empty());
    assert_eq!(
        geliefert.programm("quiver-mail").unwrap().sha256,
        "b".repeat(64)
    );

    // Ohne Eintrag gibt es nichts zu behalten.
    let mut leer = Soll::neu(Vec::new());
    assert!(leer.fehlende_programme_behalten(&bisher).is_empty());
    assert!(leer.programme.is_empty());
}
