// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Der Tausch selbst (Aufgabe 39).
//!
//! Reihenfolge, immer dieselbe:
//!
//! 1. **Entpacken** in einen Arbeitsordner im Profil (nie über das laufende
//!    Programm).
//! 2. **Selbsttest** der neuen Fassung (`--selbsttest`, Exit 0, ohne Fenster,
//!    ohne Profil). Scheitert er, bleibt alles, wie es ist.
//! 3. **Tauschen**: die alte Fassung wird umbenannt (`<name>.alt`), die neue
//!    daneben gelegt. Die Sicherung bleibt liegen, bis die neue Fassung ihren
//!    Start bewiesen hat (Marke im Profil, siehe [`marke_schreiben`]).
//! 4. **Neustart vormerken**: die neue Fassung wird gestartet, sobald dieser
//!    Prozess das Profil freigegeben hat (`neustart.json`).
//!
//! Das Profil selbst wird **nie** angefasst: es liegt außerhalb des
//! Programms, und der Tausch kennt nur den Programmpfad. Ein Test vergleicht
//! Profil, Tresor und Geräte-Token vor und nach dem Tausch.

use std::path::{Path, PathBuf};

use quiver_domain::updates::PaketArt;

use super::art::Installationsart;
use super::{entpacken, Aufstellung};

/// So heißt die Sicherung neben dem Programm: `quiver.old`.
pub const SICHERUNG_ENDUNG: &str = "old";
/// Der Name bis 0.7 – eine vorhandene Sicherung wird weiter erkannt.
pub const SICHERUNG_ENDUNG_ALT: &str = "alt";
/// Die Marke im Profil, solange die neue Fassung ihren Start nicht bewiesen hat.
pub const MARKE: &str = crate::migration::UPDATE_PENDING;
/// Die Bitte um einen Neustart, die der nächste Start des Fensters aufnimmt.
pub const NEUSTART: &str = crate::migration::UPDATE_RESTART;

/// Was der Tausch ergeben hat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ergebnis {
    /// Getauscht. `programm` ist, was neu gestartet wird; `ziel` ist, was
    /// wirklich getauscht wurde (das Programm oder bei einem Bündel ohne
    /// Schreibrecht daneben sein `Contents`); `sicherung` ist die alte
    /// Fassung (bleibt bis zum Beweis).
    Getauscht {
        programm: PathBuf,
        ziel: PathBuf,
        sicherung: PathBuf,
    },
    /// Das MSI muss laufen: der Client beendet sich, das MSI startet ihn
    /// wieder (Restart Manager, siehe `verteilung/windows/quiver.wxs`).
    Installer { programm: PathBuf, paket: PathBuf },
}

/// Welche Paketart zu welcher Installation gehört.
pub fn paketart_fuer(art: Installationsart) -> Option<PaketArt> {
    match art {
        Installationsart::Zip => Some(PaketArt::Zip),
        Installationsart::Msi => Some(PaketArt::Msi),
        Installationsart::AppBundle => Some(PaketArt::Dmg),
        Installationsart::AppImage => Some(PaketArt::AppImage),
        Installationsart::TarGz => Some(PaketArt::TarGz),
        Installationsart::Deb => Some(PaketArt::Deb),
        Installationsart::Rpm => Some(PaketArt::Rpm),
        Installationsart::Unbekannt => None,
    }
}

/// Eine neue Fassung entpacken und prüfen, **ohne** zu tauschen.
///
/// `Ok(None)` heißt: für diese Art gibt es nichts zu entpacken (AppImage, MSI).
/// `Ok(Some(pfad))` ist das neue Programm, das den Selbsttest bestanden hat;
/// `Err` heißt: es bleibt alles, wie es ist.
pub fn vorbereiten(
    art: Installationsart,
    paket: &Path,
    arbeitsordner: &Path,
    selbsttest: impl Fn(&Path) -> bool,
) -> anyhow::Result<Option<PathBuf>> {
    vorbereiten_als(art, paket, arbeitsordner, programmname(), selbsttest)
}

