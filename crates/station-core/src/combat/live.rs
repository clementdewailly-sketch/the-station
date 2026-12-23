//! Combat complet : l'équipe contre les vrais comportements des ennemis, avec
//! de vrais tirages. Cherche d'abord la meilleure façon de jouer, puis rejoue
//! le combat un grand nombre de fois.

use super::advice::parallel;
use super::engine::{Outcome, Sim};
use super::lang::Library;
use super::setup::{Fight, Fighter, Style};
use super::team::carries;

/// Combats joués pour départager les façons de jouer, à chaque étape : on
/// garde la meilleure moitié et on double le nombre de combats.
const HEATS: [u64; 3] = [4, 12, 32];

pub struct Duel<'a> {
    pub fight: &'a Fight,
    pub lib: &'a Library,
    pub team: &'a [Fighter],
}

/// Issue d'un combat, réduite à ce qui sert aux statistiques.
#[derive(Debug, Clone)]
pub struct Bout {
    pub seed: u64,
    pub won: bool,
    pub time: f64,
    /// Part des PV ennemis retirés.
    pub done: f64,
    /// Alliés tombés.
    pub fallen: Vec<bool>,
}

impl Bout {
    fn new(seed: u64, o: &Outcome) -> Self {
        Self {
            seed,
            won: o.cleared,
            time: o.time,
            done: (o.useful / o.total_hp.max(1.0)).min(1.0),
            fallen: o.allies.iter().map(|a| a.lowest_hp <= 0.0).collect(),
        }
    }

    /// Plus c'est bas, mieux c'est : une victoire rapide, sinon le plus de dégâts.
    fn cost(&self, limit: f64) -> f64 {
        if self.won {
            self.time
        } else {
            limit * (3.0 - self.done)
        }
    }
}

impl<'a> Duel<'a> {
    pub fn run(&self, style: Style, seed: u64, film: bool) -> Outcome {
        Sim::new(self.fight, self.team, &self.lib.names, style, film).with_dice(seed).run()
    }

    pub fn many(&self, style: Style, seeds: std::ops::RangeInclusive<u64>) -> Vec<Bout> {
        let seeds: Vec<u64> = seeds.collect();
        parallel(&seeds, |&s| Bout::new(s, &self.run(style, s, false)))
    }

    /// Meilleure façon de jouer ce combat, à tirages égaux.
    pub fn style(&self) -> Style {
        let mut left: Vec<Style> = Vec::new();
        for carry in carries(self.team) {
            for reserve in [0.0, 1.0, 2.0] {
                for hold in [false, true] {
                    for finish in [false, true] {
                        left.push(Style { carry, reserve, hold, finish, ..Style::default() });
                    }
                }
            }
        }
        for n in HEATS {
            let jobs: Vec<(usize, u64)> = (0..left.len()).flat_map(|i| (1..=n).map(move |s| (i, s))).collect();
            let costs = parallel(&jobs, |&(i, s)| (i, Bout::new(s, &self.run(left[i], s, false)).cost(self.fight.limit)));
            let mut sum = vec![0.0; left.len()];
            costs.iter().for_each(|(i, c)| sum[*i] += c);
            let mut order: Vec<usize> = (0..left.len()).collect();
            order.sort_by(|a, b| sum[*a].total_cmp(&sum[*b]));
            let keep = (left.len() / 4).max(1);
            left = order[..keep].iter().map(|&i| left[i]).collect();
        }
        left[0]
    }
}
