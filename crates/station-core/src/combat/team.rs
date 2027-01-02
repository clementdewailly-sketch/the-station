//! Joue une équipe contre un combat, en cherchant la meilleure façon de jouer.

use super::engine::{Outcome, Sim};
use super::lang::{Library, Role};
use super::setup::{Fight, Fighter, Style};

/// Retard des ennemis à leur arrivée et PV : un vrai combat ne tombe jamais
/// deux fois pareil, on joue donc plusieurs variantes et on fait la moyenne.
const VARIANTS: [(f64, f64); 9] = [
    (0.8, 1.0),
    (1.0, 1.0),
    (0.6, 1.0),
    (0.9, 0.93),
    (0.7, 1.07),
    (1.0, 1.1),
    (0.6, 0.9),
    (0.8, 1.04),
    (0.8, 0.96),
];

/// Variantes moins bonnes qu'avant, au-delà desquelles un essai ne vaut plus rien.
const WORSE: u32 = 3;

/// Écart sous lequel deux temps se valent.
const SAME: f64 = 1.002;

/// Ce temps est-il au moins aussi bon qu'avant, à une broutille près ?
pub fn holds(now: f64, old: f64) -> bool {
    now < old * SAME
}

/// Résultat retenu pour une équipe.
#[derive(Debug, Clone)]
pub struct Played {
    pub style: Style,
    /// Combat représentatif.
    pub outcome: Outcome,
    /// Valeur d'action moyenne pour tout vaincre.
    pub clear: f64,
    /// Temps de chaque variante, dans le même ordre pour toutes les équipes.
    pub runs: Vec<f64>,
}

impl Played {
    /// Écart entre la pire et la meilleure variante à PV normaux.
    pub fn spread(&self) -> f64 {
        let v = &self.runs[..self.runs.len().min(3)];
        v.iter().copied().fold(0.0, f64::max) - v.iter().copied().fold(f64::MAX, f64::min)
    }
}

/// Banc d'essai : un combat, et les façons de jouer à comparer.
pub struct Bench<'a> {
    pub fight: &'a Fight,
    pub lib: &'a Library,
    /// Nombre de combats comparés jusqu'ici.
    pub count: std::cell::Cell<u32>,
}

impl<'a> Bench<'a> {
    pub fn new(fight: &'a Fight, lib: &'a Library) -> Self {
        Self { fight, lib, count: 0.into() }
    }

    /// Compte `n` combats de plus parmi les combats comparés.
    fn seen(&self, n: usize) {
        self.count.set(self.count.get() + n as u32);
    }

    /// Joue un combat, sans le finir s'il dépasse `stop` : son temps vaut alors `f64::MAX`.
    fn until(&self, team: &[Fighter], style: Style, stop: f64) -> Outcome {
        self.seen(1);
        // La marge évite qu'un arrondi écarte une égalité.
        Sim::new(self.fight, team, &self.lib.names, style, false).until(stop + 1e-6).run()
    }

    /// Joue l'équipe d'une façon donnée, sur toutes les variantes.
    pub fn with(&self, team: &[Fighter], style: Style) -> Played {
        self.finish(team, style, None, f64::INFINITY).expect("sans limite")
    }

    /// Même chose ; `had` : les premières variantes, si elles sont déjà jouées.
    /// Rien si le total des temps dépasse `limit`.
    fn finish(&self, team: &[Fighter], style: Style, had: Option<[Outcome; 2]>, limit: f64) -> Option<Played> {
        let mut outcome = None;
        let mut runs = Vec::with_capacity(VARIANTS.len());
        let mut had = had.into_iter().flatten();
        let mut total = 0.0;
        for (k, (foe_delay, foe_hp)) in VARIANTS.into_iter().enumerate() {
            let o = match had.next() {
                Some(o) => {
                    self.seen(1);
                    o
                }
                None => self.until(team, Style { foe_delay, foe_hp, ..style }, (limit - total) * foe_hp),
            };
            // Ramené aux PV normaux pour comparer des variantes entre elles.
            let t = o.clear_time / foe_hp;
            total += t;
            if o.clear_time == f64::MAX || total > limit + 1e-6 {
                self.seen(VARIANTS.len() - k - 1);
                return None;
            }
            runs.push(t);
            outcome.get_or_insert(o);
        }
        let clear = runs.iter().sum::<f64>() / runs.len() as f64;
        Some(Played { style, outcome: outcome.unwrap_or_default(), clear, runs })
    }

    /// Meilleur résultat parmi quelques façons de jouer, avec leurs premières
    /// variantes si elles sont déjà jouées.
    fn top(&self, team: &[Fighter], styles: impl Iterator<Item = (Style, Option<[Outcome; 2]>)>) -> Option<Played> {
        let mut top: Option<Played> = None;
        for (style, had) in styles {
            let limit = top.as_ref().map_or(f64::INFINITY, |t| t.runs.iter().sum());
            if let Some(p) = self.finish(team, style, had, limit) {
                if top.as_ref().is_none_or(|t| p.clear < t.clear) {
                    top = Some(p);
                }
            }
        }
        top
    }

    /// Meilleur résultat parmi quelques façons de jouer.
    pub fn best(&self, team: &[Fighter], styles: &[Style]) -> Option<Played> {
        self.top(team, styles.iter().map(|s| (*s, None)))
    }

