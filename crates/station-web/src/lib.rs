//! Le cœur de l'app dans une page web : même base, mêmes calculs, mêmes
//! commandes que l'app de bureau (src-tauri), appelées par leur nom avec des
//! arguments en JSON.
//!
//! La base SQLite vit en mémoire ; la page l'enregistre dans le navigateur
//! après chaque changement (voir ui/src/lib/web). Ce qui touche à l'écran, aux
//! fichiers ou au réseau n'existe pas ici : la page s'en charge, ou le dit.

use std::collections::HashMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use station_core::catalogue::Catalogue;
use station_core::combat::advice::{stand_in, Context};
use station_core::combat::builds::owned;
use station_core::combat::lang::{self, Library};
use station_core::combat::live::live;
use station_core::combat::recruit::Recruit;
use station_core::combat::rotations::{server_offset, Node, Rotations};
use station_core::combat::setup::{Build, Data};
use station_core::combat::view::{distinct, view};
use station_core::complement::Complement;
use station_core::db::{CharacterInput, Db, EndgameRun, ModeEntry, OwnedRelic};
use station_core::kits::{self, Kits};
use station_core::odds::{self, Goal};
use station_core::relics::{from_input, judge_one, notes, report, Account, Piece, RelicInput, SLOTS};
use station_core::sheets::Sheets;
use station_core::suivi::Suivi;
use station_core::{gacha, now_secs};

type Res<T> = Result<T, String>;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Données du jeu, dans l'état où la page les a reçues.
pub struct Packs<'a> {
    pub catalogue: &'a [u8],
    pub kits: &'a [u8],
    pub sheets: &'a [u8],
    pub rotations: &'a [u8],
    /// Comportement des ennemis.
    pub scripts: &'a [u8],
    pub library: &'a str,
    /// Nouveautés du jeu que le catalogue n'a pas encore.
    pub complement: &'a [u8],
    /// Bannières et succès.
    pub suivi: &'a [u8],
}

pub struct Core {
    db: Db,
    catalogue: Catalogue,
    kits: Kits,
    sheets: Sheets,
    rotations: Rotations,
    library: Library,
    suivi: Suivi,
}

/// Relique connue, avec son porteur ; sans porteur, elle est dans le sac.
#[derive(Serialize)]
struct Known {
    owner: Option<u32>,
    #[serde(flatten)]
    relic: OwnedRelic,
}

impl Known {
    fn piece(&self) -> Option<Piece> {
        let r = &self.relic;
        Some(Piece {
            id: r.id.clone(),
            owner: self.owner,
            set_id: r.set_id,
            slot: SLOTS.into_iter().find(|s| s.as_str() == r.slot)?,
            rarity: r.rarity,
            level: r.level,
            main: r.main.property.clone(),
            subs: r.subs.iter().map(|s| (s.property.clone(), s.value)).collect(),
        })
    }
}

#[derive(Deserialize)]
struct Candidate {
    character: u32,
    cone: Option<u32>,
}

struct Args(Value);

impl Args {
    fn get<T: DeserializeOwned>(&self, name: &str) -> Res<T> {
        serde_json::from_value(self.0.get(name).cloned().unwrap_or(Value::Null)).map_err(|e| format!("{name} : {e}"))
    }
    fn account(&self) -> Res<String> {
        self.get("accountId")
    }
}

fn reply(v: impl Serialize) -> Res<String> {
    serde_json::to_string(&v).map_err(text)
}

impl Core {
    /// `base` vide : première visite.
    pub fn new(base: &[u8], packs: Packs) -> Res<Self> {
        let extra = Complement::from_json(packs.complement).map_err(text)?;
        let mut catalogue = Catalogue::from_json(packs.catalogue).map_err(text)?.pack;
        let mut sheets = Sheets::from_json(packs.sheets).map_err(text)?.pack;
        extra.fill_pack(&mut catalogue);
        extra.fill_sheets(&mut sheets);
        Ok(Self {
            db: if base.is_empty() { Db::open_in_memory() } else { Db::from_bytes(base) }.map_err(text)?,
            catalogue: Catalogue::new(catalogue),
            kits: Kits::from_json(packs.kits).map_err(text)?,
            sheets: Sheets::new(sheets),
            rotations: Rotations::with_scripts(packs.rotations, packs.scripts).map_err(text)?,
            library: lang::parse(packs.library).map_err(text)?,
            suivi: Suivi::from_json(packs.suivi).map_err(text)?,
        })
    }

