//! Actualités officielles et équipes de joueurs, relevées par
//! `tools/actus/construire.mjs` et publiées avec les autres données de l'app.

use serde_json::Value;
use station_core::{net, Error};
use tauri::ipc::Response;
use tauri::State;

use crate::bases::{Edition, Kind};
use crate::{AppState, Res};

const FORMAT: u64 = 1;

/// L'interface lit le paquet elle-même : seule sa date sert ici.
pub struct Actus {
    built_at: u64,
}

pub static ACTUS: Kind<Actus> = Kind {
    name: "actus",
    embedded: include_bytes!("../catalogue/actus.json"),
    read,
    edition: |a| Edition { built_at: a.built_at, fingerprint: a.built_at.to_string() },
    download: net::download_actus,
};

/// Le paquet, s'il est lisible par cette version de l'app.
fn read(bytes: &[u8]) -> station_core::Result<Actus> {
    let v: Value = serde_json::from_slice(bytes)?;
    match v["built_at"].as_u64() {
        Some(built_at) if v["format"] == FORMAT && v["news"].is_array() && v["lineups"].is_array() => Ok(Actus { built_at }),
        _ => Err(Error::Invalid("paquet des actualités illisible".into())),
    }
}

/// Le paquet, en JSON brut, après l'avoir rafraîchi si c'est le moment. Sans
/// réseau, le dernier connu.
#[tauri::command]
pub async fn actus_pack(state: State<'_, AppState>, force: bool) -> Res<Response> {
    match state.actus.update(&state, force).await {
        Err(e) if force => Err(e),
        _ => Ok(state.actus.pack()),
    }
}
