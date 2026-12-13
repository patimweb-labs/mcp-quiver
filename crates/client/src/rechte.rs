// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Dateirechte am Client: der Profilordner gehört 0700, was darin liegt 0600.
//!
//! Im Profilordner stehen Dinge, die nur diesen Benutzer etwas angehen: der
//! Gerätezustand, die Oberflächen-Einstellungen, die Protokolle und die
//! Sperrdatei des Tresors. Dass der Tresor selbst verschlüsselt ist, hilft
//! nicht, wenn die Protokolle und der Zustand für andere lesbar sind.
//!
//! Drei Wege, damit es kein Zeitfenster gibt:
//!
//! 1. **Alles neu Angelegte** entsteht mit 0700 bzw. 0600 ([`ordner_anlegen`],
//!    [`schreiben_atomar`]).
//! 2. **Beim Start** zieht [`profil_pruefen`] vorhandene Dateien nach – wer die
//!    Rechte von Hand verstellt hat (oder aus einer alten Fassung kommt),
//!    bekommt sie zurück.
//! 3. **Symlinks** am Ziel werden nicht verfolgt: geschrieben wird über eine
//!    Zwischendatei und ein Umbenennen, das den Symlink selbst ersetzt; beim
//!    Nachziehen der Rechte wird ein Symlink übersprungen.
//!
//! Windows kennt diese Bits nicht; dort gilt eine DACL, die nur den aktuellen
//! Benutzer nennt und die Vererbung ausschaltet (`setze_rechte`); beim Start
//! prüft `rechte_warnung`, ob das noch so ist.

use std::io::Write;
use std::path::{Path, PathBuf};

/// Rechte des Profilordners: nur der Eigentümer.
pub const ORDNER: u32 = 0o700;
/// Rechte der Dateien darin.
pub const DATEI: u32 = 0o600;
/// Rechte der Programme in der Ablage (`tools/`): nur der Eigentümer, und
/// **ausführbar** – sonst startet nach einem Neustart kein Werkzeug mehr.
pub const PROGRAMM: u32 = 0o700;
/// So alte Zwischendateien (`*.neu`) dürfen beim Start noch liegen bleiben.
pub const REST_ALTER: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// Die umask des Prozesses auf `0077` setzen (Unix; sonst nichts).
///
/// Damit ist auch das, was außerhalb unserer Funktionen entsteht, von der
/// ersten Sekunde an nur für den Benutzer da.
pub fn umask_setzen() {
    umask_setzen_impl()
}

#[cfg(unix)]
fn umask_setzen_impl() {
    // `umask` steht in der C-Bibliothek, die jedes Unix-Programm ohnehin lädt.
    extern "C" {
        fn umask(maske: u32) -> u32;
    }
    // SAFETY: `umask` nimmt und gibt nur eine Zahl, kein Zeiger.
    unsafe {
        umask(0o077);
    }
}

#[cfg(not(unix))]
fn umask_setzen_impl() {}

/// Einen Ordner anlegen (0700) – auch einen, den es schon gibt.
pub fn ordner_anlegen(ordner: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(ordner)?;
    setze_rechte(ordner, ORDNER);
    Ok(())
}

/// Eine Datei schreiben: erst daneben (0600, neue Datei), dann umbenennen.
///
/// Das Umbenennen ersetzt das Ziel; ein Symlink am Ziel wird also nicht
/// befolgt, sondern durch die neue Datei ersetzt. Die Datei ist entweder ganz
/// alt oder ganz neu – nie halb.
pub fn schreiben_atomar(pfad: &Path, inhalt: &[u8]) -> anyhow::Result<()> {
    if let Some(ordner) = pfad.parent() {
        // Was wir anlegen, gehört von Anfang an nur dem Benutzer. Was schon da
        // ist, bleibt wie es ist: hat jemand den Ordner gesperrt, bleibt er
        // gesperrt (und das Schreiben scheitert, wie es soll). Nachziehen tut
        // der Start (`profil_pruefen`).
        if !ordner.as_os_str().is_empty() && !ordner.exists() {
            ordner_anlegen(ordner)?;
        }
    }
    let zwischen = zwischenpfad(pfad);
    {
        let mut optionen = std::fs::OpenOptions::new();
        optionen.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            optionen.mode(DATEI);
        }
        let mut datei = optionen.open(&zwischen)?;
        datei.write_all(inhalt)?;
        datei.sync_all()?;
    }
    if let Err(fehler) = std::fs::rename(&zwischen, pfad) {
        let _ = std::fs::remove_file(&zwischen);
        return Err(fehler.into());
    }
    setze_rechte(pfad, DATEI);
    // Ohne `fsync` auf den Ordner kann der neue Name nach einem Stromausfall
    // fehlen.
    if let Some(ordner) = pfad.parent() {
        if let Ok(ordner) = std::fs::File::open(ordner) {
            let _ = ordner.sync_all();
        }
    }
    Ok(())
}

