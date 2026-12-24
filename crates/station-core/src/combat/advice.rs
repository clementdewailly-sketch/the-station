//! Analyse d'une équipe face à un combat.
//!
//! Aucune règle toute faite : chaque conseil est un essai. On change une chose
//! dans l'équipe (niveau, trace, cône, stat principale, sous-stats, ensemble,
//! relique d'un autre personnage, équipier), on rejoue le combat dans les mêmes
//! conditions et on mesure le temps gagné. Un gain n'est retenu que s'il se
//! retrouve dans presque toutes les variantes du combat.

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use super::builds::{main_choices, main_value, model, roll, spread, SLOTS};
use super::lang::Role;
use super::live::{Bout, Duel};
use super::rotations::{Node, Rotations};
use super::setup::{fighter, Build, ConeRef, Data, Fight, Fighter, RelicRef, Style};
use super::team::{holds, styles, Bench, Played};
use crate::catalogue::Slot;
use crate::kits::{Kits, Tier};

/// Gain en dessous duquel un conseil ne vaut pas la peine d'être donné.
const MIN_GAIN: f64 = 0.015;
/// Équipes départagées par de vrais tirages, pour chaque combat.
const FINALISTS: usize = 12;

/// Équipes essayées à fond sur chaque combat, pour un personnage à obtenir.
const SCOUTED: usize = 10;

/// Au-delà de tant de fois le temps à battre, une équipe est écartée au premier tri.
const HOPELESS: f64 = 1.6;
/// De même après avoir cherché sa façon de jouer.
const CLOSE: f64 = 1.15;
/// Chances de victoire au-delà desquelles il n'y a plus rien à sauver.
const SAFE: f64 = 0.95;
/// Combats joués pour dégrossir, puis pour mesurer une chance de victoire.
const TRY: u64 = 16;
const PROOF: u64 = 96;
/// Hausse des chances de victoire à partir de laquelle un conseil est donné.
const MIN_WINS: f64 = 0.06;
/// Part des variantes qui doivent confirmer le gain.
const AGREE: f64 = 0.75;

// ---------------------------------------------------------------------------
// Résultats
// ---------------------------------------------------------------------------

/// Changement essayé. L'interface compose la phrase à partir de ces champs.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Change {
    Level { from: u32, to: u32 },
    /// Compétence à monter : `skill` vaut basic, skill, ult, talent, elation ou memo.
    Trace { skill: String, from: u32, to: u32 },
    /// Trace majeure à débloquer (1 à 3).
    Major { index: u32, point: u32 },
    ConeLevel { from: u32, to: u32 },
    /// `owner` : personnage qui porte déjà ce cône.
    Cone { from: Option<u32>, to: u32, owner: Option<u32> },
    RelicLevel { slot: String, from: u32, to: u32 },
    MainStat { slot: String, from: String, to: String },
    /// Deux ou quatre pièces d'un autre ensemble.
    Set { to: Vec<u32>, planar: bool },
    /// Relique portée par un autre personnage.
    Relic { slot: String, set_id: u32, owner: u32, main: String },
    /// Jets de sous-stats à viser.
    Rolls { property: String, rolls: u32, amount: f64 },
    /// Vitesse à atteindre pour jouer une fois de plus.
    Speed { from: f64, to: f64 },
    /// Équipier à remplacer.
    Swap { out: u32, r#in: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effort {
    /// Déjà possédé : à faire tout de suite.
    Now,
    /// Matériaux à dépenser : résultat garanti.
    Materials,
    /// Reliques à obtenir : dépend de la chance.
    Farm,
    /// Cône à obtenir.
    Cone,
}

impl Effort {
    /// Diviseur appliqué au gain pour classer les conseils.
    fn cost(self) -> f64 {
        match self {
            Effort::Now => 0.8,
            Effort::Materials => 1.0,
            Effort::Farm => 1.6,
            Effort::Cone => 2.5,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Advice {
    pub character: u32,
    #[serde(flatten)]
    pub change: Change,
    pub effort: Effort,
    /// Valeur d'action après le changement.
    pub clear: f64,
    /// Part du temps gagné.
    pub gain: f64,
    /// Part des variantes qui confirment.
    pub agree: f64,
}

/// Constat tiré du combat.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Finding {
    /// L'élément de l'attaquant principal n'est pas une faiblesse.
    Element { character: u32, resisted: f64 },
    /// L'attaquant manque de points de compétence.
    Starved { character: u32, turns: u32, of: u32 },
    /// Beaucoup de points perdus : la barre était pleine.
    Wasted { points: f64 },
    /// Ni soin ni bouclier dans l'équipe.
    Unprotected,
    /// L'ennemi est souvent ou jamais en faille.
    Broken { share: f64, breaks: u32 },
    /// Garder les ultimes de soutien pour le tour de l'attaquant.
    HoldUltimates { character: u32, gain: f64 },
    /// Laisser les points de compétence à l'attaquant.
    SavePoints { character: u32, points: u32, gain: f64 },
}

#[derive(Debug, Clone, Serialize)]
pub struct AllyReport {
    pub id: u32,
    pub damage: f64,
    /// Part des dégâts de l'équipe.
    pub share: f64,
    /// Normale, compétence, ultime, suivi, continus, faille, additionnels, mémosprite, allégresse, brut.
    pub kinds: [f64; 10],
    pub turns: u32,
    pub ults: u32,
    pub healing: f64,
    pub shielding: f64,
    pub lowest_hp: f64,
    /// Équipement inconnu, remplacé par le kit recommandé.
    pub assumed: bool,
    /// Sous-stats qui rapportent le plus, du meilleur au moins bon : (stat, gain pour 4 jets).
    pub wants: Vec<(String, f64)>,
    pub gaps: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChoiceReport {
    pub id: u32,
    pub clear: f64,
}

/// Conseil pour gagner plus souvent, mesuré avec de vrais tirages.
#[derive(Debug, Clone, Serialize)]
pub struct Rescue {
    pub character: u32,
    #[serde(flatten)]
    pub change: Change,
    pub effort: Effort,
    /// Part de victoires après le changement.
    pub wins: f64,
}

/// Chances de victoire de l'équipe, et ce qui les améliore.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Odds {
    pub wins: f64,
    /// Part des PV ennemis retirés, en moyenne.
    pub done: f64,
    pub rescues: Vec<Rescue>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// Valeur d'action moyenne pour tout vaincre.
    pub clear: f64,
    pub goal: f64,
    pub best: f64,
    pub worst: f64,
    pub carry: u32,
    /// Effet au choix le plus favorable, et résultat avec chacun.
    pub choice: Option<u32>,
    pub choices: Vec<ChoiceReport>,
    pub damage: f64,
    pub hp: f64,
    pub allies: Vec<AllyReport>,
    pub findings: Vec<Finding>,
    pub advices: Vec<Advice>,
    pub odds: Odds,
    /// Temps en appliquant les premiers conseils compatibles.
    pub plan: Option<Plan>,
    /// Combats joués pour cette analyse.
    pub tests: u32,
    pub covered: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    /// Indices des conseils appliqués ensemble.
    pub steps: Vec<usize>,
    pub clear: f64,
}

// ---------------------------------------------------------------------------
// Analyse
// ---------------------------------------------------------------------------

pub struct Context<'a> {
    pub data: &'a Data<'a>,
    pub kits: &'a Kits,
    pub rotations: &'a Rotations,
}

impl Context<'_> {
    pub fn team(&self, builds: &[Build]) -> Option<Vec<Fighter>> {
        builds.iter().map(|b| fighter(self.data, b)).collect()
    }

