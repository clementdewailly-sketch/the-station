//! Bannières, plan de tirages et compléments des succès.

use std::sync::{Arc, RwLock};

use serde::Serialize;
use station_core::odds::{self, Counters, Goal, PlanOdds};
use station_core::suivi::{DatedBanner, Suivi, SuiviInfo};
use station_core::{gacha, net, now_secs};
use tauri::ipc::Response;
use tauri::State;

use crate::{lock_db, write_atomic, AppState, CheckedOnce, Res, UiError};

const EMBEDDED: &[u8] = include_bytes!("../catalogue/suivi.json");

struct Loaded {
    suivi: Arc<Suivi>,
    json: Arc<Vec<u8>>,
}

pub struct Store {
    loaded: RwLock<Loaded>,
    checked: CheckedOnce,
    path: std::path::PathBuf,
}

impl Store {
    /// Le fichier téléchargé s'il est valide et au moins aussi récent que celui de l'app.
    pub fn new(data_dir: &std::path::Path) -> Self {
        let path = data_dir.join("catalogue").join("suivi.json");
        let mut json = EMBEDDED.to_vec();
        let mut suivi = Suivi::from_json(&json).expect("suivi embarqué valide");
        if let Some((s, bytes)) = std::fs::read(&path).ok().and_then(|b| Suivi::from_json(&b).ok().map(|s| (s, b))) {
            if s.info.built_at >= suivi.info.built_at {
                (suivi, json) = (s, bytes);
            }
        }
        Self {
            loaded: RwLock::new(Loaded { suivi: Arc::new(suivi), json: Arc::new(json) }),
            checked: CheckedOnce::default(),
            path,
        }
    }

    pub fn get(&self) -> Arc<Suivi> {
        self.loaded.read().map(|l| l.suivi.clone()).unwrap_or_else(|p| p.into_inner().suivi.clone())
    }
}

/// Le paquet du suivi, en JSON brut.
#[tauri::command]
pub fn suivi_pack(state: State<AppState>) -> Res<Response> {
    let l = state.suivi.loaded.read().map_err(|_| UiError("suivi indisponible".into()))?;
    Ok(Response::new(l.json.as_ref().clone()))
}

#[derive(Serialize)]
pub struct SuiviUpdate {
    status: &'static str,
    info: SuiviInfo,
}

/// Télécharge le suivi publié s'il est plus récent.
#[tauri::command]
pub async fn suivi_update(state: State<'_, AppState>, force: bool) -> Res<SuiviUpdate> {
    let current = state.suivi.get().info.clone();
    let last: u64 = lock_db(&state)?.setting("suivi.checked_at")?.and_then(|v| v.parse().ok()).unwrap_or(0);
    if !force && !state.suivi.checked.is_due(last) {
        return Ok(SuiviUpdate { status: "skipped", info: current });
    }
    let bytes = tauri::async_runtime::spawn_blocking(net::download_suivi).await.map_err(|e| UiError(e.to_string()))??;
    let fresh = Suivi::from_json(&bytes)?;
    lock_db(&state)?.set_setting("suivi.checked_at", &now_secs().to_string())?;
    state.suivi.checked.done();
    let info = fresh.info.clone();
    if info.fingerprint == current.fingerprint || info.built_at <= current.built_at {
        return Ok(SuiviUpdate { status: "up_to_date", info: current });
    }
    write_atomic(&state.suivi.path, &bytes)?;
    *state.suivi.loaded.write().map_err(|_| UiError("suivi indisponible".into()))? =
        Loaded { suivi: Arc::new(fresh), json: Arc::new(bytes) };
    Ok(SuiviUpdate { status: "updated", info })
}

/// Bannières en cours et annoncées, à l'heure du serveur du compte.
#[tauri::command]
pub fn warps_banners(state: State<AppState>, account_id: Option<String>) -> Res<Vec<DatedBanner>> {
    let off = crate::combat::offset(&state, account_id.as_deref())?;
    Ok(state.suivi.get().banners(now_secs() as i64, off))
}

/// Chances de réussite d'un plan de tirages.
#[tauri::command]
pub async fn warps_plan(start: Counters, goals: Vec<Goal>) -> Res<PlanOdds> {
    if goals.len() > 20 || goals.iter().any(|g| !(1..=7).contains(&g.copies) || g.budget > 20_000) {
        return Err(UiError("plan de tirages hors limites".into()));
    }
    tauri::async_runtime::spawn_blocking(move || odds::plan(start, &goals)).await.map_err(|e| UiError(e.to_string()))
}

/// Écrit l'historique d'un compte au format UIGF v4.
#[tauri::command]
pub fn warps_export(state: State<AppState>, account_id: String, path: String) -> Res<usize> {
    let (account, pulls) = {
        let db = lock_db(&state)?;
        (db.account(&account_id)?, db.pulls(&account_id)?)
    };
    let json = gacha::to_uigf(&account.uid, &pulls, now_secs());
    std::fs::write(&path, serde_json::to_vec_pretty(&json)?)?;
    Ok(pulls.len())
}
