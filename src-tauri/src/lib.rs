//! Coquille de bureau : expose le cœur Rust à l'interface par des commandes.
//! Aucune logique métier ici, seulement du câblage.

/// Le simulateur réserve sans cesse de petits bouts de mémoire sur tous les cœurs,
/// ce que l'allocateur de Windows fait lentement.
#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod actus;
mod combat;
mod hoyolab;
mod images;
mod modes;
mod relics;
mod screen;
mod suivi;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use serde::Serialize;
use station_core::catalogue::{Catalogue, PackInfo};
use station_core::complement::Complement;
use station_core::db::{
    Account, BuildEntry, CharacterInput, Db, EndgameRun, OwnedCharacter, PullImportReport, SeenLineup,
    ShowcaseReport,
};
use station_core::gacha::{self, PoolStats, Pull};
use station_core::kits::{self, Build, Comparison, Kits, KitsInfo};
use station_core::sheets::Sheets;
use station_core::{enka, net, now_secs};
use tauri::ipc::Response;
use tauri::{Manager, State};
use tauri_plugin_window_state::StateFlags;

use screen::{Command, Screen};

/// Paquet de secours embarqué dans l'exécutable (construit à la compilation).
const EMBEDDED_PACK: &[u8] = include_bytes!("../catalogue/fr.json");
/// Kits recommandés embarqués (construits par tools/kits).
const EMBEDDED_KITS: &[u8] = include_bytes!("../catalogue/kits.json");
/// Fiches détaillées embarquées (construites avec le catalogue).
const EMBEDDED_SHEETS: &[u8] = include_bytes!("../catalogue/fiches.json");
/// Nouveautés du jeu que la source habituelle n'a pas encore (tools/complement).
const EMBEDDED_COMPLEMENT: &[u8] = include_bytes!("../catalogue/complement.json");
const LANG: &str = "fr";
/// Les bases sont vérifiées à chaque lancement, puis à cet intervalle tant que
/// l'app reste ouverte.
const CHECK_EVERY: u64 = 3 * 3600;

struct Loaded {
    catalogue: Arc<Catalogue>,
    /// Paquet déjà sérialisé, envoyé tel quel à l'interface.
    json: Arc<Vec<u8>>,
    from_disk: bool,
}

struct LoadedKits {
    kits: Arc<Kits>,
    json: Arc<Vec<u8>>,
}

struct LoadedSheets {
    sheets: Arc<Sheets>,
    json: Arc<Vec<u8>>,
}

/// Une base déjà vérifiée depuis le lancement attend [`CHECK_EVERY`].
#[derive(Default)]
struct CheckedOnce(AtomicBool);

impl CheckedOnce {
    fn is_due(&self, last_check: u64) -> bool {
        !self.0.load(Ordering::Relaxed) || now_secs().saturating_sub(last_check) >= CHECK_EVERY
    }

