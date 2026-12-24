//! Ce que vaut une relique pour un personnage.
//!
//! Tout est compté en « jets utiles » : un jet de sous-stat au palier le plus
//! bas, sur une stat essentielle, vaut 1. Les stats principales et les effets
//! d'ensemble sont ramenés à la même unité, ce qui permet de comparer une bonne
//! relique isolée et une moins bonne qui complète un ensemble.

use std::collections::{HashMap, HashSet};

use super::dist;
use super::SUBS;
use crate::catalogue::{Catalogue, Slot};
use crate::combat::lang::{Expr, Gate, Kind, Library, Sel, Stat, Who};
use crate::combat::setup::{statics, Build, Data};
use crate::kits::{CharacterKits, Kit, Target, Tier};

/// Une stat principale 5★ à +15 vaut 12,5 jets au plus bas palier de la même
/// stat (43,2 % d'ATQ contre 3,456 %) : c'est vrai de presque toutes.
pub const MAIN: f64 = 12.5;
/// Part gardée par une stat principale utile mais non conseillée.
const MAIN_OFF: f64 = 0.5;
/// Tête et mains : stat principale imposée, seule la rareté joue.
const MAIN_FIXED: f64 = 2.0;
/// Ce que pèse un ensemble complet du kit, le premier de la liste ; chaque
/// place perdue dans la liste coûte [`RANK`]. Repères choisis pour l'app.
pub const SET4: f64 = 10.0;
pub const SET2: f64 = 5.0;
const RANK: f64 = 0.07;
const FLOOR: f64 = 0.55;
/// Première moitié d'un ensemble du kit (deux pièces).
const HALF: f64 = 3.0;

/// Relique ramenée à ce que le calcul utilise.
#[derive(Debug, Clone)]
pub struct Rel {
    pub set: u32,
    /// Emplacement, de 0 (tête) à 5 (corde).
    pub slot: usize,
    pub rarity: u8,
    pub level: u32,
    pub max_level: u32,
    pub main: String,
    /// Valeur de la stat principale au niveau maximal, face à une 5★ à +15.
    pub main_ratio: f64,
    /// Sous-stats visibles.
    pub lines: Vec<usize>,
    /// Jets actuels par sous-stat.
    pub now: [f64; 12],
    /// Jets attendus en moyenne au niveau maximal.
    pub full: [f64; 12],
    /// Améliorations restantes.
    pub left: u32,
    /// Taille d'un jet face à une 5★.
    pub scale: f64,
}

/// Valeur moyenne d'un jet 5★ par sous-stat, dans l'ordre de [`SUBS`].
pub fn roll_values(cat: &Catalogue) -> [f64; 12] {
    SUBS.map(|p| crate::combat::builds::roll(cat, p))
}

pub fn sub_index(property: &str) -> Option<usize> {
    SUBS.iter().position(|p| *p == property)
}

impl Rel {
    /// `subs` : (propriété, valeur). `rolls` vient de [`roll_values`].
    #[allow(clippy::too_many_arguments)]
    pub fn new(cat: &Catalogue, rolls: &[f64; 12], set: u32, slot: Slot, rarity: u8, level: u32, main: &str, subs: &[(String, f64)]) -> Self {
        let max_level = rarity as u32 * 3;
        let scale = [0.0, 0.0, 0.4, 0.6, 0.8, 1.0][rarity.min(5) as usize];
        let value = |r: u8, l: u32| crate::combat::builds::main_value(cat, slot, r, l, main);
        let main_ratio = match (value(rarity, max_level), value(5, 15)) {
            (Some(a), Some(b)) if b > 0.0 => a / b,
            _ => scale,
        };
        let mut now = [0.0; 12];
        let mut lines = Vec::with_capacity(4);
        for (p, v) in subs {
            let Some(i) = sub_index(p) else { continue };
            now[i] += v / rolls[i] * dist::QUALITY[1];
            lines.push(i);
        }
        let left = max_level.saturating_sub(level).div_ceil(3);
        // Moyenne : les lignes manquantes apparaissent d'abord, puis chaque
        // amélioration tombe sur une des quatre.
        let mut full = now;
        let main_i = sub_index(main);
        let hidden = (4u32.saturating_sub(lines.len() as u32)).min(left);
        let ups = (left - hidden) as f64 * dist::QUALITY[1] * scale / 4.0;
        for i in &lines {
            full[*i] += ups;
        }
        if hidden > 0 {
            for (i, p) in dist::next_line(&lines, main_i).into_iter().enumerate() {
                full[i] += p * hidden as f64 * (dist::QUALITY[1] * scale + ups);
            }
        }
        Self { set, slot: slot as usize, rarity, level, max_level, main: main.to_string(), main_ratio, lines, now, full, left, scale }
    }
}