/// Der Zwischenname: `<ziel>.<pid>.<zufall>.neu`. PID **und** Zufall: zwei
/// Aufgaben im selben Prozess nutzen nie dieselbe Datei, und was nach einem
/// Absturz liegen blieb, blockiert kein späteres Schreiben. Mit `create_new`
/// belegt, damit nie ein fremder Inhalt überschrieben wird.
pub(crate) fn zwischenpfad(ziel: &Path) -> PathBuf {
    use rand::RngCore;
    let mut zufall = [0u8; 8];
    rand::rng().fill_bytes(&mut zufall);
    let mut name = ziel.file_name().unwrap_or_default().to_os_string();
    name.push(format!(
        ".{}.{}.neu",
        std::process::id(),
        hex::encode(zufall)
    ));
    ziel.with_file_name(name)
}

/// Eine vorhandene Datei auf 0600 bringen – oder auf 0700, wenn sie
/// ausführbar war; Symlinks bleiben unangetastet.
///
/// Das x-Bit bleibt, damit ein Werkzeug, das ein Programm in seinen
/// Datenordner legt (rea: `data/rea/runtime/<fassung>/node`), danach noch
/// startet (mcp-quiver #97). Gruppe und andere verlieren alles wie bisher.
pub fn datei_schuetzen(pfad: &Path) {
    let Ok(meta) = std::fs::symlink_metadata(pfad) else {
        return;
    };
    if meta.file_type().is_symlink() {
        tracing::warn!(
            "{} ist ein Symlink; die Rechte werden nicht verfolgt",
            pfad.display()
        );
        return;
    }
    if !meta.file_type().is_file() {
        return;
    }
    let modus = if ist_ausfuehrbar(&meta) {
        PROGRAMM
    } else {
        DATEI
    };
    if zu_offen(&meta) {
        tracing::warn!(
            "{} war für Gruppe oder alle zugänglich; Rechte auf {modus:o} gesetzt",
            pfad.display()
        );
    }
    setze_rechte(pfad, modus);
}

/// Beim Start: Profilordner 0700, alle Dateien darin 0600.
///
/// Unterordner (etwa `protokoll/` oder `tresor/`) bekommen 0700; hineingesehen
/// wird eine Ebene tief, weil dort genau die Dateien liegen, um die es geht.
pub fn profil_pruefen(ordner: &Path) -> std::io::Result<()> {
    ordner_anlegen(ordner)?;
    let jetzt = std::time::SystemTime::now();
    // Was nach einem Absturz liegen blieb, blockiert kein Schreiben mehr (der
    // Zwischenname ist zufällig), wäre aber für immer da. Ältere Reste weg.
    reste_entfernen(ordner, jetzt);
    let Ok(eintraege) = std::fs::read_dir(ordner) else {
        return Ok(());
    };
    for eintrag in eintraege.flatten() {
        let pfad = eintrag.path();
        let Ok(meta) = std::fs::symlink_metadata(&pfad) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            setze_rechte(&pfad, ORDNER);
            reste_entfernen(&pfad, jetzt);
            // Die Ablage der Programme (Aufgabe 37) ist die Ausnahme: ihre
            // Dateien sind **ausführbar** und liegen tiefer als eine Ebene
            // (`tools/<name>/<sha256>/<programm>`). Sie werden eigens
            // nachgezogen, damit ein Werkzeug nach einem Neustart läuft.
            if pfad.file_name().is_some_and(|name| name == "tools") {
                programme_pruefen(&pfad, 0);
                continue;
            }
            let Ok(innen) = std::fs::read_dir(&pfad) else {
                continue;
            };
            for kind in innen.flatten() {
                datei_schuetzen(&kind.path());
            }
        } else {
            datei_schuetzen(&pfad);
        }
    }
    Ok(())
}