/// Wie [`vorbereiten`], für ein Programm mit anderem Namen (der Umzug auf
/// WyrmForge).
pub(crate) fn vorbereiten_als(
    art: Installationsart,
    paket: &Path,
    arbeitsordner: &Path,
    name: &str,
    selbsttest: impl Fn(&Path) -> bool,
) -> anyhow::Result<Option<PathBuf>> {
    match art {
        Installationsart::Zip => {
            let bytes = std::fs::read(paket)?;
            let baum = arbeitsordner.join("neu");
            entpacken::zip_entpacken(&bytes, &baum)?;
            let neu = entpacken::finde_datei(&baum, name)
                .ok_or_else(|| anyhow::anyhow!("im Paket liegt kein Programm"))?;
            // Aus einem Archiv kommt kein Ausführungsrecht: das setzt der
            // Tausch, sonst könnte der Selbsttest die Fassung nicht starten.
            ausfuehrbar(&neu)?;
            selbsttest_oder_abbruch(&neu, &selbsttest)?;
            Ok(Some(neu))
        }
        Installationsart::TarGz => {
            let bytes = std::fs::read(paket)?;
            let baum = arbeitsordner.join("neu");
            entpacken::tar_gz_entpacken(&bytes, &baum)?;
            let neu = entpacken::finde_datei(&baum, name)
                .ok_or_else(|| anyhow::anyhow!("im Paket liegt kein Programm"))?;
            ausfuehrbar(&neu)?;
            selbsttest_oder_abbruch(&neu, &selbsttest)?;
            Ok(Some(neu))
        }
        Installationsart::AppImage => {
            let baum = arbeitsordner.join("neu");
            std::fs::create_dir_all(&baum)?;
            let neu = baum.join(name);
            std::fs::copy(paket, &neu)?;
            ausfuehrbar(&neu)?;
            selbsttest_oder_abbruch(&neu, &selbsttest)?;
            Ok(Some(neu))
        }
        Installationsart::AppBundle => {
            let neu = bundel_aus_dmg(paket, arbeitsordner)?;
            let programm = neu.join("Contents").join("MacOS").join(name);
            selbsttest_oder_abbruch(&programm, &selbsttest)?;
            Ok(Some(neu))
        }
        // Das MSI ist ein Installationsprogramm: es enthält das Programm, aber
        // es zu entpacken hieße, `msiexec` nachzubauen. Getestet wird es von
        // Windows selbst (`/qn`, `MajorUpgrade`, Restart Manager); der
        // Selbsttest der neuen Fassung folgt beim ersten Start.
        Installationsart::Msi => Ok(None),
        Installationsart::Deb | Installationsart::Rpm | Installationsart::Unbekannt => Ok(None),
    }
}

/// Den Tausch ausführen: vorbereiten, prüfen, tauschen.
pub fn tauschen(
    art: Installationsart,
    programm: &Path,
    paket: &Path,
    arbeitsordner: &Path,
    selbsttest: impl Fn(&Path) -> bool,
) -> anyhow::Result<Ergebnis> {
    if !art.tauschbar() {
        anyhow::bail!(
            "diese Installation tauscht quiver nicht selbst ({})",
            art.als_text()
        );
    }
    std::fs::create_dir_all(arbeitsordner)?;
    let neu = vorbereiten(art, paket, arbeitsordner, selbsttest)?;
    anwenden(art, programm, paket, neu)
}

