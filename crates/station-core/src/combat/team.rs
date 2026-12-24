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

/// Ce temps est-il au moins aussi bon qu'avant, à une broutille près ?
pub fn holds(now: f64, old: f64) -> bool {
    now < old * 1.002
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

    fn one(&self, team: &[Fighter], style: Style) -> Outcome {
        self.count.set(self.count.get() + 1);
        Sim::new(self.fight, team, &self.lib.names, style, false).run()
    }

    /// Joue l'équipe d'une façon donnée, sur toutes les variantes.
    pub fn with(&self, team: &[Fighter], style: Style) -> Played {
        self.finish(team, style, None)
    }

    /// Même chose ; `had` : les premières variantes, si elles sont déjà jouées.
    fn finish(&self, team: &[Fighter], style: Style, had: Option<[Outcome; 2]>) -> Played {
        let mut outcome = None;
        let mut runs = Vec::with_capacity(VARIANTS.len());
        let mut had = had.into_iter().flatten();
        for (foe_delay, foe_hp) in VARIANTS {
            let o = match had.next() {
                Some(o) => {
                    self.count.set(self.count.get() + 1);
                    o
                }
                None => self.one(team, Style { foe_delay, foe_hp, ..style }),
            };
            // Ramené aux PV normaux pour comparer des variantes entre elles.
            runs.push(o.clear_time / foe_hp);
            outcome.get_or_insert(o);
        }
        let clear = runs.iter().sum::<f64>() / runs.len() as f64;
        Played { style, outcome: outcome.unwrap_or_default(), clear, runs }
    }

    /// Meilleur résultat parmi quelques façons de jouer.
    pub fn best(&self, team: &[Fighter], styles: &[Style]) -> Option<Played> {
        styles.iter().map(|s| self.with(team, *s)).min_by(|a, b| a.clear.total_cmp(&b.clear))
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
                let o = self.one(team, Style { foe_delay, foe_hp, ..*style });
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
        let mut all: Vec<(f64, Style, [Outcome; 2])> = styles(team)
            .into_iter()
            .map(|s| {
                let o = [VARIANTS[0], VARIANTS[1]].map(|(foe_delay, foe_hp)| self.one(team, Style { foe_delay, foe_hp, ..s }));
                (o[0].clear_time + o[1].clear_time, s, o)
            })
            .collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.into_iter().take(keep).map(|(_, s, o)| (s, o)).collect()
    }

    /// Cherche la meilleure façon de jouer, puis fait la moyenne des variantes.
    pub fn play(&self, team: &[Fighter]) -> Option<Played> {
        self.study(team).map(|(p, _)| p)
    }

    /// Même chose, avec les façons de jouer comparées, de la meilleure à la moins bonne.
    pub fn study(&self, team: &[Fighter]) -> Option<(Played, Vec<Style>)> {
        let found = self.fastest(team, 3);
        let kept = found.iter().map(|f| f.0).collect();
        let played = found.into_iter().map(|(s, had)| self.finish(team, s, Some(had)));
        Some((played.min_by(|a, b| a.clear.total_cmp(&b.clear))?, kept))
    }

    /// Estimation rapide, pour trier un grand nombre d'équipes.
    pub fn quick(&self, team: &[Fighter]) -> f64 {
        self.glance(team).map_or(f64::MAX, |(t, _)| t)
    }

    /// Même estimation, avec la façon de jouer qui l'a donnée.
    pub fn glance(&self, team: &[Fighter]) -> Option<(f64, Style)> {
        carries(team)
            .into_iter()
            .flat_map(|carry| [1.0, 0.0].map(|reserve| Style { carry, reserve, hold: false, cue: [None; 4], foe_delay: 0.8, foe_hp: 1.0, finish: false }))
            .map(|s| (self.one(team, s).clear_time, s))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Temps d'une seule partie.
    pub fn once(&self, team: &[Fighter], style: Style) -> f64 {
        self.one(team, style).clear_time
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
                out.push(Style { carry, reserve, hold, cue: [None; 4], foe_delay: VARIANTS[0].0, foe_hp: 1.0, finish: false });
            }
        }
    }
    out
}