    /// Remplace la base. En cas de refus, l'ancienne reste en place.
    pub fn restore(&mut self, base: &[u8]) -> Res<()> {
        self.db = Db::from_bytes(base).map_err(text)?;
        Ok(())
    }

    pub fn export(&mut self) -> Res<Vec<u8>> {
        self.db.to_bytes().map_err(text)
    }

    pub fn changes(&self) -> u64 {
        self.db.changes()
    }

    /// Fichier d'historique de vœux (SRGF ou UIGF).
    pub fn import_warps(&mut self, bytes: &[u8]) -> Res<String> {
        let mut out = Vec::new();
        for mut f in gacha::parse_file(bytes).map_err(text)? {
            gacha::complete(&mut f.pulls, &self.catalogue).map_err(text)?;
            let account = self.db.ensure_account(&f.uid).map_err(text)?;
            let report = self.db.import_pulls(&account.id, &f.pulls).map_err(text)?;
            let account = self.db.account(&account.id).map_err(text)?;
            out.push(json!({ "uid": f.uid, "format": f.format, "account": account, "report": report }));
        }
        reply(out)
    }

    pub fn call(&mut self, command: &str, args: &str) -> Res<String> {
        let a = Args(serde_json::from_str(args).map_err(text)?);
        let db = &mut self.db;
        match command {
            "app_info" => reply(json!({
                "version": env!("CARGO_PKG_VERSION"),
                "data_dir": "",
                "schema_version": db.schema_version().map_err(text)?,
                "catalogue": self.catalogue.info(),
                "catalogue_from_disk": false,
            })),
            "catalogue_pack" => reply(&self.catalogue.pack),
            "sheets_pack" => reply(&self.sheets.pack),
            "setting_get" => reply(db.setting(&a.get::<String>("key")?).map_err(text)?),
            "setting_set" => reply(db.set_setting(&a.get::<String>("key")?, &a.get::<String>("value")?).map_err(text)?),

            "accounts_list" => reply(db.accounts().map_err(text)?),
            "account_add" => reply(db.ensure_account(a.get::<String>("uid")?.trim()).map_err(text)?),
            "account_rename" => reply(db.rename_account(&a.get::<String>("id")?, &a.get::<String>("nickname")?).map_err(text)?),
            "account_delete" => reply(db.delete_account(&a.get::<String>("id")?).map_err(text)?),

            "characters_list" => reply(db.characters(&a.account()?).map_err(text)?),
            "character_save" => {
                let input: CharacterInput = a.get("input")?;
                if self.catalogue.character(input.character_id).is_none() {
                    return Err("personnage inconnu du catalogue".into());
                }
                if input.light_cone.as_ref().is_some_and(|l| self.catalogue.light_cone(l.id).is_none()) {
                    return Err("cône de lumière inconnu du catalogue".into());
                }
                reply(db.save_character(&a.account()?, &input).map_err(text)?)
            }
            "character_delete" => reply(db.delete_character(&a.account()?, a.get("characterId")?).map_err(text)?),
            "kits_compare" => {
                let list = db.characters(&a.account()?).map_err(text)?;
                let out: Vec<_> = list
                    .iter()
                    .filter_map(|o| {
                        let c = self.kits.character(o.character_id)?;
                        let build = kits::Build::from(o);
                        Some((c.id, c.kits.iter().map(|k| kits::compare(&self.catalogue, k, &build)).collect::<Vec<_>>()))
                    })
                    .collect();
                reply(out)
            }

            "builds_list" => reply(db.builds(&a.account()?, a.get("characterId")?).map_err(text)?),
            "build_delete" => reply(db.delete_build(&a.account()?, &a.get::<String>("id")?).map_err(text)?),
            "lineups_list" => reply(db.lineups(&a.account()?).map_err(text)?),
            "lineup_delete" => reply(db.delete_lineup(&a.account()?, &a.get::<String>("id")?).map_err(text)?),
            "endgame_list" => reply(db.endgame_runs(&a.account()?).map_err(text)?),
            "endgame_save" => reply(db.save_endgame_run(&a.account()?, &a.get::<EndgameRun>("run")?).map_err(text)?),
            "endgame_delete" => reply(db.delete_endgame_run(&a.account()?, &a.get::<String>("id")?).map_err(text)?),

            "warps_get" => {
                let pulls = db.pulls(&a.account()?).map_err(text)?;
                reply(json!({ "stats": gacha::stats(&pulls, &self.suivi.featured), "pulls": pulls }))
            }
            "warps_banners" => {
                let off = self.offset(a.get::<Option<String>>("accountId")?.as_deref())?;
                reply(self.suivi.banners(now_secs() as i64, off))
            }
            "warps_plan" => {
                let goals: Vec<Goal> = a.get("goals")?;
                if goals.len() > 20 || goals.iter().any(|g| !(1..=7).contains(&g.copies) || g.budget > 20_000) {
                    return Err("plan de tirages hors limites".into());
                }
                reply(odds::plan(a.get("start")?, &goals))
            }
            // Le contenu du fichier : la page l'enregistre elle-même.
            "warps_export" => {
                let (account, pulls) = (db.account(&a.account()?).map_err(text)?, db.pulls(&a.account()?).map_err(text)?);
                reply(json!({ "count": pulls.len(), "file": gacha::to_uigf(&account.uid, &pulls, now_secs()) }))
            }

            "relics_report" => {
                let (account, relics) = self.relics(&a.account()?)?;
                self.work(&a.account()?, |ctx, roster, _, played| {
                    let full = Account { builds: roster.to_vec(), played: played.concat().into_iter().collect(), ..account };
                    reply(json!({ "report": report(ctx.data, ctx.kits, &full), "relics": relics }))
                })
            }
            "relics_notes" => {
                let id: u32 = a.get("characterId")?;
                let (account, _) = self.relics(&a.account()?)?;
                let pieces: Vec<Piece> = account.pieces.into_iter().filter(|p| p.owner == Some(id)).collect();
                self.work(&a.account()?, |ctx, roster, _, _| {
                    let build = roster.iter().find(|b| b.character == id);
                    reply(build.map(|b| notes(ctx.data, ctx.kits, b, &pieces)).unwrap_or_default())
                })
            }
            "relics_judge" => {
                let input: RelicInput = a.get("input")?;
                let new = Piece::of("saisie".into(), None, &from_input(&self.catalogue, &input).map_err(text)?);
                let (account, _) = self.relics(&a.account()?)?;
                self.work(&a.account()?, |ctx, roster, _, played| {
                    let full = Account { builds: roster.to_vec(), played: played.concat().into_iter().collect(), ..account };
                    reply(judge_one(ctx.data, ctx.kits, &full, &new))
                })
            }
            "relics_add" => {
                let relic = from_input(&self.catalogue, &a.get::<RelicInput>("input")?).map_err(text)?;
                reply(db.save_bag_relic(&a.account()?, &relic, "manuel").map_err(text)?)
            }
            "relics_forget" => reply(db.delete_bag_relics(&a.account()?, &a.get::<Vec<String>>("ids")?).map_err(text)?),
            "relics_wear" => {
                let ids: Vec<String> = a.get("ids")?;
                if ids.is_empty() {
                    return Err("aucune relique à équiper".into());
                }
                reply(db.wear_relics(&a.account()?, a.get("characterId")?, &ids).map_err(text)?)
            }

            "mode_entries" => reply(db.mode_entries(&a.account()?, &a.get::<String>("mode")?).map_err(text)?),
            "mode_entry_save" => reply(db.save_mode_entry(&a.account()?, &a.get::<ModeEntry>("entry")?).map_err(text)?),
            "mode_entry_delete" => reply(db.delete_mode_entry(&a.account()?, &a.get::<String>("id")?).map_err(text)?),

            "achievements_get" => reply(db.achievements(&a.account()?).map_err(text)?),
            "achievements_set" => {
                reply(db.set_achievements(&a.account()?, &a.get::<Vec<u32>>("ids")?, a.get("done")?).map_err(text)?)
            }

            "combat_now" => {
                let off = self.offset(a.get::<Option<String>>("accountId")?.as_deref())?;
                reply(view(&self.rotations, &self.library, now_secs() as i64, off))
            }
            "combat_analyse" => {
                let (mode, index, members): (String, usize, Vec<u32>) = (a.get("mode")?, a.get("index")?, a.get("members")?);
                self.work(&a.account()?, |ctx, roster, off, _| {
                    let builds = team(ctx, roster, &members)?;
                    reply(ctx.analyse(node(ctx, &mode, index, off)?, &builds, roster).ok_or(NOT_COVERED)?)
                })
            }
            "combat_live" => {
                let (mode, index, members): (String, usize, Vec<u32>) = (a.get("mode")?, a.get("index")?, a.get("members")?);
                self.work(&a.account()?, |ctx, roster, off, _| {
                    let fighters = ctx.team(&team(ctx, roster, &members)?).ok_or(NOT_COVERED)?;
                    reply(live(ctx.rotations, ctx.data.library, node(ctx, &mode, index, off)?, &members, &fighters))
                })
            }
            "combat_assign" => {
                let mode: String = a.get("mode")?;
                self.work(&a.account()?, |ctx, roster, off, played| {
                    let r = ctx.rotations.current(&mode, now_secs() as i64, off).ok_or("aucune rotation en cours")?;
                    let ready: Vec<Build> = roster.iter().filter(|b| b.level >= 60).cloned().collect();
                    reply(ctx.assign(&r.nodes, &ready, played, distinct(&mode, r.nodes.len())))
                })
            }
            "combat_gains" => {
                let (mode, candidates): (String, Vec<Candidate>) = (a.get("mode")?, a.get("candidates")?);
                self.work(&a.account()?, |ctx, roster, off, played| {
                    let r = ctx.rotations.current(&mode, now_secs() as i64, off).ok_or("aucune rotation en cours")?;
                    let ready: Vec<Build> = roster.iter().filter(|b| b.level >= 60).cloned().collect();
                    let plain = Rotations { book: None, ..ctx.rotations.clone() };
                    let ctx = &Context { data: ctx.data, kits: ctx.kits, rotations: &plain };
                    let base = ctx.baseline(&r.nodes, &ready, played, distinct(&mode, r.nodes.len()));
                    let list: Vec<Recruit> =
                        candidates.iter().map(|c| Recruit { character: c.character, cone: c.cone }).collect();
                    reply(ctx.gains(&base, &ready, played, &list, |_| {}))
                })
            }
            _ => Err("Cette fonction n'est disponible que dans l'app pour Windows.".into()),
        }
    }