/// Den zweiten Schritt allein: was [`vorbereiten`] geprüft hat, an seinen Platz
/// legen. Die alte Fassung bleibt als Sicherung liegen.
pub fn anwenden(
    art: Installationsart,
    programm: &Path,
    paket: &Path,
    neu: Option<PathBuf>,
) -> anyhow::Result<Ergebnis> {
    match art {
        Installationsart::Msi => Ok(Ergebnis::Installer {
            programm: programm.to_path_buf(),
            paket: paket.to_path_buf(),
        }),
        Installationsart::AppBundle => {
            let neu = neu.ok_or_else(|| anyhow::anyhow!("das Bündel fehlt"))?;
            // Gehört nur das Bündel dem Benutzer (die Geräteverwaltung legt es
            // nach `/Applications`), wird sein Inhalt getauscht.
            let (quelle, ziel) = if super::art::daneben_schreibbar(programm) {
                (neu, programm.to_path_buf())
            } else {
                (neu.join("Contents"), programm.join("Contents"))
            };
            let sicherung = ordner_tauschen(&quelle, &ziel)?;
            Ok(Ergebnis::Getauscht {
                programm: programm.to_path_buf(),
                ziel,
                sicherung,
            })
        }
        _ => {
            let neu = neu.ok_or_else(|| anyhow::anyhow!("die neue Fassung fehlt"))?;
            let sicherung = datei_tauschen(&neu, programm)?;
            Ok(Ergebnis::Getauscht {
                programm: programm.to_path_buf(),
                ziel: programm.to_path_buf(),
                sicherung,
            })
        }
    }
}

/// Der Programmname auf diesem System.
pub fn programmname() -> &'static str {
    if cfg!(windows) {
        "quiver.exe"
    } else {
        "quiver"
    }
}

fn selbsttest_oder_abbruch(neu: &Path, selbsttest: &impl Fn(&Path) -> bool) -> anyhow::Result<()> {
    if selbsttest(neu) {
        Ok(())
    } else {
        anyhow::bail!("die neue Fassung hat den Selbsttest nicht bestanden; nichts getauscht")
    }
}

/// Eine Datei ausführbar machen (Unix: 0755; Windows: nichts nötig).
pub(crate) fn ausfuehrbar(pfad: &Path) -> anyhow::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut rechte = std::fs::metadata(pfad)?.permissions();
        rechte.set_mode(0o755);
        std::fs::set_permissions(pfad, rechte)?;
    }
    #[cfg(not(unix))]
    {
        let _ = pfad;
    }
    Ok(())
}

/// Die Sicherung neben einer Datei: `quiver.old`, `quiver.exe.old`.
pub fn sicherung_pfad(programm: &Path) -> PathBuf {
    sicherung_pfad_mit(programm, SICHERUNG_ENDUNG)
}

/// Die Sicherung, wie sie bis 0.7 hieß (`quiver.alt`).
pub fn sicherung_pfad_alt(programm: &Path) -> PathBuf {
    sicherung_pfad_mit(programm, SICHERUNG_ENDUNG_ALT)
}

fn sicherung_pfad_mit(programm: &Path, endung: &str) -> PathBuf {
    let name = programm
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| String::from("quiver"));
    programm.with_file_name(format!("{name}.{endung}"))
}

/// Eine Datei tauschen: alte umbenennen, neue daneben legen.
///
/// Scheitert das Ablegen, kommt die alte Fassung zurück – der Ordner ist dann
/// wieder wie vorher.
pub(crate) fn datei_tauschen(neu: &Path, ziel: &Path) -> anyhow::Result<PathBuf> {
    let sicherung = sicherung_pfad(ziel);
    // Eine Sicherung von früher: sie ist nicht mehr nötig (die neue Fassung
    // lief), wird aber nur entfernt, wenn sie darf.
    if sicherung.exists() {
        let _ = std::fs::remove_file(&sicherung);
    }
    std::fs::rename(ziel, &sicherung).map_err(|fehler| {
        anyhow::anyhow!("die alte Fassung lässt sich nicht umbenennen: {fehler}")
    })?;
    let kopiert = std::fs::copy(neu, ziel)
        .map_err(|fehler| anyhow::anyhow!("die neue Fassung lässt sich nicht ablegen: {fehler}"));
    match kopiert {
        Ok(_) => {
            ausfuehrbar(ziel)?;
            Ok(sicherung)
        }
        Err(fehler) => {
            let _ = std::fs::rename(&sicherung, ziel);
            Err(fehler)
        }
    }
}

