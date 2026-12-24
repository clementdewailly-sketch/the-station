//! Commandes communes au PC et à l'iPhone (station-core::commands), et ce que
//! le PC y ajoute : fichiers, réseau, lecture à l'écran.

use serde::Serialize;
use serde_json::{json, Value};
use station_core::combat::recruit::Found;
use station_core::commands::{self, WarpImport};
use station_core::db::{Account, ShowcaseReport};
use station_core::{enka, net, now_secs};
use tauri::ipc::{Channel, Response};
use tauri::{AppHandle, Manager, State};

use crate::game::{catalogue, game};
use crate::screen::{Command, Screen};
use crate::{lock_db, AppState, Res, UiError};

const UNKNOWN: &str = "cette action n'existe pas dans cette version de l'app";

/// Action courte : exécutée sur le fil principal, donc dans l'ordre des demandes.
#[tauri::command]
pub fn core_call(state: State<AppState>, reader: State<Screen>, command: String, args: Value) -> Res<Response> {
    // La lecture à l'écran tient compte des réglages et des personnages connus.
    let refresh = match command.as_str() {
        "setting_set" => args["key"].as_str().is_some_and(|k| k == "prefs" || k.starts_with("screen.")),
        "character_save" | "character_delete" => true,
        _ => false,
    };
    let out = commands::call(&state.db, &game(&state), &command, args, &|_| {})?.ok_or(UNKNOWN)?;
    if refresh {
        reader.send(Command::Refresh);
    }
    Ok(Response::new(out))
}

/// Action longue, hors du fil principal : l'app reste utilisable.
#[tauri::command]
pub async fn core_work(app: AppHandle, command: String, args: Value) -> Res<Response> {
    Ok(Response::new(work(app, command, args, |_| {}).await?))
}

/// Ce que chaque personnage à obtenir ferait gagner sur un mode. Les résultats
/// partent un par un, dès qu'ils sont prêts.
#[tauri::command]
pub async fn combat_gains(
    app: AppHandle,
    account_id: String,
    mode: String,
    candidates: Value,
    found: Channel<Found>,
) -> Res<()> {
    let args = json!({ "accountId": account_id, "mode": mode, "candidates": candidates });
    work(app, "combat_gains".into(), args, move |f| {
        // La fenêtre a pu être fermée entre-temps : rien à signaler.
        let _ = found.send(f.clone());
    })
    .await?;
    Ok(())
}

async fn work(app: AppHandle, command: String, args: Value, found: impl Fn(&Found) + Send + Sync + 'static) -> Res<String> {
    let run = move || -> Res<String> {
        let state = app.state::<AppState>();
        Ok(commands::call(&state.db, &game(&state), &command, args, &found)?.ok_or(UNKNOWN)?)
    };
    tauri::async_runtime::spawn_blocking(run).await.map_err(|e| UiError(format!("calcul interrompu ({e})")))?
}

// ---------------------------------------------------------------------------
// Fichiers de vœux
// ---------------------------------------------------------------------------

/// Importe un fichier SRGF ou UIGF choisi par le joueur.
#[tauri::command]
pub fn warps_import(state: State<AppState>, path: String) -> Res<Vec<WarpImport>> {
    let bytes = std::fs::read(&path).map_err(|e| UiError(format!("lecture du fichier impossible : {e}")))?;
    Ok(commands::import_warps(&state.db, &game(&state), &bytes)?)
}

/// Écrit l'historique d'un compte au format UIGF v4.
#[tauri::command]
pub fn warps_export(state: State<AppState>, account_id: String, path: String) -> Res<u64> {
    let args = json!({ "accountId": account_id });
    let out = commands::call(&state.db, &game(&state), "warps_export", args, &|_| {})?.ok_or(UNKNOWN)?;
    let out: Value = serde_json::from_str(&out)?;
    std::fs::write(&path, serde_json::to_vec_pretty(&out["file"])?)?;
    Ok(out["count"].as_u64().unwrap_or(0))
}

// ---------------------------------------------------------------------------
// Vitrine
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct ShowcaseResult {
    account: Account,
    report: ShowcaseReport,
}

/// Importe la vitrine publique d'un compte depuis Enka.
#[tauri::command]
pub async fn account_import_showcase(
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