    fn offset(&self, account: Option<&str>) -> Res<i64> {
        let Some(id) = account else { return Ok(server_offset("")) };
        let uid = self.db.accounts().map_err(text)?.into_iter().find(|a| a.id == id).map(|a| a.uid);
        Ok(server_offset(uid.as_deref().unwrap_or("")))
    }

    /// Reliques du compte et priorités du joueur (même préparation que src-tauri/src/relics.rs).
    fn relics(&self, account: &str) -> Res<(Account, Vec<Known>)> {
        let mut all = Vec::new();
        for c in self.db.characters(account).map_err(text)? {
            all.extend(c.relics.into_iter().map(|relic| Known { owner: Some(c.character_id), relic }));
        }
        all.extend(self.db.bag(account).map_err(text)?.into_iter().map(|b| Known { owner: None, relic: b.relic }));
        let saved = self.db.setting(&format!("relics.ranks.{account}")).map_err(text)?;
        let ranks: HashMap<_, _> = saved.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
        let pieces = all.iter().filter_map(Known::piece).collect();
        Ok((Account { builds: Vec::new(), pieces, ranks, played: Default::default() }, all))
    }

    /// Simulation avec les personnages du compte (même préparation que src-tauri/src/combat.rs).
    fn work(&self, account: &str, f: impl FnOnce(&Context, &[Build], i64, &[Vec<u32>]) -> Res<String>) -> Res<String> {
        let off = self.offset(Some(account))?;
        let mut played: Vec<Vec<u32>> = self.db.lineups(account).map_err(text)?.into_iter().map(|l| l.characters).collect();
        played.extend(self.db.endgame_runs(account).map_err(text)?.into_iter().flat_map(|r| r.teams));
        let data = Data {
            catalogue: &self.catalogue,
            sheets: &self.sheets,
            library: &self.library,
            skills: &self.rotations.skills,
            elation: &self.rotations.elation,
        };
        let characters = self.db.characters(account).map_err(text)?;
        let roster: Vec<Build> = characters.iter().map(|c| owned(&data, self.kits.character(c.character_id), c)).collect();
        f(&Context { data: &data, kits: &self.kits, rotations: &self.rotations }, &roster, off, &played)
    }
}