/// Ein Bündel tauschen (macOS): alten Ordner umbenennen, neuen hinstellen.
pub(crate) fn ordner_tauschen(neu: &Path, ziel: &Path) -> anyhow::Result<PathBuf> {
    let sicherung = ziel.with_file_name(format!(
        "{}.{SICHERUNG_ENDUNG}",
        ziel.file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| String::from("quiver.app"))
    ));
    if sicherung.exists() {
        let _ = std::fs::remove_dir_all(&sicherung);
    }
    std::fs::rename(ziel, &sicherung).map_err(|fehler| {
        anyhow::anyhow!("das alte Bündel lässt sich nicht umbenennen: {fehler}")
    })?;
    match std::fs::rename(neu, ziel) {
        Ok(()) => Ok(sicherung),
        Err(fehler) => {
            let _ = std::fs::rename(&sicherung, ziel);
            Err(anyhow::anyhow!(
                "das neue Bündel lässt sich nicht hinstellen: {fehler}"
            ))
        }
    }
}

// -------------------------------------------------------------- macOS/DMG

/// Das Bündel aus einem `.dmg` holen – mit Bordmitteln (`hdiutil`, `ditto`).
#[cfg(target_os = "macos")]
fn bundel_aus_dmg(dmg: &Path, arbeitsordner: &Path) -> anyhow::Result<PathBuf> {
    use std::process::Command;
    let baum = arbeitsordner.join("neu");
    std::fs::create_dir_all(&baum)?;
    let berg = arbeitsordner.join("dmg");
    std::fs::create_dir_all(&berg)?;
    let status = Command::new("hdiutil")
        .arg("attach")
        .arg("-nobrowse")
        .arg("-readonly")
        .arg("-mountpoint")
        .arg(&berg)
        .arg(dmg)
        .status()
        .map_err(|fehler| anyhow::anyhow!("hdiutil nicht verfügbar: {fehler}"))?;
    if !status.success() {
        anyhow::bail!("das .dmg lässt sich nicht einhängen");
    }
    let ergebnis = (|| {
        let bundel = std::fs::read_dir(&berg)?
            .flatten()
            .map(|eintrag| eintrag.path())
            .find(|pfad| {
                pfad.extension()
                    .is_some_and(|endung| endung.eq_ignore_ascii_case("app"))
            })
            .ok_or_else(|| anyhow::anyhow!("im .dmg liegt kein .app"))?;
        let neu = baum.join("quiver.app");
        let status = Command::new("ditto")
            .arg(&bundel)
            .arg(&neu)
            .status()
            .map_err(|fehler| anyhow::anyhow!("ditto nicht verfügbar: {fehler}"))?;
        if !status.success() {
            anyhow::bail!("das Bündel lässt sich nicht kopieren");
        }
        Ok(neu)
    })();
    let _ = Command::new("hdiutil").arg("detach").arg(&berg).status();
    ergebnis
}

/// Auf allen anderen Systemen ist ein `.dmg` kein Paket für dieses Gerät.
#[cfg(not(target_os = "macos"))]
fn bundel_aus_dmg(_dmg: &Path, _arbeitsordner: &Path) -> anyhow::Result<PathBuf> {
    anyhow::bail!("ein .dmg gibt es nur für macOS")
}

/// Ein MSI still starten: der Client beendet sich danach, das MSI ersetzt die
/// Fassung und startet ihn wieder (Restart Manager).
pub fn installer_starten(paket: &Path) -> anyhow::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let kind = std::process::Command::new("msiexec")
            .arg("/i")
            .arg(paket)
            // Still, ohne Neustart des Rechners, ohne Nachfrage.
            .arg("/qn")
            .arg("/norestart")
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|fehler| anyhow::anyhow!("msiexec lässt sich nicht starten: {fehler}"))?;
        tracing::info!(paket = %paket.display(), "MSI läuft (PID {})", kind.id());
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = paket;
        anyhow::bail!("ein MSI gibt es nur für Windows")
    }
}

