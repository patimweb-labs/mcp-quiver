// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Eine App wie ein eigenes Programm: Ablage, Icon, Eintrag im Startmenü.
//!
//! Ablage: `<daten>/mcp-quiver/apps/<id>/` mit `app.json`, `icon.png` und
//! (Spike) `token`. Den Eintrag im Startmenü gibt es im Spike nur unter Linux
//! (`~/.local/share/applications/<app-id>.desktop`); Windows (`.lnk`) und
//! macOS (`.app`) folgen.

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
            let im_startmenue = startmenue(&app.datei.id).is_some_and(|p| p.exists());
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

/// Installiert eine App: Ablage, Icon, Token (falls übergeben), Startmenü.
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
    std::fs::create_dir_all(&ordner).map_err(|e| e.to_string())?;
    let app_datei = ordner.join("app.json");
    std::fs::write(&app_datei, roh).map_err(|e| e.to_string())?;
    let (_, png) = icon_raster(&d.icon)?;
    let icon = ordner.join("icon.png");
    std::fs::write(&icon, png).map_err(|e| e.to_string())?;
    let mut geschrieben = vec![app_datei.clone(), icon.clone()];
    if let Some(token) = token {
        let pfad = ordner.join("token");
        token_schreiben(&pfad, token)?;
        geschrieben.push(pfad);
    }
    let programm = std::env::current_exe().map_err(|e| e.to_string())?;
    if let Some(pfad) = startmenue(&d.id) {
        if let Some(eltern) = pfad.parent() {
            std::fs::create_dir_all(eltern).map_err(|e| e.to_string())?;
        }
        let id_pfad = PathBuf::from(&d.id);
        let befehl: Vec<&Path> = match start {
            Start::Eigenstaendig => vec![&programm, &app_datei],
            Start::UeberClient => vec![&programm, Path::new("--app"), &id_pfad],
        };
        let eintrag = desktop_eintrag(&d.id, &d.name, &d.description, &befehl, &icon);
        std::fs::write(&pfad, eintrag).map_err(|e| e.to_string())?;
        geschrieben.push(pfad);
    }
    Ok(geschrieben)
}

/// Entfernt Ablage und Startmenü-Eintrag.
pub fn entfernen(id: &str) -> Result<(), String> {
    if let Some(pfad) = startmenue(id) {
        let _ = std::fs::remove_file(pfad);
    }
    if let Some(ordner) = ordner(id) {
        if ordner.exists() {
            std::fs::remove_dir_all(ordner).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn startmenue(id: &str) -> Option<PathBuf> {
    Some(
        dirs::data_dir()?
            .join("applications")
            .join(format!("{}.desktop", system_id(id))),
    )
}

#[cfg(not(target_os = "linux"))]
fn startmenue(_id: &str) -> Option<PathBuf> {
    // Spike: Windows (.lnk) und macOS (.app) folgen.
    None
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
}
