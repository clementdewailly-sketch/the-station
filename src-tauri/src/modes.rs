//! Univers parallèle et Guerres des monnaies : paquet de la saison et notes du joueur.

use std::sync::{Arc, RwLock};

use serde::Serialize;
use station_core::db::ModeEntry;
use station_core::modes::{check, ModesInfo};
use station_core::{net, now_secs};
use tauri::ipc::Response;
use tauri::State;

use crate::{lock_db, write_atomic, AppState, CheckedOnce, Res, UiError};

const EMBEDDED: &[u8] = include_bytes!("../catalogue/modes.json");

struct Loaded {
    info: ModesInfo,
    json: Arc<Vec<u8>>,
}

pub struct Modes {
    loaded: RwLock<Loaded>,
    checked: CheckedOnce,
    path: std::path::PathBuf,
}

impl Modes {
    /// Même règle que le catalogue : le fichier téléchargé s'il est valide et
    /// au moins aussi récent que celui de l'app.
    pub fn new(data_dir: &std::path::Path) -> Self {
        let path = data_dir.join("catalogue").join("modes.json");
        let mut loaded =
            Loaded { info: check(EMBEDDED).expect("paquet des modes embarqué valide"), json: Arc::new(EMBEDDED.to_vec()) };
        if let Ok(bytes) = std::fs::read(&path) {
            if let Ok(info) = check(&bytes) {
                if info.built_at >= loaded.info.built_at {
                    loaded = Loaded { info, json: Arc::new(bytes) };
                }
            }
        }
        Self { loaded: RwLock::new(loaded), checked: CheckedOnce::default(), path }
    }
}

const UNAVAILABLE: &str = "données des modes indisponibles";

/// Le paquet, en JSON brut.
#[tauri::command]
pub fn modes_pack(state: State<AppState>) -> Res<Response> {
    let loaded = state.modes.loaded.read().map_err(|_| UiError(UNAVAILABLE.into()))?;
    Ok(Response::new(loaded.json.as_ref().clone()))
}

#[derive(Serialize)]
pub struct ModesUpdate {
    status: &'static str,
    info: ModesInfo,
}

/// Télécharge le paquet publié s'il est plus récent.
#[tauri::command]
pub async fn modes_update(state: State<'_, AppState>, force: bool) -> Res<ModesUpdate> {
    let current = state.modes.loaded.read().map_err(|_| UiError(UNAVAILABLE.into()))?.info.clone();
    let last: u64 = lock_db(&state)?.setting("modes.checked_at")?.and_then(|v| v.parse().ok()).unwrap_or(0);
    if !force && !state.modes.checked.is_due(last) {
        return Ok(ModesUpdate { status: "skipped", info: current });
    }
    let bytes = tauri::async_runtime::spawn_blocking(net::download_modes).await.map_err(|e| UiError(e.to_string()))??;
    let info = check(&bytes)?;
    lock_db(&state)?.set_setting("modes.checked_at", &now_secs().to_string())?;
    state.modes.checked.done();
    if info.fingerprint == current.fingerprint || info.built_at <= current.built_at {
        return Ok(ModesUpdate { status: "up_to_date", info: current });
    }
    write_atomic(&state.modes.path, &bytes)?;
    *state.modes.loaded.write().map_err(|_| UiError(UNAVAILABLE.into()))? = Loaded { info: info.clone(), json: Arc::new(bytes) };
    Ok(ModesUpdate { status: "updated", info })
}

#[tauri::command]
pub fn mode_entries(state: State<AppState>, account_id: String, mode: String) -> Res<Vec<ModeEntry>> {
    Ok(lock_db(&state)?.mode_entries(&account_id, &mode)?)
}

#[tauri::command]
pub fn mode_entry_save(state: State<AppState>, account_id: String, entry: ModeEntry) -> Res<String> {
    Ok(lock_db(&state)?.save_mode_entry(&account_id, &entry)?)
}

#[tauri::command]
pub fn mode_entry_delete(state: State<AppState>, account_id: String, id: String) -> Res<()> {
    Ok(lock_db(&state)?.delete_mode_entry(&account_id, &id)?)
}
