// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Nur eine Instanz je Gerät.
//!
//! Ein zweiter Start (Doppelklick im Dock, im Menü, in der Shell) soll nicht
//! zwei Kerne und zwei Tray-Symbole erzeugen, sondern das Fenster der
//! laufenden Instanz zeigen — und sich selbst beenden.
//!
//! Erkannt wird die laufende Instanz an einer **Sperrdatei** im Profil
//! (`<profil>/instance.lock`, Paket 3): wer sie sperren kann, ist die erste
//! Instanz. Daneben steht `<profil>/instance.port` mit dem Port, auf dem sie
//! lauscht — der wird **frei gewählt** (Port 0) und ist nur zum Zeigen da,
//! nicht zum Erkennen. Der frühere Weg über „MCP-Port + 1“ war falsch: er
//! kollidierte mit einem anderen Programm auf diesem Port und sagte nichts
//! über das Profil.
//!
//! Der Port steht in einer **eigenen** Datei, nicht in der gesperrten: Windows
//! sperrt verpflichtend, und zwar für jede fremde Hand — auch im selben
//! Prozess. Wer in die gesperrte Datei schriebe oder sie läse, bekäme dort
//! eine Sperrverletzung; die zweite Instanz könnte den Port also nie lesen.
//!
//! Über den Port kommt genau eine Zeile Text („zeigen“), keine Token-Wache,
//! kein Zugriff auf Werkzeuge oder Daten. Je Verbindung gibt es eine Frist von
//! [`ANNAHME_FRIST`], und höchstens [`VERBINDUNGEN_MAX`] Verbindungen werden
//! gleichzeitig angenommen — wer den Port belegt, soll den Client nicht mit
//! offenen Verbindungen ausbremsen können.

use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::tray::TrayZustand;

/// So lange darf eine Verbindung auf ihre Anfrage warten.
pub const ANNAHME_FRIST: Duration = Duration::from_millis(500);
/// So viele Verbindungen werden gleichzeitig angenommen.
pub const VERBINDUNGEN_MAX: usize = 8;
/// Die Sperrdatei im Profil: sie ist die Kennung „hier läuft eine Instanz“.
pub const SPERRE: &str = quiver_client::migration::INSTANCE_LOCK;
/// Der Port der laufenden Instanz. Bewusst **nicht** gesperrt: nur so kommt
/// die zweite Instanz an ihn heran (siehe Modulkopf).
pub const PORT: &str = quiver_client::migration::INSTANCE_PORT;
/// Die Namen bis 0.7. Der neue Client muss auch eine **alte** laufende
/// Instanz erkennen – sonst liefen nach einem Update zwei.
pub const ALTE_SPERRE: &str = quiver_client::migration::INSTANCE_LOCK_ALT;
pub const ALTER_PORT: &str = quiver_client::migration::INSTANCE_PORT_ALT;

/// Was die zweite Instanz schickt.
const ANFORDERUNG: &str = "zeigen";
/// Davor steht die Kennung einer App, die geöffnet werden soll.
const APP_ANFORDERUNG: &str = "app ";

/// Der Wächter der laufenden Instanz. Er lebt so lange wie das Programm; sein
/// Faden horcht im Hintergrund auf Anfragen und schickt dann
/// [`crate::tray::Befehl::Zeigen`].
#[derive(Debug)]
pub struct Waechter {
    adresse: SocketAddr,
    /// Die Sperre des Profils – sie fällt mit dem Wächter.
    _sperre: std::fs::File,
}