    fn done(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

struct AppState {
    db: Mutex<Db>,
    loaded: RwLock<Loaded>,
    kits: RwLock<LoadedKits>,
    sheets: RwLock<LoadedSheets>,
    complement: RwLock<Arc<Complement>>,
    images: images::Store,
    catalogue_checked: CheckedOnce,
    kits_checked: CheckedOnce,
    combat: combat::Combat,
    modes: modes::Modes,
    suivi: suivi::Store,
    actus: actus::Store,
    hoyolab: hoyolab::Store,
    data_dir: PathBuf,
}

impl AppState {
    fn pack_path(&self) -> PathBuf {
        self.data_dir.join("catalogue").join(format!("{LANG}.json"))
    }

    fn kits_path(&self) -> PathBuf {
        self.data_dir.join("catalogue").join("kits.json")
    }

    fn sheets_path(&self) -> PathBuf {
        self.data_dir.join("catalogue").join("fiches.json")
    }

    fn complement_path(&self) -> PathBuf {
        self.data_dir.join("catalogue").join("complement.json")
    }
}

/// Erreur renvoyée à l'interface : un simple message en français.
#[derive(Debug, Serialize)]
struct UiError(String);

impl<E: std::fmt::Display> From<E> for UiError {
    fn from(e: E) -> Self {
        UiError(e.to_string())
    }
}

type Res<T> = Result<T, UiError>;

fn lock_db(state: &AppState) -> Res<std::sync::MutexGuard<'_, Db>> {
    state.db.lock().map_err(|_| UiError("base locale indisponible, relance l'app".into()))
}

fn catalogue(state: &AppState) -> Arc<Catalogue> {
    state.loaded.read().map(|l| l.catalogue.clone()).unwrap_or_else(|p| p.into_inner().catalogue.clone())
}

fn sheets(state: &AppState) -> Arc<Sheets> {
    state.sheets.read().map(|l| l.sheets.clone()).unwrap_or_else(|p| p.into_inner().sheets.clone())
}

fn complement(state: &AppState) -> Arc<Complement> {
    state.complement.read().map(|c| c.clone()).unwrap_or_else(|p| p.into_inner().clone())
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

/// Même règle que le catalogue pour les kits recommandés.
fn load_kits(path: &std::path::Path) -> LoadedKits {
    let embedded = Kits::from_json(EMBEDDED_KITS).expect("kits embarqués valides");
    if let Ok(bytes) = std::fs::read(path) {
        if let Ok(disk) = Kits::from_json(&bytes) {
            if disk.pack.info.built_at >= embedded.pack.info.built_at {
                return LoadedKits { kits: Arc::new(disk), json: Arc::new(bytes) };
            }
        }
    }
    LoadedKits { kits: Arc::new(embedded), json: Arc::new(EMBEDDED_KITS.to_vec()) }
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
    let extra = load_complement(&state.complement_path());
    let (loaded, sheets) =
        (load_catalogue(&state.pack_path(), &extra), load_sheets(&state.sheets_path(), &extra));
    *state.complement.write().map_err(|_| UiError("catalogue indisponible".into()))? = extra;
    *state.sheets.write().map_err(|_| UiError("fiches indisponibles".into()))? = sheets;
    *state.loaded.write().map_err(|_| UiError("catalogue indisponible".into()))? = loaded;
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

/// Écrit un fichier d'un coup : en cas d'échec, l'ancien reste en place.
fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Un nom par écriture : deux demandes simultanées ne se mélangent pas.
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let tmp = path.with_extension(format!("{}.nouveau", NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path)
}

// ---------------------------------------------------------------------------
// App et catalogue
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct AppInfo {
    version: String,
    data_dir: String,
    schema_version: u32,
    catalogue: PackInfo,
    catalogue_from_disk: bool,
}

#[tauri::command]
fn app_info(app: tauri::AppHandle, state: State<AppState>) -> Res<AppInfo> {
    let schema_version = lock_db(&state)?.schema_version()?;
    let loaded = state.loaded.read().map_err(|_| UiError("catalogue indisponible".into()))?;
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
fn catalogue_pack(state: State<AppState>) -> Res<Response> {
    let loaded = state.loaded.read().map_err(|_| UiError("catalogue indisponible".into()))?;
    Ok(Response::new(loaded.json.as_ref().clone()))
}

#[derive(Serialize)]
struct CatalogueUpdate {
    /// « updated », « up_to_date » ou « skipped » (vérifié il y a peu).
    status: &'static str,
    info: PackInfo,
}

/// Le paquet des fiches détaillées, en JSON brut.
#[tauri::command]
fn sheets_pack(state: State<AppState>) -> Res<Response> {
    let sheets = state.sheets.read().map_err(|_| UiError("fiches indisponibles".into()))?;
    Ok(Response::new(sheets.json.as_ref().clone()))
}

/// Vérifie et installe un nouveau catalogue et les fiches qui vont avec. Les
/// paquets sont validés, écrits dans un fichier temporaire puis mis en place
/// d'un coup : en cas d'échec, les anciens restent en service.
#[tauri::command]
async fn catalogue_update(app: tauri::AppHandle, state: State<'_, AppState>, force: bool) -> Res<CatalogueUpdate> {
    let current = catalogue(&state).info().clone();
    let current_sheets = sheets(&state).pack.info.clone();
    let setting = |key: &str| -> Res<u64> { Ok(lock_db(&state)?.setting(key)?.and_then(|v| v.parse().ok()).unwrap_or(0)) };
    if !force && !state.catalogue_checked.is_due(setting("catalogue.checked_at")?) {
        return Ok(CatalogueUpdate { status: "skipped", info: current });
    }
    let last_source = setting("catalogue.source_at")?;

    // Sans réseau, la vérification du catalogue qui suit donnera l'erreur.
    let (path, extra) = (state.complement_path(), complement(&state));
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
        state.catalogue_checked.done();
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
        write_atomic(&state.sheets_path(), &bytes)?;
    }
    if new_pack {
        let bytes = serde_json::to_vec(&pack)?;
        Catalogue::from_json(&bytes)?;
        write_atomic(&state.pack_path(), &bytes)?;
    }
    checked()?;
    if new_pack || new_sheets {
        reload_bases(&state)?;
        images::prefetch(&app, Duration::from_secs(1));
    }
    let info = catalogue(&state).info().clone();
    Ok(CatalogueUpdate { status: if new_pack || new_sheets || new_extra { "updated" } else { "up_to_date" }, info })
}

// ---------------------------------------------------------------------------
// Kits recommandés
// ---------------------------------------------------------------------------

/// Le paquet des kits, en JSON brut.
#[tauri::command]
fn kits_pack(state: State<AppState>) -> Res<Response> {
    let kits = state.kits.read().map_err(|_| UiError("kits indisponibles".into()))?;
    Ok(Response::new(kits.json.as_ref().clone()))
}

#[derive(Serialize)]
struct KitsUpdate {
    /// « updated », « up_to_date » ou « skipped », comme pour le catalogue.
    status: &'static str,
    info: KitsInfo,
}

/// Télécharge les kits publiés s'ils sont plus récents que ceux de l'app.
#[tauri::command]
async fn kits_update(state: State<'_, AppState>, force: bool) -> Res<KitsUpdate> {
    let current = state.kits.read().map_err(|_| UiError("kits indisponibles".into()))?.kits.pack.info.clone();
    let last_check: u64 = lock_db(&state)?.setting("kits.checked_at")?.and_then(|v| v.parse().ok()).unwrap_or(0);
    if !force && !state.kits_checked.is_due(last_check) {
        return Ok(KitsUpdate { status: "skipped", info: current });
    }
    let bytes = tauri::async_runtime::spawn_blocking(net::download_kits).await.map_err(|e| UiError(e.to_string()))??;
    let fresh = Kits::from_json(&bytes)?;
    lock_db(&state)?.set_setting("kits.checked_at", &now_secs().to_string())?;
    state.kits_checked.done();
    let info = fresh.pack.info.clone();
    if info.fingerprint == current.fingerprint || info.built_at <= current.built_at {
        return Ok(KitsUpdate { status: "up_to_date", info: current });
    }
    write_atomic(&state.kits_path(), &bytes)?;
    let mut kits = state.kits.write().map_err(|_| UiError("kits indisponibles".into()))?;
    *kits = LoadedKits { kits: Arc::new(fresh), json: Arc::new(bytes) };
    Ok(KitsUpdate { status: "updated", info })
}

/// Compare chaque personnage du compte à ses kits : (personnage, un résultat par niveau).
#[tauri::command]
fn kits_compare(state: State<AppState>, account_id: String) -> Res<Vec<(u32, Vec<Comparison>)>> {
    let owned = lock_db(&state)?.characters(&account_id)?;
    let cat = catalogue(&state);
    let kits = state.kits.read().map_err(|_| UiError("kits indisponibles".into()))?.kits.clone();
    Ok(owned
        .iter()
        .filter_map(|o| {
            let build = Build::from(o);
            let c = kits.character(o.character_id)?;
            Some((c.id, c.kits.iter().map(|k| kits::compare(&cat, k, &build)).collect()))
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Réglages
// ---------------------------------------------------------------------------

#[tauri::command]
fn setting_get(state: State<AppState>, key: String) -> Res<Option<String>> {
    Ok(lock_db(&state)?.setting(&key)?)
}

#[tauri::command]
fn setting_set(state: State<AppState>, reader: State<Screen>, key: String, value: String) -> Res<()> {
    lock_db(&state)?.set_setting(&key, &value)?;
    if key == "prefs" || key.starts_with("screen.") {
        reader.send(Command::Refresh);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Comptes et personnages
// ---------------------------------------------------------------------------

#[tauri::command]
fn accounts_list(state: State<AppState>) -> Res<Vec<Account>> {
    Ok(lock_db(&state)?.accounts()?)
}

#[tauri::command]
fn account_add(state: State<AppState>, uid: String) -> Res<Account> {
    Ok(lock_db(&state)?.ensure_account(uid.trim())?)
}

#[tauri::command]
fn account_rename(state: State<AppState>, id: String, nickname: String) -> Res<()> {
    Ok(lock_db(&state)?.rename_account(&id, &nickname)?)
}

#[tauri::command]
fn account_delete(state: State<AppState>, id: String) -> Res<()> {
    Ok(lock_db(&state)?.delete_account(&id)?)
}

#[derive(Serialize)]
struct ShowcaseResult {
    account: Account,
    report: ShowcaseReport,
}

/// Importe la vitrine publique d'un compte depuis Enka.
#[tauri::command]
async fn account_import_showcase(
    state: State<'_, AppState>,
    reader: State<'_, Screen>,
    account_id: String,
) -> Res<ShowcaseResult> {
    let account = lock_db(&state)?.account(&account_id)?;
    if let Some(next) = account.showcase_next_at {
        let now = now_secs();
        if next > now {
            return Err(UiError(format!(
                "Enka demande d'attendre encore {} s avant une nouvelle lecture de ce profil.",
                next - now
            )));
        }
    }
    let uid = account.uid.clone();
    let body = tauri::async_runtime::spawn_blocking(move || net::fetch_enka(&uid))
        .await
        .map_err(|e| UiError(e.to_string()))??;
    let body = match body {
        net::EnkaReply::Ok(b) => b,
        net::EnkaReply::Failed { message, .. } => return Err(UiError(message)),
    };
    let cat = catalogue(&state);
    let showcase = enka::interpret(&cat, &account.uid, &body)?;
    let mut db = lock_db(&state)?;
    let report = db.apply_showcase(&account_id, &showcase)?;
    reader.send(Command::Refresh);
    Ok(ShowcaseResult { account: db.account(&account_id)?, report })
}

#[tauri::command]
fn characters_list(state: State<AppState>, account_id: String) -> Res<Vec<OwnedCharacter>> {
    Ok(lock_db(&state)?.characters(&account_id)?)
}

#[tauri::command]
fn character_save(
    state: State<AppState>,
    reader: State<Screen>,
    account_id: String,
    input: CharacterInput,
) -> Res<String> {
    if catalogue(&state).character(input.character_id).is_none() {
        return Err(UiError("personnage inconnu du catalogue".into()));
    }
    if let Some(lc) = &input.light_cone {
        if catalogue(&state).light_cone(lc.id).is_none() {
            return Err(UiError("cône de lumière inconnu du catalogue".into()));
        }
    }
    let id = lock_db(&state)?.save_character(&account_id, &input)?;
    reader.send(Command::Refresh);
    Ok(id)
}

#[tauri::command]
fn character_delete(
    state: State<AppState>,
    reader: State<Screen>,
    account_id: String,
    character_id: u32,
) -> Res<()> {
    lock_db(&state)?.delete_character(&account_id, character_id)?;
    reader.send(Command::Refresh);
    Ok(())
}

// ---------------------------------------------------------------------------
// Lecture à l'écran, historique des builds, fin de jeu
// ---------------------------------------------------------------------------

#[tauri::command]
fn screen_status(reader: State<Screen>) -> screen::Status {
    reader.status()
}

/// Enregistre les prochains écrans du jeu, pour vérifier la lecture.
#[tauri::command]
fn screen_samples(reader: State<Screen>) {
    reader.send(Command::Samples);
}

/// Import automatique : l'app parcourt les fiches des personnages en cliquant.
/// Lancé seulement par l'utilisateur, averti du risque pour son compte.
#[tauri::command]
fn screen_tour_start(reader: State<Screen>, min_level: u32, resume: bool) {
    reader.send(Command::StartTour { min_level, resume });
}

#[tauri::command]
fn screen_tour_stop(reader: State<Screen>) {
    reader.send(Command::StopTour);
}

/// Texte lu sur les dernières pages, à transmettre quand une lecture échoue.
#[tauri::command]
fn screen_diagnostic(app: tauri::AppHandle, reader: State<Screen>) -> String {
    let status = serde_json::to_string(&reader.status()).unwrap_or_default();
    // L'UID n'aide pas au diagnostic : il est retiré.
    let status = status.split(',').filter(|f| !f.contains("uid") && !f.contains("account_id")).collect::<Vec<_>>().join(",");
    format!("The Station {}\n{status}\n\n{}", app.package_info().version, reader.diagnostic())
}

/// Relance l'app en administrateur, après l'accord demandé par Windows. Le
/// nouvel exemplaire attend la fin de celui-ci (voir [`run`]).
#[tauri::command]
fn restart_as_admin(app: tauri::AppHandle) -> Res<()> {
    if !station_capture::restart_elevated(&format!("{AFTER}{}", std::process::id())) {
        return Err(UiError("Windows n'a pas relancé The Station : l'autorisation a été refusée.".into()));
    }
    app.exit(0);
    Ok(())
}

/// Dossier des captures de test, créé au besoin.
#[tauri::command]
fn screen_samples_dir(state: State<AppState>) -> Res<String> {
    let dir = screen::samples_dir(&state);
    std::fs::create_dir_all(&dir)?;
    Ok(dir.to_string_lossy().to_string())
}

#[tauri::command]
fn builds_list(state: State<AppState>, account_id: String, character_id: u32) -> Res<Vec<BuildEntry>> {
    Ok(lock_db(&state)?.builds(&account_id, character_id)?)
}

#[tauri::command]
fn build_delete(state: State<AppState>, account_id: String, id: String) -> Res<()> {
    Ok(lock_db(&state)?.delete_build(&account_id, &id)?)
}

#[tauri::command]
fn lineups_list(state: State<AppState>, account_id: String) -> Res<Vec<SeenLineup>> {
    Ok(lock_db(&state)?.lineups(&account_id)?)
}

#[tauri::command]
fn lineup_delete(state: State<AppState>, account_id: String, id: String) -> Res<()> {
    Ok(lock_db(&state)?.delete_lineup(&account_id, &id)?)
}

#[tauri::command]
fn endgame_list(state: State<AppState>, account_id: String) -> Res<Vec<EndgameRun>> {
    Ok(lock_db(&state)?.endgame_runs(&account_id)?)
}

#[tauri::command]
fn endgame_save(state: State<AppState>, account_id: String, run: EndgameRun) -> Res<String> {
    Ok(lock_db(&state)?.save_endgame_run(&account_id, &run)?)
}

#[tauri::command]
fn endgame_delete(state: State<AppState>, account_id: String, id: String) -> Res<()> {
    Ok(lock_db(&state)?.delete_endgame_run(&account_id, &id)?)
}

// ---------------------------------------------------------------------------
// Vœux
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct WarpImport {
    uid: String,
    format: &'static str,
    account: Account,
    report: PullImportReport,
}

/// Importe un fichier SRGF ou UIGF. Chaque UID du fichier est rattaché à son
/// compte, créé au besoin.
#[tauri::command]
fn warps_import(state: State<AppState>, path: String) -> Res<Vec<WarpImport>> {
    let bytes = std::fs::read(&path).map_err(|e| UiError(format!("lecture du fichier impossible : {e}")))?;
    let mut files = gacha::parse_file(&bytes)?;
    let cat = catalogue(&state);
    for f in &mut files {
        gacha::complete(&mut f.pulls, &cat)?;
    }
    let mut db = lock_db(&state)?;
    let mut out = Vec::with_capacity(files.len());
    for f in files {
        let account = db.ensure_account(&f.uid)?;
        let report = db.import_pulls(&account.id, &f.pulls)?;
        out.push(WarpImport { uid: f.uid, format: f.format, account: db.account(&account.id)?, report });
    }
    Ok(out)
}

#[derive(Serialize)]
struct Warps {
    stats: Vec<PoolStats>,
    pulls: Vec<Pull>,
}

#[tauri::command]
fn warps_get(state: State<AppState>, account_id: String) -> Res<Warps> {
    let pulls = lock_db(&state)?.pulls(&account_id)?;
    Ok(Warps { stats: gacha::stats(&pulls, &state.suivi.get().featured), pulls })
}

// ---------------------------------------------------------------------------
// Succès
// ---------------------------------------------------------------------------

#[tauri::command]
fn achievements_get(state: State<AppState>, account_id: String) -> Res<Vec<(u32, u64)>> {
    Ok(lock_db(&state)?.achievements(&account_id)?)
}

#[tauri::command]
fn achievements_set(state: State<AppState>, account_id: String, ids: Vec<u32>, done: bool) -> Res<()> {
    Ok(lock_db(&state)?.set_achievements(&account_id, &ids, done)?)
}

// ---------------------------------------------------------------------------
// Sauvegarde et fichiers
// ---------------------------------------------------------------------------

#[tauri::command]
fn backup_save(state: State<AppState>, path: String) -> Res<()> {
    Ok(lock_db(&state)?.backup_to(std::path::Path::new(&path))?)
}

#[tauri::command]
fn text_file_write(path: String, contents: String) -> Res<()> {
    Ok(std::fs::write(path, contents)?)
}

/// Enregistre une image à partager. Les octets arrivent bruts, le chemin choisi
/// par le joueur est dans l'en-tête « path ».
#[tauri::command]
fn image_write(request: tauri::ipc::Request) -> Res<()> {
    let tauri::ipc::InvokeBody::Raw(png) = request.body() else {
        return Err(UiError("image absente".into()));
    };
    let path = request.headers().get("path").and_then(|p| p.to_str().ok()).map(images::percent_decode);
    let path = path.filter(|p| p.to_ascii_lowercase().ends_with(".png")).ok_or("nom d'image invalide")?;
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(UiError("ce n'est pas une image PNG".into()));
    }
    Ok(std::fs::write(path, png)?)
}

#[tauri::command]
fn text_file_read(path: String) -> Res<String> {
    let bytes = std::fs::read(&path)?;
    if bytes.len() > 1024 * 1024 {
        return Err(UiError("fichier trop gros pour un thème (1 Mo maximum)".into()));
    }
    Ok(String::from_utf8(bytes).map_err(|_| UiError("le fichier n'est pas du texte".into()))?)
}

#[tauri::command]
fn data_dir_open(state: State<AppState>) -> Res<String> {
    Ok(state.data_dir.to_string_lossy().to_string())
}

/// Argument donné à un exemplaire relancé : numéro du précédent.
const AFTER: &str = "--apres=";

pub fn run() {
    if let Some(pid) = std::env::args().find_map(|a| a.strip_prefix(AFTER)?.parse().ok()) {
        station_capture::wait_for_exit(pid);
        // Le moteur d'affichage de l'ancien exemplaire se ferme juste après lui.
        std::thread::sleep(Duration::from_millis(1500));
    }
    tauri::Builder::default()
        .register_asynchronous_uri_scheme_protocol(images::SCHEME, images::serve)
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            // La fenêtre se rouvre là où elle était, à la même taille.
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .with_denylist(&[hoyolab::WINDOW])
                .build(),
        )
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db = Db::open(&data_dir.join("joueur.sqlite"))?;
            let extra = load_complement(&data_dir.join("catalogue").join("complement.json"));
            let loaded = load_catalogue(&data_dir.join("catalogue").join(format!("{LANG}.json")), &extra);
            let kits = load_kits(&data_dir.join("catalogue").join("kits.json"));
            let sheets = load_sheets(&data_dir.join("catalogue").join("fiches.json"), &extra);
            app.manage(AppState {
                db: Mutex::new(db),
                loaded: RwLock::new(loaded),
                kits: RwLock::new(kits),
                sheets: RwLock::new(sheets),
                complement: RwLock::new(extra),
                images: images::Store::new(&data_dir),
                catalogue_checked: CheckedOnce::default(),
                kits_checked: CheckedOnce::default(),
                combat: combat::Combat::new(&data_dir),
                modes: modes::Modes::new(&data_dir),
                suivi: suivi::Store::new(&data_dir),
                actus: actus::Store::new(&data_dir),
                hoyolab: hoyolab::Store::new(&data_dir),
                data_dir,
            });
            // Après l'ouverture de la fenêtre, pour ne pas ralentir le démarrage.
            images::prefetch(app.handle(), Duration::from_secs(8));
            app.manage(Screen::start(app.handle().clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            catalogue_pack,
            catalogue_update,
            sheets_pack,
            kits_pack,
            kits_update,
            kits_compare,
            combat::combat_update,
            combat::combat_now,
            combat::combat_quick,
            combat::combat_analyse,
            combat::combat_live,
            combat::combat_assign,
            actus::actus_pack,
            modes::modes_pack,
            modes::modes_update,
            modes::mode_entries,
            modes::mode_entry_save,
            modes::mode_entry_delete,
            combat::combat_gains,
            suivi::suivi_pack,
            suivi::suivi_update,
            suivi::warps_banners,
            suivi::warps_plan,
            suivi::warps_export,
            relics::relics_report,
            relics::relics_notes,
            relics::relics_judge,
            relics::relics_add,
            relics::relics_forget,
            relics::relics_wear,
            hoyolab::hoyolab_status,
            hoyolab::hoyolab_note,
            hoyolab::hoyolab_open,
            hoyolab::hoyolab_read,
            hoyolab::hoyolab_auto,
            hoyolab::hoyolab_disconnect,
            hoyolab::hoyolab_diagnostic,
            setting_get,
            setting_set,
            accounts_list,
            account_add,
            account_rename,
            account_delete,
            account_import_showcase,
            characters_list,
            character_save,
            character_delete,
            screen_status,
            screen_samples,
            screen_tour_start,
            screen_tour_stop,
            screen_samples_dir,
            screen_diagnostic,
            restart_as_admin,
            builds_list,
            build_delete,
            lineups_list,
            lineup_delete,
            endgame_list,
            endgame_save,
            endgame_delete,
            warps_import,
            warps_get,
            achievements_get,
            achievements_set,
            backup_save,
            text_file_write,
            image_write,
            text_file_read,
            data_dir_open,
        ])
        .run(tauri::generate_context!())
        .expect("impossible de démarrer The Station");
}