    /// Joue l'équipe, avec l'effet au choix le plus favorable. Rapide.
    pub fn play(&self, node: &Node, builds: &[Build]) -> Option<(Played, Option<u32>, Vec<ChoiceReport>)> {
        let team = self.team(builds)?;
        let options: Vec<Option<u32>> =
            if node.choices.is_empty() { vec![None] } else { node.choices.iter().map(|c| Some(*c)).collect() };
        let mut best: Option<(Played, Option<u32>)> = None;
        let mut all = Vec::new();
        for c in options {
            let fight = self.rotations.fight(node, c, self.data.library);
            let p = Bench::new(&fight, self.data.library).play(&team)?;
            if let Some(id) = c {
                all.push(ChoiceReport { id, clear: p.clear });
            }
            if best.as_ref().is_none_or(|b| p.clear < b.0.clear) {
                best = Some((p, c));
            }
        }
        let (p, c) = best?;
        Some((p, c, all))
    }

    /// Analyse complète. `roster` : tous les personnages du joueur.
    pub fn analyse(&self, node: &Node, builds: &[Build], roster: &[Build]) -> Option<Report> {
        let (_, choice, choices) = self.play(node, builds)?;
        let fight = self.rotations.fight(node, choice, self.data.library);
        let bench = Bench::new(&fight, self.data.library);
        let team = self.team(builds)?;
        let styles = bench.styles(&team, 3);
        let base = bench.best(&team, &styles)?;
        let mut lab = Lab { ctx: self, bench: &bench, builds, team, styles, base, jobs: Vec::new(), advices: Vec::new() };
        let wants = lab.run(roster);
        let findings = lab.findings(node);
        let Lab { base, mut advices, team, styles, .. } = lab;

        advices.sort_by(|a, b| (b.gain / b.effort.cost()).total_cmp(&(a.gain / a.effort.cost())));
        let advices = tidy(advices);
        let plan = self.plan(&bench, builds, &advices, &styles);
        let (odds, fights) = self.odds(&bench, builds, &team, &advices, roster);
        bench.count.set(bench.count.get() + fights);

        let o = &base.outcome;
        let allies = builds
            .iter()
            .zip(&team)
            .zip(&o.allies)
            .zip(wants)
            .map(|(((b, f), t), wants)| AllyReport {
                id: b.character,
                damage: t.total,
                share: t.total / o.damage.max(1.0),
                kinds: t.by_kind,
                turns: t.turns,
                ults: t.ults,
                healing: t.healing,
                shielding: t.shielding,
                lowest_hp: t.lowest_hp,
                assumed: b.assumed,
                wants,
                gaps: f.gaps.clone(),
            })
            .collect();
        Some(Report {
            clear: base.clear,
            goal: node.goal,
            best: base.runs.iter().copied().fold(f64::MAX, f64::min),
            worst: base.runs.iter().copied().fold(0.0, f64::max),
            carry: builds[base.style.carry].character,
            choice,
            choices,
            damage: o.damage,
            hp: o.total_hp,
            allies,
            findings,
            advices,
            odds,
            plan,
            tests: bench.count.get(),
            covered: team.iter().all(|f| f.covered),
        })
    }