impl Waechter {
    /// Die Sperrdatei belegen und den Horchfaden starten. Ein Fehler heißt:
    /// es läuft schon eine Instanz auf diesem Profil.
    pub fn belegen(profil: &Path, zustand: TrayZustand) -> std::io::Result<Self> {
        std::fs::create_dir_all(profil)?;
        let pfad = sperrpfad(profil);
        let datei = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&pfad)?;
        if datei.try_lock().is_err() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AddrInUse,
                "es läuft schon eine Instanz für dieses Profil",
            ));
        }
        // Port frei wählen: nur zum Zeigen, nie zum Erkennen. Er landet in
        // einer eigenen Datei — die gesperrte bleibt unberührt (Modulkopf).
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))?;
        let adresse = listener.local_addr()?;
        schreibe_port(&portpfad(profil), adresse.port())?;

        let offen = Arc::new(AtomicUsize::new(0));
        std::thread::spawn(move || {
            for strom in listener.incoming() {
                let Ok(strom) = strom else { continue };
                if offen.load(Ordering::SeqCst) >= VERBINDUNGEN_MAX {
                    // Zu viele gleichzeitig: sofort schließen, nicht warten.
                    continue;
                }
                offen.fetch_add(1, Ordering::SeqCst);
                let zustand = zustand.clone();
                let offen = offen.clone();
                std::thread::spawn(move || {
                    bedienen(strom, &zustand);
                    offen.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });

        Ok(Self {
            adresse,
            _sperre: datei,
        })
    }

    pub fn adresse(&self) -> SocketAddr {
        self.adresse
    }
}

/// Eine Anfrage bedienen: 500 ms Frist, dann zu.
fn bedienen(strom: TcpStream, zustand: &TrayZustand) {
    let _ = strom.set_read_timeout(Some(ANNAHME_FRIST));
    let _ = strom.set_write_timeout(Some(ANNAHME_FRIST));
    if let Some(befehl) = anfrage_lesen(&strom).as_deref().and_then(befehl_aus) {
        zustand.senden(befehl);
        let _ = (&strom).write_all(b"ok\n");
    }
}

/// Was eine Zeile bedeutet: „zeigen“ oder „app <id>“ mit harmloser Kennung.
/// Alles andere ist nichts.
fn befehl_aus(zeile: &str) -> Option<crate::tray::Befehl> {
    if zeile == ANFORDERUNG {
        return Some(crate::tray::Befehl::Zeigen);
    }
    let id = zeile.strip_prefix(APP_ANFORDERUNG)?;
    quiver_app::verknuepfung::gueltige_id(id)
        .then(|| crate::tray::Befehl::AppOeffnen(id.to_string()))
}

/// Der laufenden Instanz sagen: „diese App öffnen“. Wie [`zeigen_anfordern`].
pub fn app_anfordern(profil: &Path, id: &str) -> std::io::Result<()> {
    if !quiver_app::verknuepfung::gueltige_id(id) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "keine gültige App-Kennung",
        ));
    }
    anfordern_ueber(profil, SPERRE, PORT, &format!("{APP_ANFORDERUNG}{id}"))
}

/// Der laufenden Instanz sagen: „Fenster zeigen“. `Ok`, wenn sie antwortet;
/// ein Fehler heißt: es läuft keine.
///
/// Der Port kommt aus der Sperrdatei. Fehlt sie oder ist sie frei, läuft
/// niemand – dann wird auch nichts angefasst. Geprüft wird zuerst der neue
/// Name, dann der alte aus 0.7: nach einem Update darf nie eine zweite
/// Instanz neben einer alten laufen.
pub fn zeigen_anfordern(profil: &Path) -> std::io::Result<()> {
    match zeigen_ueber(profil, SPERRE, PORT) {
        Ok(()) => Ok(()),
        Err(fehler) => zeigen_ueber(profil, ALTE_SPERRE, ALTER_PORT).map_err(|_| fehler),
    }
}

/// Wie [`zeigen_anfordern`], mit ausdrücklichen Dateinamen.
fn zeigen_ueber(profil: &Path, sperre: &str, port: &str) -> std::io::Result<()> {
    anfordern_ueber(profil, sperre, port, ANFORDERUNG)
}

/// Eine Zeile an die laufende Instanz, falls es eine gibt.
fn anfordern_ueber(profil: &Path, sperre: &str, port: &str, zeile: &str) -> std::io::Result<()> {
    let pfad = profil.join(sperre);
    if !pfad.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "keine Sperrdatei",
        ));
    }
    let datei = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&pfad)?;
    match datei.try_lock() {
        // Free: es läuft keine Instanz.
        Ok(()) => {
            let _ = datei.unlock();
            Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "die Sperre ist frei",
            ))
        }
        Err(std::fs::TryLockError::WouldBlock) => {
            let port = port_aus_datei(&profil.join(port))?;
            senden_an(port, zeile)
        }
        Err(std::fs::TryLockError::Error(fehler)) => Err(fehler),
    }
}

/// Den Port aus der Portdatei lesen.
pub fn port_aus_sperre(profil: &Path) -> Option<u16> {
    port_aus_datei(&portpfad(profil)).ok()
}

fn senden_an(port: u16, zeile: &str) -> std::io::Result<()> {
    let adresse = SocketAddr::from(([127, 0, 0, 1], port));
    let mut strom = TcpStream::connect_timeout(&adresse, Duration::from_secs(2))?;
    strom.set_read_timeout(Some(Duration::from_secs(2)))?;
    strom.set_write_timeout(Some(Duration::from_secs(2)))?;
    strom.write_all(format!("{zeile}\n").as_bytes())?;
    strom.flush()?;
    // Die Antwort abwarten: erst dann hat die andere Instanz den Befehl.
    let mut antwort = String::new();
    let mut leser = BufReader::new(&strom);
    leser.read_line(&mut antwort)?;
    if antwort.trim() == "ok" {
        Ok(())
    } else {
        Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "keine Antwort",
        ))
    }
}