/// Place d'un personnage dans la répartition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rank {
    /// Servi en premier.
    First,
    #[default]
    Normal,
    /// Garde ce qu'il porte.
    Locked,
    /// Ses reliques peuvent toutes partir.
    Donor,
}

/// Une stat visée, avec ce que le personnage a déjà sans reliques.
#[derive(Debug, Clone)]
struct Goal {
    /// Sous-stat concernée.
    sub: usize,
    /// Valeur sans reliques ni ensembles.
    base: f64,
    /// Valeur d'un jet au plus bas palier.
    unit: f64,
    /// Vitesse de base, sur laquelle portent les bonus en pourcentage.
    percent_of: f64,
    /// En dessous, chaque jet manquant coûte `short`, jusqu'à `cap`.
    min: f64,
    short: f64,
    cap: f64,
    /// Au-dessus, chaque jet perd la part `waste` de son intérêt.
    max: f64,
    waste: f64,
    stat: Stat,
    main: &'static str,
}

/// Effets chiffrés des deux premières pièces, utiles aux stats visées.
pub type SetStats = HashMap<u32, Vec<(Stat, f64)>>;

/// Bonus fixes à deux pièces, lus dans la description des combats.
pub fn set_stats(lib: &Library) -> SetStats {
    let mut out = SetStats::new();
    for ((kind, id), s) in &lib.scripts {
        if *kind != Kind::Set {
            continue;
        }
        let fixed = s
            .main
            .passives
            .iter()
            .filter(|p| p.gate == Gate::Pieces(2) && p.cond.is_none() && matches!(p.sel, Sel::One(Who::Me) | Sel::Pair))
            .flat_map(|p| &p.mods)
            .filter_map(|m| match m.value {
                Expr::Num(v) if v > 0.0 => Some((m.stat, v)),
                _ => None,
            })
            .filter(|(s, _)| matches!(s, Stat::SpdP | Stat::Cr | Stat::Ehr | Stat::Be))
            .collect::<Vec<_>>();
        if !fixed.is_empty() {
            out.insert(*id, fixed);
        }
    }
    out
}

/// Ce qu'un personnage attend de ses reliques.
pub struct Profile {
    pub id: u32,
    pub rank: Rank,
    /// Poids dans la répartition.
    pub weight: f64,
    pub weights: [f64; 12],
    /// Stats principales conseillées, de la meilleure à la moins bonne, par emplacement.
    mains: [Vec<String>; 6],
    element: String,
    /// Ensembles de caverne du kit, avec leur valeur.
    pub sets: Vec<(Vec<u32>, f64)>,
    pub ornaments: Vec<(u32, f64)>,
    /// Ensembles cités quelque part dans le kit.
    pub wanted: HashSet<u32>,
    goals: Vec<Goal>,
    set_stats: HashMap<u32, Vec<(Stat, f64)>>,
    /// Une relique sur cent fait mieux : sert de 100 à la note.
    top: [f64; 6],
    /// Valeur d'un équipement complet et très bien monté.
    pub reference: f64,
}

pub fn kit_of(kits: &CharacterKits) -> Option<&Kit> {
    kits.kits.iter().find(|k| k.tier == Tier::Expert).or(kits.kits.last())
}

fn ranked(i: usize, best: f64) -> f64 {
    best * (1.0 - RANK * i as f64).max(FLOOR)
}