    /// Chances de victoire, et changements qui les améliorent nettement. Les
    /// essais partent de ce qui fait perdre : les personnages qui tombent, le
    /// soigneur, puis le manque de dégâts.
    fn odds(&self, bench: &Bench, builds: &[Build], team: &[Fighter], advices: &[Advice], roster: &[Build]) -> (Odds, u32) {
        let (d, fight) = (self.data, bench.fight);
        let duel = Duel { fight, lib: d.library, team };
        let (style, _) = duel.style();
        let seeds: Vec<u64> = (5001..5001 + PROOF).collect();
        let base = duel.many(style, seeds[0]..=seeds[seeds.len() - 1]);
        let share = |l: &[Bout]| l.iter().filter(|b| b.won).count() as f64 / l.len().max(1) as f64;
        let wins = share(&base);
        let mut odds = Odds { wins, done: base.iter().map(|b| b.done).sum::<f64>() / base.len() as f64, rescues: Vec::new() };
        let mut count = 400 + PROOF as u32;
        if wins >= SAFE {
            return (odds, count);
        }
        let mut jobs: Vec<Job> = Vec::new();
        let mut push = |ally: usize, change: Change, effort: Effort| {
            let mut b = builds[ally].clone();
            if !jobs.iter().any(|j| j.ally == ally && j.change == change) && (lend(roster, &mut b, &change) || apply(d, &mut b, &change)) {
                jobs.push(Job { ally, build: b, change, effort });
            }
        };
        for a in advices.iter().take(8) {
            if let Some(i) = builds.iter().position(|b| b.character == a.character) {
                push(i, a.change.clone(), a.effort);
            }
        }
        for (i, b) in builds.iter().enumerate() {
            let falls = base.iter().filter(|x| x.falls.iter().any(|f| f.ally == i)).count() as f64 / base.len() as f64;
            let sustain = team[i].role == Role::Sustain;
            if falls < 0.1 && !sustain || b.assumed {
                continue;
            }
            for r in &b.relics {
                let full = if r.rarity >= 5 { 15 } else { 12 };
                if r.level < full {
                    push(i, Change::RelicLevel { slot: r.slot.clone(), from: r.level, to: full }, Effort::Materials);
                }
                let wants: &[&str] = match (r.slot.as_str(), sustain) {
                    ("body", true) => &["HealRatioBase", "HPAddedRatio", "DefenceAddedRatio"],
                    ("feet", true) => &["SpeedDelta", "HPAddedRatio", "DefenceAddedRatio"],
                    ("rope", true) => &["SPRatioBase", "HPAddedRatio", "DefenceAddedRatio"],
                    ("body" | "feet" | "sphere" | "rope", _) => &["HPAddedRatio", "DefenceAddedRatio"],
                    _ => &[],
                };
                for to in wants.iter().filter(|to| **to != r.main.0) {
                    let change = Change::MainStat { slot: r.slot.clone(), from: r.main.0.clone(), to: to.to_string() };
                    push(i, change, Effort::Farm);
                }
            }
            for p in ["HPAddedRatio", "DefenceAddedRatio", "SpeedDelta"] {
                let amount = roll(d.catalogue, p) * 4.0;
                push(i, Change::Rolls { property: p.into(), rolls: 4, amount }, Effort::Farm);
            }
        }
        // Un autre équipier : un second protecteur, ou un protecteur différent.
        let role = |id: u32| d.library.scripts.get(&(super::lang::Kind::Character, id)).map(|s| s.role);
        let ids: HashSet<u32> = builds.iter().map(|b| b.character).collect();
        for (i, old) in builds.iter().enumerate().filter(|(i, _)| *i != style.carry) {
            let others: HashSet<u32> = ids.iter().copied().filter(|x| *x != old.character).collect();
            let known = advices.iter().filter_map(|a| match a.change {
                Change::Swap { out, r#in } if out == old.character => Some(r#in),
                _ => None,
            });
            let known: HashSet<u32> = known.collect();
            for b in roster.iter().filter(|b| b.level >= 60 && !ids.contains(&b.character) && !twin(&others, b.character)) {
                if role(b.character) == Some(Role::Sustain) || known.contains(&b.character) {
                    let change = Change::Swap { out: old.character, r#in: b.character };
                    jobs.push(Job { ally: i, build: b.clone(), change, effort: Effort::Now });
                }
            }
        }
        let teams: Vec<Option<Vec<Fighter>>> = jobs
            .iter()
            .map(|j| {
                let mut all = builds.to_vec();
                all[j.ally] = j.build.clone();
                self.team(&all).filter(|t| t.iter().all(|f| f.covered))
            })
            .collect();
        let play = |k: usize, seeds: &[u64]| -> Vec<Bout> {
            let Some(team) = &teams[k] else { return Vec::new() };
            let duel = Duel { fight, lib: d.library, team };
            seeds.iter().map(|&s| Bout::new(s, duel.run(style, s, false))).collect()
        };
        // D'abord un tri rapide : victoires, puis dégâts infligés.
        let all: Vec<usize> = (0..jobs.len()).filter(|&k| teams[k].is_some()).collect();
        let score = |l: &[Bout]| l.iter().map(|b| if b.won { 2.0 } else { b.done }).sum::<f64>();
        let heat = &seeds[..TRY as usize];
        let floor = score(&base[..TRY as usize]);
        let tried = parallel(&all, |&k| play(k, heat));
        count += all.len() as u32 * TRY as u32;
        let mut left: Vec<(usize, f64, Vec<bool>)> = all
            .into_iter()
            .zip(tried)
            .map(|(k, l)| (k, score(&l), l.iter().map(|b| b.won).collect()))
            .filter(|x: &(usize, f64, Vec<bool>)| x.1 > floor)
            .collect();
        left.sort_by(|a, b| b.1.total_cmp(&a.1));
        left.truncate(10);
        // Les combats du tri servent encore : il ne reste qu'à jouer les autres.
        let rest = &seeds[TRY as usize..];
        let pairs: Vec<(usize, u64)> = left.iter().flat_map(|x| rest.iter().map(move |s| (x.0, *s))).collect();
        let played = parallel(&pairs, |&(k, s)| play(k, &[s]).pop().is_some_and(|b| b.won));
        count += pairs.len() as u32;
        for (x, more) in left.iter().zip(played.chunks(rest.len())) {
            let won: Vec<bool> = x.2.iter().chain(more).copied().collect();
            let now = won.iter().filter(|w| **w).count() as f64 / won.len() as f64;
            // Mêmes tirages avant et après : seuls comptent les combats qui changent d'issue.
            let up = won.iter().zip(&base).filter(|(w, b)| **w && !b.won).count() as f64;
            let down = won.iter().zip(&base).filter(|(w, b)| !**w && b.won).count() as f64;
            if now - wins >= MIN_WINS && (up - down).powi(2) >= 6.0 * (up + down) {
                let j = &jobs[x.0];
                odds.rescues.push(Rescue {
                    character: builds[j.ally].character,
                    change: j.change.clone(),
                    effort: j.effort,
                    wins: now,
                });
            }
        }
        let worth = |r: &Rescue| (r.wins - wins) / r.effort.cost();
        odds.rescues.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
        // Une seule idée par personnage et par genre, deux équipiers au plus.
        let mut seen: HashMap<(u32, std::mem::Discriminant<Change>), u32> = HashMap::new();
        let mut swaps = 0;
        odds.rescues.retain(|r| {
            if matches!(r.change, Change::Swap { .. }) {
                swaps += 1;
                return swaps <= 2;
            }
            let n = seen.entry((r.character, std::mem::discriminant(&r.change))).or_insert(0);
            *n += 1;
            *n == 1
        });
        odds.rescues.truncate(4);
        (odds, count)
    }

    /// Cumule les premiers conseils tant qu'ils continuent d'aider.
    fn plan(&self, bench: &Bench, builds: &[Build], advices: &[Advice], styles: &[Style]) -> Option<Plan> {
        let mut now: Vec<Build> = builds.to_vec();
        let mut steps = Vec::new();
        let mut clear = f64::MAX;
        for (i, a) in advices.iter().enumerate() {
            if steps.len() >= 3 {
                break;
            }
            if matches!(a.change, Change::Swap { .. } | Change::Relic { .. } | Change::Cone { .. }) {
                continue;
            }
            let Some(k) = now.iter().position(|b| b.character == a.character) else { continue };
            let mut next = now.clone();
            if !apply(self.data, &mut next[k], &a.change) {
                continue;
            }
            let team = self.team(&next)?;
            let p = bench.best(&team, styles)?;
            if p.clear < clear.min(a.clear * 1.0001) {
                clear = p.clear;
                now = next;
                steps.push(i);
            }
        }
        (steps.len() >= 2).then_some(Plan { steps, clear })
    }
}

/// Garde les meilleurs conseils : un seul par sujet et par personnage.
fn tidy(all: Vec<Advice>) -> Vec<Advice> {
    let mut seen = HashSet::new();
    let mut per: HashMap<u32, u32> = HashMap::new();
    let mut swaps = 0;
    let mut out = Vec::new();
    for a in all {
        let topic = match &a.change {
            Change::Level { .. } => "level".to_string(),
            Change::Trace { skill, .. } => format!("trace{skill}"),
            Change::Major { index, .. } => format!("major{index}"),
            Change::ConeLevel { .. } => "conelevel".into(),
            Change::Cone { owner, .. } => format!("cone{}", owner.is_some()),
            Change::RelicLevel { slot, .. } => format!("rl{slot}"),
            Change::MainStat { slot, .. } => format!("main{slot}"),
            Change::Set { planar, .. } => format!("set{planar}"),
            Change::Relic { .. } => "relic".into(),
            Change::Rolls { .. } | Change::Speed { .. } => "rolls".into(),
            Change::Swap { .. } => {
                swaps += 1;
                if swaps <= 3 && seen.insert((a.character, "swap".to_string())) {
                    out.push(a);
                }
                continue;
            }
        };
        if !seen.insert((a.character, topic)) {
            continue;
        }
        let n = per.entry(a.character).or_insert(0);
        *n += 1;
        if *n > 6 {
            continue;
        }
        out.push(a);
        if out.len() >= 18 {
            break;
        }
    }
    out
}

/// Applique un changement qui prend l'équipement d'un autre personnage, ou un
/// cône à obtenir ; faux pour les autres.
fn lend(roster: &[Build], b: &mut Build, c: &Change) -> bool {
    let of = |id: &u32| roster.iter().find(|r| r.character == *id);
    match c {
        Change::Cone { to, owner: Some(o), .. } => {
            let Some(cone) = of(o).and_then(|r| r.cone.clone()).filter(|c| c.id == *to) else { return false };
            b.cone = Some(cone);
        }
        Change::Cone { to, owner: None, .. } => {
            let level = b.cone.as_ref().map_or(80, |c| c.level.max(70));
            b.cone = Some(ConeRef { id: *to, level, promotion: 6, rank: 1 });
        }
        Change::Relic { slot, owner, .. } => {
            let Some(r) = of(owner).and_then(|o| o.relics.iter().find(|r| r.slot == *slot)) else { return false };
            let Some(mine) = b.relics.iter_mut().find(|r| r.slot == *slot) else { return false };
            *mine = r.clone();
        }
        _ => return false,
    }
    true
}

/// Applique un changement à un build ; faux s'il ne s'applique pas.
fn apply(d: &Data, b: &mut Build, c: &Change) -> bool {
    match c {
        Change::Level { to, .. } => {
            b.level = *to;
            b.promotion = 6;
        }
        Change::Trace { skill, to, .. } => {
            let ids = skill_points(d, b.character, skill);
            let Some(t) = b.traces.as_mut() else { return false };
            for id in ids {
                t.insert(id, *to);
            }
        }
        Change::Major { point, .. } => {
            let Some(t) = b.traces.as_mut() else { return false };
            t.insert(*point, 1);
        }
        Change::ConeLevel { to, .. } => {
            let Some(k) = b.cone.as_mut() else { return false };
            k.level = *to;
            k.promotion = 6;
        }
        Change::RelicLevel { slot, to, .. } => {
            let Some(r) = b.relics.iter_mut().find(|r| r.slot == *slot) else { return false };
            grow(d, r, *to);
        }
        Change::MainStat { slot, to, .. } => {
            let Some(r) = b.relics.iter_mut().find(|r| r.slot == *slot) else { return false };
            let Some(v) = slot_of(slot).and_then(|s| main_value(d.catalogue, s, r.rarity, r.level, to))
            else {
                return false;
            };
            r.main = (to.clone(), v);
        }
        Change::Set { to, planar } => set_change(b, to, *planar),
        Change::Rolls { property, rolls, .. } => spread(d.catalogue, &mut b.relics, property, *rolls as f64),
        Change::Speed { from, to } => {
            let n = (to - from) / roll(d.catalogue, "SpeedDelta");
            spread(d.catalogue, &mut b.relics, "SpeedDelta", n);
        }
        _ => return false,
    }
    true
}

fn slot_of(name: &str) -> Option<Slot> {
    SLOTS.into_iter().find(|s| s.as_str() == name)
}

/// Points de trace d'une compétence, par nom simple.
fn skill_points(d: &Data, character: u32, skill: &str) -> Vec<u32> {
    let Some(s) = d.sheets.character(character) else { return Vec::new() };
    let v = s.latest();
    v.skills
        .iter()
        .filter(|k| skill_name(&k.kind) == Some(skill))
        .map(|k| k.point)
        .filter(|p| *p != 0)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect()
}

/// Nom simple d'un type de compétence du jeu.
fn skill_name(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "Normal" => "basic",
        "BPSkill" => "skill",
        "Ultra" => "ult",
        "Talent" => "talent",
        "ElationDamage" => "elation",
        k if k.starts_with("Memosprite") || k.starts_with("Servant") => "memo",
        _ => return None,
    })
}

