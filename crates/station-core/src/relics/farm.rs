//! Où dépenser son énergie : on ouvre des milliers de reliques tirées au
//! hasard dans chaque lieu et on compte celles qui feraient progresser un
//! personnage.

use serde::Serialize;

use super::dist::{self, FOUR_LINES, LINE_WEIGHTS, QUALITY};
use super::value::{sub_index, Profile, Rel};
use crate::catalogue::{Catalogue, Slot};
use crate::combat::builds::{main_choices, SLOTS};
use crate::kits::Farm;

/// Reliques 5★ obtenues en moyenne pour 40 d'énergie, au niveau d'équilibre le
/// plus haut.
pub const PER_RUN: f64 = 2.1;
/// Énergie rendue par jour, en nombre de défis à 40.
pub const RUNS_PER_DAY: f64 = 6.0;
/// Reliques ouvertes par lieu et par emplacement.
const SAMPLES: usize = 6000;
/// Gain à partir duquel une relique compte comme une vraie amélioration.
pub const REAL: f64 = 0.75;

/// Probabilité d'une stat principale. Relevés communautaires repris par
/// Fribbels hsr-optimizer, le jeu ne les publie pas.
fn main_chance(slot: Slot, property: &str) -> f64 {
    let base = matches!(property, "HPAddedRatio" | "AttackAddedRatio" | "DefenceAddedRatio");
    match slot {
        Slot::Head | Slot::Hands => 1.0,
        Slot::Body => if base { 0.2 } else { 0.1 },
        Slot::Feet => if base { 0.3 } else { 0.1 },
        Slot::Sphere => if base { 0.12 } else { 0.64 / 7.0 },
        Slot::Rope => match property {
            _ if base => 0.8 / 3.0,
            "BreakDamageAddedRatioBase" => 0.15,
            _ => 0.05,
        },
    }
}

/// Générateur pseudo-aléatoire (SplitMix64) : même départ, même résultat.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn pick(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n - 1)
    }
}

/// Sous-stats d'une relique 5★ neuve montée à +15, en jets.
fn open(rng: &mut Rng, main: Option<usize>) -> [f64; 12] {
    let mut jets = [0.0; 12];
    let mut lines = [0usize; 4];
    let mut left = LINE_WEIGHTS.iter().sum::<f64>() - main.map_or(0.0, |m| LINE_WEIGHTS[m]);
    let mut used = main.map_or(0u16, |m| 1 << m);
    for l in &mut lines {
        let mut x = rng.next() * left;
        let mut last = 0;
        for i in (0..12).filter(|i| used & (1 << i) == 0) {
            last = i;
            x -= LINE_WEIGHTS[i];
            if x < 0.0 {
                break;
            }
        }
        *l = last;
        used |= 1 << last;
        left -= LINE_WEIGHTS[last];
        jets[last] += QUALITY[rng.pick(3)];
    }
    let ups = if rng.next() < FOUR_LINES { 5 } else { 4 };
    for _ in 0..ups {
        jets[lines[rng.pick(4)]] += QUALITY[rng.pick(3)];
    }
    jets
}

/// Ce qu'un personnage cherche à réunir, et ce qu'il porte.
pub struct Aim<'a> {
    pub who: &'a Profile,
    pub worn: [Option<&'a Rel>; 6],
    /// Ensembles de caverne visés : un seul, ou deux moitiés.
    pub sets: Vec<u32>,
    sets_value: f64,
    pub ornament: Option<u32>,
    ornament_value: f64,
}

