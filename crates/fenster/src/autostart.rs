// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Autostart beim Anmelden — immer mit `--background`, also Tray statt Fenster.
//!
//! Drei Systeme, drei Ablagen (der Zustand wird **aus dem System gelesen**,
//! nicht nur gemerkt):
//!
//! * macOS: LaunchAgent `~/Library/LaunchAgents/<kennung>.plist`, `RunAtLoad`
//! * Windows: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, Wert `mcp-quiver`
//! * Linux: `~/.config/autostart/<kennung>.desktop`
//!
//! Unter Windows gehört ein zweiter Wert dazu: `…\Explorer\StartupApproved\Run`
//! (REG_BINARY, 12 Bytes, erstes Byte gerade = „an“). Dort merkt sich Windows,
//! ob der Benutzer — oder die Seite „Autostart“ im Task-Manager — den Eintrag
//! abgeschaltet hat. Ein Eintrag unter `Run` allein sagt also nichts: er kann
//! abgeschaltet sein und startet dann nicht. [`aktiv`] liest beides, und
//! [`setzen`] schaltet beim Einschalten nur **unseren** Wert dort wieder an
//! ([`freigabe_bytes`], [`freigegeben`]).
//!
//! `QUIVER_AUTOSTART_DIR` verlegt das Ziel in eine Datei (Tests, andere Sitzungen),
//! auf allen Systemen. Die Inhalte entstehen in reinen Funktionen
//! ([`plist_inhalt`], [`desktop_inhalt`], [`windows_befehl`]), damit sie sich ohne
//! System prüfen lassen.
//!
//! Beim Start **prüft** der Client den vorhandenen Eintrag ([`nachziehen`]): zeigt
//! er auf ein anderes Programm, auf ein Programm, das es nicht mehr gibt, oder
//! auf ein altes bzw. fehlendes Argument, wird er neu geschrieben — mit
//! [`programm`] und [`ARGUMENT`]. Nur nachziehen, **nie** von selbst einschalten:
//! ohne Eintrag bleibt es bei „kein Autostart". Ein Entwickler-Build aus einem
//! Cargo-Zielordner zieht nie nach, ein Wegwerf-Pfad (App-Translocation,
//! AppImage-Einbindung) ebenso wenig.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Kennung: Name der plist- und der .desktop-Datei.
pub const KENNUNG: &str = "io.github.patimweb-labs.quiver";

/// Das Argument, mit dem quiver ohne Fenster startet.
///
/// Der alte Name `--hintergrund` wird weiter gelesen
/// ([`crate::logik::argumente`]): LaunchAgents und `.desktop`-Dateien aus 0.11
/// zeigen darauf und starten unverändert. Einträge ganz **ohne** Argument
/// starten wie bisher mit Fenster.
pub const ARGUMENT: &str = "--background";

/// Umgebungsvariable, die das Zielverzeichnis verlegt (Tests).
pub const UMGEBUNG: &str = "QUIVER_AUTOSTART_DIR";

/// Dateiname der Autostart-Datei auf dieser Plattform.
pub fn dateiname() -> &'static str {
    if cfg!(target_os = "macos") {
        "io.github.patimweb-labs.quiver.plist"
    } else {
        "io.github.patimweb-labs.quiver.desktop"
    }
}

/// Zielverzeichnis der Autostart-Datei. `None` auf Windows (dort steht der
/// Eintrag in der Registry) und wenn es kein Zuhause gibt.
pub fn verzeichnis() -> Option<PathBuf> {
    verzeichnis_aus(cfg!(target_os = "macos"), |name| std::env::var_os(name))
}

/// Wie [`verzeichnis`], aber mit nachschlagbarer Umgebung (Test).
pub fn verzeichnis_aus(macos: bool, lesen: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    if let Some(pfad) = lesen(UMGEBUNG).filter(|pfad| !pfad.is_empty()) {
        return Some(PathBuf::from(pfad));
    }
    let vorhanden = |name: &str| lesen(name).filter(|wert| !wert.is_empty());
    if macos {
        return Some(PathBuf::from(vorhanden("HOME")?).join("Library/LaunchAgents"));
    }
    if let Some(konfig) = vorhanden("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(konfig).join("autostart"));
    }
    Some(PathBuf::from(vorhanden("HOME")?).join(".config/autostart"))
}

/// Pfad der Autostart-Datei (macOS, Linux).
pub fn datei() -> Option<PathBuf> {
    Some(verzeichnis()?.join(dateiname()))
}

/// Das laufende Programm — der Pfad, der im Autostart-Eintrag steht.
///
/// Ein AppImage läuft aus einer Einbindung unter `/tmp/.mount_…`; dieser Pfad
/// verschwindet mit dem nächsten Start. Dort gilt `$APPIMAGE`, die Datei, die
/// der Benutzer angeklickt hat. Sonst ist es `current_exe()` mit aufgelösten
/// Symlinks: im Eintrag steht der Pfad, der auch morgen noch existiert.
pub fn programm() -> PathBuf {
    if let Some(pfad) = std::env::var_os("APPIMAGE").filter(|wert| !wert.is_empty()) {
        return PathBuf::from(pfad);
    }
    let eigen = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("quiver"));
    aufloesen(eigen)
}

/// Symlinks auflösen, wo das unschädlich ist. Unter Windows brächte
/// `canonicalize` den Präfix `\\?\` in den Run-Wert und damit in die
/// Befehlszeile — dort bleibt der Pfad, wie er ist.
#[cfg(target_os = "windows")]
fn aufloesen(pfad: PathBuf) -> PathBuf {
    pfad
}

#[cfg(not(target_os = "windows"))]
fn aufloesen(pfad: PathBuf) -> PathBuf {
    std::fs::canonicalize(&pfad).unwrap_or(pfad)
}

/// Wo der Cargo-Zielordner liegt, wenn er verlegt ist (`CARGO_TARGET_DIR`).
pub fn zielordner() -> Option<PathBuf> {
    zielordner_aus(|name| std::env::var_os(name))
}

/// Wie [`zielordner`], aber mit nachschlagbarer Umgebung (Test).
pub fn zielordner_aus(lesen: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let wert = lesen("CARGO_TARGET_DIR")?;
    let pfad = wert.to_string_lossy().trim().to_string();
    (!pfad.is_empty()).then(|| PathBuf::from(pfad))
}

