//! Catalogue du jeu et fiches détaillées : chargement, complément, mise à jour.

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use serde::Serialize;
use station_core::catalogue::{Catalogue, PackInfo};
use station_core::commands::Game;
use station_core::complement::Complement;
use station_core::sheets::Sheets;
use station_core::{net, now_secs};
use tauri::ipc::Response;
use tauri::State;

use crate::{images, lock_db, write_atomic, AppState, CheckedOnce, Res, UiError};

/// Paquet de secours embarqué dans l'exécutable (construit à la compilation).
const EMBEDDED_PACK: &[u8] = include_bytes!("../catalogue/fr.json");
/// Fiches détaillées embarquées (construites avec le catalogue).
const EMBEDDED_SHEETS: &[u8] = include_bytes!("../catalogue/fiches.json");
/// Nouveautés du jeu que la source habituelle n'a pas encore (tools/complement).
const EMBEDDED_COMPLEMENT: &[u8] = include_bytes!("../catalogue/complement.json");
const LANG: &str = "fr";
/// Fichiers téléchargés.
const PACK: &str = "fr.json";
const SHEETS: &str = "fiches.json";
const COMPLEMENT: &str = "complement.json";

struct Loaded {
    catalogue: Arc<Catalogue>,
    /// Paquet déjà sérialisé, envoyé tel quel à l'interface.
    json: Arc<Vec<u8>>,
    from_disk: bool,
}

struct LoadedSheets {
    sheets: Arc<Sheets>,
    json: Arc<Vec<u8>>,
}

pub struct Store {
    loaded: RwLock<Loaded>,
    sheets: RwLock<LoadedSheets>,
    complement: RwLock<Arc<Complement>>,
    checked: CheckedOnce,
    dir: PathBuf,
}

impl Store {
    pub fn new(data_dir: &Path) -> Self {
        let dir = data_dir.join("catalogue");
        let extra = load_complement(&dir.join(COMPLEMENT));
        Self {
            loaded: RwLock::new(load_catalogue(&dir.join(PACK), &extra)),
            sheets: RwLock::new(load_sheets(&dir.join(SHEETS), &extra)),
            complement: RwLock::new(extra),
            checked: CheckedOnce::default(),
            dir,
        }
    }

    fn path(&self, file: &str) -> PathBuf {
        self.dir.join(file)
    }
}

/// Toutes les données du jeu en service, pour une action.
pub fn game(state: &AppState) -> Game {
    Game {
        catalogue: catalogue(state),
        kits: state.kits.get(),
        sheets: sheets(state),
        fights: state.combat.get(),
        suivi: state.suivi.get(),
    }
}

pub fn catalogue(state: &AppState) -> Arc<Catalogue> {
    state.game.loaded.read().map(|l| l.catalogue.clone()).unwrap_or_else(|p| p.into_inner().catalogue.clone())
}

pub fn sheets(state: &AppState) -> Arc<Sheets> {
    state.game.sheets.read().map(|l| l.sheets.clone()).unwrap_or_else(|p| p.into_inner().sheets.clone())
}

pub fn complement(state: &AppState) -> Arc<Complement> {
    state.game.complement.read().map(|c| c.clone()).unwrap_or_else(|p| p.into_inner().clone())
}

/// Le complément le plus récent, téléchargé ou embarqué.
fn load_complement(path: &std::path::Path) -> Arc<Complement> {
    let embedded = Complement::from_json(EMBEDDED_COMPLEMENT).expect("complément embarqué valide");
    let disk = std::fs::read(path).ok().and_then(|b| Complement::from_json(&b).ok());
    Arc::new(disk.filter(|d| d.info.built_at >= embedded.info.built_at).unwrap_or(embedded))
}

