//! Ennemis, effets et rotations de la simulation : trois fichiers mis à jour ensemble.

use std::sync::{Arc, RwLock};

use station_core::commands::Fights;
use station_core::{net, now_secs};
use tauri::State;

use crate::bases::Update;
use crate::{lock_db, write_atomic, AppState, CheckedOnce, Res, UiError};

const EMBEDDED_ROTATIONS: &[u8] = include_bytes!("../catalogue/rotations.json");
const EMBEDDED_SCRIPTS: &[u8] = include_bytes!("../catalogue/comportements.json");
const EMBEDDED_LIBRARY: &str = include_str!("../catalogue/combat.txt");

/// Ennemis et effets des combats, avec leur mise à jour.
pub struct Combat {
    loaded: RwLock<Arc<Fights>>,
    checked: CheckedOnce,
    dir: std::path::PathBuf,
}

impl Combat {
    /// Même règle que le catalogue : les fichiers téléchargés s'ils sont valides
    /// et au moins aussi récents que ceux de l'app.
    pub fn new(data_dir: &std::path::Path) -> Self {
        let dir = data_dir.join("catalogue");
        let mut loaded = Fights::load(EMBEDDED_ROTATIONS, EMBEDDED_SCRIPTS, EMBEDDED_LIBRARY).expect("données de combat embarquées valides");
        let disk = || {
            let read = |f: &str| std::fs::read(dir.join(f)).ok();
            let library = std::fs::read_to_string(dir.join("combat.txt")).ok()?;
            Fights::load(&read("rotations.json")?, &read("comportements.json")?, &library).ok()
        };
        if let Some(disk) = disk() {
            if disk.rotations.info.built_at >= loaded.rotations.info.built_at {
                loaded = disk;
            }
        }
        Self { loaded: RwLock::new(Arc::new(loaded)), checked: CheckedOnce::default(), dir }
    }

    pub fn get(&self) -> Arc<Fights> {
        self.loaded.read().map(|l| l.clone()).unwrap_or_else(|p| p.into_inner().clone())
    }
}

/// Télécharge les rotations publiées si elles sont plus récentes.
#[tauri::command]
pub async fn combat_update(state: State<'_, AppState>, force: bool) -> Res<Update> {
    let current = state.combat.get().rotations.info.clone();
    let last: u64 = lock_db(&state)?.setting("combat.checked_at")?.and_then(|v| v.parse().ok()).unwrap_or(0);
    if !force && !state.combat.checked.is_due(last) {
        return Ok(Update { status: "skipped" });
    }
    let files =
        tauri::async_runtime::spawn_blocking(net::download_combat).await.map_err(|e| UiError(e.to_string()))??;
    // Une description écrite pour une version plus récente de l'app est refusée
    // ici : on garde alors celle de l'app.
    let fresh = Fights::load(&files.rotations, &files.scripts, &files.library)?;
    lock_db(&state)?.set_setting("combat.checked_at", &now_secs().to_string())?;
    state.combat.checked.done();
    let info = fresh.rotations.info.clone();
    if info.fingerprint == current.fingerprint || info.built_at <= current.built_at {
        return Ok(Update { status: "up_to_date" });
    }
    write_atomic(&state.combat.dir.join("rotations.json"), &files.rotations)?;
    write_atomic(&state.combat.dir.join("comportements.json"), &files.scripts)?;
    write_atomic(&state.combat.dir.join("combat.txt"), files.library.as_bytes())?;
    *state.combat.loaded.write().map_err(|_| UiError("données de combat indisponibles".into()))? = Arc::new(fresh);
    Ok(Update { status: "updated" })
}
