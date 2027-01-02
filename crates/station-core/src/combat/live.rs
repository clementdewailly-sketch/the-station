//! Combat complet : l'équipe contre les vrais comportements des ennemis, avec
//! de vrais tirages. Cherche d'abord la meilleure façon de jouer, puis rejoue
//! le combat un grand nombre de fois.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::advice::parallel;
use super::engine::{Fall, Frame, Outcome, Sim, FULL};
use super::lang::Library;
use super::rotations::{Node, Rotations};
use super::setup::{Fight, Fighter, Style, HELD};
use super::team::carries;

/// Combats joués pour départager les façons de jouer, à chaque étape : on
/// garde le meilleur quart et on joue plus de combats.
const HEATS: [u64; 3] = [4, 12, 32];
/// Même chose pour le réglage fin des ultimes ; même nombre final, pour comparer.
const FINE: [u64; 2] = [8, 32];
/// Réglages d'ultimes ajoutés au plus, et combats neufs pour les confirmer.
const ROUNDS: usize = 3;
const PROOF: u64 = 96;
/// Affinage d'un combat précis : manches, façons de jouer essayées à chacune, meilleures dont
/// elles partent, et plus longue attente en occasions.
const REPLAYS: usize = 48;
const BROOD: usize = 48;
const PARENTS: usize = 24;
const LONGEST: usize = 14;
/// Manches sans progrès avant d'arrêter.
const PATIENCE: usize = 16;
/// Valeurs d'action jouées au plus en affinant : un combat long coûte autant de calcul que
/// plusieurs courts. Dans une page web, un seul fil calcule : on s'arrête plus tôt.
const EFFORT: f64 = if cfg!(target_family = "wasm") { 1e6 } else { 4e6 };
/// Meilleures façons de jouer rejouées pour finir, sur des combats neufs.
const FINALS: usize = 6;
/// Combats rejoués pour le résultat.
pub const FIGHTS: u64 = 400;
/// Colonnes du graphique des temps de victoire.
const BINS: usize = 24;

pub struct Duel<'a> {
    pub fight: &'a Fight,
    pub lib: &'a Library,
    pub team: &'a [Fighter],
}

/// Valeurs d'action d'un combat des Fantômes de l'apocalypse, seul mode à en donner autant ;
/// c'est aussi le nombre de points que valent les phases du boss.
const SHADOW: f64 = 2000.0;

/// Issue d'un combat, réduite à ce qui sert aux statistiques.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bout {
    pub seed: u64,
    pub won: bool,
    pub time: f64,
    /// Part des PV ennemis retirés.
    pub done: f64,
    /// Part des phases du boss vidées.
    pub stages: f64,
    /// Alliés tombés, et ce qui les a achevés.
    pub falls: Vec<Fall>,
}

