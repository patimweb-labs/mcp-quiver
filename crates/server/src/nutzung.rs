// SPDX-License-Identifier: MIT
// Copyright (C) 2026 Patrick Weppelmann

//! Anonyme Nutzungsstatistik (Aufgabe 41): das Gerät schickt Tageszähler, der
//! Server **addiert** sie – und vergisst, wer sie geschickt hat.
//!
//! Was hier bewusst fehlt:
//!
//! - **Kein Gerätebezug.** Der Handler bekommt die Kennung des Geräts von der
//!   Wache (es muss sich anmelden dürfen), gibt sie aber nicht weiter: weder an
//!   die Datenbank ([`crate::speicher::nutzung_addieren`] kennt sie nicht) noch
//!   ins Log. Der einzige Ort, an dem sie kurz steht, ist die Drossel im
//!   Arbeitsspeicher – sie zählt die Berichte **eines Tages** und fällt mit dem
//!   Tageswechsel weg.
//! - **Keine Prüfspur.** Der Weg liegt nicht im Verwaltungs-Router, an dem die
//!   Spur hängt; er änderte auch nichts, was ein Mensch nachlesen müsste.
//! - **Kein einzelner Bericht.** Gespeichert werden nur Summen
//!   (Tag, Eintrag, Werkzeug, Agent) und die Kennung des Berichts für die
//!   Idempotenz.
//!
//! Die Verwaltung sieht über `GET /admin/nutzung` nur Summen: je Eintrag und
//! Werkzeug, je Agent und was im Zeitraum **gar nicht** genutzt wurde.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use axum::extract::{Extension, Query, State};
use axum::http::StatusCode;
use axum::Json;
use quiver_domain::GeraetId;
use quiver_protocol::{
    tag_als_zahl, tag_aus_sekunden, tag_aus_tagen, AgentArt, NutzungAgentStand, NutzungBericht,
    NutzungEintragStand, NutzungStand, NutzungTag,
};

use crate::db;
use crate::fehler::{Ergebnis, FehlerAntwort};
use crate::speicher;
use crate::zustand::Zustand;

/// So viele Tage darf eine Abfrage der Verwaltung höchstens umfassen.
pub const ZEITRAUM_TAGE_MAX: i64 = speicher::NUTZUNG_TAGE;

