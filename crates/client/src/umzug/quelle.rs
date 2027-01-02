// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Die signierte Liste am Release von WyrmForge.
//!
//! Zeile 1 von `update.txt` ist die Ed25519-Unterschrift (hexadezimal), der
//! Rest ist JSON mit Version, Dateinamen, Größen und Prüfsummen. Geglaubt wird
//! nur, was der Schlüssel von WyrmForge unterschrieben hat.

use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::Context;
use quiver_domain::updates::{datei_passt, version_lesen, PaketArt};
use quiver_protocol::{UpdateAngebot, UpdatePaket};
use serde::Deserialize;

use crate::netz;

/// Die Releases von WyrmForge.
pub const SEITE: &str = "https://github.com/patimweb-labs/wyrmforge/releases";
/// Der öffentliche Teil. Der geheime unterschreibt Releases und liegt nur in
/// der Veröffentlichung (Secret `UPDATE_KEY`).
pub const SCHLUESSEL: &str = "0c78b497dc31204fb538b7c724f8164dc61fde6deb891af7222ae568b7a60432";
/// Die signierte Liste am Release.
pub const LISTE: &str = "update.txt";
/// So groß darf die Liste höchstens sein.
pub const LISTE_BYTES: usize = 64 * 1024;
/// So viele Weiterleitungen werden höchstens verfolgt.
const WEITERLEITUNGEN_MAX: usize = 5;
/// Die Ablagen, auf die GitHub für Dateien eines Releases weiterleitet.
const ABLAGEN: [&str; 2] = [
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// Wo gesucht und wem geglaubt wird.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quelle {
    seite: String,
    schluessel: Vec<u8>,
}

#[derive(Debug, Deserialize)]
struct Datei {
    name: String,
    size: u64,
    sha256: String,
}

#[derive(Debug, Deserialize)]
struct Liste {
    version: String,
    files: BTreeMap<String, Datei>,
}

impl Quelle {
    /// Die Veröffentlichung von WyrmForge.
    pub fn offiziell() -> Self {
        Self {
            seite: SEITE.to_string(),
            schluessel: hex::decode(SCHLUESSEL).unwrap_or_default(),
        }
    }

    /// Eine eigene Quelle – **nur** für Tests auf Loopback.
    pub fn auf_loopback(seite: &str, schluessel: &[u8]) -> Self {
        let url = reqwest::Url::parse(seite).expect("Quelle ist eine Adresse");
        assert!(
            crate::freigabe::ist_loopback(&url),
            "eine eigene Quelle gibt es nur auf Loopback, nicht für {seite}"
        );
        Self {
            seite: seite.trim_end_matches('/').to_string(),
            schluessel: schluessel.to_vec(),
        }
    }

    /// Die neueste Version und ihre Pakete für dieses System.
    pub async fn suchen(
        &self,
        http: &reqwest::Client,
        laufend: &str,
        system: &quiver_domain::System,
    ) -> anyhow::Result<UpdateAngebot> {
        let adresse = format!("{}/latest/download/{LISTE}", self.seite);
        let antwort = self.holen(http, &adresse, netz::ANTWORT_FRIST).await?;
        let text = netz::rumpf_begrenzt(antwort, LISTE_BYTES).await?;
        let liste = self.lesen(&text)?;
        let version = version_lesen(&liste.version)
            .context("die Liste nennt keine lesbare Version")?
            .to_string();
        Ok(UpdateAngebot {
            aktuelle_version: laufend.to_string(),
            aenderungen: Some(format!("{SEITE}/tag/v{version}")),
            neueste_version: Some(version),
            pakete: liste
                .files
                .into_values()
                .filter(|datei| datei_passt(&datei.name, &system.system, &system.arch))
                .filter_map(|datei| {
                    Some(UpdatePaket {
                        art: PaketArt::aus_name(&datei.name)?.als_text().to_string(),
                        name: datei.name,
                        groesse: datei.size,
                        sha256: datei.sha256,
                    })
                })
                .collect(),
        })
    }

    /// Ein Paket dieser Version. Geprüft wird es vom Aufrufer gegen die Liste.
    pub(crate) async fn paket(
        &self,
        http: &reqwest::Client,
        version: &str,
        name: &str,
        frist: Duration,
    ) -> anyhow::Result<reqwest::Response> {
        let version = version_lesen(version).context("keine lesbare Version")?;
        let adresse = format!("{}/download/v{version}/{name}", self.seite);
        self.holen(http, &adresse, frist).await
    }

