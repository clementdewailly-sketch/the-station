//! Actualités officielles et équipes de joueurs, relevées par
//! `tools/actus/construire.mjs` et publiées avec les autres données de l'app.

use std::path::Path;

use station_core::{net, now_secs};
use tauri::ipc::Response;
use tauri::State;

use crate::{lock_db, write_atomic, AppState, CheckedOnce, Res, UiError};

const FORMAT: u64 = 1;
const EMBEDDED: &[u8] = include_bytes!("../catalogue/actus.json");

pub struct Store {
    path: std::path::PathBuf,
    checked: CheckedOnce,
}

impl Store {
    pub fn new(data_dir: &Path) -> Self {
        Self { path: data_dir.join("catalogue").join("actus.json"), checked: CheckedOnce::default() }
    }

    /// Le plus récent des deux : fichier téléchargé, ou celui de l'app.
    fn current(&self) -> Vec<u8> {
        match std::fs::read(&self.path) {
            Ok(bytes) if built_at(&bytes) >= built_at(EMBEDDED) => bytes,
            _ => EMBEDDED.to_vec(),
        }
    }
}

/// Date du paquet, s'il est lisible par cette version de l'app.
fn built_at(bytes: &[u8]) -> Option<u64> {
    let v: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    (v["format"] == FORMAT && v["news"].is_array() && v["lineups"].is_array()).then(|| v["built_at"].as_u64())?
}

/// Le paquet, en JSON brut, après l'avoir rafraîchi si c'est le moment. Sans
/// réseau, le dernier connu.
#[tauri::command]
pub async fn actus_pack(state: State<'_, AppState>, force: bool) -> Res<Response> {
    let last: u64 = lock_db(&state)?.setting("actus.checked_at")?.and_then(|v| v.parse().ok()).unwrap_or(0);
    if force || state.actus.checked.is_due(last) {
        let got = tauri::async_runtime::spawn_blocking(net::download_actus).await.map_err(|e| UiError(e.to_string()))?;
        match got {
            Ok(bytes) => {
                if built_at(&bytes) > built_at(&state.actus.current()) {
                    write_atomic(&state.actus.path, &bytes)?;
                }
                lock_db(&state)?.set_setting("actus.checked_at", &now_secs().to_string())?;
                state.actus.checked.done();
            }
            Err(e) if force => return Err(e.into()),
            Err(_) => {}
        }
    }
    Ok(Response::new(state.actus.current()))
}
