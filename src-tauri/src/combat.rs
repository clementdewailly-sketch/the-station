//! Boss du moment, simulation des équipes et analyse.

use std::sync::{Arc, RwLock};

use serde::Serialize;
use station_core::combat::advice::{stand_in, ChoiceReport, Context, NodePlan, Report};
use station_core::combat::builds::owned;
use station_core::combat::lang::{self, Library};
use station_core::combat::live::{live, Live};
use station_core::combat::recruit::{Gain, Recruit};
use station_core::combat::rotations::{server_offset, Node, Rotations, RotationsInfo};
use station_core::combat::setup::{Build, Data};
use station_core::combat::view::{distinct, view, CombatView};
use station_core::{net, now_secs};
use tauri::State;

use crate::{catalogue, lock_db, sheets, write_atomic, AppState, CheckedOnce, Res, UiError};

const EMBEDDED_ROTATIONS: &[u8] = include_bytes!("../catalogue/rotations.json");
const EMBEDDED_SCRIPTS: &[u8] = include_bytes!("../catalogue/comportements.json");
const EMBEDDED_LIBRARY: &str = include_str!("../catalogue/combat.txt");

struct Loaded {
    rotations: Rotations,
    library: Library,
}

fn load(rotations: &[u8], scripts: &[u8], library: &str) -> Result<Loaded, String> {
    Ok(Loaded {
        rotations: Rotations::with_scripts(rotations, scripts).map_err(|e| e.to_string())?,
        library: lang::parse(library).map_err(|e| e.to_string())?,
    })
}

/// Ennemis et effets des combats, avec leur mise à jour.
pub struct Combat {
    loaded: RwLock<Arc<Loaded>>,
    checked: CheckedOnce,
    dir: std::path::PathBuf,
}

impl Combat {
    /// Même règle que le catalogue : les fichiers téléchargés s'ils sont valides
    /// et au moins aussi récents que ceux de l'app.
    pub fn new(data_dir: &std::path::Path) -> Self {
        let dir = data_dir.join("catalogue");
        let mut loaded = load(EMBEDDED_ROTATIONS, EMBEDDED_SCRIPTS, EMBEDDED_LIBRARY).expect("données de combat embarquées valides");
        let disk = || {
            let read = |f: &str| std::fs::read(dir.join(f)).ok();
            let library = std::fs::read_to_string(dir.join("combat.txt")).ok()?;
            load(&read("rotations.json")?, &read("comportements.json")?, &library).ok()
        };
        if let Some(disk) = disk() {
            if disk.rotations.info.built_at >= loaded.rotations.info.built_at {
                loaded = disk;
            }
        }
        Self { loaded: RwLock::new(Arc::new(loaded)), checked: CheckedOnce::default(), dir }
    }

    fn get(&self) -> Arc<Loaded> {
        self.loaded.read().map(|l| l.clone()).unwrap_or_else(|p| p.into_inner().clone())
    }
}

#[derive(Serialize)]
pub struct CombatUpdate {
    status: &'static str,
    info: RotationsInfo,
}

/// Télécharge les rotations publiées si elles sont plus récentes.
#[tauri::command]
pub async fn combat_update(state: State<'_, AppState>, force: bool) -> Res<CombatUpdate> {
    let current = state.combat.get().rotations.info.clone();
    let last: u64 = lock_db(&state)?.setting("combat.checked_at")?.and_then(|v| v.parse().ok()).unwrap_or(0);
    if !force && !state.combat.checked.is_due(last) {
        return Ok(CombatUpdate { status: "skipped", info: current });
    }
    let files =
        tauri::async_runtime::spawn_blocking(net::download_combat).await.map_err(|e| UiError(e.to_string()))??;
    // Une description écrite pour une version plus récente de l'app est refusée
    // ici : on garde alors celle de l'app.
    let fresh = load(&files.rotations, &files.scripts, &files.library).map_err(UiError)?;
    lock_db(&state)?.set_setting("combat.checked_at", &now_secs().to_string())?;
    state.combat.checked.done();
    let info = fresh.rotations.info.clone();
    if info.fingerprint == current.fingerprint || info.built_at <= current.built_at {
        return Ok(CombatUpdate { status: "up_to_date", info: current });
    }
    write_atomic(&state.combat.dir.join("rotations.json"), &files.rotations)?;
    write_atomic(&state.combat.dir.join("comportements.json"), &files.scripts)?;
    write_atomic(&state.combat.dir.join("combat.txt"), files.library.as_bytes())?;
    *state.combat.loaded.write().map_err(|_| UiError("données de combat indisponibles".into()))? = Arc::new(fresh);
    Ok(CombatUpdate { status: "updated", info })
}

