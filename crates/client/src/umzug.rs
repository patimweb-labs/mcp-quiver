// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Quiver heißt jetzt WyrmForge: der letzte Schritt dieser Reihe.
//!
//! Angeboten wird der Umzug nur, wenn der verbundene Server schon WyrmForge ist
//! (er nennt es in `GET /api/v2/sign-in-methods`) oder gar kein Server verbunden
//! ist. Solange der Server Quiver ist, bleibt alles beim Alten: seine Werkzeuge
//! heißen für WyrmForge anders.
//!
//! Auf Knopfdruck lädt Quiver das WyrmForge-Paket zur eigenen Installationsart,
//! prüft es gegen die signierte Liste, startet den Selbsttest und stellt es
//! **neben** sich. Danach startet WyrmForge mit `--von-quiver` und übernimmt das
//! Profil. Quiver und seine Daten bleiben liegen. Spätere Starte von Quiver
//! öffnen WyrmForge, solange es installiert ist.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context;
use quiver_protocol::v2;
use serde::Deserialize;

use crate::update::{
    self, art, tausch, Angebot, Aufstellung, Installationsart, UpdateLage, UpdateSchritt,
};
use crate::{netz, Innen};

mod quelle;
pub use quelle::Quelle;

/// So nennt sich der Server, auf den der Umzug wartet.
const PRODUKT: &str = "wyrmforge";
/// Mit diesem Argument übernimmt WyrmForge das Profil von Quiver.
const ARGUMENT: &str = "--von-quiver";
/// Die Marke im Profil: der Umzug ist geschehen.
const MARKE: &str = "umzug-wyrmforge";
/// So groß darf die Antwort des Servers höchstens sein.
const ANTWORT_BYTES: usize = 64 * 1024;

#[derive(Deserialize)]
struct Server {
    #[serde(default)]
    product: Option<String>,
}

/// Steht der Umzug an? `None` heißt: es geht mit den Updates von Quiver weiter.
pub(crate) async fn pruefen(
    innen: &Arc<Innen>,
    server: Option<&str>,
) -> anyhow::Result<Option<UpdateLage>> {
    let Some(quelle) = &innen.konfig.umzug_quelle else {
        return Ok(None);
    };
    if let Some(server) = server {
        if !ist_wyrmforge(&innen.http, server).await? {
            return Ok(None);
        }
    }
    let liste = quelle
        .suchen(&innen.http, crate::CLIENT_VERSION, &innen.system)
        .await?;
    let version = liste
        .neueste_version
        .clone()
        .context("WyrmForge nennt keine Version")?;
    let aufstellung = aufstellung(&innen.aufstellung, innen.konfig.vorgaben.verwaltet());
    let angebot = update::angebot_waehlen(&liste, &innen.konfig.vorgaben, &aufstellung);
    Ok(Some(UpdateLage::Umzug { version, angebot }))
}

/// Ein älterer Server kennt das Feld oder den Weg nicht: dann ist er Quiver.
async fn ist_wyrmforge(http: &reqwest::Client, server: &str) -> anyhow::Result<bool> {
    let adresse = format!("{server}{}", v2::SIGN_IN_METHODS);
    let antwort = netz::frist(http.get(&adresse))
        .send()
        .await
        .with_context(|| format!("{adresse} nicht erreichbar"))?;
    if !antwort.status().is_success() {
        return Ok(false);
    }
    let server: Server = netz::json_begrenzt(antwort, ANTWORT_BYTES).await?;
    Ok(server.product.as_deref() == Some(PRODUKT))
}

/// Die Aufstellung für WyrmForge. Es kommt neben Quiver oder in den Ordner des
/// Benutzers; Schreibrecht auf Quiver selbst braucht es dafür nicht. Nur auf
/// einem verwalteten Gerät entscheidet weiter die Verwaltung.
fn aufstellung(quiver: &Aufstellung, verwaltet: bool) -> Aufstellung {
    Aufstellung {
        schreibbar: quiver.schreibbar || !verwaltet,
        ..quiver.clone()
    }
}

/// Wo WyrmForge liegen kann, in dieser Reihenfolge: neben Quiver, sonst beim
/// Benutzer. `benutzer` ist `%LOCALAPPDATA%` (Windows) oder `$HOME`.
fn ablagen(quiver: &Aufstellung, benutzer: Option<&Path>) -> Vec<PathBuf> {
    let (name, eigen) = match quiver.art {
        Installationsart::Msi | Installationsart::Zip if cfg!(windows) => {
            ("wyrmforge.exe", "Programs/wyrmforge")
        }
        Installationsart::AppBundle => ("wyrmforge.app", "Applications"),
        Installationsart::AppImage => ("wyrmforge.AppImage", ".local/lib/wyrmforge"),
        Installationsart::Deb | Installationsart::Rpm => {
            return vec![PathBuf::from("/usr/bin/wyrmforge")]
        }
        Installationsart::Unbekannt => return Vec::new(),
        _ => ("wyrmforge", ".local/lib/wyrmforge"),
    };
    let daneben = quiver
        .programm
        .parent()
        // Ein MSI bestimmt seinen Ort selbst.
        .filter(|_| quiver.art != Installationsart::Msi)
        .map(|ordner| ordner.join(name));
    let beim_benutzer = benutzer.map(|ordner| ordner.join(eigen).join(name));
    daneben.into_iter().chain(beim_benutzer).collect()
}