impl<'a> Aim<'a> {
    pub fn new(who: &'a Profile, worn: [Option<&'a Rel>; 6]) -> Self {
        let count = |id: u32| worn[..4].iter().flatten().filter(|r| r.set == id).count();
        // L'ensemble le plus avancé, à moins qu'un bien meilleur soit au même point.
        let progress = |s: &[u32]| match s {
            [one] => count(*one),
            many => {
                let mut n: Vec<usize> = many.iter().map(|x| count(*x).min(2)).collect();
                n.sort_unstable_by(|a, b| b.cmp(a));
                n.iter().take(2).sum()
            }
        };
        let (sets, sets_value) = who
            .sets
            .iter()
            .max_by(|a, b| {
                let v = |s: &(Vec<u32>, f64)| s.1 * (0.5 + progress(&s.0) as f64 / 4.0);
                // À égalité, le premier du kit.
                v(a).total_cmp(&v(b)).then(std::cmp::Ordering::Greater)
            })
            .cloned()
            .unwrap_or_default();
        let sets = if sets.len() > 2 {
            // « Deux moitiés au choix » : les deux plus avancées.
            let mut s = sets;
            s.sort_by_key(|x| std::cmp::Reverse(count(*x)));
            s.truncate(2);
            s
        } else {
            sets
        };
        let pieces = |id: u32| worn[4..].iter().flatten().filter(|r| r.set == id).count();
        let ornament = who.ornaments.iter().max_by(|a, b| {
            let v = |o: &(u32, f64)| o.1 * (0.5 + pieces(o.0) as f64 / 2.0);
            v(a).total_cmp(&v(b)).then(std::cmp::Ordering::Greater)
        });
        Self {
            who,
            worn,
            sets,
            sets_value,
            ornament: ornament.map(|o| o.0),
            ornament_value: ornament.map_or(0.0, |o| o.1),
        }
    }

    /// Part d'effet d'ensemble apportée par une pièce.
    pub fn credit(&self, slot: usize, set: u32) -> f64 {
        if slot >= 4 {
            return if self.ornament == Some(set) { self.ornament_value / 2.0 } else { 0.0 };
        }
        if !self.sets.contains(&set) {
            return 0.0;
        }
        // Deux moitiés : une troisième pièce du même ensemble n'apporte rien.
        if self.sets.len() == 2 {
            let others = (0..4).filter(|s| *s != slot).filter_map(|s| self.worn[s]).filter(|r| r.set == set).count();
            if others >= 2 {
                return 0.0;
            }
        }
        self.sets_value / 4.0
    }

    /// Valeur, effet d'ensemble compris, de ce qui est porté à cet emplacement.
    pub fn have(&self, slot: usize) -> f64 {
        self.worn[slot].map_or(0.0, |r| self.who.alone(r) + self.credit(slot, r.set))
    }
}

/// Personnage servi par un lieu.
#[derive(Debug, Clone, Serialize)]
pub struct Served {
    pub id: u32,
    /// Part du gain total du lieu.
    pub share: f64,
    /// Jours moyens avant une vraie amélioration pour lui.
    pub days: f64,
    /// Emplacement qui a le plus à gagner.
    pub slot: Slot,
}

#[derive(Debug, Clone, Serialize)]
pub struct Place {
    pub id: u32,
    pub planar: bool,
    pub sets: [u32; 2],
    pub name: String,
    pub name_en: String,
    /// Intérêt comparé au meilleur lieu, sur 100.
    pub worth: f64,
    /// Probabilité qu'un défi (40 d'énergie) donne une vraie amélioration.
    pub chance: f64,
    /// Jours moyens avant la première, en y mettant toute son énergie.
    pub days: f64,
    pub who: Vec<Served>,
}

/// Classe les lieux, du plus rentable au moins rentable.
pub fn places(cat: &Catalogue, farms: &[Farm], aims: &[Aim]) -> Vec<Place> {
    let mut out: Vec<Place> = farms.iter().map(|f| place(cat, f, aims)).collect();
    let top = out.iter().map(|p| p.worth).fold(0.0, f64::max);
    if top > 0.0 {
        for p in &mut out {
            p.worth = 100.0 * p.worth / top;
        }
    }
    out.sort_by(|a, b| b.worth.total_cmp(&a.worth).then(a.id.cmp(&b.id)));
    out
}

