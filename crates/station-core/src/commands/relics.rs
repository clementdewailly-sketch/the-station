//! Reliques du compte : notes, répartition, sac.

use std::collections::HashMap;
use std::sync::Mutex;

use serde::Serialize;
use serde_json::json;

use super::fights::{with_player, Player};
use super::{invalid, lock, reply, Args, Game};
use crate::db::{Db, OwnedRelic};
use crate::provenance::Source;
use crate::relics::value::Rank;
use crate::relics::{from_input, judge_one, notes, report, Account, Piece, RelicInput, SLOTS};
use crate::Result;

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

/// Reliques du compte et priorités du joueur, lues au même moment.
struct Bag {
    relics: Vec<Known>,
    ranks: HashMap<u32, Rank>,
}

impl Bag {
    fn read(db: &Mutex<Db>, account: &str) -> Result<Self> {
        let db = lock(db)?;
        let mut relics = Vec::new();
        for c in db.characters(account)? {
            relics.extend(c.relics.into_iter().map(|relic| Known { owner: Some(c.character_id), relic }));
        }
        relics.extend(db.bag(account)?.into_iter().map(|relic| Known { owner: None, relic }));
        // Un réglage abîmé ne bloque pas l'analyse.
        let saved = db.setting(&format!("relics.ranks.{account}"))?;
        let ranks = saved.and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default();
        Ok(Self { relics, ranks })
    }

    fn account(&self, p: &Player) -> Account {
        Account {
            builds: p.roster.to_vec(),
            pieces: self.relics.iter().filter_map(Known::piece).collect(),
            ranks: self.ranks.clone(),
            played: p.played.iter().flatten().copied().collect(),
        }
    }
}

pub(super) fn call(db: &Mutex<Db>, game: &Game, command: &str, a: &Args) -> Result<Option<String>> {
    let account = a.account()?;
    let out = match command {
        "relics_report" => {
            let bag = Bag::read(db, &account)?;
            with_player(db, game, &account, |p| {
                reply(json!({ "report": report(p.ctx.data, p.ctx.kits, &bag.account(p)), "relics": bag.relics }))
            })
        }
        // Note de chaque relique portée par un personnage.
        "relics_notes" => {
            let id: u32 = a.get("characterId")?;
            let bag = Bag::read(db, &account)?;
            let worn: Vec<Piece> = bag.relics.iter().filter(|k| k.owner == Some(id)).filter_map(Known::piece).collect();
            with_player(db, game, &account, |p| {
                let build = p.roster.iter().find(|b| b.character == id);
                reply(build.map(|b| notes(p.ctx.data, p.ctx.kits, b, &worn)).unwrap_or_default())
            })
        }
        // Juge une relique saisie à la main, sans l'enregistrer.
        "relics_judge" => {
            let new = Piece::of("saisie".into(), None, &from_input(&game.catalogue, &a.get::<RelicInput>("input")?)?);
            let bag = Bag::read(db, &account)?;
            with_player(db, game, &account, |p| reply(judge_one(p.ctx.data, p.ctx.kits, &bag.account(p), &new)))
        }
        "relics_add" => {
            let relic = from_input(&game.catalogue, &a.get::<RelicInput>("input")?)?;
            reply(lock(db)?.save_bag_relic(&account, &relic, Source::Manuel)?)
        }
        // Oublie des reliques du sac, recyclées en jeu.
        "relics_forget" => reply(lock(db)?.delete_bag_relics(&account, &a.get::<Vec<String>>("ids")?)?),
        // Le joueur a fait ces changements en jeu.
        "relics_wear" => {
            let ids: Vec<String> = a.get("ids")?;
            if ids.is_empty() {
                return Err(invalid("aucune relique à équiper"));
            }
            reply(lock(db)?.wear_relics(&account, a.get("characterId")?, &ids)?)
        }
        _ => return Ok(None),
    };
    out.map(Some)
}
