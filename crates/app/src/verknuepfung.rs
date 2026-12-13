// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Eine App wie ein eigenes Programm: Ablage, Icon, Eintrag im Startmenü.
//!
//! Ablage: `<daten>/mcp-quiver/apps/<id>/` mit `app.json` und `icon.png`.
//! Verknüpfung je System, alle mit derselben Kennung `system_id`:
//!
//! * Linux: `~/.local/share/applications/<system_id>.desktop`
//!   (`StartupWMClass` = `app_id` des Fensters)
//! * Windows: Startmenü `Quiver Apps\<Name>.lnk` mit Icon (`.ico`) und
//!   AppUserModelID – dieselbe setzt der Prozess der App
//! * macOS: `~/Applications/Quiver Apps/<Name>.app` mit Icon (`.icns`)
//!
//! Die Verknüpfung startet `quiver --app <id>`; die laufende Instanz öffnet
//! die App als eigenen Prozess.

use std::path::{Path, PathBuf};

use quiver_oberflaeche::egui::Color32;
use quiver_oberflaeche::thema::Thema;
use resvg::{tiny_skia, usvg};

/// Kantenlänge des gerasterten Icons.
pub const ICON_PX: u32 = 256;

/// Die Kennung der App beim System (Wayland `app_id`, X11 `WM_CLASS`,
/// Dateiname des Desktop-Eintrags) – so bekommt jede App ihr eigenes Symbol
/// in der Taskleiste.
pub fn system_id(app: &str) -> String {
    format!("de.weppelmann.quiver.app.{app}")
}

/// Der Ordner einer App.
pub fn ordner(app: &str) -> Option<PathBuf> {
    Some(
        dirs::data_local_dir()?
            .join("mcp-quiver")
            .join("apps")
            .join(app),
    )
}

/// Das Lucide-Zeichen zu einem Namen; Unbekanntes wird `package`.
fn zeichen(name: &str) -> &'static str {
    crate::stil::icon_svg(name)
        .or_else(|| crate::stil::icon_svg("package"))
        .and_then(|svg| std::str::from_utf8(svg).ok())
        .unwrap_or_default()
}

fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// Das App-Icon als SVG: das Zeichen in `text_on_accent` auf einer Kachel in
/// `accent_default` – aus den Tokens, wie das Quiver-Logo.
pub fn icon_svg(name: &str) -> String {
    let f = Thema::Dunkel.farben();
    // Nur die Pfade des Zeichens; Strichfarbe und -stärke setzt die Hülle.
    let roh = zeichen(name).trim();
    let innen = roh
        .find('>')
        .map(|i| &roh[i + 1..])
        .unwrap_or("")
        .trim_end_matches("</svg>");
    // Kachel 24×24 mit Radius 5, das Zeichen auf 60 % in der Mitte.
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{ICON_PX}\" height=\"{ICON_PX}\" viewBox=\"0 0 24 24\">\
         <rect width=\"24\" height=\"24\" rx=\"5\" fill=\"{kachel}\"/>\
         <svg x=\"4.8\" y=\"4.8\" width=\"14.4\" height=\"14.4\" viewBox=\"0 0 24 24\" fill=\"none\" \
         stroke=\"{strich}\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{innen}</svg></svg>",
        kachel = hex(f.accent_default),
        strich = hex(f.text_on_accent),
    )
}

/// Das Icon gerastert: RGBA (nicht vormultipliziert) und PNG.
pub fn icon_raster(name: &str) -> Result<(Vec<u8>, Vec<u8>), String> {
    let baum = usvg::Tree::from_str(&icon_svg(name), &usvg::Options::default())
        .map_err(|e| e.to_string())?;
    let mut bild = tiny_skia::Pixmap::new(ICON_PX, ICON_PX).ok_or("Icon: kein Speicher")?;
    resvg::render(&baum, tiny_skia::Transform::default(), &mut bild.as_mut());
    let rgba = bild
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    let png = bild.encode_png().map_err(|e| e.to_string())?;
    Ok((rgba, png))
}

/// Ein Wert für eine Zeile im Desktop-Eintrag: in Anführungszeichen, mit
/// den Zeichen maskiert, die die Spezifikation verlangt.
fn exec_wert(pfad: &Path) -> String {
    let roh = pfad.to_string_lossy();
    let mut aus = String::from("\"");
    for c in roh.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            aus.push('\\');
        }
        if c == '%' {
            aus.push('%');
        }
        aus.push(c);
    }
    aus.push('"');
    aus
}