const NOT_COVERED: &str = "personnage pas encore pris en charge par la simulation";

fn node<'a>(ctx: &'a Context, mode: &str, node: usize, off: i64) -> Res<&'a Node> {
    let r = ctx.rotations.current(mode, now_secs() as i64, off);
    r.and_then(|r| r.nodes.get(node)).ok_or_else(|| "ce combat n'est plus en cours".into())
}

fn team(ctx: &Context, roster: &[Build], ids: &[u32]) -> Res<Vec<Build>> {
    if ids.is_empty() || ids.len() > 4 {
        return Err("une équipe compte de un à quatre personnages".into());
    }
    ids.iter()
        .map(|id| {
            let mine = roster.iter().find(|b| b.character == *id).cloned();
            mine.or_else(|| stand_in(ctx, *id)).ok_or_else(|| NOT_COVERED.into())
        })
        .collect()
}

#[cfg(target_family = "wasm")]
mod page {
    use sqlite_wasm_rs as _;
    use wasm_bindgen::prelude::*;

    /// Ce que voit la page.
    #[wasm_bindgen]
    pub struct Station(super::Core);

    fn js(e: String) -> JsValue {
        JsValue::from_str(&e)
    }

    #[wasm_bindgen]
    impl Station {
        #[allow(clippy::too_many_arguments)]
        #[wasm_bindgen(constructor)]
        pub fn new(base: &[u8], catalogue: &[u8], kits: &[u8], sheets: &[u8], rotations: &[u8], scripts: &[u8], library: &str, complement: &[u8], suivi: &[u8]) -> Result<Station, JsValue> {
            console_error_panic_hook::set_once();
            super::Core::new(base, super::Packs { catalogue, kits, sheets, rotations, scripts, library, complement, suivi }).map(Station).map_err(js)
        }
        pub fn call(&mut self, command: &str, args: &str) -> Result<String, JsValue> {
            self.0.call(command, args).map_err(js)
        }
        pub fn import_warps(&mut self, bytes: &[u8]) -> Result<String, JsValue> {
            self.0.import_warps(bytes).map_err(js)
        }
        pub fn restore(&mut self, base: &[u8]) -> Result<(), JsValue> {
            self.0.restore(base).map_err(js)
        }
        pub fn export(&mut self) -> Result<Vec<u8>, JsValue> {
            self.0.export().map_err(js)
        }
        pub fn changes(&self) -> f64 {
            self.0.changes() as f64
        }
    }
}