// ---------------------------------------------------------------------------
// Boss du moment
// ---------------------------------------------------------------------------

/// Décalage horaire du serveur du compte.
pub fn offset(state: &AppState, account_id: Option<&str>) -> Res<i64> {
    let Some(id) = account_id else { return Ok(server_offset("")) };
    let uid = lock_db(state)?.accounts()?.into_iter().find(|a| a.id == id).map(|a| a.uid);
    Ok(server_offset(uid.as_deref().unwrap_or("")))
}

#[tauri::command]
pub fn combat_now(state: State<AppState>, account_id: Option<String>) -> Res<CombatView> {
    let c = state.combat.get();
    let off = offset(&state, account_id.as_deref())?;
    let now = now_secs() as i64;
    Ok(view(&c.rotations, &c.library, now, off))
}

// ---------------------------------------------------------------------------
// Simulation
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct Quick {
    clear: f64,
    choice: Option<u32>,
    choices: Vec<ChoiceReport>,
}

/// Travail long : hors du fil principal, avec les données du compte figées.
pub async fn work<T: Send + 'static>(
    state: &AppState,
    account_id: String,
    f: impl FnOnce(&Context, &[Build], i64, Vec<Vec<u32>>) -> Res<T> + Send + 'static,
) -> Res<T> {
    let off = offset(state, Some(&account_id))?;
    let (characters, played) = {
        let db = lock_db(state)?;
        let mut played: Vec<Vec<u32>> = db.lineups(&account_id)?.into_iter().map(|l| l.characters).collect();
        played.extend(db.endgame_runs(&account_id)?.into_iter().flat_map(|r| r.teams));
        (db.characters(&account_id)?, played)
    };
    let (cat, sheets, combat) = (catalogue(state), sheets(state), state.combat.get());
    let kits = state.kits.read().map_err(|_| UiError("kits indisponibles".into()))?.kits.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let data = Data {
            catalogue: &cat,
            sheets: &sheets,
            library: &combat.library,
            skills: &combat.rotations.skills,
            elation: &combat.rotations.elation,
        };
        let roster: Vec<Build> =
            characters.iter().map(|c| owned(&data, kits.character(c.character_id), c)).collect();
        let ctx = Context { data: &data, kits: &kits, rotations: &combat.rotations };
        f(&ctx, &roster, off, played)
    })
    .await
    .map_err(|e| UiError(format!("calcul interrompu ({e})")))?
}

fn node<'a>(ctx: &'a Context, mode: &str, node: usize, off: i64) -> Res<&'a Node> {
    ctx.rotations
        .current(mode, now_secs() as i64, off)
        .and_then(|r| r.nodes.get(node))
        .ok_or_else(|| UiError("ce combat n'est plus en cours".into()))
}

fn team(ctx: &Context, roster: &[Build], ids: &[u32]) -> Res<Vec<Build>> {
    if ids.is_empty() || ids.len() > 4 {
        return Err(UiError("une équipe compte de un à quatre personnages".into()));
    }
    ids.iter()
        .map(|id| {
            roster
                .iter()
                .find(|b| b.character == *id)
                .cloned()
                .or_else(|| stand_in(ctx, *id))
                .ok_or_else(|| UiError("personnage pas encore pris en charge par la simulation".into()))
        })
        .collect()
}

/// Temps d'une équipe contre un combat, sans l'analyse.
#[tauri::command]
pub async fn combat_quick(
    state: State<'_, AppState>,
    account_id: String,
    mode: String,
    index: usize,
    members: Vec<u32>,
) -> Res<Quick> {
    work(&state, account_id, move |ctx, roster, off, _| {
        let builds = team(ctx, roster, &members)?;
        let (p, choice, choices) = ctx
            .play(node(ctx, &mode, index, off)?, &builds)
            .ok_or_else(|| UiError("personnage pas encore pris en charge par la simulation".into()))?;
        Ok(Quick { clear: p.clear, choice, choices })
    })
    .await
}

