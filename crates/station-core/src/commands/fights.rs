//! Boss du moment et simulation, avec les personnages du compte.

use std::sync::Mutex;

use serde::Deserialize;

use super::{invalid, lock, offset, reply, Args, Game};
use crate::combat::advice::{stand_in, Context, NodePlan, Share};
use crate::combat::builds::owned;
use crate::combat::lang::{self, Library};
use crate::combat::live::live;
use crate::combat::recruit::{Found, Recruit};
use crate::combat::rotations::{Node, Rotation, Rotations};
use crate::combat::setup::{Build, Data};
use crate::combat::view::{distinct, view};
use crate::db::Db;
use crate::{now_secs, Error, Result};

/// Ennemis et effets des combats.
pub struct Fights {
    pub rotations: Rotations,
    pub library: Library,
}

impl Fights {
    pub fn load(rotations: &[u8], scripts: &[u8], library: &str) -> Result<Self> {
        Ok(Self {
            rotations: Rotations::with_scripts(rotations, scripts)?,
            library: lang::parse(library).map_err(|e| invalid(e.to_string()))?,
        })
    }
}

/// Personnage à obtenir, et le cône qui viendrait avec.
#[derive(Deserialize)]
struct Candidate {
    character: u32,
    cone: Option<u32>,
}

/// Ce qu'un calcul sait du compte.
pub(super) struct Player<'a> {
    pub ctx: &'a Context<'a>,
    pub roster: &'a [Build],
    /// Équipes déjà jouées par le joueur.
    pub played: &'a [Vec<u32>],
    offset: i64,
}

/// Prépare un calcul : le compte est lu, puis la base est rendue.
pub(super) fn with_player<T>(
    db: &Mutex<Db>,
    game: &Game,
    account: &str,
    f: impl FnOnce(&Player) -> Result<T>,
) -> Result<T> {
    let offset = offset(db, Some(account))?;
    let (characters, played) = {
        let db = lock(db)?;
        let mut played: Vec<Vec<u32>> = db.lineups(account)?.into_iter().map(|l| l.characters).collect();
        played.extend(db.teams(account)?.into_iter().map(|t| t.characters));
        played.extend(db.endgame_runs(account)?.into_iter().flat_map(|r| r.teams));
        (db.characters(account)?, played)
    };
    let data = Data {
        catalogue: &game.catalogue,
        sheets: &game.sheets,
        library: &game.fights.library,
        skills: &game.fights.rotations.skills,
        elation: &game.fights.rotations.elation,
    };
    let mut roster: Vec<Build> = characters.iter().map(|c| owned(&data, game.kits.character(c.character_id), c)).collect();
    if roster.iter().any(|b| b.character == crate::combat::engine::AHA) {
        roster.iter_mut().for_each(|b| b.aha = true);
    }
    let ctx = Context { data: &data, kits: &game.kits, rotations: &game.fights.rotations };
    f(&Player { ctx: &ctx, roster: &roster, played: &played, offset })
}

fn not_covered() -> Error {
    invalid("personnage pas encore pris en charge par la simulation")
}

impl Player<'_> {
    fn rotation(&self, mode: &str) -> Result<&Rotation> {
        let r = self.ctx.rotations.current(mode, now_secs() as i64, self.offset);
        r.ok_or_else(|| invalid("aucune rotation en cours"))
    }

    fn node(&self, mode: &str, index: usize) -> Result<&Node> {
        let r = self.ctx.rotations.current(mode, now_secs() as i64, self.offset);
        r.and_then(|r| r.nodes.get(index)).ok_or_else(|| invalid("ce combat n'est plus en cours"))
    }

    /// Équipe demandée ; un personnage que le joueur n'a pas est joué avec un équipement type.
    fn team(&self, ids: &[u32]) -> Result<Vec<Build>> {
        if ids.is_empty() || ids.len() > 4 {
            return Err(invalid("une équipe compte de un à quatre personnages"));
        }
        ids.iter()
            .map(|id| {
                let mine = self.roster.iter().find(|b| b.character == *id).cloned();
                mine.or_else(|| stand_in(self.ctx, *id)).ok_or_else(not_covered)
            })
            .collect()
    }

    /// Les personnages à peine montés ne feraient que ralentir la recherche.
    fn ready(&self) -> Vec<Build> {
        self.roster.iter().filter(|b| b.level >= 60).cloned().collect()
    }
}