/// Charge le catalogue : celui téléchargé s'il est valide et au moins aussi
/// récent que celui embarqué, sinon celui embarqué.
fn load_catalogue(path: &std::path::Path, extra: &Complement) -> Loaded {
    let embedded = Catalogue::from_json(EMBEDDED_PACK).expect("paquet embarqué valide");
    let disk = std::fs::read(path).ok().and_then(|bytes| Some((Catalogue::from_json(&bytes).ok()?, bytes)));
    let (cat, bytes, from_disk) = match disk {
        Some((disk, bytes)) if disk.info().built_at >= embedded.info().built_at => (disk, bytes, true),
        _ => (embedded, EMBEDDED_PACK.to_vec(), false),
    };
    let mut pack = cat.pack;
    let json = if extra.fill_pack(&mut pack) { serde_json::to_vec(&pack).unwrap_or(bytes) } else { bytes };
    Loaded { catalogue: Arc::new(Catalogue::new(pack)), json: Arc::new(json), from_disk }
}

/// Même règle encore pour les fiches détaillées.
fn load_sheets(path: &std::path::Path, extra: &Complement) -> LoadedSheets {
    let embedded = Sheets::from_json(EMBEDDED_SHEETS).expect("fiches embarquées valides");
    let disk = std::fs::read(path).ok().and_then(|bytes| Some((Sheets::from_json(&bytes).ok()?, bytes)));
    let (sheets, bytes) = match disk {
        Some((disk, bytes)) if disk.pack.info.built_at >= embedded.pack.info.built_at => (disk, bytes),
        _ => (embedded, EMBEDDED_SHEETS.to_vec()),
    };
    let mut pack = sheets.pack;
    let json = if extra.fill_sheets(&mut pack) { serde_json::to_vec(&pack).unwrap_or(bytes) } else { bytes };
    LoadedSheets { sheets: Arc::new(Sheets::new(pack)), json: Arc::new(json) }
}

/// Remet en service les bases enregistrées sur l'ordinateur, complément compris.
fn reload_bases(state: &AppState) -> Res<()> {
    let extra = load_complement(&state.game.path(COMPLEMENT));
    let (loaded, sheets) =
        (load_catalogue(&state.game.path(PACK), &extra), load_sheets(&state.game.path(SHEETS), &extra));
    *state.game.complement.write().map_err(|_| UiError("catalogue indisponible".into()))? = extra;
    *state.game.sheets.write().map_err(|_| UiError("fiches indisponibles".into()))? = sheets;
    *state.game.loaded.write().map_err(|_| UiError("catalogue indisponible".into()))? = loaded;
    state.images.retry_missing();
    Ok(())
}

/// Télécharge le complément publié et l'enregistre s'il est plus récent.
fn fetch_complement(path: &std::path::Path, current: &Complement) -> Res<bool> {
    let bytes = net::download_complement()?;
    let fresh = Complement::from_json(&bytes)?;
    if fresh.info.fingerprint == current.info.fingerprint || fresh.info.built_at <= current.info.built_at {
        return Ok(false);
    }
    write_atomic(path, &bytes)?;
    Ok(true)
}

#[derive(Serialize)]
pub struct AppInfo {
    version: String,
    data_dir: String,
    schema_version: u32,
    catalogue: PackInfo,
    catalogue_from_disk: bool,
}

#[tauri::command]
pub fn app_info(app: tauri::AppHandle, state: State<AppState>) -> Res<AppInfo> {
    let schema_version = lock_db(&state)?.schema_version()?;
    let loaded = state.game.loaded.read().map_err(|_| UiError("catalogue indisponible".into()))?;
    Ok(AppInfo {
        version: app.package_info().version.to_string(),
        data_dir: state.data_dir.to_string_lossy().to_string(),
        schema_version,
        catalogue: loaded.catalogue.info().clone(),
        catalogue_from_disk: loaded.from_disk,
    })
}

/// Le paquet complet, en JSON brut (évite une resérialisation).
#[tauri::command]
pub fn catalogue_pack(state: State<AppState>) -> Res<Response> {
    let loaded = state.game.loaded.read().map_err(|_| UiError("catalogue indisponible".into()))?;
    Ok(Response::new(loaded.json.as_ref().clone()))
}

/// Le paquet des fiches détaillées, en JSON brut.
#[tauri::command]
pub fn sheets_pack(state: State<AppState>) -> Res<Response> {
    let sheets = state.game.sheets.read().map_err(|_| UiError("fiches indisponibles".into()))?;
    Ok(Response::new(sheets.json.as_ref().clone()))
}