/// `POST /geraet/nutzung`: die anonymen Tageszähler eines abgeschlossenen Tages.
///
/// Antwort **204** – auch dann, wenn der Bericht schon gezählt wurde (gleiche
/// Kennung): der Client soll nicht unterscheiden müssen, ob er der erste war.
pub(crate) async fn melden(
    State(zustand): State<Arc<Zustand>>,
    // Die Wache hat das Gerät geprüft; hier wird die Kennung **nicht** benutzt,
    // außer für die Drossel (nur im Speicher, nur für diesen Tag).
    Extension(id): Extension<GeraetId>,
    req: axum::extract::Request,
) -> Ergebnis<StatusCode> {
    let (_, rumpf) = req.into_parts();
    let bytes = axum::body::to_bytes(rumpf, quiver_protocol::NUTZUNG_RUMPF_BYTES)
        .await
        .map_err(|_| {
            FehlerAntwort::ungueltig(format!(
                "der Rumpf ist zu groß (höchstens {} KiB)",
                quiver_protocol::NUTZUNG_RUMPF_BYTES / 1024
            ))
        })?;
    // Der Serde-Text nennt Feldpfade und Werte aus dem Rumpf: nach außen nur
    // eine kurze Meldung mit Kennung, die Einzelheiten ins Log.
    let bericht: NutzungBericht = serde_json::from_slice(&bytes).map_err(|fehler| {
        let kennung = crate::hilfen::kennung_erzeugen();
        tracing::warn!(kennung = %kennung, "Nutzungsbericht nicht lesbar: {fehler}");
        FehlerAntwort::ungueltig(format!(
            "der Rumpf passt nicht zum Vertrag (Kennung {kennung})"
        ))
    })?;
    let heute = tag_aus_sekunden(zustand.uhr.jetzt().unix_timestamp());
    bericht.pruefen(&heute).map_err(FehlerAntwort::ungueltig)?;
    if !zustand.nutzung_zaehlen(&id, &heute) {
        return Err(FehlerAntwort::neu(
            StatusCode::TOO_MANY_REQUESTS,
            format!(
                "zu viele Berichte an einem Tag (höchstens {})",
                crate::zustand::NUTZUNG_BERICHTE_JE_TAG
            ),
        ));
    }
    // Ab hier ist der Bericht anonym: nur Tag, Zeilen und die Kennung.
    let gezaehlt = db(&zustand, move |conn| {
        speicher::nutzung_addieren(conn, &bericht)
    })
    .await?;
    match gezaehlt {
        Some(zeilen) => tracing::debug!(zeilen, "Nutzungsbericht gezählt"),
        None => tracing::debug!("Nutzungsbericht war schon gezählt"),
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Die Abfrage der Verwaltung: `?from=JJJJ-MM-TT&to=JJJJ-MM-TT`.
#[derive(Debug, Default, serde::Deserialize)]
pub(crate) struct Zeitraum {
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    to: Option<String>,
}

/// `GET /admin/nutzung`: Summen eines Zeitraums.
///
/// Ohne Angabe gelten die letzten 30 Tage (bis heute). Ein Zeitraum über
/// [`ZEITRAUM_TAGE_MAX`] Tagen oder ein Tag vor dem anderen ist ein Fehler –
/// sonst käme eine unbrauchbar große Antwort.
pub(crate) async fn stand(
    State(zustand): State<Arc<Zustand>>,
    Query(abfrage): Query<Zeitraum>,
) -> Ergebnis<Json<NutzungStand>> {
    let heute = tag_aus_sekunden(zustand.uhr.jetzt().unix_timestamp());
    let bis = match abfrage.to {
        Some(bis) => tag_pruefen("to", &bis)?,
        None => heute.clone(),
    };
    let von = match abfrage.from {
        Some(von) => tag_pruefen("from", &von)?,
        // Standard: 30 Tage einschließlich heute.
        None => tag_aus_tagen(tag_als_zahl(&bis).unwrap_or(0) - 29),
    };
    let (von_zahl, bis_zahl) = (
        tag_als_zahl(&von).unwrap_or(0),
        tag_als_zahl(&bis).unwrap_or(0),
    );
    if von_zahl > bis_zahl {
        return Err(FehlerAntwort::ungueltig(format!(
            "from ({von}) liegt nach to ({bis})"
        )));
    }
    if bis_zahl - von_zahl + 1 > ZEITRAUM_TAGE_MAX {
        return Err(FehlerAntwort::ungueltig(format!(
            "der Zeitraum ist zu groß (höchstens {ZEITRAUM_TAGE_MAX} Tage)"
        )));
    }

    let (zeilen, bibliothek) = db(&zustand, {
        let von = von.clone();
        let bis = bis.clone();
        move |conn| {
            Ok((
                speicher::nutzung_zeitraum(conn, &von, &bis)?,
                speicher::nutzung_bibliothek(conn)?,
            ))
        }
    })
    .await?;

    // Je Eintrag und Werkzeug eine Zeile; der Verlauf je Tag kommt dazu.
    let mut paare: BTreeMap<(String, String), NutzungEintragStand> = BTreeMap::new();
    let mut agenten: BTreeMap<AgentArt, u64> = BTreeMap::new();
    let mut genutzt: BTreeSet<String> = BTreeSet::new();
    for zeile in zeilen {
        genutzt.insert(zeile.entry.clone());
        let eintrag = paare
            .entry((zeile.entry.clone(), zeile.tool.clone()))
            .or_insert_with(|| NutzungEintragStand {
                entry: zeile.entry.clone(),
                tool: zeile.tool.clone(),
                calls: 0,
                errors: 0,
                duration: [0; quiver_protocol::NUTZUNG_DAUER_KLASSEN],
                days: Vec::new(),
            });
        eintrag.calls += zeile.calls;
        eintrag.errors += zeile.errors;
        for (ziel, quelle) in eintrag.duration.iter_mut().zip(zeile.duration) {
            *ziel += quelle;
        }
        eintrag.days.push(NutzungTag {
            day: zeile.day.clone(),
            calls: zeile.calls,
            errors: zeile.errors,
        });
        let art = AgentArt::aus_str(&zeile.agent);
        *agenten.entry(art).or_insert(0) += zeile.calls;
    }
    let mut entries: Vec<NutzungEintragStand> = paare.into_values().collect();
    for eintrag in &mut entries {
        eintrag.days.sort_by(|a, b| a.day.cmp(&b.day));
    }
    // Standard der Verwaltung: Aufrufe absteigend, dann nach Namen.
    entries.sort_by(|a, b| {
        b.calls
            .cmp(&a.calls)
            .then_with(|| a.entry.cmp(&b.entry))
            .then_with(|| a.tool.cmp(&b.tool))
    });
    let mut agents: Vec<NutzungAgentStand> = agenten
        .into_iter()
        .map(|(agent, calls)| NutzungAgentStand { agent, calls })
        .collect();
    agents.sort_by(|a, b| b.calls.cmp(&a.calls).then_with(|| a.agent.cmp(&b.agent)));

    let unused = bibliothek
        .into_iter()
        .filter(|id| !genutzt.contains(id))
        .collect();

    Ok(Json(NutzungStand {
        start: von,
        end: bis,
        entries,
        agents,
        unused,
    }))
}

/// Ein Tag aus der Abfrage; `Err` ist ein 400 mit lesbarem Text.
fn tag_pruefen(name: &str, text: &str) -> Ergebnis<String> {
    if tag_als_zahl(text).is_none() {
        return Err(FehlerAntwort::ungueltig(format!(
            "{name} ist kein Datum der Form JJJJ-MM-TT: {text:?}"
        )));
    }
    Ok(text.to_string())
}