/// Die Ordner **außerhalb** des Profils nachziehen (Programme und
/// Werkzeug-Daten, [`crate::werkzeuge::Datenorte`]).
///
/// Dieselben Regeln wie im Profil, nur tiefer: hier liegen
/// `tools/<name>/<sha256>/<programm>` (ausführbar, 0700),
/// `data/<eintrag>/tresor/tresor.json` und `data/<eintrag>/ssh/…` (0600).
/// Diese Namen gehören den Werkzeugen und bleiben in Phase 1 unverändert.
/// Verweise werden nicht verfolgt.
pub fn daten_pruefen(ordner: &Path) -> std::io::Result<()> {
    ordner_anlegen(ordner)?;
    daten_pruefen_tief(ordner, 0)
}

/// Wie tief höchstens nachgezogen wird (`data/<eintrag>/ssh/<datei>` = 3).
const DATEN_TIEFE_MAX: usize = 6;

fn daten_pruefen_tief(ordner: &Path, tiefe: usize) -> std::io::Result<()> {
    if tiefe > DATEN_TIEFE_MAX {
        return Ok(());
    }
    let eintraege = match std::fs::read_dir(ordner) {
        Ok(eintraege) => eintraege,
        Err(fehler) if fehler.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(fehler) => return Err(fehler),
    };
    for eintrag in eintraege.flatten() {
        let pfad = eintrag.path();
        let Ok(meta) = std::fs::symlink_metadata(&pfad) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            tracing::warn!(
                "{} ist ein Symlink; die Rechte werden nicht verfolgt",
                pfad.display()
            );
            continue;
        }
        if meta.is_dir() {
            setze_rechte(&pfad, ORDNER);
            daten_pruefen_tief(&pfad, tiefe + 1)?;
        } else if meta.is_file() {
            datei_schuetzen(&pfad);
        }
    }
    Ok(())
}

/// Die Ablage der Programme nachziehen: Ordner 0700, Programme 0700
/// (ausführbar). Verweise werden nicht verfolgt, und tief genug für
/// `tools/<name>/<sha256>/<programm>` – aber nicht beliebig tief.
pub(crate) fn programme_pruefen(ordner: &Path, tiefe: usize) {
    if tiefe > 8 {
        return;
    }
    let Ok(eintraege) = std::fs::read_dir(ordner) else {
        return;
    };
    for eintrag in eintraege.flatten() {
        let pfad = eintrag.path();
        let Ok(meta) = std::fs::symlink_metadata(&pfad) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            tracing::warn!(
                "{} ist ein Symlink; in der Ablage der Programme gilt er nicht",
                pfad.display()
            );
            continue;
        }
        if meta.is_dir() {
            setze_rechte(&pfad, ORDNER);
            programme_pruefen(&pfad, tiefe + 1);
        } else if meta.is_file() {
            setze_rechte(&pfad, PROGRAMM);
        }
    }
}