impl Bout {
    pub fn new(seed: u64, o: Outcome) -> Self {
        Self { seed, won: o.cleared, time: o.time, done: o.done(), stages: o.stages, falls: o.falls }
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

/// Coût des combats déjà joués, par façon de jouer, dans l'ordre des tirages (1, 2, 3…).
type Costs = Vec<(Style, Vec<f64>)>;

impl Duel<'_> {
    pub fn run(&self, style: Style, seed: u64, film: bool) -> Outcome {
        Sim::new(self.fight, self.team, &self.lib.names, style, film).with_dice(seed).run()
    }

    pub fn many(&self, style: Style, seeds: std::ops::RangeInclusive<u64>) -> Vec<Bout> {
        let seeds: Vec<u64> = seeds.collect();
        parallel(&seeds, |&s| Bout::new(s, self.run(style, s, false)))
    }

    /// Part de victoires et coût moyen d'une façon de jouer, sur un seul cœur.
    pub fn trial(&self, style: Style, n: u64) -> (f64, f64) {
        let l: Vec<Bout> = (1..=n).map(|s| Bout::new(s, self.run(style, s, false))).collect();
        let n = n as f64;
        (l.iter().filter(|b| b.won).count() as f64 / n, l.iter().map(|b| b.cost(self.fight.limit)).sum::<f64>() / n)
    }

    /// Meilleure façon de jouer ce combat, à tirages égaux, et son coût moyen.
    pub fn style(&self) -> (Style, f64) {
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
        let mut known = Costs::new();
        let (best, cost) = self.race(left, &HEATS, &mut known);
        // Puis le moment de chaque ultime : un réglage à la fois, tant que ça aide.
        let n = self.team.len().min(4);
        let (mut tuned, mut better) = (best, cost);
        for _ in 0..ROUNDS {
            let next = (0..n * n).map(|k| {
                let mut s = tuned;
                s.cue[k / n] = Some((k % n) as u8);
                s
            });
            let (s, c) = self.race(next.collect(), &FINE, &mut known);
            if c >= better {
                break;
            }
            (tuned, better) = (s, c);
        }
        if better >= cost {
            return (best, cost);
        }
        // D'autres tirages confirment : sinon on garderait parfois un coup de chance.
        let fresh = |style| self.many(style, 501..=500 + PROOF).iter().map(|b| b.cost(self.fight.limit)).sum::<f64>();
        if fresh(tuned) < fresh(best) {
            (tuned, better)
        } else {
            (best, cost)
        }
    }

    /// Affine le moment des ultimes pour ce combat précis, comme un joueur qui le rejoue : attendre
    /// l'ultime d'un équipier, garder un peu l'un des premiers. Plusieurs décisions changent à la
    /// fois : souvent, aucune n'aide seule. Trop propre à un équipement pour servir à en comparer
    /// d'autres : voir `style`.
    pub fn polish(&self, style: Style, cost: f64) -> Style {
        let n = self.team.len().min(4);
        let mut known = Costs::new();
        // Les meilleures déjà vues, parmi celles qui ont joué tous leurs combats.
        let leaders = |known: &Costs, keep: usize| {
            let mut l: Vec<(f64, Style)> = known.iter().filter(|k| k.1.len() as u64 == HEATS[2]).map(|k| (k.1.iter().sum(), k.0)).collect();
            l.sort_by(|a, b| a.0.total_cmp(&b.0));
            l.into_iter().take(keep).map(|x| x.1).collect::<Vec<_>>()
        };
        // Toujours la même suite : le même combat donne toujours le même résultat.
        let mut rng = 0x9E37_79B9_7F4A_7C15_u64;
        let mut roll = |n: usize| {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng >> 11) as usize % n
        };
        // Une équipe qui perd presque toujours n'a pas besoin de ce degré de précision.
        let rounds = if cost < 2.0 * self.fight.limit { REPLAYS } else { REPLAYS / 8 };
        let (mut lead, mut still) = (None, 0);
        for _ in 0..rounds {
            let best = leaders(&known, PARENTS);
            still = if best.first() == lead.as_ref() { still + 1 } else { 0 };
            lead = best.first().copied();
            let spent: f64 = known.iter().flat_map(|k| &k.1).map(|c| c.min(self.fight.limit)).sum();
            if still > PATIENCE || spent > EFFORT {
                break;
            }
            let mut next = vec![best.first().copied().unwrap_or(style)];
            while next.len() < BROOD {
                let mut s = if best.is_empty() { style } else { best[roll(best.len())] };
                for _ in 0..1 + roll(3) {
                    let i = roll(n);
                    match roll(8) {
                        0 => s.reserve = roll(3) as f64,
                        1 => s.hold = !s.hold,
                        2 | 3 => s.cue[i] = [None, Some(roll(n) as u8), Some(4 + roll(n) as u8)][roll(3)],
                        _ => s.wait[i][roll(HELD)] = [0, 1 + roll(LONGEST) as u8][roll(2)],
                    }
                }
                if !next.contains(&s) {
                    next.push(s);
                }
            }
            self.race(next, &HEATS, &mut known);
        }
        // D'autres tirages départagent les finalistes : sinon on garderait un coup de chance.
        let fresh = |s: &Style| self.many(*s, 501..=500 + PROOF).iter().map(|b| b.cost(self.fight.limit)).sum::<f64>();
        let finals = [style].into_iter().chain(leaders(&known, FINALS)).map(|s| (fresh(&s), s));
        finals.min_by(|a, b| a.0.total_cmp(&b.0)).map_or(style, |x| x.1)
    }