/// Monte une relique : la stat principale grandit, les jets se répartissent au hasard.
fn grow(d: &Data, r: &mut RelicRef, to: u32) {
    let jets = (to / 3).saturating_sub(r.level / 3) as f64;
    if let Some(v) =
        slot_of(&r.slot).and_then(|s| main_value(d.catalogue, s, r.rarity, to, &r.main.0))
    {
        r.main.1 = v;
    }
    let n = r.subs.len().max(1) as f64;
    let k = if r.rarity >= 5 { 1.0 } else { 0.8 };
    for s in &mut r.subs {
        s.1 += roll(d.catalogue, &s.0) * k * jets / n;
    }
    r.level = to;
}

/// Change l'ensemble porté, sans toucher aux stats.
fn set_change(b: &mut Build, to: &[u32], planar: bool) {
    let cavern = ["head", "hands", "body", "feet"];
    let mut k = 0;
    for r in &mut b.relics {
        if cavern.contains(&r.slot.as_str()) == planar {
            continue;
        }
        let i = if to.len() > 1 { k / 2 } else { 0 };
        r.set_id = to[i.min(to.len() - 1)];
        k += 1;
    }
}

/// Atelier : l'équipe de départ et tous les essais à faire dessus.
struct Lab<'a> {
    ctx: &'a Context<'a>,
    bench: &'a Bench<'a>,
    builds: &'a [Build],
    team: Vec<Fighter>,
    styles: Vec<Style>,
    base: Played,
    jobs: Vec<Job>,
    advices: Vec<Advice>,
}

/// Un essai : l'équipe, avec un seul build changé.
struct Job {
    ally: usize,
    build: Build,
    change: Change,
    effort: Effort,
}