/// Liegen gebliebene Zwischendateien (`*.neu`) entfernen, wenn sie älter als
/// [`REST_ALTER`] sind. Gibt zurück, wie viele es waren.
pub fn reste_entfernen(ordner: &Path, jetzt: std::time::SystemTime) -> usize {
    let Ok(eintraege) = std::fs::read_dir(ordner) else {
        return 0;
    };
    let mut weg = 0;
    for eintrag in eintraege.flatten() {
        let pfad = eintrag.path();
        if !pfad
            .file_name()
            .map(|name| name.to_string_lossy().ends_with(".neu"))
            .unwrap_or(false)
        {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(&pfad) else {
            continue;
        };
        // Symlinks und Ordner fasst niemand an.
        if !meta.file_type().is_file() {
            continue;
        }
        let alt = meta
            .modified()
            .ok()
            .and_then(|zeit| jetzt.duration_since(zeit).ok())
            .is_some_and(|alter| alter > REST_ALTER);
        if !alt {
            continue;
        }
        match std::fs::remove_file(&pfad) {
            Ok(()) => {
                weg += 1;
                tracing::info!("Zwischendatei {} entfernt", pfad.display());
            }
            Err(fehler) => tracing::warn!(
                "Zwischendatei {} nicht entfernbar: {fehler}",
                pfad.display()
            ),
        }
    }
    weg
}

#[cfg(unix)]
fn zu_offen(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o077 != 0
}

/// Darf irgendwer die Datei ausführen? Dann ist sie ein Programm.
#[cfg(unix)]
fn ist_ausfuehrbar(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn ist_ausfuehrbar(_meta: &std::fs::Metadata) -> bool {
    false
}

#[cfg(not(unix))]
fn zu_offen(_meta: &std::fs::Metadata) -> bool {
    false
}

#[cfg(unix)]
fn setze_rechte(pfad: &Path, modus: u32) {
    use std::os::unix::fs::PermissionsExt;
    if let Err(fehler) = std::fs::set_permissions(pfad, std::fs::Permissions::from_mode(modus)) {
        tracing::warn!("Rechte von {} nicht setzbar: {fehler}", pfad.display());
    }
}

#[cfg(windows)]
fn setze_rechte(pfad: &Path, _modus: u32) {
    // Windows kennt keine Bits: dort gilt eine DACL, die nur den aktuellen
    // Benutzer nennt und die Vererbung aus dem Elternordner ausschaltet.
    if let Err(fehler) = windows_dacl::nur_benutzer(pfad) {
        tracing::warn!("Rechte von {} nicht setzbar: {fehler}", pfad.display());
    }
}

#[cfg(all(not(unix), not(windows)))]
fn setze_rechte(_pfad: &Path, _modus: u32) {}

/// Ein Programm in der Ablage schützen (Windows: DACL nur für den Benutzer).
///
/// Auf allen anderen Systemen setzt `werkzeuge::rechte` die Bits selbst; hier
/// gibt es dann nichts zu tun.
#[cfg(not(unix))]
pub(crate) fn dacl_nur_benutzer(pfad: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        windows_dacl::nur_benutzer(pfad)?;
    }
    #[cfg(all(not(unix), not(windows)))]
    let _ = pfad;
    Ok(())
}

/// Eine Warnung für das Fenster, wenn der Profilordner mehr als den Benutzer
/// schreiben lässt. `None` heißt: in Ordnung (oder kein Windows).
pub fn rechte_warnung(ordner: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        match windows_dacl::nur_eigentuemer(ordner) {
            Ok(true) => None,
            Ok(false) => Some(
                "Der Profilordner lässt auch andere schreiben. quiver hat die Rechte \
                 gesetzt; prüfe, ob eine Ordnerumleitung oder ein Sicherungsprogramm \
                 sie wieder öffnet."
                    .to_string(),
            ),
            Err(fehler) => Some(format!(
                "Die Rechte des Profilordners ließen sich nicht prüfen: {fehler}"
            )),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = ordner;
        None
    }
}

/// Unter Windows: eine DACL nur für den aktuellen Benutzer, Vererbung aus.
///
/// `SetNamedSecurityInfoW` ist der Weg ohne externes Programm (`icacls` wäre
/// ein fremdes Programm, das geprüft werden müsste). Was unter Windows ohne
/// diese DACL gilt, ist die geerbte Rechtefolge des Benutzerprofils – bei
/// Roaming-Profilen oder Ordnerumleitung auf eine Freigabe zu viel.
#[cfg(windows)]
mod windows_dacl {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows_sys::Win32::Foundation::{CloseHandle, LocalFree, ERROR_SUCCESS, HANDLE};
    use windows_sys::Win32::Security::Authorization::{
        GetNamedSecurityInfoW, SetNamedSecurityInfoW, SE_FILE_OBJECT,
    };
    use windows_sys::Win32::Security::{
        AclSizeInformation, AddAccessAllowedAceEx, GetAce, GetAclInformation, GetLengthSid,
        GetTokenInformation, InitializeAcl, TokenUser, ACCESS_ALLOWED_ACE, ACL, ACL_REVISION,
        ACL_SIZE_INFORMATION, DACL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSID,
        TOKEN_QUERY, TOKEN_USER,
    };
    use windows_sys::Win32::System::SystemServices::ACCESS_ALLOWED_ACE_TYPE;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    /// Voller Zugriff für den Benutzer (Dateien und Ordner).
    const FILE_ALL_ACCESS: u32 = 0x001F_01FF;

    fn breit(pfad: &Path) -> Vec<u16> {
        OsStr::new(pfad)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    fn fehler() -> std::io::Error {
        std::io::Error::last_os_error()
    }

    /// Die SID des aktuellen Benutzers (in einem Puffer, den der Aufrufer hält).
    fn benutzer_sid() -> std::io::Result<Vec<u8>> {
        let mut token: HANDLE = std::ptr::null_mut();
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
            return Err(fehler());
        }
        let mut laenge: u32 = 0;
        unsafe {
            GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut laenge);
        }
        if laenge == 0 {
            unsafe { CloseHandle(token) };
            return Err(fehler());
        }
        let mut puffer = vec![0u8; laenge as usize];
        let ok = unsafe {
            GetTokenInformation(
                token,
                TokenUser,
                puffer.as_mut_ptr().cast(),
                laenge,
                &mut laenge,
            )
        } != 0;
        unsafe { CloseHandle(token) };
        if !ok {
            return Err(fehler());
        }
        // Die SID liegt im Puffer; sie muss nur so lange leben wie der Aufruf.
        let benutzer = unsafe { &*(puffer.as_ptr() as *const TOKEN_USER) };
        let laenge = unsafe { GetLengthSid(benutzer.User.Sid) } as usize;
        if laenge == 0 {
            return Err(fehler());
        }
        let mut sid = vec![0u8; laenge];
        unsafe {
            std::ptr::copy_nonoverlapping(benutzer.User.Sid as *const u8, sid.as_mut_ptr(), laenge);
        }
        Ok(sid)
    }

    /// Eine DACL setzen, in der nur `sid` steht – ohne Vererbung.
    pub fn nur_benutzer(pfad: &Path) -> std::io::Result<()> {
        let sid = benutzer_sid()?;
        let sid: PSID = sid.as_ptr() as PSID;
        let acl_laenge = std::mem::size_of::<ACL>() + std::mem::size_of::<ACCESS_ALLOWED_ACE>()
            - std::mem::size_of::<u32>()
            + unsafe { GetLengthSid(sid) } as usize;
        let mut acl_puffer = vec![0u8; acl_laenge];
        let acl = acl_puffer.as_mut_ptr() as *mut ACL;
        if unsafe { InitializeAcl(acl, acl_laenge as u32, ACL_REVISION) } == 0 {
            return Err(fehler());
        }
        // Ein Ordner gibt den Eintrag an alles darin weiter (Dateien und
        // Unterordner). Ohne Vererbung verlören Dateien, die schon im Ordner
        // liegen, ihre geerbten Rechte – und wären danach unlesbar.
        let vererbung = if pfad.is_dir() {
            windows_sys::Win32::Security::OBJECT_INHERIT_ACE
                | windows_sys::Win32::Security::CONTAINER_INHERIT_ACE
        } else {
            0
        };
        if unsafe { AddAccessAllowedAceEx(acl, ACL_REVISION, vererbung, FILE_ALL_ACCESS, sid) } == 0
        {
            return Err(fehler());
        }
        let name = breit(pfad);
        let status = unsafe {
            SetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                acl,
                std::ptr::null_mut(),
            )
        };
        if status != ERROR_SUCCESS {
            return Err(std::io::Error::from_raw_os_error(status as i32));
        }
        Ok(())
    }

    /// Steht in der DACL nur der aktuelle Benutzer – und keine Vererbung?
    pub fn nur_eigentuemer(pfad: &Path) -> std::io::Result<bool> {
        let sid = benutzer_sid()?;
        let sid: PSID = sid.as_ptr() as PSID;
        let mut acl: *mut ACL = std::ptr::null_mut();
        let mut deskriptor: *mut std::ffi::c_void = std::ptr::null_mut();
        let name = breit(pfad);
        let status = unsafe {
            GetNamedSecurityInfoW(
                name.as_ptr(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut acl,
                std::ptr::null_mut(),
                &mut deskriptor,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(std::io::Error::from_raw_os_error(status as i32));
        }
        let ergebnis = unsafe { acl_nur_sid(acl, sid) };
        unsafe { LocalFree(deskriptor) };
        Ok(ergebnis)
    }

    /// Gehört jede erlaubende ACE in dieser DACL dem Benutzer?
    unsafe fn acl_nur_sid(acl: *const ACL, sid: PSID) -> bool {
        if acl.is_null() {
            // Keine DACL: es entscheidet allein der Eigentümer.
            return true;
        }
        let mut info = std::mem::zeroed::<ACL_SIZE_INFORMATION>();
        if GetAclInformation(
            acl,
            (&mut info as *mut ACL_SIZE_INFORMATION).cast(),
            std::mem::size_of::<ACL_SIZE_INFORMATION>() as u32,
            AclSizeInformation,
        ) == 0
        {
            return false;
        }
        for nummer in 0..info.AceCount {
            let mut ace: *mut std::ffi::c_void = std::ptr::null_mut();
            if GetAce(acl, nummer, &mut ace) == 0 || ace.is_null() {
                return false;
            }
            let kopf = ace as *const ACCESS_ALLOWED_ACE;
            if u32::from((*kopf).Header.AceType) != ACCESS_ALLOWED_ACE_TYPE {
                // Verweigernde oder unbekannte ACEs sind keine Erlaubnis.
                continue;
            }
            let ace_sid = std::ptr::addr_of!((*kopf).SidStart) as PSID;
            if windows_sys::Win32::Security::EqualSid(ace_sid, sid) == 0 {
                return false;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows: Dateien, die schon im Ordner liegen, bleiben lesbar, wenn der
    /// Ordner nachträglich „nur der Benutzer“ bekommt (vererbbarer Eintrag).
    #[cfg(windows)]
    #[test]
    fn eine_vorhandene_datei_bleibt_nach_den_ordnerrechten_lesbar() {
        let wurzel = tempfile::tempdir().expect("Ordner");
        let ordner = wurzel.path().join("vorhanden");
        std::fs::create_dir_all(ordner.join("unter")).expect("Ordner");
        std::fs::write(ordner.join("vault.json"), b"inhalt").expect("Datei");
        std::fs::write(ordner.join("unter").join("datei"), b"tief").expect("Datei");
        ordner_anlegen(&ordner).expect("Rechte");
        assert_eq!(
            std::fs::read(ordner.join("vault.json")).expect("lesbar"),
            b"inhalt"
        );
        assert_eq!(
            std::fs::read(ordner.join("unter").join("datei")).expect("lesbar"),
            b"tief"
        );
        std::fs::write(ordner.join("vault.json"), b"neu").expect("schreibbar");
        std::fs::rename(ordner.join("vault.json"), ordner.join("vault.json.alt"))
            .expect("umbenennbar");
    }

    fn ordner() -> PathBuf {
        static ZAEHLER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let stempel = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("Systemzeit nach 1970")
            .as_nanos();
        let nummer = ZAEHLER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let pfad = std::env::temp_dir().join(format!(
            "quiver-client-rechte-{}-{stempel}-{nummer}",
            std::process::id()
        ));
        std::fs::create_dir_all(&pfad).expect("Ordner");
        pfad
    }

    #[cfg(unix)]
    #[test]
    fn neues_ist_von_anfang_an_dicht() {
        use std::os::unix::fs::PermissionsExt;
        let ordner = ordner();
        let ziel = ordner.join("profil").join("state.json");
        schreiben_atomar(&ziel, b"{}").expect("schreibbar");
        let modus =
            |pfad: &Path| std::fs::metadata(pfad).expect("Datei").permissions().mode() & 0o777;
        assert_eq!(modus(&ordner.join("profil")), ORDNER, "Profilordner");
        assert_eq!(modus(&ziel), DATEI, "Datei");
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[cfg(unix)]
    #[test]
    fn vorhandenes_wird_beim_start_nachgezogen() {
        use std::os::unix::fs::PermissionsExt;
        let ordner = ordner();
        let profil = ordner.join("profil");
        for name in ["state.json", "ui.json"] {
            std::fs::create_dir_all(&profil).expect("Ordner");
            let pfad = profil.join(name);
            std::fs::write(&pfad, b"{}").expect("schreibbar");
            std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o644))
                .expect("Rechte");
        }
        let protokoll = profil.join("protokoll");
        std::fs::create_dir_all(&protokoll).expect("Ordner");
        let log = protokoll.join("werkzeug-2026-01-01.jsonl");
        std::fs::write(&log, b"{}\n").expect("schreibbar");
        std::fs::set_permissions(&log, std::fs::Permissions::from_mode(0o644)).expect("Rechte");
        std::fs::set_permissions(&profil, std::fs::Permissions::from_mode(0o755)).expect("Rechte");
        std::fs::set_permissions(&protokoll, std::fs::Permissions::from_mode(0o755))
            .expect("Rechte");

        profil_pruefen(&profil).expect("Rechte");

        let modus =
            |pfad: &Path| std::fs::metadata(pfad).expect("Datei").permissions().mode() & 0o777;
        assert_eq!(modus(&profil), ORDNER, "Profilordner");
        assert_eq!(modus(&profil.join("state.json")), DATEI);
        assert_eq!(modus(&profil.join("ui.json")), DATEI);
        assert_eq!(modus(&protokoll), ORDNER, "Protokollordner");
        assert_eq!(modus(&log), DATEI, "Protokoll");
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[cfg(unix)]
    #[test]
    fn ein_symlink_am_ziel_wird_ersetzt_und_nicht_verfolgt() {
        use std::os::unix::fs::PermissionsExt;
        let ordner = ordner();
        let fremd = ordner.join("fremd");
        std::fs::write(&fremd, b"unangetastet").expect("schreibbar");
        std::fs::set_permissions(&fremd, std::fs::Permissions::from_mode(0o666)).expect("Rechte");
        let profil = ordner.join("profil");
        std::fs::create_dir_all(&profil).expect("Ordner");
        let ziel = profil.join("state.json");
        std::os::unix::fs::symlink(&fremd, &ziel).expect("Symlink");

        // Beim Nachziehen bleibt das Ziel hinter dem Symlink unberührt.
        profil_pruefen(&profil).expect("Rechte");
        assert_eq!(
            std::fs::metadata(&fremd)
                .expect("Ziel")
                .permissions()
                .mode()
                & 0o777,
            0o666
        );

        // Schreiben ersetzt den Symlink, nicht sein Ziel.
        schreiben_atomar(&ziel, b"{\"a\":1}").expect("schreibbar");
        assert_eq!(std::fs::read(&fremd).expect("Ziel"), b"unangetastet");
        assert!(!std::fs::symlink_metadata(&ziel)
            .expect("Datei")
            .file_type()
            .is_symlink());
        assert_eq!(std::fs::read(&ziel).expect("Datei"), b"{\"a\":1}");
        let _ = std::fs::remove_dir_all(&ordner);
    }

    /// Nach einem Absturz liegen gebliebene Zwischendateien werden beim Start
    /// entfernt, wenn sie älter als eine Stunde sind (Härtung, Punkt 17).
    #[test]
    fn alte_zwischendateien_verschwinden_beim_start() {
        let ordner = ordner();
        let profil = ordner.join("profil");
        std::fs::create_dir_all(&profil).expect("Ordner");
        let alt = profil.join("state.json.1234.deadbeef.neu");
        let frisch = profil.join("ui.json.1234.cafebabe.neu");
        std::fs::write(&alt, b"alt").expect("schreibbar");
        std::fs::write(&frisch, b"frisch").expect("schreibbar");
        let vor_zwei_stunden =
            std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 60 * 60);
        std::fs::File::options()
            .write(true)
            .open(&alt)
            .expect("offen")
            .set_modified(vor_zwei_stunden)
            .expect("Zeit setzbar");

        profil_pruefen(&profil).expect("Rechte");

        assert!(!alt.exists(), "die alte Zwischendatei ist weg");
        assert!(frisch.exists(), "die frische bleibt");
        // Der Zwischenname trägt PID **und** Zufall: zwei Aufgaben im selben
        // Prozess kommen sich nicht in die Quere.
        let a = zwischenpfad(&profil.join("state.json"));
        let b = zwischenpfad(&profil.join("state.json"));
        assert_ne!(a, b, "der Zufall macht den Namen eindeutig");
        assert!(a.to_string_lossy().ends_with(".neu"));
        let _ = std::fs::remove_dir_all(&ordner);
    }

    /// Nach einem Neustart sind die Ordner der Ablage 0700 und die Programme
    /// **ausführbar** – sonst startet kein Werkzeug mehr (Aufgabe 37).
    #[cfg(unix)]
    #[test]
    fn die_ablage_der_programme_bleibt_nach_dem_start_benutzbar() {
        use std::os::unix::fs::PermissionsExt;
        let ordner = ordner();
        let profil = ordner.join("profil");
        let programm = profil
            .join("tools")
            .join("quiver-devops")
            .join("a".repeat(64))
            .join("quiver-devops");
        std::fs::create_dir_all(programm.parent().expect("Ordner")).expect("Ordner");
        std::fs::write(&programm, b"#!/bin/sh\n").expect("Programm");
        // Was eine alte Fassung (oder ein anderer Weg) hinterlassen hat:
        // Ordner offen, Programm ohne Ausführungsrecht.
        for pfad in [
            profil.join("tools"),
            profil.join("tools/quiver-devops"),
            programm.parent().expect("Ordner").to_path_buf(),
        ] {
            std::fs::set_permissions(&pfad, std::fs::Permissions::from_mode(0o755))
                .expect("Rechte");
        }
        std::fs::set_permissions(&programm, std::fs::Permissions::from_mode(0o644))
            .expect("Rechte");

        profil_pruefen(&profil).expect("Rechte");

        let modus =
            |pfad: &Path| std::fs::metadata(pfad).expect("Datei").permissions().mode() & 0o777;
        assert_eq!(
            modus(&profil.join("tools")),
            ORDNER,
            "die Wurzel der Ablage"
        );
        assert_eq!(
            modus(&profil.join("tools/quiver-devops")),
            ORDNER,
            "der Ordner eines Programms"
        );
        assert_eq!(modus(&programm), PROGRAMM, "das Programm bleibt ausführbar");
        // Und die allgemeine Regel gilt weiter: der Zustand ist 0600.
        let zustand = profil.join("state.json");
        std::fs::write(&zustand, b"{}").expect("Datei");
        std::fs::set_permissions(&zustand, std::fs::Permissions::from_mode(0o644)).expect("Rechte");
        profil_pruefen(&profil).expect("Rechte");
        assert_eq!(modus(&zustand), DATEI);
        let _ = std::fs::remove_dir_all(&ordner);
    }

    /// mcp-quiver #97: Ein Programm im Datenordner eines Werkzeugs (rea legt
    /// die Node-Laufzeit dort ab) bleibt ausführbar; gewöhnliche Dateien
    /// werden 0600 wie bisher.
    #[cfg(unix)]
    #[test]
    fn programme_im_datenordner_bleiben_ausfuehrbar() {
        use std::os::unix::fs::PermissionsExt;
        let ordner = ordner();
        let daten = ordner.join("data");
        let laufzeit = daten.join("rea/runtime/0.13.0-abc");
        std::fs::create_dir_all(&laufzeit).expect("Ordner");
        let node = laufzeit.join("node");
        let paket = laufzeit.join("package.json");
        std::fs::write(&node, b"#!/bin/sh\n").expect("Programm");
        std::fs::write(&paket, b"{}").expect("Datei");
        std::fs::set_permissions(&node, std::fs::Permissions::from_mode(0o755)).expect("Rechte");
        std::fs::set_permissions(&paket, std::fs::Permissions::from_mode(0o644)).expect("Rechte");

        // Zweimal: auch der zweite Werkzeugstart darf das x-Bit nicht nehmen.
        daten_pruefen(&daten).expect("Rechte");
        daten_pruefen(&daten).expect("Rechte");

        let modus =
            |pfad: &Path| std::fs::metadata(pfad).expect("Datei").permissions().mode() & 0o777;
        assert_eq!(modus(&node), PROGRAMM, "node bleibt ausführbar");
        assert_eq!(modus(&paket), DATEI, "gewöhnliche Dateien werden 0600");
        let _ = std::fs::remove_dir_all(&ordner);
    }

    /// Unter Windows: nach dem Anlegen nennt die DACL nur den Benutzer, und
    /// die Prüfung beim Start meldet nichts.
    #[cfg(windows)]
    #[test]
    fn unter_windows_gehoert_das_profil_nur_dem_benutzer() {
        let ordner = ordner();
        let profil = ordner.join("profil");
        schreiben_atomar(&profil.join("state.json"), b"{}").expect("schreibbar");
        assert!(
            windows_dacl::nur_eigentuemer(&profil).expect("prüfbar"),
            "die DACL des Profilordners nennt nur den Benutzer"
        );
        assert!(
            windows_dacl::nur_eigentuemer(&profil.join("state.json")).expect("prüfbar"),
            "die DACL der Datei nennt nur den Benutzer"
        );
        assert_eq!(rechte_warnung(&profil), None);
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[test]
    fn schreiben_ist_ganz_oder_gar_nicht() {
        let ordner = ordner();
        let ziel = ordner.join("state.json");
        schreiben_atomar(&ziel, b"eins").expect("schreibbar");
        schreiben_atomar(&ziel, b"zwei").expect("schreibbar");
        assert_eq!(std::fs::read(&ziel).expect("Datei"), b"zwei");
        // Keine Zwischendatei zurückgelassen.
        let reste: Vec<_> = std::fs::read_dir(&ordner)
            .expect("Ordner")
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|name| name.ends_with(".neu"))
            .collect();
        assert!(reste.is_empty(), "Zwischendateien: {reste:?}");
        let _ = std::fs::remove_dir_all(&ordner);
    }
}
