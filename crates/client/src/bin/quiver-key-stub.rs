// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Eine Attrappe für den Vertrag „Schlüssel vom Client“ v1.
//!
//! Sie tut, was ein verteiltes quiver-Werkzeug ab Fassung 0.4.0 tut: die
//! **erste** Zeile von stdin lesen (64 Hex), prüfen, dann den MCP-Strom
//! weiterlesen. Was sie gesehen hat, schreibt sie als JSON in die Datei, die
//! als erstes Argument genannt ist – **nie** den Schlüssel selbst, nur seine
//! Prüfsumme.
//!
//! ```text
//! QUIVER_TOOL_DATA=/tmp/x QUIVER_KEY=stdin \
//!     quiver-key-stub /tmp/bericht.json
//! ```
//!
//! Der Bericht ist die einzige Ausgabe; er ist für Tests gedacht, nicht für
//! den Betrieb.

use std::io::BufRead;

#[derive(Debug, Default, serde::Serialize)]
struct Bericht {
    /// `QUIVER_TOOL_DATA`, wie die Attrappe ihn gesehen hat.
    daten: Option<String>,
    /// `QUIVER_KEY`, wie die Attrappe ihn gesehen hat.
    schluessel_variable: Option<String>,
    /// War die erste Zeile genau 64 kleine Hex-Zeichen?
    schluessel_gueltig: bool,
    /// Länge der ersten Zeile (ohne Zeilenende) – für Fehlersuche.
    erste_zeile_laenge: usize,
    /// SHA-256 der ganzen ersten Zeile: so prüft ein Test den **genauen**
    /// Schlüssel, ohne ihn zu schreiben.
    erste_zeile_sha256: String,
    /// Kam nach der ersten Zeile noch etwas (der MCP-Strom)?
    danach_mcp: bool,
    /// Wie viele weitere Zeilen kamen.
    weitere_zeilen: usize,
    /// Eine Variable aus der Umgebung des Eintrags (der Test setzt sie).
    marke: Option<String>,
    /// Ist `PATH` gesetzt (die gefilterte Umgebung erlaubt ihn)?
    pfad_gesetzt: bool,
}

fn main() -> std::io::Result<()> {
    // Eine Notbremse: hängt die Leitung, endet die Attrappe von selbst – ein
    // Test soll nie an ihr warten.
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(20));
        std::process::exit(3);
    });
    let ziel = std::env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Aufruf: quiver-key-stub <bericht.json>");
        std::process::exit(2);
    });

    let mut bericht = Bericht {
        daten: std::env::var("QUIVER_TOOL_DATA").ok(),
        schluessel_variable: std::env::var("QUIVER_KEY").ok(),
        marke: std::env::var("QUIVER_ATTRAPPE_MARKE").ok(),
        pfad_gesetzt: std::env::var_os("PATH").is_some(),
        ..Bericht::default()
    };

    // Die erste Zeile: der Schlüssel. Gelesen wird über einen **einen**
    // gepufferten Leser, damit kein Byte des MCP-Stroms verloren geht.
    let stdin = std::io::stdin();
    let mut leser = stdin.lock();
    let mut zeile = Vec::new();
    leser.read_until(b'\n', &mut zeile)?;
    let ohne_ende = zeile.strip_suffix(b"\n").unwrap_or(&zeile);
    bericht.erste_zeile_laenge = ohne_ende.len();
    bericht.schluessel_gueltig = ohne_ende.len() == 64
        && ohne_ende
            .iter()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    {
        use sha2::Digest as _;
        bericht.erste_zeile_sha256 = hex::encode(sha2::Sha256::digest(&zeile));
    }

    // Danach: der MCP-Strom. Ein Anmeldebefehl schließt stdin – dann kommt
    // hier nichts mehr. Gelesen wird **eine** weitere Zeile: mehr braucht der
    // Beweis nicht, und der Client hält seine Leitung offen.
    let mut weitere = Vec::new();
    leser.read_until(b'\n', &mut weitere)?;
    bericht.danach_mcp = !weitere.is_empty();
    bericht.weitere_zeilen = usize::from(!weitere.is_empty());

    std::fs::write(&ziel, serde_json::to_vec(&bericht)?)?;
    Ok(())
}
