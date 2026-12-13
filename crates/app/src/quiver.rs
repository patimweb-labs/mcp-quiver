// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Der Weg zu den Tools: MCP über den lokalen Quiver-Endpunkt, mit dem Token
//! der App. Zugangsdaten zu den Diensten sieht die App nie.

use rmcp::model::{CallToolRequestParams, JsonObject};
use rmcp::service::RunningService;
use rmcp::transport::streamable_http_client::{
    StreamableHttpClientTransport, StreamableHttpClientTransportConfig,
};
use rmcp::{RoleClient, ServiceExt};
use serde_json::{Map, Value};
use tokio::sync::Mutex;

use crate::laufzeit::{Antwort, Werkzeuge, Zukunft};

pub struct Quiver {
    url: String,
    token: String,
    verbindung: Mutex<Option<RunningService<RoleClient, ()>>>,
}

impl Quiver {
    pub fn neu(url: String, token: String) -> Self {
        Self {
            url,
            token,
            verbindung: Mutex::new(None),
        }
    }

    async fn verbinden(&self) -> Result<RunningService<RoleClient, ()>, String> {
        let transport = StreamableHttpClientTransport::from_config(
            StreamableHttpClientTransportConfig::with_uri(self.url.clone())
                .auth_header(&self.token),
        );
        ().serve(transport)
            .await
            .map_err(|e| format!("Quiver nicht erreichbar – läuft der Client? ({e})"))
    }

    async fn einmal(&self, name: &str, argumente: &JsonObject) -> Result<Antwort, String> {
        let mut verbindung = self.verbindung.lock().await;
        if verbindung.is_none() {
            *verbindung = Some(self.verbinden().await?);
        }
        let dienst = verbindung.as_ref().ok_or("keine Verbindung")?;
        let anfrage =
            CallToolRequestParams::new(name.to_string()).with_arguments(argumente.clone());
        match dienst.peer().call_tool(anfrage).await {
            Ok(ergebnis) => {
                let text = ergebnis
                    .content
                    .iter()
                    .filter_map(|b| b.as_text().map(|t| t.text.clone()))
                    .collect::<Vec<_>>()
                    .join("\n");
                Ok(Antwort {
                    text,
                    strukturiert: ergebnis.structured_content.clone(),
                    fehler: ergebnis.is_error.unwrap_or(false),
                })
            }
            Err(fehler) => {
                // Sitzung abgelaufen oder Client neu gestartet: beim nächsten
                // Versuch neu verbinden.
                *verbindung = None;
                Err(fehler.to_string())
            }
        }
    }
}

impl Werkzeuge for Quiver {
    fn aufrufen(
        &self,
        name: String,
        argumente: Map<String, Value>,
        wiederholbar: bool,
    ) -> Zukunft<'_, Result<Antwort, String>> {
        Box::pin(async move {
            match self.einmal(&name, &argumente).await {
                // Einmal neu verbinden – nach 10 Minuten ohne Nutzung ist die
                // Sitzung am Endpunkt abgelaufen. Nur bei lesenden Tools:
                // ein Senden wird nie wiederholt.
                Err(_) if wiederholbar => self.einmal(&name, &argumente).await,
                anderes => anderes,
            }
        })
    }
}