impl Lab<'_> {
    fn gain(&self, clear: f64) -> f64 {
        1.0 - clear / self.base.clear
    }

    fn agree(&self, p: &Played) -> f64 {
        let ok = p.runs.iter().zip(&self.base.runs).filter(|(a, b)| holds(**a, **b)).count();
        ok as f64 / p.runs.len().max(1) as f64
    }

    fn keep(&mut self, i: usize, change: Change, effort: Effort, r: (f64, f64)) {
        let gain = self.gain(r.0);
        if gain >= MIN_GAIN && r.1 >= AGREE {
            self.advices.push(Advice {
                character: self.builds[i].character,
                change,
                effort,
                clear: r.0,
                gain,
                agree: r.1,
            });
        }
    }

    fn push(&mut self, ally: usize, build: Build, change: Change, effort: Effort) {
        self.jobs.push(Job { ally, build, change, effort });
    }

    /// Prévoit l'essai d'un changement du build d'un équipier.
    fn attempt(&mut self, i: usize, change: Change, effort: Effort) {
        let mut b = self.builds[i].clone();
        if apply(self.ctx.data, &mut b, &change) {
            self.push(i, b, change, effort);
        }
    }

    /// Tous les essais. Rend les sous-stats les plus rentables de chacun.
    fn run(&mut self, roster: &[Build]) -> Vec<Vec<(String, f64)>> {
        for i in 0..self.builds.len() {
            self.levels(i);
            self.cones(i, roster);
            self.relics(i, roster);
        }
        let jobs = std::mem::take(&mut self.jobs);
        let (ctx, builds, styles, fight, base) = (self.ctx, self.builds, &self.styles, self.bench.fight, &self.base);
        let done = parallel(&jobs, |j| {
            let mut all = builds.to_vec();
            all[j.ally] = j.build.clone();
            let bench = Bench::new(fight, ctx.data.library);
            let p = ctx.team(&all).and_then(|t| bench.rival(&t, styles, base));
            (p, bench.count.get())
        });
        self.bench.count.set(self.bench.count.get() + done.iter().map(|d| d.1).sum::<u32>());

        let mut wants: Vec<Vec<(String, f64)>> = vec![Vec::new(); builds.len()];
        let mut speed: Vec<Option<(f64, Change, (f64, f64))>> = vec![None; builds.len()];
        for (j, (p, _)) in jobs.into_iter().zip(done) {
            let Some(p) = p else { continue };
            let r = (p.clear, self.agree(&p));
            let g = self.gain(r.0);
            match &j.change {
                Change::Rolls { property, .. } => {
                    if g >= 0.005 && r.1 >= 0.6 {
                        wants[j.ally].push((property.clone(), g));
                    }
                    // La vitesse se conseille par palier, plus bas.
                    if builds[j.ally].assumed || property == "SpeedDelta" {
                        continue;
                    }
                }
                Change::Speed { from, to } => {
                    // Plus petit palier qui rapporte : temps gagné par point de vitesse.
                    let score = g / (to - from + 2.0);
                    let better = speed[j.ally].as_ref().is_none_or(|b| score > b.0);
                    if g >= MIN_GAIN && r.1 >= AGREE && better {
                        speed[j.ally] = Some((score, j.change, r));
                    }
                    continue;
                }
                _ => {}
            }
            self.keep(j.ally, j.change, j.effort, r);
        }
        for (i, s) in speed.into_iter().enumerate() {
            if let Some((_, c, r)) = s {
                self.keep(i, c, Effort::Farm, r);
            }
        }
        for w in &mut wants {
            w.sort_by(|a, b| b.1.total_cmp(&a.1));
        }
        self.swaps(roster);
        wants
    }

    fn levels(&mut self, i: usize) {
        let b = self.builds[i].clone();
        if b.level < 80 {
            self.attempt(i, Change::Level { from: b.level, to: 80 }, Effort::Materials);
        }
        if let Some(c) = b.cone.as_ref().filter(|c| c.level < 80) {
            self.attempt(i, Change::ConeLevel { from: c.level, to: 80 }, Effort::Materials);
        }
        let Some(traces) = &b.traces else { return };
        let Some(sheet) = self.ctx.data.sheets.character(b.character) else { return };
        let v = sheet.latest();
        for (name, goal) in [("basic", 6), ("skill", 10), ("ult", 10), ("talent", 10), ("elation", 10), ("memo", 6)] {
            let points = skill_points(self.ctx.data, b.character, name);
            let Some(from) = points
                .iter()
                .map(|p| {
                    let max = v.points.iter().find(|x| x.id == *p).map_or(1, |x| x.max_level);
                    b.point_level(*p, max, (0, 0)).min(max)
                })
                .min()
            else {
                continue;
            };
            let max = points
                .iter()
                .filter_map(|p| v.points.iter().find(|x| x.id == *p))
                .map(|x| x.max_level)
                .min()
                .unwrap_or(goal)
                .min(goal);
            if from < max {
                self.attempt(i, Change::Trace { skill: name.into(), from, to: max }, Effort::Materials);
            }
        }
        let base = if sheet.enhanced.is_some() { 10_000 + sheet.id } else { sheet.id };
        for index in 1..=3 {
            let id = base * 1000 + 100 + index;
            if v.points.iter().any(|p| p.id == id) && !has_point(traces, id) {
                self.attempt(i, Change::Major { index, point: id }, Effort::Materials);
            }
        }
    }

    fn cones(&mut self, i: usize, roster: &[Build]) {
        let b = self.builds[i].clone();
        let Some(path) = self.ctx.data.catalogue.character(b.character).map(|c| c.path.clone()) else { return };
        let same = |id: u32| self.ctx.data.catalogue.light_cone(id).is_some_and(|c| c.path == path);
        let now = b.cone.as_ref().map(|c| c.id);
        let team: HashSet<u32> = self.builds.iter().map(|b| b.character).collect();
        // Cônes déjà possédés, portés par un personnage hors de l'équipe.
        let mut owned: Vec<(ConeRef, u32)> = roster
            .iter()
            .filter(|r| !team.contains(&r.character) && !r.assumed)
            .filter_map(|r| r.cone.clone().map(|c| (c, r.character)))
            .filter(|(c, _)| same(c.id) && Some(c.id) != now)
            .collect();
        owned.sort_by_key(|(c, _)| (c.id, std::cmp::Reverse(c.level)));
        owned.dedup_by_key(|(c, _)| c.id);
        let have: HashSet<u32> = owned.iter().map(|(c, _)| c.id).collect();
        for (c, owner) in owned {
            let mut n = b.clone();
            let to = c.id;
            n.cone = Some(c);
            self.push(i, n, Change::Cone { from: now, to, owner: Some(owner) }, Effort::Now);
        }
        let wanted: HashSet<u32> = self
            .ctx
            .kits
            .character(b.character)
            .map(|k| k.kits.iter().flat_map(|k| k.cones.iter().copied()).collect())
            .unwrap_or_default();
        let mut wanted: Vec<u32> = wanted.into_iter().filter(|c| Some(*c) != now && !have.contains(c)).collect();
        wanted.sort_unstable();
        for id in wanted {
            let mut n = b.clone();
            // Un cône à obtenir : au niveau du cône actuel, sans superposition.
            let level = b.cone.as_ref().map_or(80, |c| c.level.max(70));
            n.cone = Some(ConeRef { id, level, promotion: 6, rank: 1 });
            self.push(i, n, Change::Cone { from: now, to: id, owner: None }, Effort::Cone);
        }
    }

    fn relics(&mut self, i: usize, roster: &[Build]) {
        let b = self.builds[i].clone();
        if b.relics.is_empty() {
            return;
        }
        let cat = self.ctx.data.catalogue;
        let element = cat.character(b.character).map(|c| c.element.clone()).unwrap_or_default();
        if !b.assumed {
            for r in &b.relics {
                let full = if r.rarity >= 5 { 15 } else { 12 };
                if r.level < full {
                    self.attempt(
                        i,
                        Change::RelicLevel { slot: r.slot.clone(), from: r.level, to: full },
                        Effort::Materials,
                    );
                }
            }
            // Stats principales : seulement celles qui ont un sens pour l'élément.
            for r in b.relics.iter().filter(|r| !matches!(r.slot.as_str(), "head" | "hands")) {
                let Some(slot) = slot_of(&r.slot) else { continue };
                for to in main_choices(cat, slot) {
                    let other = super::builds::sphere_element(&to).is_some() && to != format!("{element}AddedRatio");
                    if to != r.main.0 && !other {
                        self.attempt(
                            i,
                            Change::MainStat { slot: r.slot.clone(), from: r.main.0.clone(), to },
                            Effort::Farm,
                        );
                    }
                }
            }
            self.sets(i);
            self.swap_relics(i, roster);
        }
        // Sensibilité aux sous-stats, quatre jets de plus à chaque fois.
        for p in [
            "SpeedDelta",
            "CriticalChanceBase",
            "CriticalDamageBase",
            "AttackAddedRatio",
            "HPAddedRatio",
            "DefenceAddedRatio",
            "BreakDamageAddedRatioBase",
            "StatusProbabilityBase",
        ] {
            let amount = roll(cat, p) * 4.0;
            self.attempt(i, Change::Rolls { property: p.into(), rolls: 4, amount }, Effort::Farm);
        }
        if !b.assumed {
            let st = &self.team[i].statics;
            let from = st.base_spd * (1.0 + st.add[super::lang::Stat::SpdP as usize])
                + st.add[super::lang::Stat::Spd as usize];
            for add in [2.0, 4.0, 6.0, 9.0, 12.0] {
                self.attempt(i, Change::Speed { from, to: from + add }, Effort::Farm);
            }
        }
    }

    fn sets(&mut self, i: usize) {
        let b = self.builds[i].clone();
        let Some(k) = self.ctx.kits.character(b.character) else { return };
        let mine = b.sets();
        let mut caves: Vec<Vec<u32>> = Vec::new();
        let mut planar: Vec<u32> = Vec::new();
        for kit in &k.kits {
            for s in &kit.sets {
                if !caves.contains(s) {
                    caves.push(s.clone());
                }
            }
            for o in &kit.ornaments {
                if !planar.contains(o) {
                    planar.push(*o);
                }
            }
        }
        for s in caves.into_iter().take(8) {
            let need = if s.len() > 1 { 2 } else { 4 };
            if !s.is_empty() && s.iter().any(|x| mine.get(x).copied().unwrap_or(0) < need) {
                self.attempt(i, Change::Set { to: s, planar: false }, Effort::Farm);
            }
        }
        for o in planar.into_iter().take(6) {
            if mine.get(&o).copied().unwrap_or(0) < 2 {
                self.attempt(i, Change::Set { to: vec![o], planar: true }, Effort::Farm);
            }
        }
    }

    /// Reliques portées par des personnages hors de l'équipe.
    fn swap_relics(&mut self, i: usize, roster: &[Build]) {
        let b = self.builds[i].clone();
        let team: HashSet<u32> = self.builds.iter().map(|b| b.character).collect();
        let sets = b.sets();
        for slot in SLOTS {
            let slot = slot.as_str();
            let Some(k) = b.relics.iter().position(|r| r.slot == slot) else { continue };
            for o in roster.iter().filter(|o| !team.contains(&o.character) && !o.assumed) {
                let Some(r) = o.relics.iter().find(|r| r.slot == slot) else { continue };
                // Inutile d'essayer une relique qui n'a aucune chance.
                if r.rarity < b.relics[k].rarity || r.level + 3 < b.relics[k].level {
                    continue;
                }
                let kept = sets.get(&r.set_id).is_some() || sets.get(&b.relics[k].set_id).is_some_and(|n| *n != 2 && *n != 4);
                if !kept && r.subs.len() < 4 {
                    continue;
                }
                let mut n = b.clone();
                n.relics[k] = r.clone();
                let c = Change::Relic { slot: slot.into(), set_id: r.set_id, owner: o.character, main: r.main.0.clone() };
                self.push(i, n, c, Effort::Now);
            }
        }
    }

    /// Remplacements d'équipiers par d'autres personnages du joueur.
    fn swaps(&mut self, roster: &[Build]) {
        let (ctx, builds, fight) = (self.ctx, self.builds, self.bench.fight);
        let ids: HashSet<u32> = builds.iter().map(|b| b.character).collect();
        let role = |id: u32| ctx.data.library.scripts.get(&(super::lang::Kind::Character, id)).map(|s| s.role);
        let mut jobs: Vec<(usize, &Build)> = Vec::new();
        for (i, old) in builds.iter().enumerate() {
            let sustain = role(old.character) == Some(Role::Sustain);
            for b in roster {
                let Some(r) = role(b.character) else { continue };
                // La survie n'est qu'estimée : jamais de conseil qui retire le soigneur.
                let fits = (r == Role::Sustain) == sustain && b.level >= 60;
                let others: HashSet<u32> = ids.iter().copied().filter(|x| *x != old.character).collect();
                if fits && !ids.contains(&b.character) && !twin(&others, b.character) {
                    jobs.push((i, b));
                }
            }
        }
        let with = |&(i, b): &(usize, &Build)| {
            let mut all = builds.to_vec();
            all[i] = b.clone();
            ctx.team(&all).filter(|t| t.iter().all(|f| f.covered))
        };
        let times = parallel(&jobs, |j| {
            with(j).map_or(f64::MAX, |t| Bench::new(fight, ctx.data.library).quick(&t))
        });
        let mut order: Vec<usize> = (0..jobs.len()).filter(|&k| times[k] < f64::MAX).collect();
        order.sort_by(|a, b| times[*a].total_cmp(&times[*b]));
        order.truncate(8);
        let played = parallel(&order, |&k| Bench::new(fight, ctx.data.library).play(&with(&jobs[k])?));
        self.bench.count.set(self.bench.count.get() + (jobs.len() * 4 + order.len() * 50) as u32);
        for (k, p) in order.into_iter().zip(played) {
            let Some(p) = p else { continue };
            let (i, b) = jobs[k];
            // Changer d'équipier demande un gain net : 5 % au moins.
            if self.gain(p.clear) >= 0.05 {
                let r = (p.clear, self.agree(&p));
                self.keep(i, Change::Swap { out: builds[i].character, r#in: b.character }, Effort::Now, r);
            }
        }
    }

    fn findings(&mut self, node: &Node) -> Vec<Finding> {
        let mut out = Vec::new();
        let o = &self.base.outcome;
        let carry = self.base.style.carry;
        let id = self.builds[carry].character;
        let el = self.team[carry].element as usize;
        // Élément : comparé aux ennemis qui ont le plus de PV.
        let mut total = 0.0;
        let mut hard = 0.0;
        for f in node.waves.iter().flat_map(|w| &w.foes) {
            if let Some(m) = self.ctx.rotations.monsters.get(&f.0) {
                let hp = f.1 * m.phases.max(1) as f64;
                total += hp;
                if !m.weak.contains(&(el as u8)) && m.res[el] > 0.0 {
                    hard += hp;
                }
            }
        }
        let share = hard / f64::max(total, 1.0);
        if share >= 0.5 {
            out.push(Finding::Element { character: id, resisted: share });
        }
        let t = &o.allies[carry];
        if o.sp_starved * 4 > t.turns.max(1) {
            out.push(Finding::Starved { character: id, turns: o.sp_starved, of: t.turns });
        }
        if !self.team.iter().any(|f| f.role == Role::Sustain) {
            out.push(Finding::Unprotected);
        }
        if o.breaks > 0 {
            out.push(Finding::Broken { share: o.broken_share, breaks: o.breaks });
        }
        // Façon de jouer : comparée à l'inverse, toutes choses égales.
        let s = self.base.style;
        if s.hold {
            let alt = self.bench.with(&self.team, Style { hold: false, ..s });
            let gain = 1.0 - self.base.clear / alt.clear;
            if gain >= 0.02 {
                out.push(Finding::HoldUltimates { character: id, gain });
            }
        }
        if s.reserve > 0.0 {
            let alt = self.bench.with(&self.team, Style { reserve: 0.0, ..s });
            let gain = 1.0 - self.base.clear / alt.clear;
            if gain >= 0.02 {
                out.push(Finding::SavePoints { character: id, points: s.reserve as u32, gain });
            }
        } else {
            let o = &self.base.outcome;
            let turns: u32 = o.allies.iter().map(|a| a.turns).sum();
            if o.sp_wasted > 0.35 * turns as f64 && o.sp_wasted > 5.0 {
                out.push(Finding::Wasted { points: o.sp_wasted });
            }
        }
        out
    }
}

fn has_point(traces: &HashMap<u32, u32>, id: u32) -> bool {
    [id, id % 10_000_000, id + 10_000_000].iter().any(|k| traces.get(k).is_some_and(|v| *v > 0))
}

/// Le Pionnier et les deux Mars ne peuvent pas doubler dans une équipe.
fn twin(ids: &HashSet<u32>, id: u32) -> bool {
    let person = |i: u32| match i {
        8001..=8099 => 8000,
        1001 | 1224 => 1001,
        i => i,
    };
    ids.iter().any(|i| person(*i) == person(id))
}

// ---------------------------------------------------------------------------
// Répartition des équipes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct TeamResult {
    pub team: Vec<u32>,
    pub clear: f64,
    pub choice: Option<u32>,
    /// Part des combats gagnés avec de vrais tirages, parmi les équipes les plus rapides.
    pub wins: Option<f64>,
    /// Ce qui classe les équipes : temps moyen, alourdi par les défaites.
    #[serde(skip)]
    cost: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct NodePlan {
    /// Meilleures équipes pour ce combat, sans tenir compte des autres combats.
    pub ranked: Vec<TeamResult>,
    /// Équipe retenue pour que chaque personnage ne serve qu'une fois.
    pub pick: Option<usize>,
}

impl Context<'_> {
    /// Équipes jouables avec les personnages du joueur : celles des guides, et
    /// celles qu'il joue déjà.
    pub fn candidates(&self, roster: &[Build], played: &[Vec<u32>]) -> Vec<Vec<u32>> {
        let have: HashSet<u32> = roster.iter().map(|b| b.character).collect();
        let role = |id: u32| {
            self.data.library.scripts.get(&(super::lang::Kind::Character, id)).map(|s| s.role).unwrap_or_default()
        };
        let mut sustains: Vec<&Build> = roster.iter().filter(|b| role(b.character) == Role::Sustain).collect();
        sustains.sort_by_key(|b| std::cmp::Reverse(b.level));
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let mut add = |t: Vec<u32>| {
            let mut k = t.clone();
            k.sort_unstable();
            k.dedup();
            if k.len() == 4 && seen.insert(k) {
                out.push(t);
            }
        };
        for t in played {
            if t.iter().all(|i| have.contains(i)) {
                add(t.clone());
            }
        }
        for t in self.kits.pack.characters.iter().flat_map(|c| &c.teams) {
            let ids: Vec<u32> = t.iter().map(|m| m.id).collect();
            let missing: Vec<usize> = (0..ids.len()).filter(|&i| !have.contains(&ids[i])).collect();
            match missing.as_slice() {
                [] => add(ids),
                // Un seul absent : on essaie les personnages du joueur au même rôle.
                [i] => {
                    let r = role(ids[*i]);
                    for b in roster.iter().filter(|b| {
                        let x = role(b.character);
                        b.level >= 60 && (x == r || (r == Role::Sub && x == Role::Support))
                    }) {
                        let mut t = ids.clone();
                        t[*i] = b.character;
                        add(t);
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Classe les équipes sur chaque combat d'une rotation, puis les répartit.
    /// `distinct` : nombre de combats, au début, qui se partagent les personnages.
    pub fn assign(&self, nodes: &[Node], roster: &[Build], played: &[Vec<u32>], distinct: usize) -> Vec<NodePlan> {
        let mut plans = self.rank(nodes, roster, &self.candidates(roster, played));
        settle(&mut plans, distinct);
        for p in &mut plans {
            let keep = p.pick.map_or(5, |i| (i + 1).max(5));
            p.ranked.truncate(keep);
        }
        plans
    }

    /// Joue ces équipes sur chaque combat et les classe, sans les répartir.
    pub fn rank(&self, nodes: &[Node], roster: &[Build], teams: &[Vec<u32>]) -> Vec<NodePlan> {
        let by_id: HashMap<u32, &Build> = roster.iter().map(|b| (b.character, b)).collect();
        let build = |t: &[u32]| -> Option<Vec<Build>> { t.iter().map(|i| by_id.get(i).map(|b| (*b).clone())).collect() };
        // Premier tri rapide de toutes les équipes, réparti sur les cœurs.
        // Les attaques simplifiées des ennemis suffisent à ce stade.
        let plain = Rotations { book: None, ..self.rotations.clone() };
        let fights: Vec<Fight> =
            nodes.iter().map(|n| plain.fight(n, n.choices.first().copied(), self.data.library)).collect();
        let quick: Vec<Vec<f64>> = parallel(teams, |t| {
            let f = build(t).and_then(|b| self.team(&b));
            fights
                .iter()
                .map(|x| f.as_ref().map_or(f64::MAX, |f| Bench::new(x, self.data.library).quick(f)))
                .collect()
        });
        let jobs = self.shortlist(teams, &quick, nodes.len(), 30);
        let done = parallel(&jobs, |&(n, t)| {
            let (p, choice, _) = self.play(&nodes[n], &build(&teams[t])?)?;
            Some((TeamResult { team: teams[t].clone(), clear: p.clear, choice, wins: None, cost: p.clear }, p.style))
        });
        let mut found: Vec<Vec<(TeamResult, Style)>> = nodes.iter().map(|_| Vec::new()).collect();
        for ((n, _), r) in jobs.iter().zip(done) {
            found[*n].extend(r);
        }
        // Enfin de vrais tirages pour les plus rapides : gagner compte avant tout.
        let mut finals: Vec<(usize, usize)> = Vec::new();
        for (n, l) in found.iter_mut().enumerate() {
            l.sort_by(|a, b| a.0.clear.total_cmp(&b.0.clear));
            // Sans le comportement des ennemis, un tirage n'apprendrait rien de plus.
            if self.rotations.book.is_some() {
                finals.extend((0..l.len().min(FINALISTS)).map(|i| (n, i)));
            }
        }
        let tried = parallel(&finals, |&(n, i)| {
            let (r, style) = &found[n][i];
            let fight = self.rotations.fight(&nodes[n], r.choice, self.data.library);
            let team = self.team(&build(&r.team)?)?;
            Some(Duel { fight: &fight, lib: self.data.library, team: &team }.trial(*style, 24))
        });
        for (&(n, i), t) in finals.iter().zip(tried) {
            if let Some((wins, cost)) = t {
                (found[n][i].0.wins, found[n][i].0.cost) = (Some(wins), cost);
            }
        }
        found
            .into_iter()
            .map(|l| {
                let (mut a, b): (Vec<_>, Vec<_>) = l.into_iter().map(|(r, _)| r).partition(|r| r.wins.is_some());
                a.sort_by(|a, b| a.cost.total_cmp(&b.cost));
                // Les autres équipes restent derrière, au mieux à égalité.
                let worst = a.last().map_or(0.0, |r| r.cost);
                a.extend(b.into_iter().map(|r| TeamResult { cost: r.cost.max(worst), ..r }));
                NodePlan { ranked: a, pick: None }
            })
            .collect()
    }
}

impl Context<'_> {
    /// Équipes à essayer vraiment sur chaque combat, d'après le tri rapide. Elles
    /// restent variées : trois au plus autour du même attaquant.
    fn shortlist(&self, teams: &[Vec<u32>], quick: &[Vec<f64>], nodes: usize, keep: usize) -> Vec<(usize, usize)> {
        let role = |id: &u32| {
            self.data.library.scripts.get(&(super::lang::Kind::Character, *id)).map(|s| s.role).unwrap_or_default()
        };
        let mut jobs = Vec::new();
        for n in 0..nodes {
            let mut q: Vec<usize> = (0..teams.len()).filter(|&t| quick[t][n] < f64::MAX).collect();
            q.sort_by(|a, b| quick[*a][n].total_cmp(&quick[*b][n]));
            let mut seen: HashMap<Vec<u32>, u32> = HashMap::new();
            let mut kept = 0;
            for t in q {
                let mut core: Vec<u32> = teams[t].iter().filter(|i| role(i) == Role::Dps).copied().collect();
                core.sort_unstable();
                let k = seen.entry(core).or_insert(0);
                *k += 1;
                if *k <= 3 {
                    jobs.push((n, t));
                    kept += 1;
                }
                if kept >= keep {
                    break;
                }
            }
        }
        jobs
    }

    /// Comme `rank`, pour comparer des dizaines de personnages : moins d'équipes
    /// essayées à fond, sur le seul effet au choix qui leur va le mieux. `fights` :
    /// chaque combat, avec chacun de ses effets ; `bar` : le temps à battre.
    pub fn scout(&self, fights: &[Vec<(Option<u32>, Fight)>], bar: &[f64], roster: &[Build], teams: &[Vec<u32>]) -> Vec<NodePlan> {
        let by_id: HashMap<u32, Option<Fighter>> =
            roster.iter().map(|b| (b.character, fighter(self.data, b))).collect();
        let build = |t: &[u32]| -> Option<Vec<Fighter>> { t.iter().map(|i| by_id.get(i).cloned().flatten()).collect() };
        let built: Vec<Option<Vec<Fighter>>> = teams.iter().map(|t| build(t)).collect();
        let seen: Vec<Vec<Option<(f64, Style)>>> = parallel(&built, |f| {
            fights
                .iter()
                .map(|x| f.as_ref().and_then(|f| Bench::new(&x[0].1, self.data.library).glance(f)))
                .collect()
        });
        // Bien plus lente que ce que le joueur a déjà : inutile d'aller plus loin.
        let quick: Vec<Vec<f64>> = seen
            .iter()
            .map(|t| t.iter().zip(bar).map(|(x, b)| x.map_or(f64::MAX, |(q, _)| if q > b * HOPELESS { f64::MAX } else { q })).collect())
            .collect();
        let jobs = self.shortlist(teams, &quick, fights.len(), SCOUTED);
        let done = parallel(&jobs, |&(n, t)| {
            let (team, (_, style)) = (built[t].as_ref()?, seen[t][n]?);
            let (choice, fight) = match fights[n].as_slice() {
                [one] => one,
                many => many
                    .iter()
                    .map(|x| (Bench::new(&x.1, self.data.library).once(team, style), x))
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, x)| x)?,
            };
            let (choice, bench) = (*choice, Bench::new(fight, self.data.library));
            let mut ways: Vec<(f64, Style)> =
                styles(team).into_iter().map(|s| (bench.once(team, s), s)).collect();
            ways.sort_by(|a, b| a.0.total_cmp(&b.0));
            ways.truncate(2);
            // La moyenne des variantes ne sert qu'aux équipes qui peuvent compter.
            let clear = if ways[0].0 > bar[n] * CLOSE {
                ways[0].0
            } else {
                bench.best(team, &[ways[0].1, ways[ways.len() - 1].1])?.clear
            };
            Some(TeamResult { team: teams[t].clone(), clear, choice, wins: None, cost: clear })
        });
        let mut plans: Vec<NodePlan> = fights.iter().map(|_| NodePlan { ranked: Vec::new(), pick: None }).collect();
        for ((n, _), r) in jobs.iter().zip(done) {
            plans[*n].ranked.extend(r);
        }
        plans
    }
}

/// Retient une équipe par combat ; les `distinct` premiers se partagent les personnages.
pub fn settle(plans: &mut [NodePlan], distinct: usize) {
    pick(&mut plans[..distinct]);
    for p in &mut plans[distinct..] {
        p.pick = (!p.ranked.is_empty()).then_some(0);
    }
}

thread_local! {
    /// Vrai dans un fil déjà lancé par `parallel`.
    static BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Applique une fonction à une liste sur tous les cœurs, en gardant l'ordre.
/// Un appel imbriqué reste sur son cœur : les autres sont déjà pris.
pub fn parallel<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    // Une page web n'a pas de fils d'exécution à partager.
    if cfg!(target_family = "wasm") || BUSY.get() {
        return items.iter().map(f).collect();
    }
    let n = std::thread::available_parallelism().map_or(2, |n| n.get()).min(12);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out: Vec<(usize, R)> = std::thread::scope(|s| {
        let work: Vec<_> = (0..n)
            .map(|_| {
                s.spawn(|| {
                    BUSY.set(true);
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(x) = items.get(i) else { return mine };
                        mine.push((i, f(x)));
                    }
                })
            })
            .collect();
        work.into_iter().flat_map(|w| w.join().expect("essai interrompu")).collect()
    });
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, r)| r).collect()
}