/// Das Format eines Autostart-Eintrags. Dieselbe Reihenfolge wie die drei
/// Ablagen, damit sich alle drei ohne ihr System prüfen lassen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// launchd-Eigenschaftenliste (macOS).
    Plist,
    /// `.desktop`-Datei (Linux).
    Desktop,
    /// Registry-Wert unter `…\CurrentVersion\Run` (Windows).
    Windows,
}

/// Ein gelesener Autostart-Eintrag: Programm und die Argumente dahinter.
///
/// Gelesen wird gezielt, nicht mit einem vollen plist-Parser: gebraucht werden
/// allein `ProgramArguments` bzw. `Exec` — und die auch nur zum Vergleichen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Eintrag {
    /// Das Programm aus dem Eintrag. `None`: kein Programm lesbar.
    pub programm: Option<PathBuf>,
    /// Die Argumente **hinter** dem Programm.
    pub argumente: Vec<String>,
}

impl Eintrag {
    /// Liest Programm und Argumente aus dem Inhalt eines Eintrags.
    pub fn lesen(inhalt: &str, format: Format) -> Self {
        let teile = match format {
            Format::Plist => programmargumente(inhalt),
            Format::Desktop => exec_zeile(inhalt),
            Format::Windows => windows_teile(inhalt),
        };
        let mut teile = teile.into_iter();
        let programm = teile
            .next()
            .filter(|wert| !wert.is_empty())
            .map(PathBuf::from);
        Self {
            programm,
            argumente: teile.collect(),
        }
    }
}

/// Was mit einem vorhandenen Eintrag zu geschehen hat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Befund {
    /// Kein Eintrag — nichts tun. Autostart schaltet niemand von selbst ein.
    Nichts,
    /// Eintrag zeigt auf dieses Programm mit [`ARGUMENT`] — nichts tun.
    Passt,
    /// Eintrag neu schreiben, mit diesem Programm und [`ARGUMENT`].
    Nachziehen(PathBuf),
}

/// Die reine Entscheidung: Inhalt des Eintrags plus laufendes Programm.
///
/// `zielordner` ist der verlegte Cargo-Zielordner (`CARGO_TARGET_DIR`), damit
/// auch ein Entwickler-Build außerhalb von `target/` erkannt wird.
pub fn entscheiden(
    inhalt: Option<&str>,
    format: Format,
    programm: &Path,
    zielordner: Option<&Path>,
) -> Befund {
    // Ein Entwickler-Build hat im Autostart nichts zu suchen: genau so entstand
    // ein Eintrag auf `…/target/release/quiver`, den es später nicht mehr gab.
    if wegwerf_pfad(programm) || entwickler_build(programm, zielordner) {
        return Befund::Nichts;
    }
    let Some(inhalt) = inhalt else {
        return Befund::Nichts;
    };
    befund_von(&Eintrag::lesen(inhalt, format), programm)
}

/// Der Vergleich selbst: Programm **und** Argument müssen stimmen.
fn befund_von(eintrag: &Eintrag, programm: &Path) -> Befund {
    let programm_passt = eintrag.programm.as_deref() == Some(programm);
    let argument_passt = eintrag.argumente.len() == 1 && eintrag.argumente[0] == ARGUMENT;
    if programm_passt && argument_passt {
        Befund::Passt
    } else {
        Befund::Nachziehen(programm.to_path_buf())
    }
}

/// Liegt das Programm unter `CARGO_TARGET_DIR`, oder folgt im Pfad auf eine
/// Komponente, die `target` enthält (`target`, `.cargo-target`, …), irgendwo
/// später `debug` oder `release`? Das zweite erkennt auch einen verlegten
/// Zielordner (`~/.cargo-target/<repo>/debug/quiver`), wenn die Variable zur
/// Laufzeit nicht gesetzt ist.
fn entwickler_build(programm: &Path, zielordner: Option<&Path>) -> bool {
    if let Some(ziel) = zielordner {
        if programm.starts_with(ziel) {
            return true;
        }
    }
    let teile: Vec<String> = programm
        .components()
        .map(|teil| teil.as_os_str().to_string_lossy().to_ascii_lowercase())
        .collect();
    teile.iter().enumerate().any(|(i, teil)| {
        teil.contains("target")
            && teile[i + 1..]
                .iter()
                .any(|spaeter| matches!(spaeter.as_str(), "debug" | "release"))
    })
}

/// Ein Pfad, der beim nächsten Start weg ist: App-Translocation unter macOS
/// (`/private/var/folders/…/AppTranslocation/…`) und die Einbindung eines
/// AppImage. Dort lohnt kein Nachziehen — der Eintrag wäre gleich wieder falsch.
fn wegwerf_pfad(programm: &Path) -> bool {
    hat_teil(programm, "apptranslocation") || programm.starts_with("/tmp/.mount_")
}

fn hat_teil(pfad: &Path, gesucht: &str) -> bool {
    pfad.components().any(|teil| {
        teil.as_os_str()
            .to_string_lossy()
            .eq_ignore_ascii_case(gesucht)
    })
}

/// Zieht einen **vorhandenen** Autostart-Eintrag auf das laufende Programm nach.
///
/// Wird beim Start ohne Vorgabe aufgerufen. Ein fehlender Eintrag bleibt
/// fehlend; passt der Eintrag, bleibt er unangetastet.
pub fn nachziehen() -> Befund {
    nachziehen_mit(&programm(), zielordner().as_deref())
}

/// Wie [`nachziehen`], aber mit nachschlagbarem Programm (Test): der Testlauf
/// selbst ist ein Entwickler-Build und dürfte sonst nie nachziehen.
pub fn nachziehen_mit(programm: &Path, zielordner: Option<&Path>) -> Befund {
    #[cfg(target_os = "windows")]
    if !verlegt() {
        return windows::nachziehen(programm, zielordner);
    }
    let Some(pfad) = datei() else {
        return Befund::Nichts;
    };
    if !pfad.is_file() {
        return Befund::Nichts;
    }
    let inhalt = match std::fs::read_to_string(&pfad) {
        Ok(inhalt) => inhalt,
        Err(fehler) => {
            tracing::warn!(
                "Autostart-Eintrag {} nicht lesbar: {fehler}",
                pfad.display()
            );
            return Befund::Nichts;
        }
    };
    let plist = cfg!(target_os = "macos");
    let format = if plist {
        Format::Plist
    } else {
        Format::Desktop
    };
    let befund = entscheiden(Some(&inhalt), format, programm, zielordner);
    if let Befund::Nachziehen(neu) = &befund {
        let alt = Eintrag::lesen(&inhalt, format).programm;
        tracing::info!(
            "Autostart-Eintrag zeigt auf {} statt auf {} — neu geschrieben",
            alt.as_deref()
                .map(|pfad| pfad.display().to_string())
                .unwrap_or_else(|| String::from("kein Programm")),
            neu.display()
        );
        if let Err(fehler) = setzen_in(&pfad, true, plist, neu) {
            tracing::warn!(
                "Autostart-Eintrag {} nicht nachziehbar: {fehler:#}",
                pfad.display()
            );
        }
    }
    befund
}