fn benutzerordner() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "LOCALAPPDATA"
    } else {
        "HOME"
    };
    std::env::var_os(name)
        .filter(|wert| !wert.is_empty())
        .map(PathBuf::from)
}

/// Das Programm zu einer Ablage: im Bündel liegt es innen.
fn programm_in(ablage: &Path) -> PathBuf {
    if ablage.extension().is_some_and(|endung| endung == "app") {
        ablage.join("Contents/MacOS/wyrmforge")
    } else {
        ablage.to_path_buf()
    }
}

/// „Jetzt umziehen“: laden, prüfen, danebenstellen, Marke setzen.
pub(crate) async fn einspielen(
    innen: &Arc<Innen>,
    version: &str,
    angebot: Angebot,
) -> anyhow::Result<()> {
    let ergebnis = einspielen_mit(innen, version, angebot).await;
    innen.update_setzen(match &ergebnis {
        Ok(()) => UpdateLage::Umgezogen {
            version: version.to_string(),
        },
        Err(fehler) => UpdateLage::Fehler {
            text: format!("{fehler:#}"),
        },
    });
    ergebnis
}

async fn einspielen_mit(innen: &Arc<Innen>, version: &str, angebot: Angebot) -> anyhow::Result<()> {
    let (Angebot::Bereit { paket } | Angebot::MitRechten { paket }) = angebot else {
        anyhow::bail!("für diese Installation gibt es kein WyrmForge-Paket");
    };
    let quelle = innen
        .konfig
        .umzug_quelle
        .as_ref()
        .context("der Umzug ist hier abgeschaltet")?;
    let schritt = |schritt, anteil| innen.update_setzen(UpdateLage::Arbeit { schritt, anteil });
    schritt(UpdateSchritt::Laedt, Some(0));
    let ordner = innen
        .konfig
        .profil
        .join("updates")
        .join(format!("wyrmforge-{}", crate::version_sicher(version)));
    let datei = match update::schon_da(&paket, &ordner).await? {
        Some(datei) => datei,
        None => {
            let antwort = quelle
                .paket(&innen.http, version, &paket.name, update::PAKET_FRIST)
                .await?;
            update::paket_ablegen(antwort, &paket, &ordner, |anteil| {
                schritt(UpdateSchritt::Laedt, anteil)
            })
            .await?
        }
    };
    schritt(UpdateSchritt::Prueft, None);
    let quiver = innen.aufstellung.clone();
    let profil = innen.konfig.profil.clone();
    let arbeit = ordner.join("entpackt");
    let neu = {
        let (datei, arbeit, art) = (datei.clone(), arbeit.clone(), quiver.art);
        let name = if cfg!(windows) {
            "wyrmforge.exe"
        } else {
            "wyrmforge"
        };
        im_hintergrund(move || {
            tausch::vorbereiten_als(art, &datei, &arbeit, name, update::selbsttest)
        })
        .await?
    };
    schritt(UpdateSchritt::Tauscht, None);
    im_hintergrund(move || {
        let ablage = match neu {
            Some(neu) => danebenstellen(&neu, &quiver, benutzerordner().as_deref())?,
            None => {
                installieren(&quiver, &datei, &paket.sha256)?;
                ablagen(&quiver, benutzerordner().as_deref())
                    .into_iter()
                    .next()
                    .context("der Ort von WyrmForge ist unbekannt")?
            }
        };
        anyhow::ensure!(
            update::selbsttest(&programm_in(&ablage)),
            "WyrmForge startet nicht ({})",
            ablage.display()
        );
        if quiver.art == Installationsart::TarGz {
            if let Err(fehler) = startmenue(&arbeit, &ablage) {
                tracing::warn!("kein Startmenü-Eintrag für WyrmForge: {fehler:#}");
            }
        }
        crate::rechte::schreiben_atomar(&profil.join(MARKE), b"")
    })
    .await
}

async fn im_hintergrund<T: Send + 'static>(
    arbeit: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> anyhow::Result<T> {
    tokio::task::spawn_blocking(arbeit)
        .await
        .context("der Umzug ist abgebrochen")?
}

