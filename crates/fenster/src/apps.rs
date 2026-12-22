// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Quiver-Apps im Client: jede offene App ist ein **eigener Prozess**
//! (`quiver --app-fenster <id>`) – nur so hat sie auf allen Systemen ihr
//! eigenes Symbol in Taskleiste und Dock, ihren eigenen Eintrag beim
//! Umschalten und ihr eigenes Strg/Cmd+Q.
//!
//! Den Zugang holt der Client (ein Agent „App · <Name>“ mit frischem Token)
//! und gibt ihn dem Prozess über **stdin**: Adresse in der ersten Zeile, Token
//! in der zweiten. Nie als Argument oder in der Umgebung, die andere
//! Prozesse lesen könnten; auf dem Datenträger liegt er nie.

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::process::{Child, Command, Stdio};

use quiver_app::verknuepfung;

/// Der Schalter für den Prozess einer App.
pub const SCHALTER: &str = "--app-fenster";

/// Die laufenden App-Prozesse.
#[derive(Default)]
pub struct Apps {
    laufend: BTreeMap<String, Child>,
}

/// Fehlende Pakete und nicht lesbare Installationen unterscheiden. Eine
/// veränderte lokale Datei darf die Vorschau nicht still überschreiben.
pub(crate) fn lokales_paket(id: &str) -> Result<Option<String>, String> {
    let pfad = verknuepfung::ordner(id)
        .ok_or("kein Datenordner")?
        .join("app.json");
    match std::fs::read_to_string(pfad) {
        Ok(roh) => Ok(Some(roh)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

impl Apps {
    pub fn beendete(&mut self) -> Vec<String> {
        let mut ids = Vec::new();
        self.laufend.retain(|id, kind| {
            if matches!(kind.try_wait(), Ok(None)) {
                true
            } else {
                ids.push(id.clone());
                false
            }
        });
        ids
    }
    /// Nur beendete() entfernt Prozesse, damit der Kern jeden Zugang widerruft.
    pub fn ist_offen(&self, id: &str) -> bool {
        self.laufend.contains_key(id)
    }

    /// Den Prozess einer App starten und ihm den Zugang geben.
    pub fn starten(&mut self, id: &str, url: &str, token: Option<&str>) -> Result<(), String> {
        if !verknuepfung::gueltige_id(id) {
            return Err(format!("„{id}“ ist keine gültige App-Kennung"));
        }
        if self.ist_offen(id) {
            return Ok(());
        }
        let programm = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut kind = Command::new(programm)
            .arg(SCHALTER)
            .arg(id)
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("App nicht startbar: {e}"))?;
        if let Some(mut ein) = kind.stdin.take() {
            let zeilen = format!("{url}\n{}\n", token.unwrap_or_default());
            ein.write_all(zeilen.as_bytes())
                .map_err(|e| format!("App nicht startbar: {e}"))?;
            // `ein` fällt hier: stdin ist zu, der Prozess liest nichts mehr.
        }
        self.laufend.insert(id.to_string(), kind);
        Ok(())
    }
}

/// Der Zugang aus stdin: Adresse und Token (leer = keiner).
pub fn zugang_lesen(ein: impl BufRead) -> (String, Option<String>) {
    let mut zeilen = ein.lines().map_while(Result::ok);
    let url = zeilen.next().unwrap_or_default().trim().to_string();
    let token = zeilen
        .next()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    (url, token)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zugang_kommt_zeilenweise() {
        let (url, token) = zugang_lesen("http://127.0.0.1:8741/mcp\nabc\n".as_bytes());
        assert_eq!(url, "http://127.0.0.1:8741/mcp");
        assert_eq!(token.as_deref(), Some("abc"));
        let (_, ohne) = zugang_lesen("http://x/mcp\n\n".as_bytes());
        assert_eq!(ohne, None, "leere Zeile = kein Token");
        let (leer, nichts) = zugang_lesen("".as_bytes());
        assert!(leer.is_empty() && nichts.is_none());
    }

    #[test]
    fn nur_gueltige_kennungen_starten() {
        let mut apps = Apps::default();
        assert!(apps.starten("../x", "u", None).is_err());
        assert!(!apps.ist_offen("gibts-nicht"));
    }
}