fn anfrage_lesen(strom: &TcpStream) -> Option<String> {
    let mut zeile = String::new();
    BufReader::new(strom).read_line(&mut zeile).ok()?;
    Some(zeile.trim().to_string())
}

fn sperrpfad(profil: &Path) -> PathBuf {
    // `instance.lock` – oder der alte Name, wenn der Umzug nicht ging.
    quiver_client::migration::pfad(profil, SPERRE)
}

fn portpfad(profil: &Path) -> PathBuf {
    // Der Port gehört zum Namen der Sperre: sonst sucht die zweite Instanz ihn
    // unter dem anderen Namen und sähe die laufende Instanz nicht.
    if sperrpfad(profil) == profil.join(SPERRE) {
        profil.join(PORT)
    } else {
        profil.join(ALTER_PORT)
    }
}

/// Den Port schreiben (nur den Port, sonst nichts). Über eine Zwischendatei
/// und ein Umbenennen: eine halb geschriebene Zahl läse niemand gern.
fn schreibe_port(pfad: &Path, port: u16) -> std::io::Result<()> {
    let zwischen = pfad.with_extension("port.neu");
    std::fs::write(&zwischen, format!("{port}\n"))?;
    if let Err(fehler) = std::fs::rename(&zwischen, pfad) {
        let _ = std::fs::remove_file(&zwischen);
        return Err(fehler);
    }
    Ok(())
}

