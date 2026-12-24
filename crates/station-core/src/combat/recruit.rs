//! Ce qu'un personnage à obtenir changerait pour le joueur, contre les combats
//! en cours : on lui donne le personnage, équipé comme dans les kits, et on
//! regarde combien de temps ses meilleures équipes gagnent.

use serde::Serialize;

use super::advice::{parallel, settle, Context, NodePlan};
use super::builds::model;
use super::rotations::Node;
use super::setup::{Build, ConeRef, Fight};
use crate::kits::Tier;

/// Ce que le joueur obtiendrait.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recruit {
    pub character: u32,
    /// Cône de signature, au rang 1 ; sinon le meilleur cône 4 étoiles.
    pub cone: Option<u32>,
}

/// Gain sur un combat.
#[derive(Debug, Clone, Serialize)]
pub struct NodeGain {
    /// Temps sans et avec, en valeur d'action. Absent : aucune équipe.
    pub before: Option<f64>,
    pub after: Option<f64>,
    /// Équipe retenue avec le personnage.
    pub team: Vec<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gain {
    pub character: u32,
    pub cone: Option<u32>,
    pub nodes: Vec<NodeGain>,
    /// Part du temps total gagnée, de 0 à 1.
    pub gain: f64,
    /// Combats jouables en plus : le joueur n'a pas assez d'équipes sans lui.
    pub opened: usize,
    /// Le personnage est dans au moins une des équipes retenues.
    pub used: bool,
}

/// Résultat d'un candidat ; sans gain : la simulation ne sait pas le jouer.
#[derive(Debug, Clone, Serialize)]
pub struct Found {
    pub character: u32,
    pub cone: Option<u32>,
    pub gain: Option<Gain>,
}

/// Résultats du joueur sans renfort, réutilisés pour chaque candidat.
pub struct Baseline {
    plans: Vec<NodePlan>,
    distinct: usize,
    /// Chaque combat, avec chacun de ses effets au choix.
    fights: Vec<Vec<(Option<u32>, Fight)>>,
}

fn picked(p: &NodePlan) -> Option<&super::advice::TeamResult> {
    p.pick.map(|i| &p.ranked[i])
}

impl Context<'_> {
    pub fn baseline(&self, nodes: &[Node], roster: &[Build], played: &[Vec<u32>], distinct: usize) -> Baseline {
        let mut plans = self.rank(nodes, roster, &self.candidates(roster, played));
        settle(&mut plans, distinct);
        let fights = nodes
            .iter()
            .map(|n| {
                let options = if n.choices.is_empty() { vec![None] } else { n.choices.iter().copied().map(Some).collect() };
                options.into_iter().map(|c| (c, self.rotations.fight(n, c, self.data.library))).collect()
            })
            .collect();
        Baseline { plans, distinct, fights }
    }

    /// Build prêté au joueur : le sien s'il a déjà le personnage, sinon celui du kit.
    pub fn recruit(&self, roster: &[Build], r: Recruit) -> Option<Build> {
        let cone = r.cone.map(|id| ConeRef { id, level: 80, promotion: 6, rank: 1 });
        if let Some(own) = roster.iter().find(|b| b.character == r.character) {
            let mut b = own.clone();
            if cone.is_some() {
                b.cone = cone;
                // Les stats lues en jeu valaient pour l'ancien cône.
                b.shown = None;
            }
            return Some(b);
        }
        model(self.data, self.kits.character(r.character)?, Tier::Recommended, r.cone, 3.0)
    }

    /// Gains de plusieurs personnages, un par cœur. `each` reçoit chaque résultat
    /// dès qu'il est prêt, dans le désordre.
    pub fn gains(
        &self,
        base: &Baseline,
        roster: &[Build],
        played: &[Vec<u32>],
        list: &[Recruit],
        each: impl Fn(&Found) + Sync,
    ) -> Vec<Found> {
        parallel(list, |&r| {
            let f = Found { character: r.character, cone: r.cone, gain: self.gain(base, roster, played, r) };
            each(&f);
            f
        })
    }

    /// Gain d'un personnage sur les combats d'un mode. `None` s'il n'est pas simulé.
    pub fn gain(&self, base: &Baseline, roster: &[Build], played: &[Vec<u32>], r: Recruit) -> Option<Gain> {
        let lent = self.recruit(roster, r)?;
        self.team(std::slice::from_ref(&lent)).filter(|t| t[0].covered)?;
        let mut with: Vec<Build> = roster.iter().filter(|b| b.character != r.character).cloned().collect();
        with.push(lent);
        // Les équipes sans lui sont déjà jouées : seules les nouvelles comptent.
        let teams: Vec<Vec<u32>> =
            self.candidates(&with, played).into_iter().filter(|t| t.contains(&r.character)).collect();
        let bar: Vec<f64> = base.plans.iter().map(|p| picked(p).map_or(f64::INFINITY, |t| t.clear)).collect();
        let mut plans = self.scout(&base.fights, &bar, &with, &teams);
        for (p, b) in plans.iter_mut().zip(&base.plans) {
            // Un personnage déjà possédé garde aussi ses anciens résultats, s'ils sont meilleurs.
            p.ranked.extend(b.ranked.iter().cloned());
            p.ranked.sort_by(|a, b| a.clear.total_cmp(&b.clear));
        }
        settle(&mut plans, base.distinct);

        let nodes: Vec<NodeGain> = plans
            .iter()
            .zip(&base.plans)
            .map(|(p, b)| NodeGain {
                before: picked(b).map(|t| t.clear),
                after: picked(p).map(|t| t.clear),
                team: picked(p).map(|t| t.team.clone()).unwrap_or_default(),
            })
            .collect();
        // Autant de combats joués : on compare les totaux, même si les équipes ont
        // changé de combat. Sinon, seulement les combats joués des deux côtés.
        let count = |f: fn(&NodeGain) -> Option<f64>| nodes.iter().filter_map(f).count();
        let opened = count(|n| n.after).saturating_sub(count(|n| n.before));
        let sum = |f: fn(&NodeGain) -> Option<f64>| {
            nodes.iter().filter(|n| opened == 0 || n.before.is_some() && n.after.is_some()).filter_map(f).sum::<f64>()
        };
        let (before, after) = (sum(|n| n.before), sum(|n| n.after));
        Some(Gain {
            character: r.character,
            cone: r.cone,
            gain: if before > 0.0 { (1.0 - after / before).max(0.0) } else { 0.0 },
            opened,
            used: nodes.iter().any(|n| n.team.contains(&r.character)),
            nodes,
        })
    }
}