/// Alle `<string>`-Einträge aus `ProgramArguments` (plist).
fn programmargumente(inhalt: &str) -> Vec<String> {
    let Some(anfang) = inhalt.find("<key>ProgramArguments</key>") else {
        return Vec::new();
    };
    let rest = &inhalt[anfang..];
    let block = match rest.find("</array>") {
        Some(ende) => &rest[..ende],
        None => rest,
    };
    let mut werte = Vec::new();
    let mut raste = block;
    while let Some(auf) = raste.find("<string>") {
        let nach_auf = &raste[auf + "<string>".len()..];
        let Some(zu) = nach_auf.find("</string>") else {
            break;
        };
        werte.push(xml_auf(&nach_auf[..zu]));
        raste = &nach_auf[zu + "</string>".len()..];
    }
    werte
}

/// Der Wert hinter `Exec=` (`.desktop`).
fn exec_zeile(inhalt: &str) -> Vec<String> {
    inhalt
        .lines()
        .find_map(|zeile| zeile.trim().strip_prefix("Exec="))
        .map(befehlszeile)
        .unwrap_or_default()
}

/// Eine **Windows**-Befehlszeile zerlegen, so wie Windows selbst zerlegt
/// (`CommandLineToArgvW`): Leerzeichen trennen, Anführungszeichen halten
/// zusammen, und ein `\` ist nur dann eine Auszeichnung, wenn direkt ein `"`
/// folgt — `2n` Schrägstriche werden zu `n`, `2n+1` zu `n` und einem
/// Anführungszeichen. Deshalb bleibt ein Pfad wie `"\\server\share\quiver.exe"`
/// heil; [`befehlzeile`] hätte daraus einen Schrägstrich gemacht und den
/// Eintrag bei jedem Start neu geschrieben.
fn windows_teile(zeile: &str) -> Vec<String> {
    let mut teile = Vec::new();
    let mut aktuell = String::new();
    let mut in_anfuehrung = false;
    let mut schraegstriche = 0usize;
    // Ein `""` ergibt ein leeres Argument — anders als in `befehlzeile`.
    let mut begonnen = false;
    let anhaengen = |aktuell: &mut String, zeichen: char, anzahl: usize| {
        for _ in 0..anzahl {
            aktuell.push(zeichen);
        }
    };
    for c in zeile.trim().chars() {
        match c {
            '\\' => schraegstriche += 1,
            '"' => {
                anhaengen(&mut aktuell, '\\', schraegstriche / 2);
                if schraegstriche % 2 == 1 {
                    aktuell.push('"');
                } else {
                    in_anfuehrung = !in_anfuehrung;
                }
                schraegstriche = 0;
                begonnen = true;
            }
            c if c.is_whitespace() && !in_anfuehrung => {
                anhaengen(&mut aktuell, '\\', schraegstriche);
                schraegstriche = 0;
                if begonnen || !aktuell.is_empty() {
                    teile.push(std::mem::take(&mut aktuell));
                    begonnen = false;
                }
            }
            c => {
                anhaengen(&mut aktuell, '\\', schraegstriche);
                schraegstriche = 0;
                aktuell.push(c);
            }
        }
    }
    anhaengen(&mut aktuell, '\\', schraegstriche);
    if begonnen || !aktuell.is_empty() {
        teile.push(aktuell);
    }
    teile
}

/// Eine Befehlszeile in Programm und Argumente zerlegen: Leerzeichen trennen,
/// Anführungszeichen halten zusammen, `\"` ist ein Anführungszeichen.
///
/// Gilt für `.desktop`-Dateien (Freedesktop-Vorgabe), **nicht** für Windows —
/// dort zerlegt [`windows_teile`].
fn befehlszeile(zeile: &str) -> Vec<String> {
    let mut teile = Vec::new();
    let mut aktuell = String::new();
    let mut in_anfuehrung = false;
    let mut zeichen = zeile.trim().chars().peekable();
    while let Some(c) = zeichen.next() {
        match c {
            '"' => in_anfuehrung = !in_anfuehrung,
            '\\' if in_anfuehrung => {
                if let Some(&naechstes) = zeichen.peek() {
                    if naechstes == '"' || naechstes == '\\' {
                        aktuell.push(naechstes);
                        zeichen.next();
                    } else {
                        aktuell.push('\\');
                    }
                } else {
                    aktuell.push('\\');
                }
            }
            c if c.is_whitespace() && !in_anfuehrung => {
                if !aktuell.is_empty() {
                    teile.push(std::mem::take(&mut aktuell));
                }
            }
            c => aktuell.push(c),
        }
    }
    if !aktuell.is_empty() {
        teile.push(aktuell);
    }
    teile
}

/// So viele Bytes schreibt Windows nach `StartupApproved\Run`.
pub const FREIGABE_BYTES: usize = 12;

/// Was Windows unter `…\Explorer\StartupApproved\Run` als „an“ bzw. „aus“
/// ablegt: 12 Bytes, erstes Byte `02` = an, `03` = aus, der Rest Zeitstempel
/// und Füllung. Geschrieben wird von quiver nur das erste Byte; der Rest bleibt
/// null, was Windows genauso annimmt.
pub fn freigabe_bytes(an: bool) -> [u8; FREIGABE_BYTES] {
    let mut wert = [0u8; FREIGABE_BYTES];
    wert[0] = if an { 0x02 } else { 0x03 };
    wert
}

/// Ist der Eintrag laut `StartupApproved` freigegeben?
///
/// Fehlt der Wert, ist er es: ohne den Eintrag gilt Windows' Vorgabe, und die
/// ist „an“ — genau so entsteht er beim ersten Eintragen. Sonst entscheidet das
/// **niedrigste Bit** des ersten Bytes (gerade = an, ungerade = aus); Windows
/// schreibt außer `02`/`03` auch `06`/`07`.
pub fn freigegeben(wert: Option<&[u8]>) -> bool {
    match wert.and_then(|wert| wert.first()) {
        Some(&erstes) => erstes % 2 == 0,
        None => true,
    }
}