fn port_aus_datei(pfad: &Path) -> std::io::Result<u16> {
    let text = std::fs::read_to_string(pfad)?;
    text.trim()
        .parse::<u16>()
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "kein Port"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tray::{Befehl, TrayZustand};

    fn ordner() -> PathBuf {
        // Zähler statt Uhr: unter macOS zählt sie nur in Mikrosekunden,
        // zwei gleichzeitige Tests teilten sich sonst Sperrdatei und Port.
        static ZAEHLER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let nummer = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let pfad = std::env::temp_dir().join(format!(
            "quiver-fenster-instanz-{}-{nummer}",
            std::process::id()
        ));
        std::fs::remove_dir_all(&pfad).ok();
        std::fs::create_dir_all(&pfad).expect("Ordner");
        pfad
    }

    fn zustand() -> (TrayZustand, std::sync::mpsc::Receiver<Befehl>) {
        let (sender, empfaenger) = std::sync::mpsc::channel();
        (TrayZustand::neu(sender), empfaenger)
    }

    #[test]
    fn zweite_instanz_weckt_die_erste() {
        let profil = ordner();
        let (zustand, empfaenger) = zustand();
        let waechter = Waechter::belegen(&profil, zustand).expect("Sperre frei");
        assert_ne!(waechter.adresse().port(), 0, "der Port steht fest");
        assert_eq!(
            port_aus_sperre(&profil),
            Some(waechter.adresse().port()),
            "der Port steht in der Portdatei"
        );

        assert!(zeigen_anfordern(&profil).is_ok());
        assert_eq!(
            empfaenger
                .recv_timeout(Duration::from_secs(2))
                .expect("Befehl angekommen"),
            Befehl::Zeigen
        );
        std::fs::remove_dir_all(&profil).ok();
    }

    #[test]
    fn die_sperrdatei_ist_das_erkennungszeichen() {
        let profil = ordner();
        let (zustand, _empfaenger) = zustand();
        let erster = Waechter::belegen(&profil, zustand.clone()).expect("Sperre frei");
        // Ein zweiter Wächter auf demselben Profil scheitert — daran erkennt
        // die zweite Instanz, dass sie nicht die erste ist. Der Port ist
        // dabei egal: auch ein anderer Port ändert nichts.
        let zweiter = Waechter::belegen(&profil, zustand);
        assert!(zweiter.is_err(), "dieselbe Sperrdatei zweimal belegt");
        assert_ne!(erster.adresse().port(), 0);
        std::fs::remove_dir_all(&profil).ok();
    }

    /// Nach einem Update läuft vielleicht noch die **alte** Fassung (0.7) mit
    /// `instanz.sperre`/`instanz.port`. Der neue Client muss sie erkennen –
    /// sonst liefen zwei Instanzen.
    #[test]
    fn eine_alte_instanz_wird_erkannt() {
        let profil = ordner();
        let (zustand, empfaenger) = zustand();
        // Die alte Sperrdatei halten (wie es die laufende alte Fassung täte).
        let sperre = profil.join(ALTE_SPERRE);
        let datei = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&sperre)
            .expect("Sperrdatei");
        datei.try_lock().expect("frei");
        // Der alte Port steht in `instanz.port`; ein Horcher antwortet.
        let listener = TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))).expect("Port");
        std::fs::write(
            profil.join(ALTER_PORT),
            format!("{}\n", listener.local_addr().expect("Adresse").port()),
        )
        .expect("Portdatei");
        let horcher = std::thread::spawn(move || {
            if let Ok((strom, _)) = listener.accept() {
                bedienen(strom, &zustand);
            }
        });

        assert!(
            zeigen_anfordern(&profil).is_ok(),
            "die alte Instanz antwortet"
        );
        assert_eq!(
            empfaenger
                .recv_timeout(Duration::from_secs(2))
                .expect("Befehl angekommen"),
            Befehl::Zeigen
        );
        let _ = horcher.join();
        std::fs::remove_dir_all(&profil).ok();
    }

    #[test]
    fn ohne_instanz_antwortet_niemand() {
        let profil = ordner();
        assert!(
            zeigen_anfordern(&profil).is_err(),
            "ohne Sperrdatei läuft keine Instanz"
        );
        // Eine freie Sperrdatei (niemand hält sie) ist auch keine Instanz.
        std::fs::write(portpfad(&profil), "65000\n").expect("schreibbar");
        std::fs::write(sperrpfad(&profil), "").expect("schreibbar");
        assert!(zeigen_anfordern(&profil).is_err());
        std::fs::remove_dir_all(&profil).ok();
    }

    /// Der Port steht in einer **eigenen** Datei, nicht in der gesperrten:
    /// unter Windows gilt eine Sperre für jede fremde Hand (auch im selben
    /// Prozess), ein Port darin wäre für die zweite Instanz unlesbar. Dass er
    /// **während** der Sperre lesbar ist, prüfen die Tests davor.
    #[test]
    fn der_port_steht_in_der_portdatei() {
        let profil = ordner();
        let (zustand, _empfaenger) = zustand();
        let waechter = Waechter::belegen(&profil, zustand).expect("Sperre frei");
        assert!(sperrpfad(&profil).is_file(), "die Sperrdatei gibt es");
        let text = std::fs::read_to_string(portpfad(&profil)).expect("lesbar");
        assert_eq!(
            text,
            format!("{}\n", waechter.adresse().port()),
            "in der Portdatei steht nur der Port"
        );
        std::fs::remove_dir_all(&profil).ok();
    }

    #[test]
    fn fremder_text_zeigt_kein_fenster() {
        let profil = ordner();
        let (zustand, empfaenger) = zustand();
        let waechter = Waechter::belegen(&profil, zustand).expect("Sperre frei");
        let mut strom = TcpStream::connect(waechter.adresse()).expect("verbunden");
        strom.write_all(b"irgendwas\n").expect("schreibbar");
        assert!(
            empfaenger.recv_timeout(Duration::from_millis(300)).is_err(),
            "nur „zeigen“ öffnet das Fenster"
        );
        std::fs::remove_dir_all(&profil).ok();
    }

    /// `quiver --app <id>` bei laufender Instanz: die App öffnet dort. Eine
    /// Kennung mit Pfadzeichen kommt gar nicht erst an.
    #[test]
    fn eine_zweite_instanz_oeffnet_eine_app_in_der_ersten() {
        let profil = ordner();
        let (zustand, empfaenger) = zustand();
        let _waechter = Waechter::belegen(&profil, zustand).expect("Sperre frei");
        assert!(app_anfordern(&profil, "mini-mail").is_ok());
        assert_eq!(
            empfaenger
                .recv_timeout(Duration::from_secs(2))
                .expect("Befehl angekommen"),
            Befehl::AppOeffnen("mini-mail".into())
        );
        assert!(app_anfordern(&profil, "../boese").is_err());
        assert_eq!(befehl_aus("app ../boese"), None);
        assert_eq!(befehl_aus("app "), None);
        std::fs::remove_dir_all(&profil).ok();
    }

    /// Eine Verbindung, die nichts schickt, wird nach [`ANNAHME_FRIST`]
    /// geschlossen – der Wächter wartet nicht ewig.
    #[test]
    fn eine_stumme_verbindung_haelt_den_waechter_nicht_auf() {
        let profil = ordner();
        let (zustand, empfaenger) = zustand();
        let waechter = Waechter::belegen(&profil, zustand).expect("Sperre frei");
        let stumm = TcpStream::connect(waechter.adresse()).expect("verbunden");
        std::thread::sleep(ANNAHME_FRIST + Duration::from_millis(200));
        // Danach geht eine echte Anfrage weiterhin durch.
        assert!(zeigen_anfordern(&profil).is_ok());
        assert_eq!(
            empfaenger
                .recv_timeout(Duration::from_secs(2))
                .expect("Befehl angekommen"),
            Befehl::Zeigen
        );
        drop(stumm);
        std::fs::remove_dir_all(&profil).ok();
    }
}