pub(super) fn call(
    db: &Mutex<Db>,
    game: &Game,
    command: &str,
    a: &Args,
    found: &(dyn Fn(&Found) + Sync),
) -> Result<Option<String>> {
    let play = |f: &dyn Fn(&Player) -> Result<String>| with_player(db, game, &a.account()?, f);
    let out = match command {
        "combat_now" => {
            let off = offset(db, a.get::<Option<String>>("accountId")?.as_deref())?;
            reply(view(&game.fights.rotations, &game.fights.library, now_secs() as i64, off))
        }
        // Simulation et analyse complète d'une équipe.
        "combat_analyse" => {
            let (mode, index, members): (String, usize, Vec<u32>) = (a.get("mode")?, a.get("index")?, a.get("members")?);
            let shares: Vec<Share> = a.get::<Option<_>>("shares")?.unwrap_or_default();
            play(&|p| {
                let team = p.team(&members)?;
                reply(p.ctx.analyse(p.node(&mode, index)?, &team, p.roster, &shares).ok_or_else(not_covered)?)
            })
        }
        // Une part de cette analyse, pour la partager entre plusieurs moteurs.
        "combat_share" => {
            let (mode, index, members): (String, usize, Vec<u32>) = (a.get("mode")?, a.get("index")?, a.get("members")?);
            let (part, of): (usize, usize) = (a.get("part")?, a.get("of")?);
            play(&|p| {
                let team = p.team(&members)?;
                reply(p.ctx.share(p.node(&mode, index)?, &team, p.roster, part, of).ok_or_else(not_covered)?)
            })
        }
        // Le combat rejoué des centaines de fois contre le vrai comportement des
        // ennemis, avec un combat typique à regarder.
        "combat_live" => {
            let (mode, index, members): (String, usize, Vec<u32>) = (a.get("mode")?, a.get("index")?, a.get("members")?);
            play(&|p| {
                let fighters = p.ctx.team(&p.team(&members)?).ok_or_else(not_covered)?;
                reply(live(p.ctx.rotations, p.ctx.data.library, p.node(&mode, index)?, &members, &fighters))
            })
        }
        // Meilleures équipes du compte pour chaque combat d'un mode.
        "combat_assign" => {
            let (mode, ranked): (String, Option<Vec<NodePlan>>) = (a.get("mode")?, a.get("ranked")?);
            play(&|p| {
                let r = p.rotation(&mode)?;
                reply(p.ctx.assign(&r.nodes, &p.ready(), p.played, distinct(&mode, r.nodes.len()), ranked.clone()))
            })
        }
        // Le classement pour un seul combat, à réunir dans « combat_assign ».
        "combat_rank" => {
            let (mode, index): (String, usize) = (a.get("mode")?, a.get("index")?);
            play(&|p| {
                let (node, ready) = (p.node(&mode, index)?, p.ready());
                reply(p.ctx.rank(std::slice::from_ref(node), &ready, &p.ctx.candidates(&ready, p.played)))
            })
        }
        // Ce que chaque personnage à obtenir ferait gagner sur un mode.
        "combat_gains" => {
            let (mode, candidates): (String, Vec<Candidate>) = (a.get("mode")?, a.get("candidates")?);
            let list: Vec<Recruit> =
                candidates.iter().map(|c| Recruit { character: c.character, cone: c.cone }).collect();
            play(&|p| {
                let (r, ready) = (p.rotation(&mode)?, p.ready());
                // Des dizaines de candidats à comparer : les attaques simplifiées des
                // ennemis suffisent, et répondent bien plus vite que de vrais tirages.
                let plain = Rotations { book: None, ..p.ctx.rotations.clone() };
                let ctx = Context { data: p.ctx.data, kits: p.ctx.kits, rotations: &plain };
                let base = ctx.baseline(&r.nodes, &ready, p.played, distinct(&mode, r.nodes.len()));
                reply(ctx.gains(&base, &ready, p.played, &list, found))
            })
        }
        _ => return Ok(None),
    };
    out.map(Some)
}
