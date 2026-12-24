//! Commandes de l'interface, écrites une seule fois pour le PC et l'iPhone.
//!
//! L'interface demande une action par son nom, avec des arguments en JSON. Les
//! coquilles (src-tauri, station-web) ne gardent que ce qui dépend de l'appareil :
//! l'écran, les fichiers, le réseau, les fenêtres.

mod fights;
mod relics;

use std::sync::{Arc, Mutex, MutexGuard};

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

use crate::catalogue::Catalogue;
use crate::combat::recruit::Found;
use crate::combat::rotations::server_offset;
use crate::db::{Account, CharacterInput, Db, EndgameRun, ModeEntry, PullImportReport, Team};
use crate::kits::{self, Kits};
use crate::odds::{self, Goal};
use crate::sheets::Sheets;
use crate::suivi::Suivi;
use crate::{gacha, now_secs, Error, Result};

pub use fights::Fights;

/// Données du jeu en service. Une copie ne coûte rien : un calcul long garde les
/// siennes, même si une mise à jour arrive entre-temps.
#[derive(Clone)]
pub struct Game {
    pub catalogue: Arc<Catalogue>,
    pub kits: Arc<Kits>,
    pub sheets: Arc<Sheets>,
    pub fights: Arc<Fights>,
    pub suivi: Arc<Suivi>,
}

/// Compte rendu d'un fichier de vœux, pour un UID.
#[derive(Serialize)]
pub struct WarpImport {
    uid: String,
    format: &'static str,
    account: Account,
    report: PullImportReport,
}

/// Arguments d'une commande.
struct Args(Value);

impl Args {
    fn get<T: DeserializeOwned>(&self, name: &str) -> Result<T> {
        let v = self.0.get(name).cloned().unwrap_or(Value::Null);
        serde_json::from_value(v).map_err(|e| invalid(format!("{name} : {e}")))
    }
    fn account(&self) -> Result<String> {
        self.get("accountId")
    }
}

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

fn reply(v: impl Serialize) -> Result<String> {
    Ok(serde_json::to_string(&v)?)
}

/// La base n'est retenue que le temps de lire ou d'écrire, jamais pendant un calcul.
fn lock(db: &Mutex<Db>) -> Result<MutexGuard<'_, Db>> {
    db.lock().map_err(|_| invalid("base locale indisponible, relance l'app"))
}

