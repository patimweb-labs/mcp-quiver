// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Rechte am lokalen MCP-Endpunkt. Einträge kommen aus der Werkzeugtabelle,
//! App-Freigaben beziehen sich auf den vollständigen Werkzeugnamen.
use super::{hilfen, name_vergeben, profil, Kern};
use quiver_domain::EintragId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "items", rename_all = "camelCase")]
pub enum Zugriff {
    #[default]
    #[serde(rename = "all")]
    Alle,
    #[serde(rename = "entries")]
    Auswahl(BTreeSet<EintragId>),
    App(BTreeSet<String>),
}

impl Zugriff {
    pub(crate) fn erlaubt(&self, name: &str, eintrag: Option<&EintragId>) -> bool {
        match self {
            Self::Alle => true,
            Self::Auswahl(ids) => {
                name.starts_with(super::endpunkt::EIGEN_PRAEFIX)
                    || eintrag.is_some_and(|id| ids.contains(id))
            }
            Self::App(namen) => {
                !name.starts_with(super::endpunkt::EIGEN_PRAEFIX) && namen.contains(name)
            }
        }
    }
}

impl Kern {
    /// Einen Agenten koppeln. Das Token kommt **einmal** zurück; gespeichert
    /// wird nur sein Hash.
    ///
    /// Jeder Agent nur einmal: ein Name, den es schon gibt (ohne Groß-/
    /// Kleinschreibung und ohne Leerzeichen am Rand), wird abgelehnt. Mehrere
    /// *Sitzungen* desselben Agenten sind davon nicht betroffen – sie teilen
    /// sich das eine Token.
    pub async fn agent_koppeln(&self, name: &str) -> anyhow::Result<String> {
        let name = name.trim();
        if name.to_lowercase().starts_with("app · ") {
            anyhow::bail!("Der Namensraum App · ist für Quiver-Apps reserviert");
        }
        if name.is_empty() {
            anyhow::bail!("Name fehlt");
        }
        let token = hilfen::token_erzeugen();
        let id = hilfen::kennung_erzeugen();
        {
            let mut stand = self.innen.stand();
            if name_vergeben(&stand.agenten, name) {
                anyhow::bail!("Agent {name} ist schon gekoppelt");
            }
            stand.agenten.push(profil::Agent {
                id,
                name: name.to_string(),
                token_hash: hilfen::hash(&token),
                zugriff: Zugriff::Alle,
            });
        }
        self.innen.speichern();
        self.innen.modell_schicken();
        Ok(token)
    }

    /// Neues Token für einen gekoppelten Agenten. Das alte gilt sofort nicht
    /// mehr: offene Sitzungen werden beim nächsten Aufruf mit 401 abgewiesen.
    pub async fn agent_token_erneuern(&self, id: &str) -> anyhow::Result<String> {
        let token = hilfen::token_erzeugen();
        let hash = hilfen::hash(&token);
        {
            let mut stand = self.innen.stand();
            let agent = stand
                .agenten
                .iter_mut()
                .find(|agent| agent.id == id)
                .ok_or_else(|| anyhow::anyhow!("Agent {id} ist nicht gekoppelt"))?;
            if matches!(agent.zugriff, Zugriff::App(_)) {
                anyhow::bail!("App bitte neu öffnen");
            }
            agent.token_hash = hash;
        }
        self.innen.speichern();
        self.innen.modell_schicken();
        Ok(token)
    }

    /// Die Auswahl betrifft auch bereits offene Sitzungen.
    pub async fn agent_auswahl(
        &self,
        id: &str,
        auswahl: Option<BTreeSet<EintragId>>,
    ) -> anyhow::Result<()> {
        {
            // Wie beim gewöhnlichen Speichern zuerst die Schreibsperre nehmen.
            // Neue Rechte gelten erst nach erfolgreichem atomarem Schreiben.
            let _wache = self
                .innen
                .speicher_wache
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let mut profil = self.innen.stand().profil();
            let agent = profil
                .agenten
                .iter_mut()
                .find(|a| a.id == id)
                .ok_or_else(|| anyhow::anyhow!("Agent nicht vorhanden"))?;
            let zugriff = auswahl.map_or(Zugriff::Alle, Zugriff::Auswahl);
            agent.zugriff = zugriff.clone();
            profil.speichern(&self.innen.konfig.profil)?;
            if let Some(agent) = self.innen.stand().agenten.iter_mut().find(|a| a.id == id) {
                agent.zugriff = zugriff;
            }
        }
        self.innen.modell_schicken();
        self.innen.liste_geaendert().await;
        Ok(())
    }

    /// App-Zugänge bleiben im Arbeitsspeicher. Eine Umbenennung ändert die ID nicht.
    pub fn app_zugang(
        &self,
        app_id: &str,
        name: &str,
        tools: BTreeSet<String>,
    ) -> anyhow::Result<String> {
        if app_id.is_empty() || name.trim().is_empty() {
            anyhow::bail!("App-Kennung oder Name fehlt");
        }
        let id = format!("app:{app_id}");
        let token = hilfen::token_erzeugen();
        {
            let mut stand = self.innen.stand();
            stand.agenten.retain(|a| a.id != id);
            stand.agenten.push(profil::Agent {
                id,
                name: format!("App · {}", name.trim()),
                token_hash: hilfen::hash(&token),
                zugriff: Zugriff::App(tools),
            });
        }
        self.innen.modell_schicken();
        Ok(token)
    }

    pub fn app_entziehen(&self, app_id: &str) {
        let id = format!("app:{app_id}");
        self.innen.stand().agenten.retain(|a| a.id != id);
        self.innen.modell_schicken();
    }

    /// Einem Agenten den Zugang nehmen.
    pub async fn agent_entfernen(&self, id: &str) -> anyhow::Result<()> {
        {
            let mut stand = self.innen.stand();
            stand.agenten.retain(|agent| agent.id != id);
        }
        self.innen.speichern();
        self.innen.modell_schicken();
        Ok(())
    }
}