/// Simulation et analyse complète d'une équipe.
#[tauri::command]
pub async fn combat_analyse(
    state: State<'_, AppState>,
    account_id: String,
    mode: String,
    index: usize,
    members: Vec<u32>,
) -> Res<Report> {
    work(&state, account_id, move |ctx, roster, off, _| {
        let builds = team(ctx, roster, &members)?;
        ctx.analyse(node(ctx, &mode, index, off)?, &builds, roster)
            .ok_or_else(|| UiError("personnage pas encore pris en charge par la simulation".into()))
    })
    .await
}

/// Le combat rejoué des centaines de fois contre le vrai comportement des
/// ennemis, avec un combat typique à regarder.
#[tauri::command]
pub async fn combat_live(
    state: State<'_, AppState>,
    account_id: String,
    mode: String,
    index: usize,
    members: Vec<u32>,
) -> Res<Live> {
    work(&state, account_id, move |ctx, roster, off, _| {
        let builds = team(ctx, roster, &members)?;
        let fighters = ctx
            .team(&builds)
            .ok_or_else(|| UiError("personnage pas encore pris en charge par la simulation".into()))?;
        Ok(live(ctx.rotations, ctx.data.library, node(ctx, &mode, index, off)?, &members, &fighters))
    })
    .await
}

/// Meilleures équipes du compte pour chaque combat d'un mode.
#[tauri::command]
pub async fn combat_assign(state: State<'_, AppState>, account_id: String, mode: String) -> Res<Vec<NodePlan>> {
    work(&state, account_id, move |ctx, roster, off, played| {
        let r = ctx
            .rotations
            .current(&mode, now_secs() as i64, off)
            .ok_or_else(|| UiError("aucune rotation en cours".into()))?;
        // Les personnages à peine montés ne feraient que ralentir la recherche.
        let ready: Vec<Build> = roster.iter().filter(|b| b.level >= 60).cloned().collect();
        Ok(ctx.assign(&r.nodes, &ready, &played, distinct(&mode, r.nodes.len())))
    })
    .await
}

#[derive(serde::Deserialize)]
pub struct Candidate {
    character: u32,
    cone: Option<u32>,
}

/// Résultat d'un candidat ; sans gain : la simulation ne sait pas le jouer.
#[derive(Clone, Serialize)]
pub struct CandidateGain {
    character: u32,
    cone: Option<u32>,
    gain: Option<Gain>,
}

/// Ce que chaque personnage à obtenir ferait gagner sur un mode. Les résultats
/// partent un par un, dès qu'ils sont prêts.
#[tauri::command]
pub async fn combat_gains(
    state: State<'_, AppState>,
    account_id: String,
    mode: String,
    candidates: Vec<Candidate>,
    found: tauri::ipc::Channel<CandidateGain>,
) -> Res<()> {
    work(&state, account_id, move |ctx, roster, off, played| {
        let r = ctx
            .rotations
            .current(&mode, now_secs() as i64, off)
            .ok_or_else(|| UiError("aucune rotation en cours".into()))?;
        let ready: Vec<Build> = roster.iter().filter(|b| b.level >= 60).cloned().collect();
        // Des dizaines de candidats à comparer : les attaques simplifiées des
        // ennemis suffisent, et répondent bien plus vite que de vrais tirages.
        let plain = Rotations { book: None, ..ctx.rotations.clone() };
        let ctx = &Context { data: ctx.data, kits: ctx.kits, rotations: &plain };
        let base = ctx.baseline(&r.nodes, &ready, &played, distinct(&mode, r.nodes.len()));
        let list: Vec<Recruit> =
            candidates.iter().map(|c| Recruit { character: c.character, cone: c.cone }).collect();
        ctx.gains(&base, &ready, &played, &list, |r, g| {
            // La fenêtre a pu être fermée entre-temps : rien à signaler.
            let _ = found.send(CandidateGain { character: r.character, cone: r.cone, gain: g.cloned() });
        });
        Ok(())
    })
    .await
}