/// Den Tausch mit Administratorrechten ausführen: das System zeigt seinen
/// Passwortdialog (Linux `pkexec`, macOS Administrator-Dialog, Windows UAC).
/// Wartet, bis alles fertig ist.
///
/// `sha256` ist die Prüfsumme des Pakets; jedes Skript prüft sie **als
/// Administrator noch einmal** an einer Kopie, die der Benutzer nicht mehr
/// ändern kann.
/// Ein Abbruch im Dialog ist ein Fehler mit klarem Text; das Update bleibt
/// dann angeboten. Eine Marke zum Zurückholen gibt es hier nicht: die alte
/// Fassung bleibt als `.old` liegen, gehört aber dem Administrator.
pub fn mit_rechten_einspielen(
    art: Installationsart,
    programm: &Path,
    paket: &Path,
    sha256: &str,
) -> anyhow::Result<()> {
    if !quiver_domain::updates::sha256_gueltig(sha256) {
        anyhow::bail!("die Prüfsumme des Pakets ist unlesbar");
    }
    match art {
        Installationsart::Deb | Installationsart::Rpm => linux_paket(art, paket, sha256),
        Installationsart::AppBundle => mac_buendel(programm, paket, sha256),
        Installationsart::Zip => windows_datei(programm, paket, sha256),
        _ => anyhow::bail!("diese Installation lässt sich nicht mit Rechten einspielen"),
    }
}

fn abgebrochen(status: std::process::ExitStatus, abbruch: &[i32]) -> anyhow::Error {
    if status.code().is_some_and(|code| abbruch.contains(&code)) {
        anyhow::anyhow!("Die Anmeldung wurde abgebrochen; es wurde nichts installiert.")
    } else {
        anyhow::anyhow!("Die Installation mit Administratorrechten ist fehlgeschlagen ({status}).")
    }
}

/// Das Skript für `pkexec` (Linux): kopiert das Paket in einen Ordner, den nur
/// root beschreibt, prüft es dort und installiert die Kopie. Pfad, Art und
/// Prüfsumme kommen als Argumente, nie im Text.
#[cfg(any(target_os = "linux", test))]
const LINUX_SKRIPT: &str = r#"set -eu
art="$1"; summe="$2"; quelle="$3"
ordner=$(mktemp -d)
trap 'rm -rf "$ordner"' EXIT
chmod 700 "$ordner"
ziel="$ordner/quiver.$art"
cp -- "$quelle" "$ziel"
echo "$summe  $ziel" | sha256sum -c - >/dev/null
case "$art" in
  deb) apt-get install -y "$ziel" ;;
  rpm)
    if command -v dnf >/dev/null 2>&1; then dnf install -y "$ziel"
    else rpm -U --replacepkgs "$ziel"; fi ;;
  *) exit 2 ;;
esac
"#;

#[cfg(target_os = "linux")]
fn linux_paket(art: Installationsart, paket: &Path, sha256: &str) -> anyhow::Result<()> {
    let endung = if art == Installationsart::Deb {
        "deb"
    } else {
        "rpm"
    };
    let status = std::process::Command::new("pkexec")
        .args([
            "/bin/sh",
            "-c",
            LINUX_SKRIPT,
            "quiver-update",
            endung,
            sha256,
        ])
        .arg(paket)
        .status()
        .map_err(|fehler| {
            anyhow::anyhow!(
                "pkexec lässt sich nicht starten ({fehler}); bitte das Paket von Hand einspielen"
            )
        })?;
    if status.success() {
        Ok(())
    } else {
        // pkexec: 126 = nicht berechtigt oder Dialog abgebrochen, 127 = keine Anmeldung.
        Err(abgebrochen(status, &[126, 127]))
    }
}

#[cfg(not(target_os = "linux"))]
fn linux_paket(_art: Installationsart, _paket: &Path, _sha256: &str) -> anyhow::Result<()> {
    anyhow::bail!("deb und rpm gibt es nur unter Linux")
}

