//! Chances d'obtenir un 5 étoiles, et réussite d'un plan de tirages.
//!
//! Modèle : 0,6 % par saut (0,8 % pour un cône), puis une hausse régulière à
//! l'approche de la garantie. Le début de cette hausse n'est pas publié ; les
//! valeurs relevées par les joueurs redonnent bien les taux moyens affichés en
//! jeu (1,600 % et 1,870 %).
//!
//! Chance que le 5 étoiles soit l'objet vedette : le jeu affiche 1,113 % pour un
//! personnage vedette et 1,534 % pour un cône vedette, garantie comprise. Avec
//! les taux ci-dessus, cela fait 56,25 % et 78,125 %, un peu plus que les 50 %
//! et 75 % habituellement cités.

use serde::{Deserialize, Serialize};

use crate::gacha::Pool;

struct Rates {
    base: f64,
    /// Dernier saut au taux de base.
    flat: u32,
    step: f64,
}

fn rates(pool: Pool) -> Rates {
    if pool.is_light_cone() {
        Rates { base: 0.008, flat: 65, step: 0.07 }
    } else {
        Rates { base: 0.006, flat: 73, step: 0.06 }
    }
}

/// Part des 5 étoiles qui sont l'objet vedette, hors garantie.
pub fn featured_rate(pool: Pool) -> f64 {
    match pool {
        p if p.is_light_cone() => 0.78125,
        p if p.has_guarantee() => 0.5625,
        _ => 1.0,
    }
}

/// Chance d'un 5 étoiles au saut suivant, après `pity` sauts sans en avoir.
pub fn rate(pool: Pool, pity: u32) -> f64 {
    let n = pity + 1;
    if n >= pool.hard_pity() {
        return 1.0;
    }
    let r = rates(pool);
    (r.base + n.saturating_sub(r.flat) as f64 * r.step).min(1.0)
}

/// Probabilité d'obtenir le prochain 5 étoiles en exactement `n` sauts (case `n`).
pub fn next_five(pool: Pool, pity: u32) -> Vec<f64> {
    let mut out = vec![0.0];
    let mut alive = 1.0;
    for p in pity.min(pool.hard_pity() - 1)..pool.hard_pity() {
        let r = rate(pool, p);
        out.push(alive * r);
        alive *= 1.0 - r;
    }
    out
}

fn convolve(a: &[f64], b: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0; a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate().filter(|(_, x)| **x > 0.0) {
        for (j, y) in b.iter().enumerate() {
            out[i + j] += x * y;
        }
    }
    out
}

/// Situation d'un compteur.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Start {
    pub pity: u32,
    pub guaranteed: bool,
}

/// Probabilité d'obtenir `copies` objets vedettes en exactement `n` sauts (case `n`).
pub fn cost(pool: Pool, start: Start, copies: u32) -> Vec<f64> {
    let win = featured_rate(pool);
    let fresh = next_five(pool, 0);
    let one = |first: &[f64], sure: bool| {
        if sure || win >= 1.0 {
            return first.to_vec();
        }
        let mut out: Vec<f64> = convolve(first, &fresh).iter().map(|x| x * (1.0 - win)).collect();
        for (o, x) in out.iter_mut().zip(first) {
            *o += x * win;
        }
        out
    };
    let mut out = vec![1.0];
    for i in 0..copies {
        let next = if i == 0 { one(&next_five(pool, start.pity), start.guaranteed) } else { one(&fresh, false) };
        out = convolve(&out, &next);
    }
    out
}

/// Nombre de sauts qui suffit dans une part donnée des cas.
pub fn quantile(pmf: &[f64], share: f64) -> u32 {
    let mut sum = 0.0;
    for (n, p) in pmf.iter().enumerate() {
        sum += p;
        if sum >= share - 1e-9 {
            return n as u32;
        }
    }
    pmf.len() as u32 - 1
}

/// Part des joueurs qui auraient dépensé plus de sauts pour autant de 5 étoiles.
/// À égalité, on compte la moitié.
pub fn luck(pool: Pool, fives: usize, spent: u32) -> Option<f64> {
    if fives == 0 || pool == Pool::Departure || pool == Pool::Other {
        return None;
    }
    let one = next_five(pool, 0);
    if fives > 25 {
        // Au-delà, la loi normale donne la même chose bien plus vite.
        let mean: f64 = one.iter().enumerate().map(|(n, p)| n as f64 * p).sum();
        let var: f64 = one.iter().enumerate().map(|(n, p)| (n as f64 - mean).powi(2) * p).sum();
        let z = (spent as f64 - mean * fives as f64) / (var * fives as f64).sqrt();
        return Some(1.0 / (1.0 + (1.5976 * z + 0.07056 * z.powi(3)).exp()));
    }
    let mut all = vec![1.0];
    for _ in 0..fives {
        all = convolve(&all, &one);
    }
    let at = spent as usize;
    let more: f64 = all.iter().skip(at + 1).sum();
    Some((more + all.get(at).copied().unwrap_or(0.0) / 2.0).clamp(0.0, 1.0))
}