fn place(cat: &Catalogue, f: &Farm, aims: &[Aim]) -> Place {
    let slots: &[usize] = if f.planar { &[4, 5] } else { &[0, 1, 2, 3] };
    let mut rng = Rng(f.id as u64);
    // Par personnage : gain cumulé, vraies améliorations, gain par emplacement.
    let mut got: Vec<(f64, f64, [f64; 6])> = vec![(0.0, 0.0, [0.0; 6]); aims.len()];
    let (mut worth, mut real) = (0.0, 0.0);
    for set in f.sets {
        for &slot in slots {
            let mains = main_choices(cat, SLOTS[slot]);
            let chances: Vec<f64> = mains.iter().map(|m| main_chance(SLOTS[slot], m)).collect();
            let sum: f64 = chances.iter().sum();
            for (m, chance) in mains.iter().zip(&chances) {
                // Personnages que cette pièce peut intéresser, avec la barre à dépasser.
                let keen: Vec<(usize, f64)> = aims
                    .iter()
                    .enumerate()
                    .filter_map(|(i, a)| {
                        let credit = a.credit(slot, set);
                        let base = if slot < 2 { 2.0 } else { super::value::MAIN * a.who.main_share(slot, m) };
                        let bar = a.have(slot) - credit - base;
                        // Une relique 5★ ne dépasse jamais 9 jets à 1,25.
                        (credit > 0.0 && a.who.weight > 0.05 && bar < 11.25).then_some((i, bar))
                    })
                    .collect();
                if keen.is_empty() {
                    continue;
                }
                let n = ((SAMPLES as f64 * chance / sum) as usize).max(400);
                let p = 0.5 / slots.len() as f64 * chance / sum / n as f64;
                let main = sub_index(m);
                for _ in 0..n {
                    let jets = open(&mut rng, main);
                    // Une relique ne sert qu'à un personnage : celui qui y gagne le plus.
                    let best = keen
                        .iter()
                        .map(|(i, bar)| (*i, aims[*i].who.useful(&jets) - bar))
                        .max_by(|a, b| (a.1 * aims[a.0].who.weight).total_cmp(&(b.1 * aims[b.0].who.weight)));
                    let Some((i, gain)) = best.filter(|b| b.1 > 0.0) else { continue };
                    let weighed = gain * aims[i].who.weight * p;
                    worth += weighed;
                    got[i].0 += weighed;
                    got[i].2[slot] += weighed;
                    if gain >= REAL {
                        real += p;
                        got[i].1 += p;
                    }
                }
            }
        }
    }
    let days = |p: f64| if p > 0.0 { 1.0 / (p * PER_RUN * RUNS_PER_DAY) } else { f64::MAX };
    let mut who: Vec<Served> = got
        .iter()
        .enumerate()
        .filter(|(_, g)| worth > 0.0 && g.0 / worth >= 0.03 && g.1 > 0.0)
        .map(|(i, g)| Served {
            id: aims[i].who.id,
            share: g.0 / worth,
            days: days(g.1),
            slot: SLOTS[(0..6).max_by(|a, b| g.2[*a].total_cmp(&g.2[*b])).unwrap_or(0)],
        })
        .collect();
    who.sort_by(|a, b| b.share.total_cmp(&a.share));
    who.truncate(6);
    Place {
        id: f.id,
        planar: f.planar,
        sets: f.sets,
        name: f.name.clone(),
        name_en: f.name_en.clone(),
        worth,
        chance: 1.0 - (1.0 - real).powf(PER_RUN),
        days: days(real).min(999.0),
        who,
    }
}

/// Relique à fabriquer avec la résine auto-modelante, qui laisse choisir
/// l'ensemble, l'emplacement et la stat principale.
#[derive(Debug, Clone, Serialize)]
pub struct Craft {
    pub id: u32,
    pub set: u32,
    pub slot: Slot,
    pub main: String,
    /// Probabilité que la relique fabriquée soit une vraie amélioration.
    pub chance: f64,
    /// Jours de caverne qu'il faudrait en moyenne pour la même chose.
    pub days: f64,
}

/// Meilleure fabrication pour chaque personnage, les plus utiles d'abord.
pub fn crafts(aims: &[Aim], keep: usize) -> Vec<Craft> {
    let mut all: Vec<(f64, Craft)> = Vec::new();
    for a in aims.iter().filter(|a| a.who.weight >= 0.5) {
        let mut best: Option<(f64, Craft)> = None;
        for slot in 0..6 {
            let sets: Vec<u32> = if slot >= 4 { a.ornament.into_iter().collect() } else { a.sets.clone() };
            for set in sets {
                for main in a.who.advised(slot) {
                    let base = if slot < 2 { 2.0 } else { super::value::MAIN * a.who.main_share(slot, main) };
                    let bar = a.have(slot) - a.credit(slot, set) - base;
                    let d = dist::fresh(&a.who.weights, sub_index(main));
                    let gain = d.excess(bar);
                    // Ce que la caverne met longtemps à donner vaut plus que ce
                    // qu'elle donne vite.
                    let drop = 0.5 * if slot >= 4 { 0.5 } else { 0.25 } * main_chance(SLOTS[slot], main);
                    let chance = d.above(bar + REAL);
                    let score = gain * a.who.weight * drop.powf(-0.35);
                    if chance > 0.05 && best.as_ref().is_none_or(|b| score > b.0) {
                        best = Some((score, Craft {
                            id: a.who.id,
                            set,
                            slot: SLOTS[slot],
                            main: main.to_string(),
                            chance,
                            days: 1.0 / (chance * drop * PER_RUN * RUNS_PER_DAY),
                        }));
                    }
                }
            }
        }
        all.extend(best);
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.into_iter().take(keep).map(|c| c.1).collect()
}