impl Profile {
    /// `build` : niveau, cône et traces du personnage, sans ses reliques.
    pub fn new(d: &Data, kits: &CharacterKits, build: &Build, bonus: &SetStats, rolls: &[f64; 12]) -> Option<Self> {
        let kit = kit_of(kits)?;
        let element = d.catalogue.character(kits.id)?.element.clone();
        let weights = SUBS.map(|p| kit.weights.get(p).copied().unwrap_or(0.0).clamp(0.0, 1.0));
        let slots = crate::combat::builds::SLOTS;
        let mains = slots.map(|s| kit.mains.of(s).to_vec());
        let sets: Vec<_> = kit.sets.iter().enumerate().map(|(i, s)| (s.clone(), ranked(i, SET4))).collect();
        let ornaments: Vec<_> = kit.ornaments.iter().enumerate().map(|(i, s)| (*s, ranked(i, SET2))).collect();
        let wanted: HashSet<u32> = kit.sets.iter().flatten().chain(&kit.ornaments).copied().collect();
        let set_stats = wanted.iter().filter_map(|s| Some((*s, bonus.get(s)?.clone()))).collect();

        let bare = Build { relics: Vec::new(), shown: None, ..build.clone() };
        let st = statics(d, &bare);
        let goals = kit
            .targets
            .iter()
            .filter(|t| !t.combat)
            .filter_map(|t| {
                let st = st.as_ref()?;
                let mut g = goal(t, |s| st.add[s as usize], st.base_spd, rolls)?;
                // Une limite à ne pas dépasser coûte même si la stat n'intéresse pas.
                if t.min.is_some() {
                    g.waste *= weights[g.sub];
                }
                Some(g)
            })
            .collect();

        let mut top = [0.0; 6];
        let mut reference = SET4 + SET2;
        for (i, m) in mains.iter().enumerate() {
            let d = dist::fresh(&weights, m.first().and_then(|m| sub_index(m)).or([Some(0), Some(1)].get(i).copied().flatten()));
            top[i] = d.quantile(0.99).max(0.1);
            // Une relique sur trente : très bon, sans être un coup de chance.
            reference += d.quantile(0.967) + if i < 2 { MAIN_FIXED } else { MAIN };
        }
        Some(Self {
            id: kits.id,
            rank: Rank::Normal,
            weight: 1.0,
            weights,
            mains,
            element,
            sets,
            ornaments,
            wanted,
            goals,
            set_stats,
            top,
            reference,
        })
    }

    /// Intérêt d'une stat principale : 1 pour une stat conseillée.
    pub fn main_share(&self, slot: usize, main: &str) -> f64 {
        if slot < 2 {
            return 1.0;
        }
        if let Some(i) = self.mains[slot].iter().position(|m| m == main) {
            return 1.0 - 0.02 * i as f64;
        }
        if let Some(i) = sub_index(main) {
            return MAIN_OFF * self.weights[i];
        }
        match main {
            // Dégâts de son élément : utiles à tout attaquant.
            m if m.strip_suffix("AddedRatio") == Some(&self.element) && self.deals_damage() => 0.6,
            "SPRatioBase" | "HealRatioBase" => 0.15,
            _ => 0.0,
        }
    }

    fn deals_damage(&self) -> bool {
        self.weights[4] >= 0.75 || self.weights[8] >= 0.75
    }

    /// Stats principales conseillées à un emplacement.
    pub fn advised(&self, slot: usize) -> Vec<&str> {
        match slot {
            0 => vec!["HPDelta"],
            1 => vec!["AttackDelta"],
            _ => self.mains[slot].iter().map(String::as_str).collect(),
        }
    }

    pub fn main_ok(&self, slot: usize, main: &str) -> bool {
        slot < 2 || self.mains[slot].iter().any(|m| m == main)
    }

    pub fn main_value(&self, r: &Rel) -> f64 {
        let full = if r.slot < 2 { MAIN_FIXED } else { MAIN };
        full * r.main_ratio * self.main_share(r.slot, &r.main)
    }

    pub fn useful(&self, jets: &[f64; 12]) -> f64 {
        self.weights.iter().zip(jets).map(|(w, j)| w * j).sum()
    }

    /// Valeur attendue d'une relique une fois montée, hors effet d'ensemble.
    pub fn alone(&self, r: &Rel) -> f64 {
        self.main_value(r) + self.useful(&r.full)
    }

    /// Note sur 100 : 100 pour une relique que seule une sur cent dépasse.
    pub fn note(&self, r: &Rel, useful: f64) -> f64 {
        let share = if r.slot < 2 { 1.0 } else { self.main_share(r.slot, &r.main) };
        (100.0 * share * useful / self.top[r.slot]).clamp(0.0, 100.0)
    }