/// Der Desktop-Eintrag (freedesktop.org) einer App. `befehl` ist das
/// Programm samt Argumenten, jedes für sich maskiert.
pub fn desktop_eintrag(
    id: &str,
    name: &str,
    beschreibung: &str,
    befehl: &[&Path],
    icon: &Path,
) -> String {
    let ohne_umbruch = |s: &str| s.replace(['\n', '\r'], " ");
    let exec: Vec<String> = befehl.iter().map(|teil| exec_wert(teil)).collect();
    format!(
        "[Desktop Entry]\nType=Application\nName={}\nComment={}\nExec={}\nIcon={}\nStartupWMClass={}\nTerminal=false\nCategories=Office;\n",
        ohne_umbruch(name),
        ohne_umbruch(beschreibung),
        exec.join(" "),
        icon.to_string_lossy(),
        system_id(id),
    )
}

/// Wie die App gestartet wird.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// `quiver-app <app.json>` – eigenständig, Token aus Datei oder Umgebung.
    Eigenstaendig,
    /// `quiver --app <id>` – der Quiver-Client öffnet sie und meldet sie an.
    UeberClient,
}

/// Fenster-Eigenschaften einer App: Titel, Größe, eigenes Icon, `app_id`.
pub fn viewport(app: &crate::paket::App) -> quiver_oberflaeche::egui::ViewportBuilder {
    use quiver_oberflaeche::egui;
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(&app.datei.name)
        .with_app_id(system_id(&app.datei.id))
        .with_inner_size([1100.0, 720.0])
        .with_min_inner_size([640.0, 420.0]);
    if let Ok((rgba, _)) = icon_raster(&app.datei.icon) {
        viewport = viewport.with_icon(std::sync::Arc::new(egui::IconData {
            rgba,
            width: ICON_PX,
            height: ICON_PX,
        }));
    }
    viewport
}

/// Eine installierte App: gelesen aus ihrem Ordner.
pub struct Installiert {
    pub app: crate::paket::App,
    pub ordner: PathBuf,
    /// Steht ein Eintrag im Startmenü?
    pub im_startmenue: bool,
}

/// Alle installierten Apps, nach Name. Unlesbare werden übersprungen.
pub fn liste() -> Vec<Installiert> {
    let Some(wurzel) = dirs::data_local_dir().map(|d| d.join("mcp-quiver").join("apps")) else {
        return Vec::new();
    };
    let mut aus: Vec<Installiert> = std::fs::read_dir(&wurzel)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let ordner = e.path();
            let roh = std::fs::read_to_string(ordner.join("app.json")).ok()?;
            let app = crate::paket::lesen(&roh).ok()?;
            let im_startmenue =
                startmenue(&app.datei.id, &app.datei.name).is_some_and(|p| p.exists());
            Some(Installiert {
                app,
                ordner,
                im_startmenue,
            })
        })
        .collect();
    aus.sort_by(|a, b| {
        a.app
            .datei
            .name
            .to_lowercase()
            .cmp(&b.app.datei.name.to_lowercase())
    });
    aus
}