/// Ist der Autostart eingetragen? Gefragt wird das System, nicht das Fenster.
pub fn aktiv() -> bool {
    #[cfg(target_os = "windows")]
    if !verlegt() {
        return windows::aktiv();
    }
    datei().is_some_and(|pfad| pfad.is_file())
}

/// Nennt [`UMGEBUNG`] einen anderen Ort? Dann gilt auch unter Windows die Datei
/// dort: ein Test darf nie in die Registry des Rechners schreiben.
#[cfg(target_os = "windows")]
fn verlegt() -> bool {
    std::env::var_os(UMGEBUNG).is_some_and(|wert| !wert.is_empty())
}

/// Autostart ein- oder ausschalten.
///
/// Auf Windows steht der Eintrag in der Registry, sonst (und mit [`UMGEBUNG`])
/// in einer Datei.
pub fn setzen(an: bool) -> anyhow::Result<()> {
    #[cfg(target_os = "windows")]
    if !verlegt() {
        return windows::setzen(an);
    }
    let pfad = datei().ok_or_else(|| anyhow::anyhow!("kein Zuhause für den Autostart"))?;
    setzen_in(&pfad, an, cfg!(target_os = "macos"), &programm())
}

/// Schreibt oder entfernt die Autostart-Datei an `pfad`. `plist` wählt das
/// Format: `true` für macOS, `false` für Linux.
pub fn setzen_in(pfad: &Path, an: bool, plist: bool, programm: &Path) -> anyhow::Result<()> {
    if !an {
        if pfad.is_file() {
            std::fs::remove_file(pfad)?;
        }
        return Ok(());
    }
    if let Some(ordner) = pfad.parent() {
        std::fs::create_dir_all(ordner)?;
    }
    let inhalt = if plist {
        plist_inhalt(programm)
    } else {
        desktop_inhalt(programm)
    };
    std::fs::write(pfad, inhalt)?;
    Ok(())
}

/// Inhalt der launchd-Datei (macOS). `RunAtLoad` startet sie beim Anmelden.
pub fn plist_inhalt(programm: &Path) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \
         \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\
         <dict>\n\
         \t<key>Label</key>\n\
         \t<string>{KENNUNG}</string>\n\
         \t<key>ProgramArguments</key>\n\
         \t<array>\n\
         \t\t<string>{}</string>\n\
         \t\t<string>{ARGUMENT}</string>\n\
         \t</array>\n\
         \t<key>RunAtLoad</key>\n\
         \t<true/>\n\
         \t<key>ProcessType</key>\n\
         \t<string>Interactive</string>\n\
         </dict>\n\
         </plist>\n",
        xml_frei(&programm.display().to_string())
    )
}

/// Inhalt der .desktop-Datei (Linux). `NoDisplay` hält sie aus dem
/// Anwendungsmenü heraus — sie startet nur.
pub fn desktop_inhalt(programm: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=mcp-quiver\n\
         Comment=mcp-quiver im Hintergrund starten (Tray-Symbol)\n\
         Exec={} {ARGUMENT}\n\
         Terminal=false\n\
         NoDisplay=true\n\
         Hidden=false\n\
         X-GNOME-Autostart-enabled=true\n",
        exec_pfad(programm)
    )
}

/// Ein Pfad für `Exec=`: mit Leerzeichen in Anführungszeichen, sonst nackt.
pub fn exec_pfad(programm: &Path) -> String {
    let pfad = programm.display().to_string();
    if pfad.contains([' ', '\t', '"']) {
        format!("\"{}\"", pfad.replace('"', "\\\""))
    } else {
        pfad
    }
}