#[cfg(any(target_os = "macos", test))]
/// In Einzelhochkommas für die `sh`.
fn sh_text(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

#[cfg(any(target_os = "macos", test))]
/// Das Skript für macOS: Kopie und Prüfsumme als root, dann das `.dmg`
/// einhängen, das Bündel in einen root-eigenen Ordner kopieren und
/// tauschen (die alte Fassung wird zu `<name>.old`).
fn mac_skript(buendel: &Path, dmg: &Path, sha256: &str) -> String {
    let ziel = sh_text(&buendel.to_string_lossy());
    let alt = sh_text(&format!("{}.{SICHERUNG_ENDUNG}", buendel.to_string_lossy()));
    let dmg = sh_text(&dmg.to_string_lossy());
    format!(
        "set -eu; d=$(mktemp -d); trap 'hdiutil detach \"$d/m\" >/dev/null 2>&1 || true; rm -rf \"$d\"' EXIT; \
         chmod 700 \"$d\"; cp -- {dmg} \"$d/p.dmg\"; \
         echo '{sha256}  '\"$d/p.dmg\" | shasum -a 256 -c - >/dev/null; \
         mkdir \"$d/m\"; hdiutil attach -nobrowse -readonly -mountpoint \"$d/m\" \"$d/p.dmg\" >/dev/null; \
         ditto \"$d\"/m/*.app \"$d/neu.app\"; \
         rm -rf {alt}; mv {ziel} {alt}; mv \"$d/neu.app\" {ziel}"
    )
}

#[cfg(any(target_os = "macos", test))]
/// Text für ein AppleScript-Literal in Anführungszeichen.
fn applescript_text(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(target_os = "macos")]
fn mac_buendel(buendel: &Path, dmg: &Path, sha256: &str) -> anyhow::Result<()> {
    let skript = format!(
        "do shell script {} with administrator privileges",
        applescript_text(&mac_skript(buendel, dmg, sha256))
    );
    let status = std::process::Command::new("osascript")
        .arg("-e")
        .arg(skript)
        .status()
        .map_err(|fehler| anyhow::anyhow!("osascript lässt sich nicht starten: {fehler}"))?;
    if status.success() {
        Ok(())
    } else {
        // osascript meldet „Abbrechen“ im Dialog mit Exit 1.
        Err(abgebrochen(status, &[1]))
    }
}

#[cfg(not(target_os = "macos"))]
fn mac_buendel(_buendel: &Path, _dmg: &Path, _sha256: &str) -> anyhow::Result<()> {
    anyhow::bail!("ein .dmg gibt es nur für macOS")
}

#[cfg(any(windows, test))]
/// Das PowerShell-Skript für Windows: kopiert das **Paket** in einen Ordner
/// unter `%windir%\Temp` (den ein Benutzerprozess nicht mehr ändern kann),
/// prüft dort die Prüfsumme, entpackt es dort und tauscht die Datei (die alte
/// wird zu `<name>.old`).
fn windows_skript(programm: &Path, zip: &Path, sha256: &str) -> String {
    let ps = |pfad: &Path| format!("'{}'", pfad.to_string_lossy().replace('\'', "''"));
    let alt = format!("{}.{SICHERUNG_ENDUNG}", programm.to_string_lossy());
    format!(
        "$ErrorActionPreference='Stop'; \
         $d = Join-Path $env:windir ('Temp\\quiver-' + [guid]::NewGuid()); \
         New-Item -ItemType Directory -Path $d | Out-Null; \
         try {{ \
           Copy-Item -LiteralPath {zip} -Destination \"$d\\p.zip\"; \
           if ((Get-FileHash -Algorithm SHA256 -LiteralPath \"$d\\p.zip\").Hash.ToLower() -ne '{sha256}') {{ throw 'Pruefsumme' }}; \
           Expand-Archive -LiteralPath \"$d\\p.zip\" -DestinationPath \"$d\\x\"; \
           $neu = Get-ChildItem -Path \"$d\\x\" -Recurse -Filter quiver.exe | Select-Object -First 1; \
           if (-not $neu) {{ throw 'kein Programm im Paket' }}; \
           Move-Item -Force -LiteralPath {programm} -Destination '{alt}'; \
           Copy-Item -Force -LiteralPath $neu.FullName -Destination {programm} \
         }} finally {{ Remove-Item -Recurse -Force -LiteralPath $d -ErrorAction SilentlyContinue }}",
        zip = ps(zip),
        programm = ps(programm),
        alt = alt.replace('\'', "''"),
    )
}

#[cfg(any(windows, test))]
/// PowerShell nimmt `-EncodedCommand` als Base64 von UTF-16LE.
fn windows_kodiert(skript: &str) -> String {
    use base64::Engine as _;
    let bytes: Vec<u8> = skript
        .encode_utf16()
        .flat_map(|einheit| einheit.to_le_bytes())
        .collect();
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

#[cfg(windows)]
fn windows_datei(programm: &Path, zip: &Path, sha256: &str) -> anyhow::Result<()> {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let innen = windows_kodiert(&windows_skript(programm, zip, sha256));
    // Der äußere Befehl startet den inneren erhöht (UAC) und gibt dessen Code weiter.
    let aussen = format!(
        "$p = Start-Process powershell -Verb RunAs -Wait -PassThru -WindowStyle Hidden \
         -ArgumentList '-NoProfile','-EncodedCommand','{innen}'; exit $p.ExitCode"
    );
    let status = std::process::Command::new("powershell")
        .args(["-NoProfile", "-EncodedCommand", &windows_kodiert(&aussen)])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|fehler| anyhow::anyhow!("PowerShell lässt sich nicht starten: {fehler}"))?;
    if status.success() {
        Ok(())
    } else {
        // Bricht der Benutzer die UAC ab, wirft Start-Process: Exit 1.
        Err(abgebrochen(status, &[1]))
    }
}

#[cfg(not(windows))]
fn windows_datei(_programm: &Path, _zip: &Path, _sha256: &str) -> anyhow::Result<()> {
    anyhow::bail!("diese Installationsart gibt es nur unter Windows")
}

// --------------------------------------------------- Marke und Neustart

/// Die Marke im Profil: „die neue Fassung ist getauscht und muss ihren Start
/// noch beweisen“.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Marke {
    /// Was ersetzt wurde.
    #[serde(rename = "target", alias = "ziel")]
    pub ziel: PathBuf,
    /// Die alte Fassung daneben.
    #[serde(rename = "backup", alias = "sicherung")]
    pub sicherung: PathBuf,
    /// Wie oft die neue Fassung schon starten sollte.
    #[serde(rename = "attempts", alias = "versuche", default)]
    pub versuche: u32,
}