/// Eine installierte App lesen.
pub fn lesen(id: &str) -> Result<crate::paket::App, String> {
    if !gueltige_id(id) {
        return Err(format!("„{id}“ ist keine gültige App-Kennung"));
    }
    let pfad = ordner(id).ok_or("kein Datenordner")?.join("app.json");
    let roh = std::fs::read_to_string(&pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    crate::paket::lesen(&roh)
}

/// Kennungen sind kurz und harmlos: Kleinbuchstaben, Ziffern, Bindestrich.
pub fn gueltige_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Installiert eine App: Ablage, Icon, Token (falls übergeben), Verknüpfung
/// im Startmenü (Linux), Startmenü (Windows) oder `~/Applications` (macOS).
pub fn installieren(roh: &str, token: Option<&str>, start: Start) -> Result<Vec<PathBuf>, String> {
    let app = crate::paket::lesen(roh)?;
    let d = &app.datei;
    if !gueltige_id(&d.id) {
        return Err(format!(
            "„{}“ ist keine gültige App-Kennung (a–z, 0–9, -)",
            d.id
        ));
    }
    let ordner = ordner(&d.id).ok_or("kein Datenordner")?;
    // Eine ältere Fassung kann einen anderen Namen (also eine andere
    // Verknüpfung) haben: die alte zuerst weg.
    if let Ok(alt) = lesen(&d.id) {
        if alt.datei.name != d.name {
            verknuepfung_entfernen(&d.id, &alt.datei.name);
        }
    }
    std::fs::create_dir_all(&ordner).map_err(|e| e.to_string())?;
    let app_datei = ordner.join("app.json");
    std::fs::write(&app_datei, roh).map_err(|e| e.to_string())?;
    let (_, png) = icon_raster(&d.icon)?;
    let icon = ordner.join("icon.png");
    std::fs::write(&icon, &png).map_err(|e| e.to_string())?;
    let mut geschrieben = vec![app_datei.clone(), icon.clone()];
    if let Some(token) = token {
        let pfad = ordner.join("token");
        token_schreiben(&pfad, token)?;
        geschrieben.push(pfad);
    }
    let programm = std::env::current_exe().map_err(|e| e.to_string())?;
    let id_pfad = PathBuf::from(&d.id);
    let befehl: Vec<&Path> = match start {
        Start::Eigenstaendig => vec![&programm, &app_datei],
        Start::UeberClient => vec![&programm, Path::new("--app"), &id_pfad],
    };
    if let Some(pfad) = startmenue(&d.id, &d.name) {
        verknuepfung_schreiben(&pfad, &app, &befehl, &ordner, &png)?;
        geschrieben.push(pfad);
    }
    Ok(geschrieben)
}

/// Entfernt Ablage und Verknüpfung.
pub fn entfernen(id: &str) -> Result<(), String> {
    if !gueltige_id(id) {
        return Err(format!("„{id}“ ist keine gültige App-Kennung"));
    }
    let name = lesen(id)
        .map(|app| app.datei.name)
        .unwrap_or_else(|_| id.to_string());
    verknuepfung_entfernen(id, &name);
    if let Some(ordner) = ordner(id) {
        if ordner.exists() {
            std::fs::remove_dir_all(ordner).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn verknuepfung_entfernen(id: &str, name: &str) {
    if let Some(pfad) = startmenue(id, name) {
        if pfad.is_dir() {
            let _ = std::fs::remove_dir_all(&pfad);
        } else {
            let _ = std::fs::remove_file(&pfad);
        }
    }
}

/// Ein Name als Datei- oder Ordnername auf allen drei Systemen: ohne
/// `<>:"/\|?*`, ohne Steuerzeichen, ohne Punkt oder Leerzeichen am Ende.
pub fn dateiname(name: &str, ersatz: &str) -> String {
    let sauber: String = name
        .chars()
        .filter(|c| !c.is_control())
        .map(|c| if "<>:\"/\\|?*".contains(c) { '-' } else { c })
        .collect();
    let sauber = sauber.trim().trim_end_matches(['.', ' ']).to_string();
    if sauber.is_empty() {
        ersatz.to_string()
    } else {
        sauber.chars().take(80).collect()
    }
}

/// Wo die Verknüpfung einer App liegt.
fn startmenue(id: &str, name: &str) -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        // %APPDATA%\Microsoft\Windows\Start Menu\Programs\Quiver Apps\<Name>.lnk
        Some(
            dirs::data_dir()?
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join("Quiver Apps")
                .join(format!("{}.lnk", dateiname(name, id))),
        )
    } else if cfg!(target_os = "macos") {
        Some(
            dirs::home_dir()?
                .join("Applications")
                .join("Quiver Apps")
                .join(format!("{}.app", dateiname(name, id))),
        )
    } else {
        Some(
            dirs::data_dir()?
                .join("applications")
                .join(format!("{}.desktop", system_id(id))),
        )
    }
}

fn verknuepfung_schreiben(
    pfad: &Path,
    app: &crate::paket::App,
    befehl: &[&Path],
    ordner: &Path,
    png: &[u8],
) -> Result<(), String> {
    let d = &app.datei;
    if let Some(eltern) = pfad.parent() {
        std::fs::create_dir_all(eltern).map_err(|e| e.to_string())?;
    }
    if cfg!(target_os = "windows") {
        let ico = ordner.join("icon.ico");
        std::fs::write(&ico, ico_aus_png(png, ICON_PX)).map_err(|e| e.to_string())?;
        windows_verknuepfung(pfad, &d.id, &d.description, befehl, &ico)
    } else if cfg!(target_os = "macos") {
        mac_buendel(pfad, &d.id, &d.name, befehl, png)
    } else {
        let eintrag = desktop_eintrag(
            &d.id,
            &d.name,
            &d.description,
            befehl,
            &ordner.join("icon.png"),
        );
        std::fs::write(pfad, eintrag).map_err(|e| e.to_string())
    }
}

/// Eine `.ico`-Datei mit einem PNG darin (seit Windows Vista erlaubt).
pub fn ico_aus_png(png: &[u8], px: u32) -> Vec<u8> {
    let seite = if px >= 256 { 0 } else { px as u8 };
    let mut aus = Vec::with_capacity(22 + png.len());
    aus.extend_from_slice(&[0, 0, 1, 0, 1, 0]); // ICONDIR: Typ 1, ein Bild
    aus.extend_from_slice(&[seite, seite, 0, 0]); // Breite, Höhe, Farben, frei
    aus.extend_from_slice(&1u16.to_le_bytes()); // Ebenen
    aus.extend_from_slice(&32u16.to_le_bytes()); // Bit je Pixel
    aus.extend_from_slice(&(png.len() as u32).to_le_bytes());
    aus.extend_from_slice(&22u32.to_le_bytes()); // Beginn der Daten
    aus.extend_from_slice(png);
    aus
}

/// Eine `.icns`-Datei mit dem 256-px-PNG (`ic08`).
pub fn icns_aus_png(png: &[u8]) -> Vec<u8> {
    let eintrag = 8 + png.len() as u32;
    let mut aus = Vec::with_capacity(16 + png.len());
    aus.extend_from_slice(b"icns");
    aus.extend_from_slice(&(8 + eintrag).to_be_bytes());
    aus.extend_from_slice(b"ic08");
    aus.extend_from_slice(&eintrag.to_be_bytes());
    aus.extend_from_slice(png);
    aus
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Ein kleines macOS-Bündel: `Info.plist`, ein Startskript, das Icon. Das
/// Skript ruft `quiver --app <id>`; das Fenster der App gehört dann zu einem
/// eigenen Prozess mit eigenem Dock-Symbol.
pub fn mac_buendel(
    ziel: &Path,
    id: &str,
    name: &str,
    befehl: &[&Path],
    png: &[u8],
) -> Result<(), String> {
    let inhalt = ziel.join("Contents");
    let macos = inhalt.join("MacOS");
    let resources = inhalt.join("Resources");
    for ordner in [&macos, &resources] {
        std::fs::create_dir_all(ordner).map_err(|e| e.to_string())?;
    }
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n<dict>\n\
  <key>CFBundleExecutable</key><string>start</string>\n\
  <key>CFBundleIdentifier</key><string>{}</string>\n\
  <key>CFBundleName</key><string>{}</string>\n\
  <key>CFBundleDisplayName</key><string>{}</string>\n\
  <key>CFBundleIconFile</key><string>icon</string>\n\
  <key>CFBundlePackageType</key><string>APPL</string>\n\
  <key>CFBundleShortVersionString</key><string>1.0</string>\n\
  <key>LSUIElement</key><true/>\n\
</dict>\n</plist>\n",
        xml(&system_id(id)),
        xml(name),
        xml(name),
    );
    std::fs::write(inhalt.join("Info.plist"), plist).map_err(|e| e.to_string())?;
    let teile: Vec<String> = befehl.iter().map(|t| shell_wert(t)).collect();
    let skript = format!("#!/bin/sh\nexec {}\n", teile.join(" "));
    let start = macos.join("start");
    std::fs::write(&start, skript).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&start, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
    }
    std::fs::write(resources.join("icon.icns"), icns_aus_png(png)).map_err(|e| e.to_string())
}

/// Ein Wert für `sh`: in einfachen Anführungszeichen, `'` maskiert.
fn shell_wert(pfad: &Path) -> String {
    format!("'{}'", pfad.to_string_lossy().replace('\'', "'\\''"))
}

#[cfg(target_os = "windows")]
fn windows_verknuepfung(
    pfad: &Path,
    id: &str,
    beschreibung: &str,
    befehl: &[&Path],
    ico: &Path,
) -> Result<(), String> {
    windows_lnk::schreiben(pfad, &system_id(id), beschreibung, befehl, ico)
        .map_err(|e| format!("Verknüpfung nicht schreibbar: {e}"))
}

#[cfg(not(target_os = "windows"))]
fn windows_verknuepfung(
    _pfad: &Path,
    _id: &str,
    _beschreibung: &str,
    _befehl: &[&Path],
    _ico: &Path,
) -> Result<(), String> {
    Err("nur unter Windows".into())
}

/// Die Kennung dieses Prozesses bei Windows (AppUserModelID): so bekommt die
/// App eine eigene Gruppe in der Taskleiste – mit ihrem Icon, anheftbar über
/// die Verknüpfung, die dieselbe Kennung trägt. Anderswo nichts zu tun:
/// Wayland und X11 nehmen die `app_id` des Fensters, macOS den Prozess.
pub fn prozess_kennung_setzen(id: &str) {
    #[cfg(target_os = "windows")]
    windows_lnk::prozess_kennung(&system_id(id));
    #[cfg(not(target_os = "windows"))]
    let _ = id;
}

#[cfg(target_os = "windows")]
mod windows_lnk {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows::core::{Interface, HSTRING, PCWSTR};
    use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
    use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::Win32::UI::Shell::{
        IShellLinkW, SetCurrentProcessExplicitAppUserModelID, ShellLink,
    };

    fn breit(text: &std::ffi::OsStr) -> Vec<u16> {
        text.encode_wide().chain(Some(0)).collect()
    }

    /// Argumente nach den Regeln von `CommandLineToArgvW`.
    fn argument(pfad: &Path) -> String {
        let roh = pfad.to_string_lossy();
        if !roh.is_empty() && !roh.contains([' ', '\t', '"']) {
            return roh.into_owned();
        }
        let mut aus = String::from('"');
        let mut schraeg = 0;
        for c in roh.chars() {
            match c {
                '\\' => schraeg += 1,
                '"' => {
                    aus.push_str(&"\\".repeat(schraeg * 2 + 1));
                    aus.push('"');
                    schraeg = 0;
                }
                _ => {
                    aus.push_str(&"\\".repeat(schraeg));
                    aus.push(c);
                    schraeg = 0;
                }
            }
        }
        aus.push_str(&"\\".repeat(schraeg * 2));
        aus.push('"');
        aus
    }

    pub fn schreiben(
        pfad: &Path,
        kennung: &str,
        beschreibung: &str,
        befehl: &[&Path],
        ico: &Path,
    ) -> windows::core::Result<()> {
        let (programm, rest) = befehl.split_first().expect("Programm");
        let argumente: Vec<String> = rest.iter().map(|a| argument(a)).collect();
        unsafe {
            // Schon initialisiert (eframe, OLE) ist kein Fehler.
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let programm_w = breit(programm.as_os_str());
            link.SetPath(PCWSTR(programm_w.as_ptr()))?;
            link.SetArguments(&HSTRING::from(argumente.join(" ")))?;
            link.SetDescription(&HSTRING::from(beschreibung))?;
            let ico_w = breit(ico.as_os_str());
            link.SetIconLocation(PCWSTR(ico_w.as_ptr()), 0)?;
            let speicher: IPropertyStore = link.cast()?;
            let wert = PROPVARIANT::from(kennung);
            speicher.SetValue(&PKEY_AppUserModel_ID, &wert)?;
            speicher.Commit()?;
            let datei: IPersistFile = link.cast()?;
            let pfad_w = breit(pfad.as_os_str());
            datei.Save(PCWSTR(pfad_w.as_ptr()), true)?;
        }
        Ok(())
    }

    pub fn prozess_kennung(kennung: &str) {
        unsafe {
            if let Err(fehler) = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(kennung)) {
                tracing::warn!("AppUserModelID nicht setzbar: {fehler}");
            }
        }
    }
}