/// Exécute une commande et rend sa réponse en JSON. `None` : ce n'est pas une
/// commande du cœur. `found` reçoit les résultats d'une longue recherche un par un.
pub fn call(
    db: &Mutex<Db>,
    game: &Game,
    command: &str,
    args: Value,
    found: &(dyn Fn(&Found) + Sync),
) -> Result<Option<String>> {
    let a = Args(args);
    let out = match command {
        "setting_get" => reply(lock(db)?.setting(&a.get::<String>("key")?)?),
        "setting_set" => reply(lock(db)?.set_setting(&a.get::<String>("key")?, &a.get::<String>("value")?)?),

        // Du PC à l'iPhone : le texte à envoyer, et s'il y a ici du nouveau à perdre.
        "transfer_pack" => reply(lock(db)?.to_transfer()?),
        "transfer_touched" => reply(lock(db)?.touched()?),

        "accounts_list" => reply(lock(db)?.accounts()?),
        "account_add" => reply(lock(db)?.ensure_account(a.get::<String>("uid")?.trim())?),
        "account_rename" => reply(lock(db)?.rename_account(&a.get::<String>("id")?, &a.get::<String>("nickname")?)?),
        "account_delete" => reply(lock(db)?.delete_account(&a.get::<String>("id")?)?),

        "characters_list" => reply(lock(db)?.characters(&a.account()?)?),
        "character_save" => {
            let input: CharacterInput = a.get("input")?;
            if game.catalogue.character(input.character_id).is_none() {
                return Err(invalid("personnage inconnu du catalogue"));
            }
            if input.light_cone.as_ref().is_some_and(|l| game.catalogue.light_cone(l.id).is_none()) {
                return Err(invalid("cône de lumière inconnu du catalogue"));
            }
            reply(lock(db)?.save_character(&a.account()?, &input)?)
        }
        "character_delete" => reply(lock(db)?.delete_character(&a.account()?, a.get("characterId")?)?),
        // Chaque personnage du compte face à ses kits : un résultat par niveau de kit.
        "kits_compare" => {
            let owned = lock(db)?.characters(&a.account()?)?;
            let compared = owned.iter().filter_map(|o| {
                let c = game.kits.character(o.character_id)?;
                let build = kits::Build::from(o);
                Some((c.id, c.kits.iter().map(|k| kits::compare(&game.catalogue, k, &build)).collect::<Vec<_>>()))
            });
            reply(compared.collect::<Vec<_>>())
        }

        "builds_list" => reply(lock(db)?.builds(&a.account()?, a.get("characterId")?)?),
        "build_delete" => reply(lock(db)?.delete_build(&a.account()?, &a.get::<String>("id")?)?),
        "lineups_list" => reply(lock(db)?.lineups(&a.account()?)?),
        "lineup_delete" => reply(lock(db)?.delete_lineup(&a.account()?, &a.get::<String>("id")?)?),
        "teams_list" => reply(lock(db)?.teams(&a.account()?)?),
        "team_save" => {
            let team: Team = a.get("team")?;
            if team.characters.iter().any(|id| game.catalogue.character(*id).is_none()) {
                return Err(invalid("personnage inconnu du catalogue"));
            }
            reply(lock(db)?.save_team(&a.account()?, &team)?)
        }
        "team_delete" => reply(lock(db)?.delete_team(&a.account()?, &a.get::<String>("id")?)?),
        "endgame_list" => reply(lock(db)?.endgame_runs(&a.account()?)?),
        "endgame_save" => reply(lock(db)?.save_endgame_run(&a.account()?, &a.get::<EndgameRun>("run")?)?),
        "endgame_delete" => reply(lock(db)?.delete_endgame_run(&a.account()?, &a.get::<String>("id")?)?),

        "warps_get" => {
            let (pulls, reads) = {
                let (db, id) = (lock(db)?, a.account()?);
                (db.pulls(&id)?, db.hoyolab_warps(&id)?)
            };
            let stats = gacha::with_hoyolab(gacha::stats(&pulls, &game.suivi.featured), &reads);
            reply(json!({ "stats": stats, "pulls": pulls }))
        }
        // Bannières en cours et annoncées, à l'heure du serveur du compte.
        "warps_banners" => {
            let off = offset(db, a.get::<Option<String>>("accountId")?.as_deref())?;
            reply(game.suivi.banners(now_secs() as i64, off))
        }
        "warps_plan" => {
            let goals: Vec<Goal> = a.get("goals")?;
            if goals.len() > 20 || goals.iter().any(|g| !(1..=7).contains(&g.copies) || g.budget > 20_000) {
                return Err(invalid("plan de tirages hors limites"));
            }
            reply(odds::plan(a.get("start")?, &goals))
        }
        // Le contenu du fichier : chaque appareil l'enregistre à sa façon.
        "warps_export" => {
            let (account, pulls) = {
                let (db, id) = (lock(db)?, a.account()?);
                (db.account(&id)?, db.pulls(&id)?)
            };
            reply(json!({ "count": pulls.len(), "file": gacha::to_uigf(&account.uid, &pulls, now_secs()) }))
        }

        "mode_entries" => reply(lock(db)?.mode_entries(&a.account()?, &a.get::<String>("mode")?)?),
        "mode_entry_save" => reply(lock(db)?.save_mode_entry(&a.account()?, &a.get::<ModeEntry>("entry")?)?),
        "mode_entry_delete" => reply(lock(db)?.delete_mode_entry(&a.account()?, &a.get::<String>("id")?)?),

        "achievements_get" => reply(lock(db)?.achievements(&a.account()?)?),
        "achievements_set" => {
            reply(lock(db)?.set_achievements(&a.account()?, &a.get::<Vec<u32>>("ids")?, a.get("done")?)?)
        }

        c if c.starts_with("relics_") => return relics::call(db, game, c, &a),
        c if c.starts_with("combat_") => return fights::call(db, game, c, &a, found),
        _ => return Ok(None),
    };
    out.map(Some)
}

/// Fichier d'historique de vœux (SRGF ou UIGF). Chaque UID du fichier est
/// rattaché à son compte, créé au besoin.
pub fn import_warps(db: &Mutex<Db>, game: &Game, bytes: &[u8]) -> Result<Vec<WarpImport>> {
    let mut files = gacha::parse_file(bytes)?;
    // Tout est vérifié avant la première écriture.
    for f in &mut files {
        gacha::complete(&mut f.pulls, &game.catalogue)?;
    }
    let mut db = lock(db)?;
    let mut out = Vec::with_capacity(files.len());
    for f in files {
        let account = db.ensure_account(&f.uid)?;
        let report = db.import_pulls(&account.id, &f.pulls)?;
        out.push(WarpImport { uid: f.uid, format: f.format, account: db.account(&account.id)?, report });
    }
    Ok(out)
}

/// Décalage horaire du serveur du compte.
fn offset(db: &Mutex<Db>, account: Option<&str>) -> Result<i64> {
    let Some(id) = account else { return Ok(server_offset("")) };
    let uid = lock(db)?.accounts()?.into_iter().find(|a| a.id == id).map(|a| a.uid);
    Ok(server_offset(uid.as_deref().unwrap_or("")))
}