fn marke_pfad(profil: &Path) -> PathBuf {
    // `update-pending.json` oder der alte Name `update-offen.json`.
    crate::migration::pfad(profil, MARKE)
}

/// Gehören die Pfade einer Marke zu dieser Installation?
///
/// Marke und Neustart-Bitte stehen im Profil. Wer das Profil beschreiben kann,
/// könnte dort einen beliebigen Pfad nennen – gestartet, gelöscht oder
/// überschrieben wird aber nur, was zu **dieser** Aufstellung gehört.
fn pfade_passen(marke: &Marke, eigen: &Path) -> bool {
    (marke.ziel == eigen || marke.ziel == eigen.join("Contents"))
        && (marke.sicherung == sicherung_pfad(&marke.ziel)
            || marke.sicherung == sicherung_pfad_alt(&marke.ziel))
}

/// Gehört diese Marke zur eigenen Aufstellung?
pub fn marke_gehoert_hierher(marke: &Marke) -> bool {
    pfade_passen(marke, &Aufstellung::dieses().programm)
}

/// Nach dem Tausch die Marke schreiben.
pub fn marke_schreiben(profil: &Path, ziel: &Path, sicherung: &Path) -> anyhow::Result<()> {
    let marke = Marke {
        ziel: ziel.to_path_buf(),
        sicherung: sicherung.to_path_buf(),
        versuche: 0,
    };
    let text = serde_json::to_string(&marke)?;
    crate::rechte::schreiben_atomar(&marke_pfad(profil), text.as_bytes())
}