#[cfg(unix)]
fn token_schreiben(pfad: &Path, token: &str) -> Result<(), String> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut datei = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(pfad)
        .map_err(|e| e.to_string())?;
    datei
        .write_all(token.trim().as_bytes())
        .map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn token_schreiben(pfad: &Path, token: &str) -> Result<(), String> {
    std::fs::write(pfad, token.trim()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_wird_gerastert_und_die_ecke_ist_durchsichtig() {
        let (rgba, png) = icon_raster("mail").expect("Icon");
        assert_eq!(rgba.len(), (ICON_PX * ICON_PX * 4) as usize);
        assert_eq!(rgba[3], 0, "Ecke oben links durchsichtig (abgerundet)");
        let mitte = ((ICON_PX / 2 * ICON_PX + 8) * 4) as usize;
        assert_eq!(rgba[mitte + 3], 255, "Kachel deckend");
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        assert!(icon_raster("gibtsnicht").is_ok(), "Rückfall auf package");
    }

    #[test]
    fn desktop_eintrag_maskiert_und_kennt_die_app() {
        let e = desktop_eintrag(
            "mini-mail",
            "Mini\nMail",
            "Test",
            &[
                Path::new("/opt/q $x/quiver-app"),
                Path::new("/home/a/100%/app.json"),
            ],
            Path::new("/home/a/icon.png"),
        );
        assert!(e.contains("Name=Mini Mail\n"), "{e}");
        assert!(
            e.contains("Exec=\"/opt/q \\$x/quiver-app\" \"/home/a/100%%/app.json\"\n"),
            "{e}"
        );
        assert!(
            e.contains("StartupWMClass=de.weppelmann.quiver.app.mini-mail\n"),
            "{e}"
        );
        let ueber_client = desktop_eintrag(
            "mini-mail",
            "Mini-Mail",
            "",
            &[
                Path::new("/usr/bin/quiver"),
                Path::new("--app"),
                Path::new("mini-mail"),
            ],
            Path::new("/i.png"),
        );
        assert!(
            ueber_client.contains("Exec=\"/usr/bin/quiver\" \"--app\" \"mini-mail\"\n"),
            "{ueber_client}"
        );
    }

    #[test]
    fn nur_harmlose_kennungen() {
        assert!(gueltige_id("mini-mail"));
        assert!(gueltige_id("sap-2"));
        for falsch in ["", "../x", "Mini", "a b", "a/b", &"x".repeat(65)] {
            assert!(!gueltige_id(falsch), "{falsch}");
        }
    }

    #[test]
    fn dateinamen_gehen_auf_allen_systemen() {
        assert_eq!(dateiname("Mini-Mail", "x"), "Mini-Mail");
        assert_eq!(dateiname("SAP: Umsatz/Q1?", "x"), "SAP- Umsatz-Q1-");
        assert_eq!(dateiname("Bericht. ", "x"), "Bericht");
        assert_eq!(dateiname(" \n ", "ersatz"), "ersatz");
    }

    #[test]
    fn ico_und_icns_tragen_das_png() {
        let png = b"\x89PNGdaten".to_vec();
        let ico = ico_aus_png(&png, 256);
        assert_eq!(&ico[..6], &[0, 0, 1, 0, 1, 0]);
        assert_eq!(ico[6], 0, "256 px steht als 0");
        assert_eq!(
            u32::from_le_bytes(ico[14..18].try_into().unwrap()),
            png.len() as u32
        );
        assert_eq!(u32::from_le_bytes(ico[18..22].try_into().unwrap()), 22);
        assert!(ico.ends_with(&png));

        let icns = icns_aus_png(&png);
        assert_eq!(&icns[..4], b"icns");
        assert_eq!(
            u32::from_be_bytes(icns[4..8].try_into().unwrap()) as usize,
            icns.len()
        );
        assert_eq!(&icns[8..12], b"ic08");
        assert!(icns.ends_with(&png));
    }

    #[test]
    fn das_mac_buendel_startet_quiver_mit_der_app() {
        let ziel = std::env::temp_dir().join(format!("quiver-buendel-{}", std::process::id()));
        let buendel = ziel.join("Mini & Mail.app");
        mac_buendel(
            &buendel,
            "mini-mail",
            "Mini & Mail",
            &[
                Path::new("/Applications/Quiver.app/Contents/MacOS/quiver"),
                Path::new("--app"),
                Path::new("mini-mail"),
            ],
            b"png",
        )
        .expect("Bündel");
        let plist = std::fs::read_to_string(buendel.join("Contents/Info.plist")).unwrap();
        assert!(plist.contains("<string>de.weppelmann.quiver.app.mini-mail</string>"));
        assert!(plist.contains("<string>Mini &amp; Mail</string>"));
        let skript = std::fs::read_to_string(buendel.join("Contents/MacOS/start")).unwrap();
        assert_eq!(
            skript,
            "#!/bin/sh\nexec '/Applications/Quiver.app/Contents/MacOS/quiver' '--app' 'mini-mail'\n"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let modus = std::fs::metadata(buendel.join("Contents/MacOS/start"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(modus & 0o111, 0o111, "ausführbar");
        }
        assert!(buendel.join("Contents/Resources/icon.icns").exists());
        std::fs::remove_dir_all(ziel).ok();
    }
}
