//! Coquille de bureau : expose le cœur Rust à l'interface par des commandes.
//! Aucune logique métier ici, seulement du câblage.

/// Le simulateur réserve sans cesse de petits bouts de mémoire sur tous les cœurs,
/// ce que l'allocateur de Windows fait lentement.
#[global_allocator]
static MEMORY: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod actions;
mod actus;
mod bases;
mod combat;
mod game;
mod hoyolab;
mod images;
mod live;
mod screen;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use station_core::carte::CarteInfo;
use station_core::db::Db;
use station_core::kits::Kits;
use station_core::modes::ModesInfo;
use station_core::now_secs;
use station_core::reference::ReferenceInfo;
use station_core::suivi::Suivi;
use tauri::{Manager, State};
use tauri_plugin_window_state::StateFlags;

use bases::Base;
use game::{catalogue, complement, sheets};
use screen::{Command, Screen};

/// Les bases sont vérifiées à chaque lancement, puis à cet intervalle tant que
/// l'app reste ouverte.
const CHECK_EVERY: u64 = 3 * 3600;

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
    game: game::Store,
    kits: Base<Kits>,
    combat: combat::Combat,
    actus: Base<actus::Actus>,
    modes: Base<ModesInfo>,
    carte: Base<CarteInfo>,
    reference: Base<ReferenceInfo>,
    ennemis: Base<ReferenceInfo>,
    suivi: Base<Suivi>,
    images: images::Store,
    hoyolab: hoyolab::Store,
    data_dir: PathBuf,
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

/// Import automatique : l'app parcourt les fiches des personnages ou les équipes
/// enregistrées dans le jeu, en cliquant.
/// Lancé seulement par l'utilisateur, averti du risque pour son compte.
#[tauri::command]
fn screen_tour_start(reader: State<Screen>, min_level: u32, resume: bool, characters: bool, teams: bool) {
    reader.send(Command::StartTour { min_level, resume, characters, teams });
}

#[tauri::command]
fn screen_tour_stop(reader: State<Screen>) {
    reader.send(Command::StopTour);
}

/// Texte lu sur les dernières pages, à transmettre quand une lecture échoue.
#[tauri::command]
fn screen_diagnostic(app: tauri::AppHandle, reader: State<Screen>, live: State<live::Live>) -> String {
    let status = serde_json::to_string(&reader.status()).unwrap_or_default();
    // L'UID n'aide pas au diagnostic : il est retiré.
    let status = status.split(',').filter(|f| !f.contains("uid") && !f.contains("account_id")).collect::<Vec<_>>().join(",");
    let game = serde_json::to_string(&live.state()).unwrap_or_default();
    format!("The Station {}\n{status}\n{game}\n\n{}", app.package_info().version, reader.diagnostic())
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

// ---------------------------------------------------------------------------
// Sauvegarde et fichiers
// ---------------------------------------------------------------------------

#[tauri::command]
fn backup_save(state: State<AppState>, path: String) -> Res<()> {
    Ok(lock_db(&state)?.backup_to(std::path::Path::new(&path))?)
}

/// Remplace les données du joueur par une sauvegarde. L'interface relance
/// ensuite l'app, pour que tout reparte des nouvelles données.
#[tauri::command]
fn backup_restore(state: State<AppState>, path: String) -> Res<String> {
    Ok(lock_db(&state)?.restore_from(std::path::Path::new(&path))?.to_string_lossy().to_string())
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
            app.manage(AppState {
                db: Mutex::new(db),
                game: game::Store::new(&data_dir),
                kits: Base::new(&data_dir, &bases::KITS),
                combat: combat::Combat::new(&data_dir),
                actus: Base::new(&data_dir, &actus::ACTUS),
                modes: Base::new(&data_dir, &bases::MODES),
                carte: Base::new(&data_dir, &bases::CARTE),
                reference: Base::new(&data_dir, &bases::REFERENCE),
                ennemis: Base::new(&data_dir, &bases::ENNEMIS),
                suivi: Base::new(&data_dir, &bases::SUIVI),
                images: images::Store::new(&data_dir),
                hoyolab: hoyolab::Store::new(&data_dir),
                data_dir,
            });
            // Après l'ouverture de la fenêtre, pour ne pas ralentir le démarrage.
            images::prefetch(app.handle(), Duration::from_secs(8));
            app.manage(live::Live::default());
            live::close_with_main(app.handle());
            app.manage(Screen::start(app.handle().clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Les actions communes au PC et à l'iPhone passent par ces deux-là.
            actions::core_call,
            actions::core_work,
            actions::combat_gains,
            actions::warps_import,
            actions::warps_export,
            actions::account_import_showcase,
            game::app_info,
            game::catalogue_pack,
            game::catalogue_update,
            game::sheets_pack,
            bases::kits_pack,
            bases::kits_update,
            bases::modes_pack,
            bases::modes_update,
            bases::carte_pack,
            bases::carte_update,
            bases::reference_pack,
            bases::reference_update,
            bases::ennemis_pack,
            bases::ennemis_update,
            bases::suivi_pack,
            bases::suivi_update,
            combat::combat_update,
            actus::actus_pack,
            hoyolab::hoyolab_status,
            hoyolab::hoyolab_note,
            hoyolab::hoyolab_open,
            hoyolab::hoyolab_read,
            hoyolab::hoyolab_auto,
            hoyolab::hoyolab_disconnect,
            hoyolab::hoyolab_diagnostic,
            live::live_state,
            live::live_open,
            live::live_close,
            screen_status,
            screen_samples,
            screen_tour_start,
            screen_tour_stop,
            screen_samples_dir,
            screen_diagnostic,
            restart_as_admin,
            backup_save,
            backup_restore,
            text_file_write,
            image_write,
            text_file_read,
        ])
        .run(tauri::generate_context!())
        .expect("impossible de démarrer The Station");
}