    /// Comme `best`, face à une équipe déjà mesurée. Une façon de jouer est
    /// abandonnée dès qu'elle ne peut plus donner un conseil : trop de variantes
    /// moins bonnes qu'avant, ou un total déjà plus long que la meilleure.
    pub fn rival(&self, team: &[Fighter], styles: &[Style], base: &Played) -> Option<Played> {
        let mut top: Option<Played> = None;
        let first = styles.iter().filter(|s| **s == base.style);
        'next: for style in first.chain(styles.iter().filter(|s| **s != base.style)) {
            let limit = top.as_ref().map_or(f64::MAX, |t| t.runs.iter().sum());
            let (mut outcome, mut runs, mut total, mut worse) = (None, Vec::with_capacity(VARIANTS.len()), 0.0, 0);
            for ((foe_delay, foe_hp), old) in VARIANTS.into_iter().zip(&base.runs) {
                // Plus aucune variante à perdre : celle-ci doit battre l'ancienne.
                let must = if worse == WORSE { *old * SAME } else { f64::MAX };
                let o = self.until(team, Style { foe_delay, foe_hp, ..*style }, must.min(limit - total) * foe_hp);
                let t = o.clear_time / foe_hp;
                total += t;
                worse += !holds(t, *old) as u32;
                if total >= limit || worse > WORSE {
                    continue 'next;
                }
                runs.push(t);
                outcome.get_or_insert(o);
            }
            let clear = total / runs.len() as f64;
            top = Some(Played { style: *style, outcome: outcome.unwrap_or_default(), clear, runs });
        }
        top
    }

    /// Façons de jouer les plus rapides, de la meilleure à la moins bonne, avec
    /// leurs deux premières variantes.
    fn fastest(&self, team: &[Fighter], keep: usize) -> Vec<(Style, [Outcome; 2])> {
        let mut all: Vec<(f64, Style, [Outcome; 2])> = Vec::with_capacity(keep + 1);
        for s in styles(team) {
            let worst = if all.len() == keep { all[keep - 1].0 } else { f64::INFINITY };
            let play = |k: usize, stop: f64| {
                let (foe_delay, foe_hp) = VARIANTS[k];
                self.until(team, Style { foe_delay, foe_hp, ..s }, stop)
            };
            let first = play(0, worst);
            if first.clear_time == f64::MAX {
                self.seen(1);
                continue;
            }
            let second = play(1, worst - first.clear_time);
            let sum = first.clear_time + second.clear_time;
            // À égalité, la première essayée reste devant.
            let at = all.partition_point(|x| x.0 <= sum);
            if at < keep && second.clear_time < f64::MAX {
                all.insert(at, (sum, s, [first, second]));
                all.truncate(keep);
            }
        }
        all.into_iter().map(|(_, s, o)| (s, o)).collect()
    }

    /// Cherche la meilleure façon de jouer, puis fait la moyenne des variantes.
    pub fn play(&self, team: &[Fighter]) -> Option<Played> {
        self.study(team).map(|(p, _)| p)
    }

    /// Même chose, avec les façons de jouer comparées, de la meilleure à la moins bonne.
    pub fn study(&self, team: &[Fighter]) -> Option<(Played, Vec<Style>)> {
        let found = self.fastest(team, 3);
        let kept = found.iter().map(|f| f.0).collect();
        Some((self.top(team, found.into_iter().map(|(s, had)| (s, Some(had))))?, kept))
    }

    /// Estimation rapide, pour trier un grand nombre d'équipes.
    pub fn quick(&self, team: &[Fighter]) -> f64 {
        self.glance(team, f64::INFINITY).map_or(f64::MAX, |(t, _)| t)
    }

    /// Même estimation, avec la façon de jouer qui l'a donnée. Au-delà de `stop`,
    /// le temps vaut `f64::MAX`.
    pub fn glance(&self, team: &[Fighter], stop: f64) -> Option<(f64, Style)> {
        let ways = carries(team)
            .into_iter()
            .flat_map(|carry| [1.0, 0.0].map(|reserve| Style { carry, reserve, hold: false, cue: [None; 4], wait: Default::default(), foe_delay: 0.8, foe_hp: 1.0, finish: false }));
        self.quickest(team, ways, 1, stop).into_iter().next()
    }

    /// Les `keep` façons de jouer les plus rapides sur une seule partie, et leur temps.
    pub fn quickest(&self, team: &[Fighter], ways: impl IntoIterator<Item = Style>, keep: usize, stop: f64) -> Vec<(f64, Style)> {
        let mut top: Vec<(f64, Style)> = Vec::with_capacity(keep + 1);
        for s in ways {
            let worst = if top.len() == keep { top[keep - 1].0 } else { f64::INFINITY };
            let t = self.until(team, s, worst.min(stop)).clear_time;
            let at = top.partition_point(|x| x.0 <= t);
            if at < keep {
                top.insert(at, (t, s));
                top.truncate(keep);
            }
        }
        top
    }

    /// Temps d'une seule partie, `f64::MAX` au-delà de `stop`.
    pub fn once(&self, team: &[Fighter], style: Style, stop: f64) -> f64 {
        self.until(team, style, stop).clear_time
    }
}

/// Personnages que l'équipe peut mettre en avant.
pub fn carries(team: &[Fighter]) -> Vec<usize> {
    for role in [Role::Dps, Role::Sub] {
        let v: Vec<usize> = (0..team.len()).filter(|&i| team[i].role == role).collect();
        if !v.is_empty() {
            return v;
        }
    }
    (0..team.len()).collect()
}

/// Façons de jouer à essayer pour une équipe.
pub fn styles(team: &[Fighter]) -> Vec<Style> {
    let mut out = Vec::new();
    for carry in carries(team) {
        for reserve in [0.0, 1.0, 2.0] {
            for hold in [false, true] {
                out.push(Style { carry, reserve, hold, cue: [None; 4], wait: Default::default(), foe_delay: VARIANTS[0].0, foe_hp: 1.0, finish: false });
            }
        }
    }
    out
}