// ---------------------------------------------------------------------------
// Plan de tirages
// ---------------------------------------------------------------------------

/// Objectif d'un plan, dans l'ordre où le joueur compte tirer.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Goal {
    pub pool: Pool,
    pub copies: u32,
    /// Sauts disponibles en tout d'ici la fin de la bannière, dépenses des
    /// objectifs précédents non déduites.
    pub budget: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GoalOdds {
    /// Chance de l'obtenir en suivant le plan.
    pub chance: f64,
    /// Chance en ne visant que lui.
    pub alone: f64,
    /// Sauts qui suffisent une fois sur deux, neuf fois sur dix, et toujours.
    pub half: u32,
    pub most: u32,
    pub worst: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlanOdds {
    pub goals: Vec<GoalOdds>,
    /// Chance de tout obtenir.
    pub all: f64,
    /// Sauts restants à la fin, en médiane.
    pub left: u32,
}

/// Compteurs de départ, par bannière.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Counters {
    pub character: Start,
    pub light_cone: Start,
    pub collab_character: Start,
    pub collab_light_cone: Start,
}

impl Counters {
    fn get(&mut self, pool: Pool) -> &mut Start {
        match pool {
            Pool::LightCone => &mut self.light_cone,
            Pool::CollabCharacter => &mut self.collab_character,
            Pool::CollabLightCone => &mut self.collab_light_cone,
            _ => &mut self.character,
        }
    }
}

/// Parties jouées pour estimer un plan : précision d'environ 0,2 point.
const RUNS: u32 = 60_000;

/// Tirage au sort reproductible (splitmix64) : même plan, mêmes chiffres.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Chances de survie `alive[n]` : aucun 5 étoiles après `n` sauts depuis zéro.
fn survival(pool: Pool) -> Vec<f64> {
    let mut v = vec![1.0];
    for p in 0..pool.hard_pity() {
        v.push(v[p as usize] * (1.0 - rate(pool, p)));
    }
    v
}

/// Joue le plan un grand nombre de fois : objectifs dans l'ordre, chacun jusqu'à
/// réussite ou jusqu'à épuisement de son budget. Compteurs et garanties passent
/// d'un objectif au suivant, comme en jeu.
pub fn plan(start: Counters, goals: &[Goal]) -> PlanOdds {
    let curves: Vec<Vec<f64>> = goals.iter().map(|g| survival(g.pool)).collect();
    let mut dice = Dice(0x5741_5250);
    let mut won = vec![0u32; goals.len()];
    let mut all = 0u32;
    let mut lefts = Vec::with_capacity(RUNS as usize);
    let last = goals.iter().map(|g| g.budget).max().unwrap_or(0);
    for _ in 0..RUNS {
        let mut at = start;
        let mut spent = 0u32;
        let mut wins = 0;
        for (i, g) in goals.iter().enumerate() {
            let c = at.get(g.pool);
            let mut need = g.copies;
            while need > 0 {
                // Position du prochain 5 étoiles, sachant la pitié actuelle.
                let alive = &curves[i];
                let pity = c.pity.min(g.pool.hard_pity() - 1);
                let x = dice.roll() * alive[pity as usize];
                let hit = alive.partition_point(|a| *a > x) as u32;
                let pulls = hit.clamp(pity + 1, g.pool.hard_pity()) - pity;
                let room = g.budget.saturating_sub(spent);
                if pulls > room {
                    c.pity = pity + room;
                    spent += room;
                    break;
                }
                spent += pulls;
                c.pity = 0;
                if c.guaranteed || dice.roll() < featured_rate(g.pool) {
                    c.guaranteed = false;
                    need -= 1;
                } else {
                    c.guaranteed = true;
                }
            }
            if need == 0 {
                won[i] += 1;
                wins += 1;
            }
        }
        all += u32::from(wins == goals.len());
        lefts.push(last.saturating_sub(spent));
    }
    lefts.sort_unstable();
    let mut first = start;
    PlanOdds {
        goals: goals
            .iter()
            .zip(won)
            .map(|(g, w)| {
                let pmf = cost(g.pool, *first.get(g.pool), g.copies);
                GoalOdds {
                    chance: w as f64 / RUNS as f64,
                    alone: pmf.iter().take(g.budget as usize + 1).sum::<f64>().min(1.0),
                    half: quantile(&pmf, 0.5),
                    most: quantile(&pmf, 0.9),
                    worst: pmf.iter().rposition(|p| *p > 0.0).unwrap_or(0) as u32,
                }
            })
            .collect(),
        all: all as f64 / RUNS as f64,
        left: lefts[lefts.len() / 2],
    }
}