    /// Tournoi entre façons de jouer : un quart passe à chaque manche. Un combat
    /// déjà joué (même façon, mêmes tirages) n'est jamais rejoué.
    fn race(&self, mut left: Vec<Style>, heats: &[u64], known: &mut Costs) -> (Style, f64) {
        let mut cost = f64::MAX;
        for &n in heats {
            let mut jobs: Vec<(Style, u64)> = Vec::new();
            for (i, &s) in left.iter().enumerate() {
                if !left[..i].contains(&s) {
                    let had = known.iter().find(|k| k.0 == s).map_or(0, |k| k.1.len() as u64);
                    jobs.extend((had + 1..=n).map(|seed| (s, seed)));
                }
            }
            let costs = parallel(&jobs, |&(s, seed)| Bout::new(seed, self.run(s, seed, false)).cost(self.fight.limit));
            for ((s, _), c) in jobs.into_iter().zip(costs) {
                match known.iter_mut().find(|k| k.0 == s) {
                    Some(k) => k.1.push(c),
                    None => known.push((s, vec![c])),
                }
            }
            let total = |s: &Style| {
                known.iter().find(|k| k.0 == *s).map_or(f64::MAX, |k| k.1[..n as usize].iter().fold(0.0, |a, c| a + c))
            };
            let sum: Vec<f64> = left.iter().map(total).collect();
            let mut order: Vec<usize> = (0..left.len()).collect();
            order.sort_by(|a, b| sum[*a].total_cmp(&sum[*b]));
            cost = sum[order[0]] / n as f64;
            let keep = (left.len() / 4).max(1);
            left = order[..keep].iter().map(|&i| left[i]).collect();
        }
        (left[0], cost)
    }
}

// ---------------------------------------------------------------------------
// Compte rendu
// ---------------------------------------------------------------------------

