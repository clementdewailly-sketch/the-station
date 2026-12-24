//! Range les lectures dans la base, sur le bon compte.
//!
//! Une lecture n'est jamais écrite au hasard : on attend de savoir quel compte
//! est à l'écran (son UID est affiché en bas du jeu) et, pour un personnage
//! inconnu, d'avoir vu son niveau.

use crate::db::{Account, BagEffect, Db, ReadingEffect};
use crate::enka::Relic;
use crate::error::{Error, Result};
use crate::provenance::Source;

use super::{EndgameResult, Lineup, Reading};

/// Compte concerné par ce qui est à l'écran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Account(String),
    /// UID lu à l'écran, mais absent de l'app : rien n'est écrit.
    UnknownUid(String),
    /// Aucun compte dans l'app.
    NoAccount,
}

/// Au-delà, les lectures en attente les plus anciennes sont oubliées.
/// Assez pour tous les personnages du jeu, si le compte est ajouté après coup.
const MAX_PENDING: usize = 2000;

#[derive(Default)]
pub struct Recorder {
    uid: Option<String>,
    pending: Vec<(u32, Reading)>,
    lineups: Vec<Lineup>,
    /// Équipes des emplacements du jeu : numéro, nom affiché, membres.
    game_teams: Vec<(u32, Option<String>, Lineup)>,
    runs: Vec<(EndgameResult, Vec<Lineup>)>,
    achievements: Vec<u32>,
    bag: Vec<Relic>,
    /// Vrai s'il y a quelque chose de nouveau à essayer d'écrire.
    dirty: bool,
    last_target: Option<Target>,
}

impl Recorder {
    /// UID affiché par le jeu. Ce qui attendait encore est relu à l'écran si le
    /// compte change : on ne mélange jamais deux comptes.
    pub fn set_uid(&mut self, uid: String) {
        if self.uid.as_ref().is_some_and(|u| *u != uid) {
            self.pending.clear();
            self.lineups.clear();
            self.game_teams.clear();
            self.runs.clear();
            self.achievements.clear();
            self.bag.clear();
        }
        self.uid = Some(uid);
        self.dirty = true;
    }

    pub fn push(&mut self, character_id: u32, reading: Reading) {
        self.pending.retain(|(id, r)| *id != character_id || r.key() != reading.key());
        self.pending.push((character_id, reading));
        if self.pending.len() > MAX_PENDING {
            self.pending.remove(0);
        }
        self.dirty = true;
    }

    pub fn push_lineup(&mut self, team: Lineup) {
        self.lineups.retain(|t| *t != team);
        self.lineups.push(team);
        self.dirty = true;
    }

    /// Équipe d'un emplacement du jeu, à partir de 1. Sans membre, l'emplacement
    /// est vide : à n'envoyer que si c'est sûr, l'équipe connue est alors retirée.
    pub fn push_game_team(&mut self, slot: u32, name: Option<String>, team: Lineup) {
        self.game_teams.retain(|(s, ..)| *s != slot);
        self.game_teams.push((slot, name, team));
        self.dirty = true;
    }

    /// `teams` : équipes vues pendant le défi, dans l'ordre des nœuds.
    pub fn push_run(&mut self, run: EndgameResult, teams: Vec<Lineup>) {
        self.runs.push((run, teams));
        self.dirty = true;
    }

    /// Succès vus comme accomplis dans la liste du jeu.
    pub fn push_achievements(&mut self, ids: Vec<u32>) {
        self.achievements.extend(ids);
        self.dirty = true;
    }

    /// Relique du Sac que personne ne porte.
    pub fn push_bag(&mut self, relic: Relic) {
        self.bag.push(relic);
        self.dirty = true;
    }

    /// Le personnage attend que son niveau soit lu (onglet Détails).
    pub fn waits_for_summary(&self, character_id: u32) -> bool {
        self.pending.iter().any(|(id, _)| *id == character_id)
    }

    /// `active` : compte choisi dans l'app, utilisé si l'UID est illisible.
    pub fn target(&self, accounts: &[Account], active: &str) -> Target {
        if let Some(uid) = &self.uid {
            return match accounts.iter().find(|a| a.uid == *uid) {
                Some(a) => Target::Account(a.id.clone()),
                None => Target::UnknownUid(uid.clone()),
            };
        }
        match accounts.iter().find(|a| a.id == active).or(accounts.first()) {
            Some(a) => Target::Account(a.id.clone()),
            None => Target::NoAccount,
        }
    }

    /// Écrit ce qui peut l'être. Renvoie vrai si la base a changé.
    pub fn flush(&mut self, db: &mut Db, target: &Target) -> Result<bool> {
        if self.last_target.as_ref() != Some(target) {
            self.last_target = Some(target.clone());
            self.dirty = true;
        }
        let Target::Account(account) = target else { return Ok(false) };
        if !self.dirty {
            return Ok(false);
        }
        self.dirty = false;
        let mut changed = false;
        for team in std::mem::take(&mut self.lineups) {
            let team = db.resolve_lineup(account, &team)?;
            changed |= db.record_lineup(account, &team)?;
        }
        for (slot, name, team) in std::mem::take(&mut self.game_teams) {
            let team = db.resolve_lineup(account, &team)?;
            // Une équipe impossible est une mauvaise lecture : le reste s'écrit quand même.
            match db.save_game_team(account, slot, name.as_deref(), &team) {
                Err(Error::Invalid(_)) => {}
                saved => changed |= saved?,
            }
        }
        for (run, teams) in std::mem::take(&mut self.runs) {
            let teams = teams.iter().map(|t| db.resolve_lineup(account, t)).collect::<Result<_>>()?;
            changed |= db.add_endgame_run(account, &run, teams)?.is_some();
        }
        let ids = std::mem::take(&mut self.achievements);
        if !ids.is_empty() {
            db.set_achievements(account, &ids, true)?;
            changed = true;
        }
        for relic in std::mem::take(&mut self.bag) {
            changed |= db.save_bag_relic(account, &relic, Source::Ecran)? != BagEffect::Known;
        }
        // Le résumé d'abord : c'est lui qui crée un personnage inconnu.
        let mut queue = std::mem::take(&mut self.pending);
        queue.sort_by_key(|(id, r)| (*id, r.key()));
        for (id, reading) in queue {
            match db.apply_reading(account, id, &reading)? {
                ReadingEffect::Added | ReadingEffect::Updated => changed = true,
                ReadingEffect::Unchanged => {}
                ReadingEffect::NeedsSummary => self.pending.push((id, reading)),
            }
        }
        Ok(changed)
    }
}