    /// Zeile 1: Unterschrift. Der Rest: was unterschrieben ist.
    fn lesen(&self, text: &[u8]) -> anyhow::Result<Liste> {
        let ende = text
            .iter()
            .position(|b| *b == b'\n')
            .context("der Update-Liste fehlt die Unterschrift")?;
        let (unterschrift, inhalt) = (&text[..ende], &text[ende + 1..]);
        let unterschrift = hex::decode(unterschrift).unwrap_or_default();
        ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, &self.schluessel)
            .verify(inhalt, &unterschrift)
            .map_err(|_| anyhow::anyhow!("die Unterschrift der Update-Liste stimmt nicht"))?;
        serde_json::from_slice(inhalt).context("die Update-Liste ist nicht lesbar")
    }

    /// Holen und Weiterleitungen selbst verfolgen, ohne Token oder Kennung.
    async fn holen(
        &self,
        http: &reqwest::Client,
        adresse: &str,
        frist: Duration,
    ) -> anyhow::Result<reqwest::Response> {
        let mut url = reqwest::Url::parse(adresse).context("unbrauchbare Adresse")?;
        for _ in 0..=WEITERLEITUNGEN_MAX {
            anyhow::ensure!(
                self.erlaubt(&url),
                "die Adresse {url} gehört nicht zum Release von WyrmForge"
            );
            let antwort = http
                .get(url.clone())
                .timeout(frist)
                .send()
                .await
                .context("die Veröffentlichung ist nicht erreichbar")?;
            let status = antwort.status();
            if !status.is_redirection() {
                anyhow::ensure!(
                    status.is_success(),
                    "die Veröffentlichung antwortet mit {status}"
                );
                return Ok(antwort);
            }
            let ziel = antwort
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|wert| wert.to_str().ok())
                .context("eine Weiterleitung ohne Ziel")?;
            url = url.join(ziel).context("unbrauchbares Ziel")?;
        }
        anyhow::bail!("zu viele Weiterleitungen")
    }

    /// Nur die Releases dieses Projekts und die Ablagen von GitHub.
    fn erlaubt(&self, url: &reqwest::Url) -> bool {
        if url.as_str().starts_with(&format!("{}/", self.seite)) {
            return true;
        }
        self.seite == SEITE
            && url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.host_str().is_some_and(|host| ABLAGEN.contains(&host))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair as _};

    fn paar(saat: u8) -> Ed25519KeyPair {
        Ed25519KeyPair::from_seed_unchecked(&[saat; 32]).unwrap()
    }

    fn quelle() -> Quelle {
        Quelle::auf_loopback("http://127.0.0.1:1", paar(7).public_key().as_ref())
    }

    fn signiert(saat: u8, inhalt: &str) -> Vec<u8> {
        let unterschrift = hex::encode(paar(saat).sign(inhalt.as_bytes()));
        format!("{unterschrift}\n{inhalt}").into_bytes()
    }

    #[test]
    fn nur_die_eigene_unterschrift_gilt() {
        let inhalt = r#"{"version":"1.2.3","files":{"a":{"name":"a","size":1,"sha256":"x"}}}"#;
        let gut = signiert(7, inhalt);
        assert_eq!(quelle().lesen(&gut).unwrap().version, "1.2.3");
        let mut veraendert = gut.clone();
        let stelle = veraendert.len() - 5;
        veraendert[stelle] ^= 1;
        for schlecht in [
            signiert(8, inhalt),
            veraendert,
            inhalt.as_bytes().to_vec(),
            vec![],
        ] {
            assert!(quelle().lesen(&schlecht).is_err());
        }
        assert_eq!(Quelle::offiziell().schluessel.len(), 32);
    }

    #[test]
    fn nur_eigene_releases_und_die_ablagen_von_github() {
        let q = Quelle::offiziell();
        let url = |s: &str| reqwest::Url::parse(s).unwrap();
        for gut in [
            "https://github.com/patimweb-labs/wyrmforge/releases/latest/download/update.txt",
            "https://github.com/patimweb-labs/wyrmforge/releases/download/v1.0.0/update.txt",
            "https://release-assets.githubusercontent.com/x",
        ] {
            assert!(q.erlaubt(&url(gut)), "{gut}");
        }
        for schlecht in [
            "https://github.com/angreifer/repo/releases/download/v1/update.txt",
            "https://github.com/patimweb-labs/wyrmforge/releases/../../../angreifer/x",
            "http://release-assets.githubusercontent.com/x",
            "https://x@release-assets.githubusercontent.com/x",
            "https://example.test/x",
        ] {
            assert!(!q.erlaubt(&url(schlecht)), "{schlecht}");
        }
    }
}