/// Ce qui fait tomber un personnage.
#[derive(Debug, Clone, Serialize)]
pub struct Killer {
    /// Ennemi ; 0 pour un effet sur la durée ou un coût en PV.
    pub foe: u32,
    pub attack: String,
    /// Part des combats où c'est arrivé.
    pub share: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Survival {
    pub id: u32,
    /// Part des combats où il tombe au moins une fois.
    pub falls: f64,
    pub killers: Vec<Killer>,
}

/// Ennemi vu dans le combat, invocations comprises.
#[derive(Debug, Clone, Serialize)]
pub struct Face {
    pub name: String,
    pub icon: String,
    pub rank: u8,
    pub weak: Vec<u8>,
    /// Règles de son script que la simulation ne reproduit pas ; absent si son
    /// comportement n'est pas connu.
    pub gaps: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Live {
    pub fights: u32,
    pub wins: u32,
    /// Temps des victoires : rapide (un sur dix), médian, lent (neuf sur dix).
    pub times: Option<[f64; 3]>,
    /// Répartition des temps de victoire : début de la première colonne, largeur, nombres.
    pub bars: Option<(f64, f64, Vec<u32>)>,
    /// Victoires sans perdre personne.
    pub clean: u32,
    /// Part des PV ennemis retirés dans une défaite typique.
    pub done: Option<f64>,
    /// Fiction pure : score médian de tous les combats, sur 40 000.
    pub score: Option<f64>,
    /// Fantômes de l'apocalypse : score médian de l'équipe, sur 4 000.
    pub shadow: Option<f64>,
    pub limit: f64,
    pub first: f64,
    /// Personnage mis en avant, et façon de jouer retenue.
    pub carry: u32,
    pub reserve: u32,
    pub hold: bool,
    pub choice: Option<u32>,
    pub team: Vec<Survival>,
    pub foes: HashMap<u32, Face>,
    /// Un combat typique, à regarder.
    pub won: bool,
    pub seed: u64,
    pub film: Vec<Frame>,
}

/// Joue l'équipe contre un combat, avec l'effet au choix qui lui réussit le mieux.
pub fn live(rot: &Rotations, lib: &Library, node: &Node, ids: &[u32], team: &[Fighter]) -> Live {
    let options: Vec<Option<u32>> =
        if node.choices.is_empty() { vec![None] } else { node.choices.iter().map(|c| Some(*c)).collect() };
    let (choice, fight, style, cost) = options
        .into_iter()
        .map(|c| {
            let fight = rot.fight(node, c, lib);
            let (style, cost) = Duel { fight: &fight, lib, team }.style();
            (c, fight, style, cost)
        })
        .min_by(|a, b| a.3.total_cmp(&b.3))
        .expect("au moins une option");
    let duel = Duel { fight: &fight, lib, team };
    let style = duel.polish(style, cost);
    // D'autres tirages que ceux qui ont choisi la façon de jouer.
    let mut bouts = duel.many(style, 1001..=1000 + FIGHTS);
    let n = bouts.len() as f64;

    let survival = |i: usize| {
        let mut by: HashMap<(u32, &str), u32> = HashMap::new();
        for b in &bouts {
            if let Some(f) = b.falls.iter().find(|f| f.ally == i) {
                *by.entry((f.by, &f.label)).or_default() += 1;
            }
        }
        let falls = by.values().sum::<u32>() as f64 / n;
        let mut killers: Vec<Killer> =
            by.into_iter().map(|((foe, a), k)| Killer { foe, attack: a.to_string(), share: k as f64 / n }).collect();
        killers.sort_by(|a, b| b.share.total_cmp(&a.share).then_with(|| a.attack.cmp(&b.attack)));
        killers.truncate(3);
        Survival { id: ids[i], falls, killers }
    };
    let survival = (0..team.len()).map(survival).collect();
    let clean = bouts.iter().filter(|b| b.won && b.falls.is_empty()).count() as u32;

    // Un combat typique : le médian de l'issue la plus fréquente.
    let wins = bouts.iter().filter(|b| b.won).count();
    let won = wins * 2 >= bouts.len();
    bouts.sort_by(|a, b| a.time.total_cmp(&b.time));
    let times: Vec<f64> = bouts.iter().filter(|b| b.won).map(|b| b.time).collect();
    let mut lost: Vec<&Bout> = bouts.iter().filter(|b| !b.won).collect();
    lost.sort_by(|a, b| a.done.total_cmp(&b.done));
    let shown = if won { bouts.iter().filter(|b| b.won).nth(wins / 2) } else { lost.get(lost.len() / 2).copied() };
    let seed = shown.map_or(1, |b| b.seed);
    let mut film = duel.run(style, seed, true).film;
    let book = fight.book.as_deref();
    film.iter_mut().for_each(|f| tidy(f, book));

    let mut foes: HashMap<u32, Face> = HashMap::new();
    let seen = film.iter().flat_map(|f| &f.state).map(|s| s.foe).chain(node.waves.iter().flat_map(|w| &w.foes).map(|f| f.0));
    for id in seen.chain(node.minions.iter().map(|f| f.0)).filter(|id| *id > 0) {
        if foes.contains_key(&id) {
            continue;
        }
        let beast = book.and_then(|b| b.beasts.get(&id));
        let face = match rot.monsters.get(&id) {
            Some(m) => Face {
                name: m.name.clone(),
                icon: m.icon.clone(),
                rank: m.rank,
                weak: m.weak.clone(),
                gaps: beast.map(|b| b.gaps.clone()),
            },
            None => {
                let Some(e) = book.and_then(|b| b.events.get(&id)) else { continue };
                Face { name: e.name.clone(), icon: String::new(), rank: 0, weak: Vec::new(), gaps: Some(Vec::new()) }
            }
        };
        foes.insert(id, face);
    }
    let at = |q: f64| times[((times.len() - 1) as f64 * q).round() as usize];
    Live {
        fights: bouts.len() as u32,
        wins: wins as u32,
        times: (!times.is_empty()).then(|| [at(0.1), at(0.5), at(0.9)]),
        bars: bars(&times),
        clean,
        done: lost.get(lost.len() / 2).map(|b| b.done),
        score: fight.fiction.then(|| {
            let mut l: Vec<f64> = bouts.iter().map(|b| b.done).collect();
            l.sort_by(f64::total_cmp);
            (l[l.len() / 2] * FULL).round()
        }),
        shadow: (fight.limit == SHADOW).then(|| {
            // 1 000 points par phase vidée, puis un par valeur d'action restante.
            let points = |b: &Bout| if b.won { 2.0 * SHADOW - b.time } else { SHADOW * b.stages };
            let mut l: Vec<f64> = bouts.iter().map(points).collect();
            l.sort_by(f64::total_cmp);
            l[l.len() / 2].round()
        }),
        limit: fight.limit,
        first: fight.first,
        carry: ids[style.carry],
        reserve: style.reserve as u32,
        hold: style.hold,
        choice,
        team: survival,
        foes,
        won,
        seed,
        film,
    }
}

/// Répartition des temps, en colonnes de largeur ronde.
fn bars(times: &[f64]) -> Option<(f64, f64, Vec<u32>)> {
    let (lo, hi) = (*times.first()?, *times.last()?);
    let width = [5.0, 10.0, 20.0, 25.0, 50.0, 100.0]
        .into_iter()
        .find(|w| ((hi / w).floor() - (lo / w).floor()) < BINS as f64)
        .unwrap_or(200.0);
    let from = (lo / width).floor() * width;
    let mut n = vec![0; ((hi - from) / width) as usize + 1];
    for t in times {
        n[((t - from) / width) as usize] += 1;
    }
    Some((from, width, n))
}

/// Allège une étape : nombres arrondis, et seulement les états qui ont un nom en jeu.
fn tidy(f: &mut Frame, book: Option<&super::book::Book>) {
    let r = |x: &mut f64| *x = (*x * 1000.0).round() / 1000.0;
    [&mut f.at, &mut f.sp, &mut f.sp_max, &mut f.punch].into_iter().for_each(r);
    f.marks.retain(|m| m.2 >= 0.5 || !matches!(m.0, "soin" | "touche"));
    f.marks.iter_mut().for_each(|m| r(&mut m.2));
    for b in &mut f.blows {
        r(&mut b.dmg);
        b.parts.iter_mut().for_each(r);
    }
    for s in &mut f.state {
        let l = [&mut s.hp, &mut s.max_hp, &mut s.shield, &mut s.energy, &mut s.tough, &mut s.max_tough, &mut s.gauge, &mut s.speed, &mut s.wait];
        l.into_iter().for_each(r);
        s.stats.iter_mut().for_each(r);
        s.effects = std::mem::take(&mut s.effects)
            .into_iter()
            // Un état interne, sans intérêt pour qui regarde.
            .filter(|e| e.0 != "MCommon_Servant")
            .filter_map(|(id, n, dur, _)| {
                let (name, kind) = book?.titles.get(&id)?;
                Some((name.clone(), n, dur, matches!(kind, 1 | 2)))
            })
            .collect();
    }
}
