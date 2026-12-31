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

mod odds;
mod search;
mod teams;

use odds::Start;
pub use search::Share;
use search::{apply, lend, tidy, twin, Job, Lab};
pub use teams::{settle, NodePlan, TeamResult};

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
    /// Dégâts pour 100 de valeur d'action.
    pub rate: f64,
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

/// Une équipe jouée avec l'effet qui lui réussit le mieux.
struct Study {
    choice: Option<u32>,
    played: Played,
    /// Façons de jouer les plus rapides.
    styles: Vec<Style>,
    count: u32,
}

impl Context<'_> {
    pub fn team(&self, builds: &[Build]) -> Option<Vec<Fighter>> {
        builds.iter().map(|b| fighter(self.data, b)).collect()
    }

    /// Joue l'équipe, avec l'effet au choix le plus favorable. Rapide.
    pub fn play(&self, node: &Node, builds: &[Build]) -> Option<(Played, Option<u32>, Vec<ChoiceReport>)> {
        let (first, choices) = self.study(node, &self.team(builds)?)?;
        Some((first.played, first.choice, choices))
    }

    fn study(&self, node: &Node, team: &[Fighter]) -> Option<(Study, Vec<ChoiceReport>)> {
        let options: Vec<Option<u32>> =
            if node.choices.is_empty() { vec![None] } else { node.choices.iter().map(|c| Some(*c)).collect() };
        let mut best: Option<Study> = None;
        let mut all = Vec::new();
        for choice in options {
            let fight = self.rotations.fight(node, choice, self.data.library);
            let bench = Bench::new(&fight, self.data.library);
            let (played, styles) = bench.study(team)?;
            if let Some(id) = choice {
                all.push(ChoiceReport { id, clear: played.clear });
            }
            if best.as_ref().is_none_or(|b| played.clear < b.played.clear) {
                best = Some(Study { choice, played, styles, count: bench.count.get() });
            }
        }
        Some((best?, all))
    }

    /// Équipe où un personnage en remplace un autre, si la simulation sait la jouer.
    fn with(&self, builds: &[Build], swap: &(usize, &Build)) -> Option<Vec<Fighter>> {
        let mut all = builds.to_vec();
        all[swap.0] = swap.1.clone();
        self.team(&all).filter(|t| t.iter().all(|f| f.covered))
    }

    /// Une part de l'analyse, à réunir avec les autres dans `analyse` : un essai
    /// sur `of`, à partir du rang `part`.
    pub fn share(&self, node: &Node, builds: &[Build], roster: &[Build], part: usize, of: usize) -> Option<Share> {
        let team = self.team(builds)?;
        let (Study { choice, played: base, styles, .. }, _) = self.study(node, &team)?;
        let fight = self.rotations.fight(node, choice, self.data.library);
        let bench = Bench::new(&fight, self.data.library);
        let mut lab = Lab { ctx: self, bench: &bench, builds, team, styles, base, jobs: Vec::new(), advices: Vec::new() };
        Some(lab.share(roster, part, of.max(1)))
    }

    /// Analyse complète. `roster` : tous les personnages du joueur ; `shares` : les
    /// parts déjà jouées, s'il y en a. Ce qui manque est joué ici.
    pub fn analyse(&self, node: &Node, builds: &[Build], roster: &[Build], shares: &[Share]) -> Option<Report> {
        let team = self.team(builds)?;
        let (Study { choice, played: base, styles, count }, choices) = self.study(node, &team)?;
        let fight = self.rotations.fight(node, choice, self.data.library);
        let bench = Bench::new(&fight, self.data.library);
        bench.count.set(count);
        let mut lab = Lab { ctx: self, bench: &bench, builds, team, styles, base, jobs: Vec::new(), advices: Vec::new() };
        let wants = lab.run(roster, shares);
        let findings = lab.findings(node);
        let Lab { base, mut advices, team, styles, .. } = lab;

        advices.sort_by(|a, b| (b.gain / b.effort.cost()).total_cmp(&(a.gain / a.effort.cost())));
        let advices = tidy(advices);
        let plan = self.plan(&bench, builds, &advices, &styles);
        let (odds, fights) = self.odds(&bench, builds, &team, &advices, roster, shares.iter().find_map(|s| s.start.clone()));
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
                rate: t.total / o.time.max(1.0) * 100.0,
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

/// Build recommandé d'un personnage que le joueur n'a pas (ou pas encore importé).
pub fn stand_in(ctx: &Context, id: u32) -> Option<Build> {
    model(ctx.data, ctx.kits.character(id)?, Tier::Recommended, None, 3.0)
}