/// Beim Start: ist die neue Fassung schon einmal **nicht** gekommen?
///
/// Der erste Start nach dem Tausch zählt eins und läuft normal weiter. Bleibt
/// die Marke danach stehen (die neue Fassung kam über diesen Punkt nicht
/// hinaus), zählt der nächste Start zwei – dann wird die alte Fassung wieder
/// hingestellt, und der Aufrufer startet sie. `Some(pfad)` ist das Programm,
/// das dafür gestartet werden soll.
pub fn rueckfall(profil: &Path, eigen: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(marke_pfad(profil)).ok()?;
    let mut marke: Marke = serde_json::from_str(&text).ok()?;
    if !pfade_passen(&marke, eigen) {
        tracing::warn!(
            "die Marke im Profil gehört nicht zu dieser Installation; sie wird nicht angefasst"
        );
        let _ = std::fs::remove_file(marke_pfad(profil));
        return None;
    }
    if marke.versuche == 0 {
        marke.versuche = 1;
        if let Ok(text) = serde_json::to_string(&marke) {
            let _ = crate::rechte::schreiben_atomar(&marke_pfad(profil), text.as_bytes());
        }
        return None;
    }
    // Zweiter Versuch: die Sicherung zurückholen.
    if !marke.sicherung.exists() {
        let _ = std::fs::remove_file(marke_pfad(profil));
        return None;
    }
    // Die kaputte Fassung wegräumen, dann die alte wieder hinstellen.
    if marke.ziel.is_dir() {
        let _ = std::fs::remove_dir_all(&marke.ziel);
        if std::fs::rename(&marke.sicherung, &marke.ziel).is_ok() {
            let _ = std::fs::remove_file(marke_pfad(profil));
            tracing::warn!(
                "die neue Fassung ist nicht gestartet; zurück auf {}",
                marke.ziel.display()
            );
            // Gestartet wird das Programm, nicht sein `Contents`.
            return Some(eigen.to_path_buf());
        }
        return None;
    }
    let _ = std::fs::remove_file(&marke.ziel);
    if std::fs::copy(&marke.sicherung, &marke.ziel).is_err() {
        return None;
    }
    let _ = ausfuehrbar(&marke.ziel);
    let _ = std::fs::remove_file(marke_pfad(profil));
    tracing::warn!(
        "die neue Fassung ist nicht gestartet; zurück auf {}",
        marke.ziel.display()
    );
    Some(marke.ziel)
}

/// Die neue Fassung hat ihren Start bewiesen: Marke und Sicherung weg.
pub fn bestaetigen(profil: &Path, eigen: &Path) {
    let Ok(text) = std::fs::read_to_string(marke_pfad(profil)) else {
        return;
    };
    if let Ok(marke) = serde_json::from_str::<Marke>(&text) {
        if pfade_passen(&marke, eigen) {
            if marke.sicherung.is_file() {
                let _ = std::fs::remove_file(&marke.sicherung);
            } else if marke.sicherung.is_dir() {
                let _ = std::fs::remove_dir_all(&marke.sicherung);
            }
        } else {
            tracing::warn!(
                "die Marke im Profil gehört nicht zu dieser Installation; die Sicherung bleibt liegen"
            );
        }
    }
    let _ = std::fs::remove_file(marke_pfad(profil));
}

/// Den Neustart vormerken: das übernimmt der nächste Start des Fensters,
/// nachdem dieser Prozess das Profil freigegeben hat.
pub fn neustart_vormerken(profil: &Path, programm: &Path) -> anyhow::Result<()> {
    let text = serde_json::to_string(&programm.to_path_buf())?;
    crate::rechte::schreiben_atomar(&neustart_pfad(profil), text.as_bytes())
}

/// `update-restart.json` oder der alte Name `update-neustart.json`.
fn neustart_pfad(profil: &Path) -> PathBuf {
    crate::migration::pfad(profil, NEUSTART)
}

/// Einen vorgemerkten Neustart übernehmen (einmal).
///
/// Nur das eigene Programm: eine Bitte um einen Start irgendeines Pfades wird
/// verworfen, ohne etwas anzufassen.
pub fn neustart_uebernehmen(profil: &Path, eigen: &Path) -> Option<PathBuf> {
    let pfad = neustart_pfad(profil);
    let text = std::fs::read_to_string(&pfad).ok()?;
    let _ = std::fs::remove_file(&pfad);
    let programm: PathBuf = serde_json::from_str(&text).ok()?;
    if programm != eigen {
        tracing::warn!(
            "die Neustart-Bitte im Profil gehört nicht zu dieser Installation; sie wird verworfen"
        );
        return None;
    }
    Some(programm)
}

#[cfg(test)]
mod tests;