#[derive(Serialize)]
pub struct CatalogueUpdate {
    /// « updated », « up_to_date » ou « skipped » (vérifié il y a peu).
    status: &'static str,
    info: PackInfo,
}

/// Vérifie et installe un nouveau catalogue et les fiches qui vont avec. Les
/// paquets sont validés, écrits dans un fichier temporaire puis mis en place
/// d'un coup : en cas d'échec, les anciens restent en service.
#[tauri::command]
pub async fn catalogue_update(app: tauri::AppHandle, state: State<'_, AppState>, force: bool) -> Res<CatalogueUpdate> {
    let current = catalogue(&state).info().clone();
    let current_sheets = sheets(&state).pack.info.clone();
    let setting = |key: &str| -> Res<u64> { Ok(lock_db(&state)?.setting(key)?.and_then(|v| v.parse().ok()).unwrap_or(0)) };
    if !force && !state.game.checked.is_due(setting("catalogue.checked_at")?) {
        return Ok(CatalogueUpdate { status: "skipped", info: current });
    }
    let last_source = setting("catalogue.source_at")?;

    // Sans réseau, la vérification du catalogue qui suit donnera l'erreur.
    let (path, extra) = (state.game.path(COMPLEMENT), complement(&state));
    let new_extra = tauri::async_runtime::spawn_blocking(move || fetch_complement(&path, &extra).unwrap_or(false))
        .await
        .map_err(|e| UiError(e.to_string()))?;
    if new_extra {
        reload_bases(&state)?;
        images::prefetch(&app, Duration::from_secs(1));
    }

    let (cur, cur_sheets) = (current.clone(), current_sheets.clone());
    let (packs, source) = tauri::async_runtime::spawn_blocking(move || -> station_core::Result<_> {
        let revision = match net::latest_revision() {
            Ok(r) if r == cur.revision && r == cur_sheets.revision => return Ok((None, None)),
            Ok(r) => r,
            // GitHub limite ces demandes : la date publiée par la source suffit
            // à savoir si quelque chose a changé depuis la dernière fois.
            Err(_) => net::FALLBACK_REVISION.to_string(),
        };
        let source = net::source_version(&revision).ok().map(|v| v.timestamp);
        if revision == net::FALLBACK_REVISION && source.is_some_and(|t| t > 0 && t == last_source) {
            return Ok((None, source));
        }
        Ok((Some(net::download_packs(&revision, LANG)?), source))
    })
    .await
    .map_err(|e| UiError(e.to_string()))??;

    let checked = || -> Res<()> {
        let db = lock_db(&state)?;
        db.set_setting("catalogue.checked_at", &now_secs().to_string())?;
        if let Some(t) = source {
            db.set_setting("catalogue.source_at", &t.to_string())?;
        }
        state.game.checked.done();
        Ok(())
    };
    let Some((pack, sheet_pack)) = packs else {
        checked()?;
        return Ok(CatalogueUpdate { status: if new_extra { "updated" } else { "up_to_date" }, info: current });
    };

    let new_pack = pack.info.fingerprint != current.fingerprint;
    let new_sheets = sheet_pack.info.fingerprint != current_sheets.fingerprint;
    if new_sheets {
        let bytes = serde_json::to_vec(&sheet_pack)?;
        Sheets::from_json(&bytes)?;
        write_atomic(&state.game.path(SHEETS), &bytes)?;
    }
    if new_pack {
        let bytes = serde_json::to_vec(&pack)?;
        Catalogue::from_json(&bytes)?;
        write_atomic(&state.game.path(PACK), &bytes)?;
    }
    checked()?;
    if new_pack || new_sheets {
        reload_bases(&state)?;
        images::prefetch(&app, Duration::from_secs(1));
    }
    let info = catalogue(&state).info().clone();
    Ok(CatalogueUpdate { status: if new_pack || new_sheets || new_extra { "updated" } else { "up_to_date" }, info })
}