/// An den ersten beschreibbaren Ort legen. Ein WyrmForge, das dort schon liegt,
/// bleibt als `.old` daneben.
fn danebenstellen(
    neu: &Path,
    quiver: &Aufstellung,
    benutzer: Option<&Path>,
) -> anyhow::Result<PathBuf> {
    for ablage in ablagen(quiver, benutzer) {
        let Some(ordner) = ablage.parent() else {
            continue;
        };
        let _ = std::fs::create_dir_all(ordner);
        if !art::probe_schreibbar(ordner) {
            continue;
        }
        if neu.is_dir() {
            if ablage.exists() {
                tausch::ordner_tauschen(neu, &ablage)?;
            } else {
                std::fs::rename(neu, &ablage).context("WyrmForge lässt sich nicht ablegen")?;
            }
        } else if ablage.exists() {
            tausch::datei_tauschen(neu, &ablage)?;
        } else {
            std::fs::copy(neu, &ablage).context("WyrmForge lässt sich nicht ablegen")?;
            tausch::ausfuehrbar(&ablage)?;
        }
        return Ok(ablage);
    }
    anyhow::bail!("es gibt keinen beschreibbaren Ordner für WyrmForge")
}

/// Pakete, die das System einspielt: MSI, deb und rpm.
fn installieren(quiver: &Aufstellung, datei: &Path, sha256: &str) -> anyhow::Result<()> {
    if quiver.art != Installationsart::Msi {
        return tausch::mit_rechten_einspielen(quiver.art, &quiver.programm, datei, sha256);
    }
    let status = std::process::Command::new("msiexec")
        .arg("/i")
        .arg(datei)
        .args(["/qn", "/norestart"])
        .status()
        .context("msiexec lässt sich nicht starten")?;
    // 3010: fertig, Windows möchte irgendwann neu starten.
    anyhow::ensure!(
        matches!(status.code(), Some(0 | 3010)),
        "die Installation von WyrmForge ist gescheitert ({status})"
    );
    Ok(())
}

/// Startmenü-Eintrag und Symbole aus dem Archiv (Linux, nur `.tar.gz`; die
/// anderen Pakete bringen ihren Eintrag selbst mit).
fn startmenue(arbeit: &Path, programm: &Path) -> anyhow::Result<()> {
    let daten = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|ordner| ordner.is_absolute())
        .or_else(|| benutzerordner().map(|ordner| ordner.join(".local/share")))
        .context("kein Datenordner")?;
    startmenue_in(arbeit, programm, &daten)
}

fn startmenue_in(arbeit: &Path, programm: &Path, daten: &Path) -> anyhow::Result<()> {
    const KENNUNG: &str = "de.weppelmann.wyrmforge";
    let Some(eintrag) =
        update::entpacken::finde_datei(&arbeit.join("neu"), &format!("{KENNUNG}.desktop"))
    else {
        return Ok(());
    };
    let text: String = std::fs::read_to_string(&eintrag)?
        .lines()
        .map(|zeile| {
            if zeile.starts_with("Exec=") {
                format!("Exec=\"{}\"\n", programm.display())
            } else {
                format!("{zeile}\n")
            }
        })
        .collect();
    let apps = daten.join("applications");
    std::fs::create_dir_all(&apps)?;
    std::fs::write(apps.join(format!("{KENNUNG}.desktop")), text)?;
    // `<baum>/share/applications/x.desktop` → `<baum>/share/icons/hicolor`
    let symbole = eintrag
        .ancestors()
        .nth(2)
        .map(|share| share.join("icons/hicolor"));
    for groesse in ["32x32", "64x64", "256x256"] {
        let teil = format!("{groesse}/apps/{KENNUNG}.png");
        let Some(von) = symbole.as_ref().map(|ordner| ordner.join(&teil)) else {
            break;
        };
        let nach = daten.join("icons/hicolor").join(&teil);
        if let (true, Some(ordner)) = (von.is_file(), nach.parent()) {
            std::fs::create_dir_all(ordner)?;
            std::fs::copy(von, &nach)?;
        }
    }
    Ok(())
}

/// Das Programm von WyrmForge, wenn dieses Profil umgezogen ist. Der Pfad kommt
/// aus der eigenen Installation, nie aus einer Datei. Ist WyrmForge wieder
/// weg, startet Quiver wie früher.
pub fn nachfolger(profil: &Path, quiver: &Aufstellung) -> Option<PathBuf> {
    nachfolger_in(profil, quiver, benutzerordner().as_deref())
}

fn nachfolger_in(profil: &Path, quiver: &Aufstellung, benutzer: Option<&Path>) -> Option<PathBuf> {
    profil.join(MARKE).exists().then_some(())?;
    ablagen(quiver, benutzer)
        .iter()
        .map(|ablage| programm_in(ablage))
        .find(|programm| programm.is_file())
}

/// WyrmForge starten. Es übernimmt das Profil, sobald Quiver es freigegeben hat;
/// ist das schon geschehen, startet es einfach.
pub fn starten(programm: &Path, argumente: &[String]) -> std::io::Result<std::process::Child> {
    std::process::Command::new(programm)
        .arg(ARGUMENT)
        .args(argumente)
        .spawn()
}

#[cfg(test)]
mod tests;