/// `&`, `<` und `>` sind in XML nicht erlaubt — in Pfaden selten, aber möglich.
fn xml_frei(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Der Rückweg von [`xml_frei`] beim Lesen. `&amp;` zuletzt, sonst würde aus
/// `&amp;lt;` ein `<` statt `&lt;`.
fn xml_auf(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Der Wert, den Windows beim Anmelden ausführt: Programm in Anführungszeichen
/// plus [`ARGUMENT`]. Reine Funktion, damit sie auch außerhalb von Windows
/// geprüft werden kann — geschrieben wird sie nur von [`windows`].
pub fn windows_befehl(programm: &Path) -> String {
    let pfad = programm.display().to_string();
    // Ein Pfad, der auf `\` endet, bekäme sonst `\"` — und das ist nach den
    // Windows-Regeln ein Anführungszeichen, kein Pfadende (siehe
    // [`windows_teile`]). Der Schrägstrich muss verdoppelt werden.
    let pfad = if pfad.ends_with('\\') {
        format!("{pfad}\\")
    } else {
        pfad
    };
    format!("\"{pfad}\" {ARGUMENT}")
}

/// Windows: ein Wert unter `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`
/// und der Freigabevermerk unter `…\Explorer\StartupApproved\Run`.
#[cfg(target_os = "windows")]
mod windows {
    use std::path::Path;

    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_BINARY};
    use winreg::{RegKey, RegValue};

    use super::programm;
    const SCHLUESSEL: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const WERT: &str = "mcp-quiver";
    /// Hier merkt Windows, ob der Benutzer den Eintrag abgeschaltet hat.
    const FREIGABE: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

    fn schluessel(pfad: &str, zugriff: u32) -> anyhow::Result<RegKey> {
        Ok(RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(pfad, zugriff)?)
    }

    fn key() -> anyhow::Result<RegKey> {
        schluessel(SCHLUESSEL, KEY_READ | KEY_WRITE)
    }

    /// Der `Run`-Schlüssel zum Schreiben – legt ihn an, wenn er fehlt.
    ///
    /// Auf einem frischen Profil gibt es `…\CurrentVersion\Run` erst, wenn ein
    /// Programm dort etwas einträgt. Nur zu öffnen hieß dann `os error 2`, und
    /// der Autostart ließ sich nicht einschalten.
    fn key_anlegen() -> anyhow::Result<RegKey> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey_with_flags(SCHLUESSEL, KEY_READ | KEY_WRITE)?;
        Ok(key)
    }

    /// Der Vermerk aus `StartupApproved`; `None`, wenn es ihn nicht gibt.
    fn freigabe() -> Option<Vec<u8>> {
        schluessel(FREIGABE, KEY_READ)
            .ok()?
            .get_raw_value(WERT)
            .ok()
            .map(|wert| wert.bytes)
    }

    pub fn aktiv() -> bool {
        // Nur lesen: der Zustand soll auch dann stimmen, wenn der Schlüssel
        // gerade nicht schreibbar ist.
        let eingetragen = schluessel(SCHLUESSEL, KEY_READ)
            .is_ok_and(|key| key.get_value::<String, _>(WERT).is_ok());
        // Ein Eintrag, den Windows abgeschaltet hat, startet nichts; er ist
        // also nicht „an“, auch wenn er unter `Run` steht (siehe Modulkopf).
        eingetragen && super::freigegeben(freigabe().as_deref())
    }

    pub fn setzen(an: bool) -> anyhow::Result<()> {
        if an {
            // Erst die Freigabe: der Run-Wert allein startet nichts, wenn der
            // Benutzer ihn im Task-Manager abgeschaltet hat.
            freigeben()?;
            key_anlegen()?.set_value(WERT, &befehl(&programm()))?;
        } else if let Ok(key) = key() {
            // Fehlt der Schlüssel, steht auch kein Wert darin: dann ist der
            // Autostart schon aus.
            if key.get_value::<String, _>(WERT).is_ok() {
                key.delete_value(WERT)?;
            }
        }
        Ok(())
    }

    /// Unseren Eintrag in `StartupApproved` wieder auf „an“ setzen.
    ///
    /// Nur, wenn er dort steht und abgeschaltet ist: fehlt er, gilt Windows'
    /// Vorgabe („an“), und fremde Werte gehen uns nichts an.
    fn freigeben() -> anyhow::Result<()> {
        let Some(vorhanden) = freigabe() else {
            return Ok(());
        };
        if super::freigegeben(Some(&vorhanden)) {
            return Ok(());
        }
        let key = schluessel(FREIGABE, KEY_READ | KEY_WRITE)?;
        key.set_raw_value(
            WERT,
            &RegValue {
                bytes: super::freigabe_bytes(true).to_vec(),
                vtype: REG_BINARY,
            },
        )?;
        tracing::info!("Autostart war unter Windows abgeschaltet — wieder eingeschaltet");
        Ok(())
    }

    /// Zieht einen vorhandenen Run-Wert auf dieses Programm nach.
    pub fn nachziehen(programm: &Path, zielordner: Option<&Path>) -> super::Befund {
        let vorhanden = key()
            .ok()
            .and_then(|key| key.get_value::<String, _>(WERT).ok());
        let befund = super::entscheiden(
            vorhanden.as_deref(),
            super::Format::Windows,
            programm,
            zielordner,
        );
        if let super::Befund::Nachziehen(neu) = &befund {
            tracing::info!(
                "Autostart-Wert zeigt auf {} statt auf {} — neu geschrieben",
                vorhanden.as_deref().unwrap_or("kein Programm"),
                neu.display()
            );
            let ergebnis = key().and_then(|key| {
                key.set_value(WERT, &befehl(neu))
                    .map_err(anyhow::Error::from)
            });
            match ergebnis {
                Ok(()) => {}
                Err(fehler) => tracing::warn!("Autostart-Wert nicht nachziehbar: {fehler:#}"),
            }
        }
        befund
    }

    /// Der Wert, der beim Anmelden ausgeführt wird.
    pub fn befehl(programm: &Path) -> String {
        super::windows_befehl(programm)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ordner(tag: &str) -> PathBuf {
        let stempel = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("Systemzeit nach 1970")
            .as_nanos();
        static ZAEHLER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let nummer = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let pfad = std::env::temp_dir().join(format!(
            "quiver-autostart-{}-{tag}-{stempel}-{nummer}",
            std::process::id()
        ));
        std::fs::create_dir_all(&pfad).expect("Ordner");
        pfad
    }

    #[test]
    fn plist_traegt_programm_und_hintergrund() {
        let text = plist_inhalt(Path::new("/Applications/quiver"));
        assert!(text.starts_with("<?xml version=\"1.0\""), "{text}");
        assert!(text.contains(&format!("<string>{KENNUNG}</string>")));
        assert!(
            text.contains("<string>/Applications/quiver</string>"),
            "Programm fehlt"
        );
        assert!(
            text.contains(&format!("<string>{ARGUMENT}</string>")),
            "ohne --hintergrund startet es mit Fenster"
        );
        assert!(text.contains("<key>RunAtLoad</key>\n\t<true/>"));
        assert!(text.ends_with("</plist>\n"));
        // Ausgewogenes XML: ebenso viele öffnende wie schließende dict/array.
        assert_eq!(
            text.matches("<dict>").count(),
            text.matches("</dict>").count()
        );
        assert_eq!(
            text.matches("<array>").count(),
            text.matches("</array>").count()
        );
    }

    #[test]
    fn plist_entschaerft_sonderzeichen() {
        let text = plist_inhalt(Path::new("/tmp/a & b/<quiver>"));
        assert!(text.contains("<string>/tmp/a &amp; b/&lt;quiver&gt;</string>"));
    }

    #[test]
    fn desktop_traegt_programm_und_hintergrund() {
        let text = desktop_inhalt(Path::new("/usr/bin/quiver"));
        assert!(text.starts_with("[Desktop Entry]\n"), "{text}");
        assert!(
            text.contains(&format!("Exec=/usr/bin/quiver {ARGUMENT}\n")),
            "Exec fehlt"
        );
        assert!(text.contains("X-GNOME-Autostart-enabled=true\n"));
        assert!(
            text.contains("NoDisplay=true\n"),
            "kein zweiter Menüeintrag"
        );
    }

    /// Der Windows-Wert (Registry `Run`) trägt Programm **und** Argument.
    #[test]
    fn windows_wert_traegt_programm_und_hintergrund() {
        let wert = windows_befehl(Path::new(r"C:\Program Files\quiver\quiver.exe"));
        assert_eq!(
            wert,
            format!("\"C:\\Program Files\\quiver\\quiver.exe\" {ARGUMENT}"),
            "Programm in Anführungszeichen, dann das Argument"
        );
        assert!(wert.ends_with(ARGUMENT), "ohne Argument käme ein Fenster");
    }

    /// Der Run-Wert kommt so zurück, wie er geschrieben wurde — auch mit
    /// Leerzeichen, UNC-Pfaden (`\\server\share`) und einem Pfad, der auf `\`
    /// endet.
    #[test]
    fn windows_wert_geht_heil_durch_das_zuruecklesen() {
        for programm in [
            Path::new(r"C:\Users\ich\AppData\Local\Programs\mcp-quiver\quiver.exe"),
            Path::new(r"C:\Program Files\quiver\quiver.exe"),
            Path::new(r"\\server\share\mcp-quiver\quiver.exe"),
            Path::new(r"C:\quiver\"),
        ] {
            let wert = windows_befehl(programm);
            let eintrag = Eintrag::lesen(&wert, Format::Windows);
            assert_eq!(
                eintrag.programm.as_deref(),
                Some(programm),
                "{wert} wurde nicht heil gelesen"
            );
            assert_eq!(eintrag.argumente, vec![String::from(ARGUMENT)], "{wert}");
            // … und deshalb bleibt der Eintrag unangetastet.
            assert_eq!(
                entscheiden(Some(&wert), Format::Windows, programm, None),
                Befund::Passt,
                "{wert}"
            );
        }
        // Getrennt wird an Leerzeichen und Tabulatoren, Anführungszeichen
        // halten zusammen.
        assert_eq!(windows_teile("\"a b\" --background"), vec!["a b", ARGUMENT]);
        assert_eq!(windows_teile("a\tb"), vec!["a", "b"]);
        assert_eq!(
            windows_teile("  "),
            Vec::<String>::new(),
            "nichts ist nichts"
        );
    }

    /// `StartupApproved` in beide Richtungen: 12 Bytes, erstes Byte `02` = an,
    /// `03` = aus. Fehlt der Wert, gilt „an“ (Windows' Vorgabe).
    #[test]
    fn startup_approved_wird_gelesen_und_geschrieben() {
        assert_eq!(FREIGABE_BYTES, 12);
        let an = freigabe_bytes(true);
        let aus = freigabe_bytes(false);
        assert_eq!(an[0], 0x02, "Windows schreibt 02 für an");
        assert_eq!(aus[0], 0x03, "und 03 für aus");
        assert_eq!(&an[1..], &[0u8; 11], "der Rest ist der Zeitstempel");
        // Was wir schreiben, lesen wir auch so.
        assert!(freigegeben(Some(&an)));
        assert!(!freigegeben(Some(&aus)));
        // Fehlt der Wert, ist der Eintrag freigegeben.
        assert!(freigegeben(None));
        assert!(freigegeben(Some(&[])), "leer zählt wie nicht da");
        // Windows schreibt auch 06/07 (verschobene Startzeit): gerade = an.
        assert!(freigegeben(Some(&[0x06, 0, 0, 0])));
        assert!(!freigegeben(Some(&[0x07, 0, 0, 0])));
    }

    /// Der Autostart-Eintrag im **temporären** Zuhause: der Pfad entsteht aus
    /// einer gefälschten Umgebung, geschrieben wird eine Wegwerf-Datei. Kein
    /// echter LaunchAgent, keine echte Registry.
    #[test]
    fn eintrag_im_temporaeren_zuhause_traegt_das_argument() {
        let zuhause = ordner("zuhause");
        let umgebung = |werte: Vec<(&'static str, String)>| {
            move |name: &str| {
                werte
                    .iter()
                    .find(|(schluessel, _)| *schluessel == name)
                    .map(|(_, wert)| OsString::from(wert.clone()))
            }
        };
        let haus = zuhause.display().to_string();
        // macOS: LaunchAgents im gefälschten Zuhause.
        let launchagents = verzeichnis_aus(
            true,
            umgebung(vec![("HOME", haus.clone()), (UMGEBUNG, String::new())]),
        )
        .expect("Ziel im Zuhause");
        assert_eq!(launchagents, zuhause.join("Library/LaunchAgents"));
        let plist = launchagents.join("io.github.patimweb-labs.quiver.plist");
        setzen_in(&plist, true, true, Path::new("/Applications/quiver")).expect("schreibbar");
        let text = std::fs::read_to_string(&plist).expect("lesbar");
        assert!(
            text.contains(&format!("<string>{ARGUMENT}</string>")),
            "der LaunchAgent startet im Hintergrund: {text}"
        );

        // Linux: dieselbe Prüfung für die `.desktop`-Datei.
        let autostart = verzeichnis_aus(
            false,
            umgebung(vec![("HOME", haus), (UMGEBUNG, String::new())]),
        )
        .expect("Ziel im Zuhause");
        assert_eq!(autostart, zuhause.join(".config/autostart"));
        let desktop = autostart.join("io.github.patimweb-labs.quiver.desktop");
        setzen_in(&desktop, true, false, Path::new("/usr/bin/quiver")).expect("schreibbar");
        let text = std::fs::read_to_string(&desktop).expect("lesbar");
        assert!(
            text.contains(&format!("Exec=/usr/bin/quiver {ARGUMENT}\n")),
            "der Autostart startet im Hintergrund: {text}"
        );

        std::fs::remove_dir_all(&zuhause).ok();
    }

    /// Ein Eintrag aus 0.11 (`--hintergrund`) startet weiterhin im
    /// Hintergrund; ein Eintrag ganz ohne Argument zeigt wie bisher das Fenster.
    #[test]
    fn alte_eintraege_starten_wie_bisher() {
        let alt = crate::logik::argumente(["--hintergrund"]);
        assert!(alt.hintergrund, "der alte Name gilt weiter");
        let ohne = crate::logik::argumente(Vec::<&str>::new());
        assert!(!ohne.hintergrund, "ohne Argument kommt das Fenster");
    }

    #[test]
    fn exec_pfad_setzt_leerzeichen_in_anfuehrungszeichen() {
        assert_eq!(exec_pfad(Path::new("/usr/bin/quiver")), "/usr/bin/quiver");
        assert_eq!(
            exec_pfad(Path::new("/Applications/Mein Quiver/quiver")),
            "\"/Applications/Mein Quiver/quiver\""
        );
    }

    #[test]
    fn verzeichnis_folgt_der_umgebung() {
        let umgebung = |werte: Vec<(&'static str, &'static str)>| {
            move |name: &str| {
                werte
                    .iter()
                    .find(|(schluessel, _)| *schluessel == name)
                    .map(|(_, wert)| OsString::from(*wert))
            }
        };
        // Die eigene Variable gilt zuerst — auf allen Plattformen.
        assert_eq!(
            verzeichnis_aus(true, umgebung(vec![(UMGEBUNG, "/tmp/test")])),
            Some(PathBuf::from("/tmp/test"))
        );
        assert_eq!(
            verzeichnis_aus(
                true,
                umgebung(vec![("HOME", "/Users/ich"), (UMGEBUNG, "/tmp/test")])
            ),
            Some(PathBuf::from("/tmp/test"))
        );
        // macOS: LaunchAgents im Zuhause.
        assert_eq!(
            verzeichnis_aus(true, umgebung(vec![("HOME", "/Users/ich")])),
            Some(PathBuf::from("/Users/ich/Library/LaunchAgents"))
        );
        // Linux: XDG vor dem Zuhause.
        assert_eq!(
            verzeichnis_aus(
                false,
                umgebung(vec![
                    ("HOME", "/home/ich"),
                    ("XDG_CONFIG_HOME", "/home/ich/.config")
                ])
            ),
            Some(PathBuf::from("/home/ich/.config/autostart"))
        );
        assert_eq!(
            verzeichnis_aus(false, umgebung(vec![("HOME", "/home/ich")])),
            Some(PathBuf::from("/home/ich/.config/autostart"))
        );
        // Ohne Zuhause und ohne eigene Variable: kein Ziel.
        assert_eq!(verzeichnis_aus(false, umgebung(vec![])), None);
    }

    #[test]
    fn dateiname_traegt_die_kennung() {
        let name = dateiname();
        assert!(name.starts_with(KENNUNG), "{name}");
        assert!(
            name.ends_with(if cfg!(target_os = "macos") {
                ".plist"
            } else {
                ".desktop"
            }),
            "{name}"
        );
    }

    #[test]
    fn setzen_in_schreibt_und_entfernt() {
        let ordner = ordner("schreiben");
        let ziel = ordner.join("autostart").join(dateiname());
        let programm = Path::new("/usr/bin/quiver");
        let plist = true;

        assert!(!ziel.is_file());
        setzen_in(&ziel, true, plist, programm).expect("schreibbar");
        assert!(ziel.is_file());
        let text = std::fs::read_to_string(&ziel).expect("lesbar");
        assert_eq!(
            text,
            plist_inhalt(programm),
            "derselbe Inhalt wie die reine Funktion"
        );
        // Erneut einschalten ist folgenlos.
        setzen_in(&ziel, true, plist, programm).expect("schreibbar");

        setzen_in(&ziel, false, plist, programm).expect("entfernbar");
        assert!(!ziel.is_file());
        // Ausschalten ohne Datei ist ebenfalls folgenlos.
        setzen_in(&ziel, false, plist, programm).expect("entfernbar");

        std::fs::remove_dir_all(&ordner).ok();
    }

    #[test]
    fn setzen_in_schreibt_desktop_auf_wunsch() {
        let ordner = ordner("desktop");
        let ziel = ordner.join("quiver.desktop");
        setzen_in(&ziel, true, false, Path::new("/usr/bin/quiver")).expect("schreibbar");
        let text = std::fs::read_to_string(&ziel).expect("lesbar");
        assert_eq!(text, desktop_inhalt(Path::new("/usr/bin/quiver")));
        std::fs::remove_dir_all(&ordner).ok();
    }

    // ---- Nachziehen: die reine Entscheidung ----------------------------------

    fn gebuendelt() -> PathBuf {
        PathBuf::from("/Applications/quiver.app/Contents/MacOS/quiver")
    }

    /// Was im echten kaputten Eintrag stand: ein Entwickler-Build, den es nicht
    /// mehr gibt. Das laufende Programm ist die installierte App.
    #[test]
    fn fehlendes_programm_zieht_nach() {
        let inhalt = plist_inhalt(Path::new("/Users/ich/quiver/target/release/quiver"));
        assert_eq!(
            entscheiden(Some(&inhalt), Format::Plist, &gebuendelt(), None),
            Befund::Nachziehen(gebuendelt())
        );
    }

    #[test]
    fn anderes_programm_zieht_nach() {
        let inhalt = plist_inhalt(Path::new("/usr/local/bin/quiver"));
        assert_eq!(
            entscheiden(Some(&inhalt), Format::Plist, &gebuendelt(), None),
            Befund::Nachziehen(gebuendelt())
        );
        let desktop = desktop_inhalt(Path::new("/opt/quiver/quiver"));
        assert_eq!(
            entscheiden(
                Some(&desktop),
                Format::Desktop,
                Path::new("/usr/bin/quiver"),
                None
            ),
            Befund::Nachziehen(PathBuf::from("/usr/bin/quiver"))
        );
    }

    /// Der alte Name aus 0.11 wird gelesen (das Programm startet weiter), im
    /// Eintrag soll aber `--background` stehen.
    #[test]
    fn altes_argument_wird_umgeschrieben() {
        let alt = plist_inhalt(&gebuendelt()).replace(ARGUMENT, "--hintergrund");
        assert!(alt.contains("--hintergrund"), "{alt}");
        assert_eq!(
            entscheiden(Some(&alt), Format::Plist, &gebuendelt(), None),
            Befund::Nachziehen(gebuendelt())
        );
        let desktop =
            desktop_inhalt(Path::new("/usr/bin/quiver")).replace(ARGUMENT, "--hintergrund");
        assert_eq!(
            entscheiden(
                Some(&desktop),
                Format::Desktop,
                Path::new("/usr/bin/quiver"),
                None
            ),
            Befund::Nachziehen(PathBuf::from("/usr/bin/quiver"))
        );
    }

    /// Ohne Argument startet quiver mit Fenster — der Eintrag bekommt
    /// `--background`.
    #[test]
    fn fehlendes_argument_zieht_nach() {
        let ohne =
            plist_inhalt(&gebuendelt()).replace(&format!("\t\t<string>{ARGUMENT}</string>\n"), "");
        assert!(!ohne.contains(ARGUMENT), "{ohne}");
        assert_eq!(
            entscheiden(Some(&ohne), Format::Plist, &gebuendelt(), None),
            Befund::Nachziehen(gebuendelt())
        );
        let desktop =
            desktop_inhalt(Path::new("/usr/bin/quiver")).replace(&format!(" {ARGUMENT}\n"), "\n");
        assert_eq!(
            entscheiden(
                Some(&desktop),
                Format::Desktop,
                Path::new("/usr/bin/quiver"),
                None
            ),
            Befund::Nachziehen(PathBuf::from("/usr/bin/quiver"))
        );
    }

    #[test]
    fn passender_eintrag_bleibt_unangetastet() {
        assert_eq!(
            entscheiden(
                Some(&plist_inhalt(&gebuendelt())),
                Format::Plist,
                &gebuendelt(),
                None
            ),
            Befund::Passt
        );
        let desktop = desktop_inhalt(Path::new("/usr/bin/quiver"));
        assert_eq!(
            entscheiden(
                Some(&desktop),
                Format::Desktop,
                Path::new("/usr/bin/quiver"),
                None
            ),
            Befund::Passt
        );
        let windows = windows_befehl(Path::new(r"C:\Users\ich\Programs\mcp-quiver\quiver.exe"));
        assert_eq!(
            entscheiden(
                Some(&windows),
                Format::Windows,
                Path::new(r"C:\Users\ich\Programs\mcp-quiver\quiver.exe"),
                None
            ),
            Befund::Passt
        );
    }

    /// Kein Eintrag heißt: kein Autostart. Nachgezogen wird nichts, was es nicht
    /// gibt — sonst schaltete jeder Start den Autostart ein.
    #[test]
    fn kein_eintrag_bleibt_ohne_wirkung() {
        for format in [Format::Plist, Format::Desktop, Format::Windows] {
            assert_eq!(
                entscheiden(None, format, &gebuendelt(), None),
                Befund::Nichts,
                "{format:?}"
            );
        }
    }

    /// Der Weg, auf dem der kaputte Eintrag entstand: ein Entwickler-Build
    /// schreibt nie nach.
    #[test]
    fn entwickler_build_zieht_nicht_nach() {
        let eintrag = plist_inhalt(&gebuendelt());
        for programm in [
            Path::new("/Users/ich/mcp-quiver/target/debug/quiver"),
            Path::new("/Users/ich/mcp-quiver/target/release/quiver"),
            Path::new("/Users/ich/mcp-quiver/target/debug/deps/quiver-3f2a"),
        ] {
            assert_eq!(
                entscheiden(Some(&eintrag), Format::Plist, programm, None),
                Befund::Nichts,
                "{}",
                programm.display()
            );
        }
        // Ein verlegter Zielordner: kein `target` im Pfad, aber `CARGO_TARGET_DIR`.
        let ziel = Path::new("/Users/ich/.cargo-target/mcp-quiver");
        let verlegt = ziel.join("debug/quiver");
        assert_eq!(
            entscheiden(Some(&eintrag), Format::Plist, &verlegt, Some(ziel)),
            Befund::Nichts
        );
        // … und ohne die Umgebungsvariable erkennt ihn der Name `.cargo-target`.
        assert_eq!(
            entscheiden(Some(&eintrag), Format::Plist, &verlegt, None),
            Befund::Nichts
        );
        // Ein gewöhnlicher Ort mit `release` im Pfad, aber ohne `target`, zieht nach.
        let gewoehnlich = Path::new("/opt/release/quiver");
        assert_eq!(
            entscheiden(Some(&eintrag), Format::Plist, gewoehnlich, None),
            Befund::Nachziehen(gewoehnlich.to_path_buf())
        );
        // … aber `target/debug` erkennt sich selbst.
        let zielordner =
            zielordner_aus(|name| (name == "CARGO_TARGET_DIR").then(|| OsString::from("  ")));
        assert_eq!(zielordner, None, "leer zählt nicht");
        assert_eq!(
            zielordner_aus(|name| (name == "CARGO_TARGET_DIR").then(|| OsString::from("/tmp/t"))),
            Some(PathBuf::from("/tmp/t"))
        );
    }

    /// App-Translocation: ein Wegwerf-Pfad unter `/private/var/folders`. Dort
    /// lohnt kein Nachziehen, der Eintrag wäre beim nächsten Start falsch.
    #[test]
    fn app_translocation_zieht_nicht_nach() {
        let programm = Path::new(
            "/private/var/folders/ab/cdef/T/AppTranslocation/9F1E-d/quit/quiver.app/Contents/MacOS/quiver",
        );
        assert_eq!(
            entscheiden(
                Some(&plist_inhalt(&gebuendelt())),
                Format::Plist,
                programm,
                None
            ),
            Befund::Nichts
        );
    }

    /// Im `.app`-Bündel steht die ausführbare Datei im Eintrag, nicht das Bündel.
    #[test]
    fn buendel_pfad_bleibt_der_pfad_in_der_ausfuehrbaren_datei() {
        let text = plist_inhalt(&gebuendelt());
        assert!(
            text.contains("<string>/Applications/quiver.app/Contents/MacOS/quiver</string>"),
            "{text}"
        );
        let eintrag = Eintrag::lesen(&text, Format::Plist);
        assert_eq!(eintrag.programm, Some(gebuendelt()));
        assert_eq!(eintrag.argumente, vec![String::from(ARGUMENT)]);
    }

    /// Der Windows-Wert wird gelesen wie er geschrieben wird: Programm in
    /// Anführungszeichen, dann das Argument.
    #[test]
    fn windows_wert_wird_verglichen() {
        let programm = Path::new(r"C:\Users\ich\Programs\mcp-quiver\quiver.exe");
        // Anderes Programm: etwa nach dem Wechsel von Zip auf MSI.
        let alt = windows_befehl(Path::new(r"C:\quiver\quiver.exe"));
        assert_eq!(
            entscheiden(Some(&alt), Format::Windows, programm, None),
            Befund::Nachziehen(programm.to_path_buf())
        );
        // Altes Argument.
        let alt = windows_befehl(programm).replace(ARGUMENT, "--hintergrund");
        assert_eq!(
            entscheiden(Some(&alt), Format::Windows, programm, None),
            Befund::Nachziehen(programm.to_path_buf())
        );
        // Ohne Argument.
        assert_eq!(
            entscheiden(
                Some(&format!("\"{}\"", programm.display())),
                Format::Windows,
                programm,
                None
            ),
            Befund::Nachziehen(programm.to_path_buf())
        );
        // Kein Wert: nichts tun.
        assert_eq!(
            entscheiden(None, Format::Windows, programm, None),
            Befund::Nichts
        );
    }

    /// Unlesbarer Inhalt ist kein passender Eintrag: er wird nachgezogen.
    #[test]
    fn unlesbarer_eintrag_zieht_nach() {
        for format in [Format::Plist, Format::Desktop, Format::Windows] {
            assert_eq!(
                entscheiden(Some("kein Eintrag"), format, &gebuendelt(), None),
                Befund::Nachziehen(gebuendelt()),
                "{format:?}"
            );
        }
    }

    /// Pfade mit Leerzeichen überstehen den Weg durch `Exec` und zurück.
    #[test]
    fn befehlszeile_liest_anfuehrungszeichen() {
        assert_eq!(
            befehlszeile("\"/Applications/Mein Quiver/quiver\" --background"),
            vec![
                String::from("/Applications/Mein Quiver/quiver"),
                String::from(ARGUMENT)
            ]
        );
        assert_eq!(
            befehlszeile(r#""C:\Program Files\quiver\quiver.exe" --background"#),
            vec![
                String::from(r"C:\Program Files\quiver\quiver.exe"),
                String::from(ARGUMENT)
            ]
        );
    }
}