/// Répartition qui minimise le temps total, sans personnage en double.
fn pick(plans: &mut [NodePlan]) {
    fn go(plans: &[NodePlan], n: usize, used: &mut Vec<u32>, cost: f64, now: &mut Vec<Option<usize>>, best: &mut (f64, Vec<Option<usize>>)) {
        if cost >= best.0 {
            return;
        }
        if n == plans.len() {
            *best = (cost, now.clone());
            return;
        }
        for (i, t) in plans[n].ranked.iter().enumerate() {
            if t.team.iter().any(|c| used.contains(c)) {
                continue;
            }
            let k = used.len();
            used.extend(&t.team);
            now.push(Some(i));
            go(plans, n + 1, used, cost + t.cost, now, best);
            now.pop();
            used.truncate(k);
        }
        // Aucune équipe : très coûteux, seulement en dernier recours.
        now.push(None);
        go(plans, n + 1, used, cost + 100_000.0, now, best);
        now.pop();
    }
    let mut best = (f64::MAX, vec![None; plans.len()]);
    go(plans, 0, &mut Vec::new(), 0.0, &mut Vec::new(), &mut best);
    for (p, i) in plans.iter_mut().zip(best.1) {
        p.pick = i;
    }
}

/// Build recommandé d'un personnage que le joueur n'a pas (ou pas encore importé).
pub fn stand_in(ctx: &Context, id: u32) -> Option<Build> {
    model(ctx.data, ctx.kits.character(id)?, Tier::Recommended, None, 3.0)
}