    /// Valeur des effets d'ensemble pour quatre reliques et deux ornements.
    pub fn sets_value(&self, sets: &[Option<u32>; 6]) -> f64 {
        let count = |id: u32| sets[..4].iter().filter(|s| **s == Some(id)).count();
        let mut best: f64 = 0.0;
        for (s, v) in &self.sets {
            best = best.max(match s.as_slice() {
                [one] => match count(*one) {
                    4 => *v,
                    2 | 3 => HALF * v / SET4,
                    _ => 0.0,
                },
                many => match many.iter().filter(|id| count(**id) >= 2).count() {
                    0 => 0.0,
                    1 => HALF * v / SET4,
                    _ => *v,
                },
            });
        }
        let planar = match (sets[4], sets[5]) {
            (Some(a), Some(b)) if a == b => self.ornaments.iter().find(|o| o.0 == a).map_or(0.0, |o| o.1),
            _ => 0.0,
        };
        best + planar
    }

    /// Correction selon les stats visées : manque de vitesse, critique perdu…
    /// Toujours négative ou nulle.
    pub fn goals_value(&self, worn: &[Option<&Rel>; 6]) -> f64 {
        if self.goals.is_empty() {
            return 0.0;
        }
        let mut bonus: [(Stat, f64); 6] = [(Stat::Atk, 0.0); 6];
        let mut n = 0;
        for i in 0..6 {
            let Some(r) = worn[i] else { continue };
            // Compté une fois, à la deuxième pièce de l'ensemble.
            if worn[..i].iter().flatten().filter(|o| o.set == r.set).count() == 1 {
                for b in self.set_stats.get(&r.set).into_iter().flatten() {
                    if n < bonus.len() {
                        bonus[n] = *b;
                        n += 1;
                    }
                }
            }
        }
        let mut out = 0.0;
        for g in &self.goals {
            let mut have = g.base;
            for r in worn.iter().flatten() {
                have += r.full[g.sub] * g.unit;
                if r.main == g.main {
                    have += MAIN * r.main_ratio * g.unit;
                }
            }
            for (s, v) in &bonus[..n] {
                if *s == g.stat {
                    have += v * g.percent_of;
                }
            }
            if have < g.min {
                out -= ((g.min - have) / g.unit * g.short).min(g.cap);
            } else if have > g.max {
                out -= (have - g.max) / g.unit * g.waste;
            }
        }
        out
    }

    /// Valeur d'un équipement complet.
    pub fn total(&self, worn: &[Option<&Rel>; 6]) -> f64 {
        let alone: f64 = worn.iter().flatten().map(|r| self.alone(r)).sum();
        alone + self.sets_value(&worn.map(|r| r.map(|r| r.set))) + self.goals_value(worn)
    }

    /// Même valeur sur 100.
    pub fn score(&self, total: f64) -> f64 {
        (100.0 * total / self.reference).clamp(0.0, 100.0)
    }
}

fn goal(t: &Target, add: impl Fn(Stat) -> f64, base_spd: f64, rolls: &[f64; 12]) -> Option<Goal> {
    let sub = sub_index(&t.property)?;
    let unit = rolls[sub] / dist::QUALITY[1];
    let top = t.also.iter().copied().chain(t.min).chain(t.max).fold(0.0, f64::max);
    let g = |stat, base, short, cap, max: f64, waste, main, percent_of| Goal {
        sub,
        base,
        unit,
        percent_of,
        min: t.min.unwrap_or(0.0),
        short,
        cap,
        max,
        waste,
        stat,
        main,
    };
    Some(match t.property.as_str() {
        "SpeedDelta" => {
            let base = base_spd * (1.0 + add(Stat::SpdP)) + add(Stat::Spd);
            // « Moins de 95 » : aller plus vite fait perdre un effet.
            let (waste, max) = if t.min.is_none() { (1.0, top) } else { (0.7, top) };
            // Rester à la vitesse de base vaut aussi bien : ne pas pousser à courir après le palier.
            let short = if t.either { 0.0 } else { 0.8 };
            g(Stat::SpdP, base, short, 6.0, max, waste, "SpeedDelta", base_spd)
        }
        // Au-delà du palier visé, le reste vient en général du combat.
        "CriticalChanceBase" => g(Stat::Cr, add(Stat::Cr), 0.0, 0.0, t.max.unwrap_or(1.0).min(1.0), 0.8, "CriticalChanceBase", 1.0),
        "StatusProbabilityBase" => g(Stat::Ehr, add(Stat::Ehr), 0.6, 5.0, top, 0.8, "StatusProbabilityBase", 1.0),
        "BreakDamageAddedRatioBase" => {
            g(Stat::Be, add(Stat::Be), 0.3, 4.0, top, 0.4, "BreakDamageAddedRatioBase", 1.0)
        }
        _ => return None,
    })
}
