// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Tests für den Tausch (Aufgabe 39): im Testordner, mit einer Attrappe als
//! „neue Fassung“. Kein echtes Programm wird ersetzt, kein Netz, kein Profil
//! angefasst.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use flate2::write::GzEncoder;

use super::*;

/// Ein frischer Testordner (Prozessnummer und Zähler: ohne Doppelpunkt).
fn testordner() -> PathBuf {
    static ZAEHLER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let nummer = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let ordner =
        std::env::temp_dir().join(format!("quiver-tausch-{}-{nummer}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ordner);
    std::fs::create_dir_all(&ordner).expect("Ordner");
    ordner
}

/// Ein ZIP mit einer Datei an einem beliebigen Ort (gespeichert).
fn zip_mit(name: &str, inhalt: &[u8]) -> Vec<u8> {
    let mut daten = Vec::new();
    let kopf = daten.len();
    daten.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
    daten.extend_from_slice(&20u16.to_le_bytes());
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten.extend_from_slice(&0u32.to_le_bytes());
    daten.extend_from_slice(&(inhalt.len() as u32).to_le_bytes());
    daten.extend_from_slice(&(inhalt.len() as u32).to_le_bytes());
    daten.extend_from_slice(&(name.len() as u16).to_le_bytes());
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten.extend_from_slice(name.as_bytes());
    daten.extend_from_slice(inhalt);
    let verzeichnis = daten.len();
    let mut mitte = Vec::new();
    mitte.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
    mitte.extend_from_slice(&20u16.to_le_bytes());
    mitte.extend_from_slice(&20u16.to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u32.to_le_bytes());
    mitte.extend_from_slice(&(inhalt.len() as u32).to_le_bytes());
    mitte.extend_from_slice(&(inhalt.len() as u32).to_le_bytes());
    mitte.extend_from_slice(&(name.len() as u16).to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u16.to_le_bytes());
    mitte.extend_from_slice(&0u32.to_le_bytes());
    mitte.extend_from_slice(&(kopf as u32).to_le_bytes());
    mitte.extend_from_slice(name.as_bytes());
    daten.extend_from_slice(&mitte);
    daten.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten.extend_from_slice(&1u16.to_le_bytes());
    daten.extend_from_slice(&1u16.to_le_bytes());
    daten.extend_from_slice(&(mitte.len() as u32).to_le_bytes());
    daten.extend_from_slice(&(verzeichnis as u32).to_le_bytes());
    daten.extend_from_slice(&0u16.to_le_bytes());
    daten
}

/// Ein tar.gz mit einer Datei.
fn tar_gz_mit(name: &str, inhalt: &[u8]) -> Vec<u8> {
    let mut archiv = Vec::new();
    let mut kopf = [0u8; 512];
    kopf[..name.len()].copy_from_slice(name.as_bytes());
    let groesse = format!("{:07o}\0", inhalt.len());
    kopf[124..124 + groesse.len()].copy_from_slice(groesse.as_bytes());
    kopf[156] = b'0';
    kopf[257..262].copy_from_slice(b"ustar");
    archiv.extend_from_slice(&kopf);
    archiv.extend_from_slice(inhalt);
    archiv.extend(std::iter::repeat_n(0u8, (512 - inhalt.len() % 512) % 512));
    archiv.extend(std::iter::repeat_n(0u8, 1024));
    let mut bauer = GzEncoder::new(Vec::new(), flate2::Compression::default());
    bauer.write_all(&archiv).expect("tar");
    bauer.finish().expect("gzip")
}

/// Der Selbsttest der Attrappe: sie besteht ihn, wenn die Datei „gut“ heißt.
fn selbsttest_gut(pfad: &Path) -> bool {
    std::fs::read(pfad).is_ok_and(|inhalt| inhalt.starts_with(b"gut"))
}

#[test]
fn ein_zip_wird_getauscht_und_die_alte_fassung_bleibt_liegen() {
    let ordner = testordner();
    let programm = ordner.join(programmname());
    std::fs::write(&programm, b"alt").expect("alte Fassung");
    let paket = ordner.join("quiver.zip");
    std::fs::write(
        &paket,
        zip_mit(&format!("quiver-0.5.0/{}", programmname()), b"gut-neu"),
    )
    .expect("Paket");

    let ergebnis = tauschen(
        Installationsart::Zip,
        &programm,
        &paket,
        &ordner.join("arbeit"),
        selbsttest_gut,
    )
    .expect("getauscht");
    let Ergebnis::Getauscht {
        programm: ziel,
        sicherung,
        ..
    } = ergebnis
    else {
        panic!("erwartet: getauscht");
    };
    assert_eq!(ziel, programm);
    assert_eq!(std::fs::read(&programm).expect("neu"), b"gut-neu");
    assert_eq!(std::fs::read(&sicherung).expect("Sicherung"), b"alt");
    assert_eq!(sicherung, sicherung_pfad(&programm));
    let _ = std::fs::remove_dir_all(&ordner);
}

#[test]
fn ein_tar_gz_wird_getauscht() {
    let ordner = testordner();
    let programm = ordner.join(programmname());
    std::fs::write(&programm, b"alt").expect("alte Fassung");
    let paket = ordner.join("quiver.tar.gz");
    std::fs::write(
        &paket,
        tar_gz_mit(&format!("quiver-0.5.0/bin/{}", programmname()), b"gut-neu"),
    )
    .expect("Paket");
    let ergebnis = tauschen(
        Installationsart::TarGz,
        &programm,
        &paket,
        &ordner.join("arbeit"),
        selbsttest_gut,
    )
    .expect("getauscht");
    assert!(matches!(ergebnis, Ergebnis::Getauscht { .. }));
    assert_eq!(std::fs::read(&programm).expect("neu"), b"gut-neu");
    let _ = std::fs::remove_dir_all(&ordner);
}

#[test]
fn ein_appimage_wird_ersetzt() {
    let ordner = testordner();
    let programm = ordner.join("quiver.AppImage");
    std::fs::write(&programm, b"alt").expect("alte Fassung");
    let paket = ordner.join("quiver-0.5.0.AppImage");
    std::fs::write(&paket, b"gut-neu").expect("Paket");
    let ergebnis = tauschen(
        Installationsart::AppImage,
        &programm,
        &paket,
        &ordner.join("arbeit"),
        selbsttest_gut,
    )
    .expect("getauscht");
    assert!(matches!(ergebnis, Ergebnis::Getauscht { .. }));
    assert_eq!(std::fs::read(&programm).expect("neu"), b"gut-neu");
    assert_eq!(
        std::fs::read(sicherung_pfad(&programm)).expect("Sicherung"),
        b"alt"
    );
    let _ = std::fs::remove_dir_all(&ordner);
}

#[test]
fn ein_gescheiterter_selbsttest_tauscht_nichts() {
    let ordner = testordner();
    let programm = ordner.join(programmname());
    std::fs::write(&programm, b"alt").expect("alte Fassung");
    let paket = ordner.join("quiver.zip");
    std::fs::write(&paket, zip_mit(programmname(), b"kaputt")).expect("Paket");
    let fehler = tauschen(
        Installationsart::Zip,
        &programm,
        &paket,
        &ordner.join("arbeit"),
        selbsttest_gut,
    )
    .expect_err("der Selbsttest scheitert");
    assert!(format!("{fehler:#}").contains("Selbsttest"), "{fehler:#}");
    // Alles ist, wie es war: keine Sicherung, kein neues Programm.
    assert_eq!(std::fs::read(&programm).expect("alt"), b"alt");
    assert!(!sicherung_pfad(&programm).exists());
    let _ = std::fs::remove_dir_all(&ordner);
}

#[test]
fn ein_deb_oder_rpm_wird_nicht_getauscht() {
    let ordner = testordner();
    for art in [
        Installationsart::Deb,
        Installationsart::Rpm,
        Installationsart::Unbekannt,
    ] {
        let fehler = tauschen(
            art,
            &ordner.join("quiver"),
            &ordner.join("paket"),
            &ordner.join("arbeit"),
            selbsttest_gut,
        )
        .expect_err("nicht tauschbar");
        assert!(format!("{fehler:#}").contains("nicht selbst"), "{fehler:#}");
    }
    let _ = std::fs::remove_dir_all(&ordner);
}

#[test]
fn ein_msi_wird_dem_installationsprogramm_gegeben() {
    let ordner = testordner();
    let programm = ordner.join(programmname());
    let paket = ordner.join("quiver.msi");
    std::fs::write(&paket, b"msi").expect("Paket");
    let ergebnis = tauschen(
        Installationsart::Msi,
        &programm,
        &paket,
        &ordner.join("arbeit"),
        |_| panic!("ein MSI hat keinen Selbsttest"),
    )
    .expect("MSI");
    assert_eq!(
        ergebnis,
        Ergebnis::Installer {
            programm,
            paket: paket.clone()
        }
    );
    let _ = std::fs::remove_dir_all(&ordner);
}

/// Nur auf macOS: das `.app` aus einem `.dmg` – mit `hdiutil` und `ditto`,
/// also mit einem wirklich gebauten Datenträger (kein Netz, kein Profil).
#[cfg(target_os = "macos")]
#[test]
fn ein_app_buendel_wird_getauscht() {
    let ordner = testordner();
    // Ein Bündel bauen und als .dmg verpacken.
    let quelle = ordner.join("quelle");
    let app = quelle.join("quiver.app/Contents/MacOS");
    std::fs::create_dir_all(&app).expect("Bündel");
    std::fs::write(app.join("quiver"), b"gut-neu").expect("Programm");
    let dmg = ordner.join("quiver-0.5.0-macos-arm64.dmg");
    let status = std::process::Command::new("hdiutil")
        .arg("create")
        .arg("-quiet")
        .arg("-volname")
        .arg("quiver")
        .arg("-srcfolder")
        .arg(quelle.join("quiver.app"))
        .arg(&dmg)
        .status()
        .expect("hdiutil");
    assert!(status.success(), "das Test-DMG ließ sich nicht bauen");

    // Das laufende Bündel.
    let ziel = ordner.join("quiver.app");
    let ziel_app = ziel.join("Contents/MacOS");
    std::fs::create_dir_all(&ziel_app).expect("Ziel");
    std::fs::write(ziel_app.join("quiver"), b"alt").expect("alte Fassung");

    let ergebnis = tauschen(
        Installationsart::AppBundle,
        &ziel,
        &dmg,
        &ordner.join("arbeit"),
        selbsttest_gut,
    )
    .expect("getauscht");
    let Ergebnis::Getauscht {
        programm,
        sicherung,
        ..
    } = ergebnis
    else {
        panic!("erwartet: getauscht");
    };
    assert_eq!(programm, ziel);
    assert_eq!(
        std::fs::read(ziel_app.join("quiver")).expect("neu"),
        b"gut-neu"
    );
    assert_eq!(
        std::fs::read(sicherung.join("Contents/MacOS/quiver")).expect("Sicherung"),
        b"alt"
    );
    let _ = std::fs::remove_dir_all(&ordner);
}

#[test]
fn die_marke_zaehlt_und_gibt_die_alte_fassung_zurueck() {
    let ordner = testordner();
    let profil = ordner.join("profil");
    let programm = ordner.join(programmname());
    std::fs::write(&programm, b"neu").expect("neu");
    let sicherung = sicherung_pfad(&programm);
    std::fs::write(&sicherung, b"alt").expect("alt");
    marke_schreiben(&profil, &programm, &sicherung).expect("Marke");

    // Der erste Start: die neue Fassung läuft weiter, die Marke bleibt.
    assert_eq!(rueckfall(&profil, &programm), None);
    assert!(profil.join(MARKE).exists());
    assert_eq!(std::fs::read(&programm).expect("neu"), b"neu");

    // Der zweite Start ohne Beweis: die alte Fassung kommt zurück.
    assert_eq!(rueckfall(&profil, &programm), Some(programm.clone()));
    assert_eq!(std::fs::read(&programm).expect("alt"), b"alt");
    assert!(!profil.join(MARKE).exists(), "die Marke ist verbraucht");

    // Nach einem Beweis bleibt nichts liegen.
    std::fs::write(&programm, b"neu").expect("neu");
    std::fs::write(&sicherung, b"alt").expect("alt");
    marke_schreiben(&profil, &programm, &sicherung).expect("Marke");
    bestaetigen(&profil, &programm);
    assert!(!profil.join(MARKE).exists());
    assert!(!sicherung.exists(), "die Sicherung ist weg");
    let _ = std::fs::remove_dir_all(&ordner);
}

/// Eine Marke, die woandershin zeigt, wird nicht angefasst: kein Löschen,
/// kein Überschreiben, kein Start. Liegen bleibt sie auch nicht.
#[test]
fn eine_marke_mit_fremden_pfaden_wird_verworfen() {
    let ordner = testordner();
    let profil = ordner.join("profil");
    let eigen = ordner.join("eigen").join(programmname());
    std::fs::create_dir_all(eigen.parent().expect("Ordner")).expect("Ordner");
    std::fs::write(&eigen, b"eigen").expect("eigen");

    // Ein Opfer, das ein Angreifer (oder eine alte Installation) im Profil
    // nennt, und eine „Sicherung“ daneben.
    let opfer = ordner.join("opfer.txt");
    std::fs::write(&opfer, b"unangetastet").expect("Opfer");
    let boese = ordner.join("boese");
    std::fs::write(&boese, b"boese").expect("boese");
    let marke = Marke {
        ziel: opfer.clone(),
        sicherung: boese.clone(),
        versuche: 1,
    };
    std::fs::create_dir_all(&profil).expect("Profil");
    std::fs::write(
        profil.join(MARKE),
        serde_json::to_vec(&marke).expect("JSON"),
    )
    .expect("Marke");

    assert_eq!(rueckfall(&profil, &eigen), None);
    assert_eq!(std::fs::read(&opfer).expect("Opfer"), b"unangetastet");
    assert!(boese.exists(), "die angebliche Sicherung bleibt liegen");
    assert!(!profil.join(MARKE).exists(), "die Marke ist weg");

    // Auch die Bestätigung löscht keine fremde Datei.
    std::fs::write(
        profil.join(MARKE),
        serde_json::to_vec(&marke).expect("JSON"),
    )
    .expect("Marke");
    bestaetigen(&profil, &eigen);
    assert!(boese.exists(), "die fremde Datei bleibt liegen");
    assert_eq!(std::fs::read(&opfer).expect("Opfer"), b"unangetastet");
    let _ = std::fs::remove_dir_all(&ordner);
}

#[test]
fn ein_fremder_neustart_wird_verworfen() {
    let ordner = testordner();
    let profil = ordner.join("profil");
    let eigen = ordner.join(programmname());
    let fremd = ordner.join("woanders").join("quiver");
    neustart_vormerken(&profil, &fremd).expect("Neustart");
    assert_eq!(neustart_uebernehmen(&profil, &eigen), None);
    assert_eq!(
        neustart_uebernehmen(&profil, &eigen),
        None,
        "die Bitte ist verworfen und weg"
    );
    let _ = std::fs::remove_dir_all(&ordner);
}

#[test]
fn ein_eigener_neustart_wird_einmal_uebernommen() {
    let ordner = testordner();
    let profil = ordner.join("profil");
    let programm = ordner.join(programmname());
    neustart_vormerken(&profil, &programm).expect("Neustart");
    assert_eq!(
        neustart_uebernehmen(&profil, &programm),
        Some(programm.clone())
    );
    assert_eq!(neustart_uebernehmen(&profil, &programm), None, "nur einmal");
    let _ = std::fs::remove_dir_all(&ordner);
}

/// Die Marke der eigenen Installation ist die eigene: Ziel = Programm,
/// Sicherung = `<Programm>.alt`.
#[test]
fn die_eigene_marke_passt_zu_dieser_installation() {
    let ordner = testordner();
    let programm = ordner.join(programmname());
    let passend = Marke {
        ziel: programm.clone(),
        sicherung: sicherung_pfad(&programm),
        versuche: 0,
    };
    assert!(pfade_passen(&passend, &programm));
    // Eine andere Sicherung ist nicht die eigene.
    let andere = Marke {
        sicherung: ordner.join("beliebig"),
        ..passend.clone()
    };
    assert!(!pfade_passen(&andere, &programm));
    let woanders = Marke {
        ziel: ordner.join("woanders"),
        ..passend
    };
    assert!(!pfade_passen(&woanders, &programm));
    let _ = std::fs::remove_dir_all(&ordner);
}

#[test]
fn die_sicherung_liegt_neben_dem_programm() {
    assert_eq!(
        sicherung_pfad(Path::new("/a/b/quiver")),
        PathBuf::from("/a/b/quiver.old")
    );
    assert_eq!(
        sicherung_pfad(Path::new("/a/b/quiver.exe")),
        PathBuf::from("/a/b/quiver.exe.old")
    );
}

/// Aufgabe 44: Ein Bündel, das dem Benutzer gehört, in einem Ordner ohne
/// Schreibrecht (`/Applications` unter der Geräteverwaltung): getauscht wird
/// `Contents`, die Marke nennt es, der Rückfall holt es zurück und nennt zum
/// Starten das Bündel.
#[cfg(unix)]
#[test]
fn ein_buendel_ohne_schreibrecht_daneben_tauscht_seinen_inhalt() {
    use std::os::unix::fs::PermissionsExt;
    let ordner = testordner();
    let programme = ordner.join("Applications");
    let buendel = programme.join("quiver.app");
    std::fs::create_dir_all(buendel.join("Contents/MacOS")).expect("alt");
    std::fs::write(buendel.join("Contents/MacOS/quiver"), b"alt").expect("alt");
    let neu = ordner.join("arbeit/quiver.app");
    std::fs::create_dir_all(neu.join("Contents/MacOS")).expect("neu");
    std::fs::write(neu.join("Contents/MacOS/quiver"), b"neu").expect("neu");
    let profil = ordner.join("profil");
    std::fs::create_dir_all(&profil).expect("Profil");

    std::fs::set_permissions(&programme, std::fs::Permissions::from_mode(0o555)).expect("Rechte");
    // Als root greift die Sperre nicht; dann sagt der Test nichts aus.
    if std::fs::write(programme.join("probe"), b"").is_ok() {
        std::fs::set_permissions(&programme, std::fs::Permissions::from_mode(0o755))
            .expect("Rechte");
        let _ = std::fs::remove_dir_all(&ordner);
        return;
    }

    let ergebnis = anwenden(
        Installationsart::AppBundle,
        &buendel,
        &ordner.join("paket.dmg"),
        Some(neu),
    )
    .expect("getauscht");
    let Ergebnis::Getauscht {
        programm,
        ziel,
        sicherung,
    } = ergebnis
    else {
        panic!("erwartet: getauscht");
    };
    assert_eq!(programm, buendel, "neu gestartet wird das Bündel");
    assert_eq!(ziel, buendel.join("Contents"));
    assert_eq!(sicherung, buendel.join("Contents.old"));
    assert_eq!(
        std::fs::read(buendel.join("Contents/MacOS/quiver")).expect("neu"),
        b"neu"
    );

    // Die neue Fassung kommt nicht hoch: zweiter Start holt die alte zurück.
    marke_schreiben(&profil, &ziel, &sicherung).expect("Marke");
    assert_eq!(rueckfall(&profil, &buendel), None, "erster Start zählt");
    assert_eq!(rueckfall(&profil, &buendel), Some(buendel.clone()));
    assert_eq!(
        std::fs::read(buendel.join("Contents/MacOS/quiver")).expect("alt"),
        b"alt"
    );
    assert!(!buendel.join("Contents.old").exists());

    std::fs::set_permissions(&programme, std::fs::Permissions::from_mode(0o755)).expect("Rechte");
    let _ = std::fs::remove_dir_all(&ordner);
}

// ------------------------------------- Tausch mit Administratorrechten

const SUMME: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

#[test]
fn das_mac_skript_prueft_die_summe_und_haelt_pfade_in_hochkommas() {
    let skript = mac_skript(
        Path::new("/Applications/it's quiver.app"),
        Path::new("/tmp/x y/quiver.dmg"),
        SUMME,
    );
    assert!(
        skript.contains(SUMME),
        "die Prüfsumme wird als root geprüft"
    );
    assert!(skript.contains("shasum -a 256 -c"));
    // Das Hochkomma im Namen kann das Skript nicht aufbrechen.
    assert!(
        skript.contains(r"'/Applications/it'\''s quiver.app'"),
        "{skript}"
    );
    assert!(skript.contains("quiver.app.old"), "die alte Fassung bleibt");
}

#[test]
fn applescript_text_maskiert_anfuehrungszeichen_und_rueckstriche() {
    assert_eq!(applescript_text(r#"a"b\c"#), r#""a\"b\\c""#);
}

#[test]
fn das_windows_skript_prueft_die_datei_und_tauscht_sie() {
    let skript = windows_skript(
        Path::new(r"C:\Program Files\quiver\it's.exe"),
        Path::new(r"C:\Temp\paket.zip"),
        SUMME,
    );
    assert!(skript.contains("Get-FileHash"));
    assert!(
        skript.contains("Expand-Archive"),
        "es wird als Administrator entpackt"
    );
    assert!(skript.contains("paket.zip"));
    assert!(skript.contains(SUMME));
    assert!(
        skript.contains("it''s.exe"),
        "Hochkomma wird verdoppelt: {skript}"
    );
    assert!(skript.contains(".exe.old"));
}

#[test]
fn windows_kodiert_ist_base64_von_utf16le() {
    // „A“ ist in UTF-16LE `41 00` – Base64 „QQA=“.
    assert_eq!(windows_kodiert("A"), "QQA=");
}

#[test]
fn mit_rechten_lehnt_unlesbare_summe_und_fremde_arten_ab() {
    let weg = Path::new("/nichts");
    assert!(mit_rechten_einspielen(Installationsart::Deb, weg, weg, "kaputt").is_err());
    assert!(mit_rechten_einspielen(Installationsart::TarGz, weg, weg, SUMME).is_err());
    // Mit gültiger Summe und einer echten Art würde der Dialog des Systems
    // aufgehen (unter Windows UAC) – das gehört nicht in einen Test.
}

#[test]
fn das_linux_skript_prueft_die_summe_als_root_an_einer_kopie() {
    assert!(LINUX_SKRIPT.contains("mktemp -d"));
    assert!(LINUX_SKRIPT.contains("sha256sum -c"));
    // Pfad, Art und Summe kommen nur als Argumente.
    assert!(LINUX_SKRIPT.contains(r#"quelle="$3""#));
}
