//! Loi de probabilité des sous-stats : ce que vaut une relique tirée au hasard,
//! ou une relique pas encore montée une fois au niveau maximal.
//!
//! Tout est exact (convolutions), rien n'est tiré au sort : deux calculs
//! donnent toujours le même résultat.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Poids d'apparition des sous-stats, dans l'ordre de [`super::SUBS`]. Relevés
/// par la communauté (repris par Fribbels hsr-optimizer), non publiés par le jeu.
pub const LINE_WEIGHTS: [f64; 12] = [10.0, 10.0, 10.0, 10.0, 10.0, 10.0, 4.0, 6.0, 6.0, 8.0, 8.0, 8.0];

/// Une relique 5★ sur cinq arrive avec quatre sous-stats, les autres avec trois.
pub const FOUR_LINES: f64 = 0.2;

/// Valeur d'un jet selon son palier, le plus bas valant 1.
pub const QUALITY: [f64; 3] = [1.0, 1.125, 1.25];

/// Finesse du calcul, en jets.
const STEP: f64 = 0.02;

/// Répartition des jets utiles d'une relique au niveau maximal.
#[derive(Debug, Clone)]
pub struct Dist {
    /// Probabilité de chaque valeur, par pas de [`STEP`].
    p: Vec<f64>,
}

impl Dist {
    fn at(x: f64) -> Self {
        let mut p = vec![0.0; (x / STEP).round() as usize + 1];
        *p.last_mut().unwrap() = 1.0;
        Self { p }
    }

    /// Ajoute un tirage : chaque `(valeur, probabilité)` possible.
    fn plus(&self, roll: &[(usize, f64)]) -> Self {
        let far = roll.iter().map(|r| r.0).max().unwrap_or(0);
        let mut p = vec![0.0; self.p.len() + far];
        for (i, a) in self.p.iter().enumerate().filter(|(_, a)| **a > 0.0) {
            for (j, b) in roll {
                p[i + j] += a * b;
            }
        }
        Self { p }
    }

    fn add(&mut self, other: &Dist, share: f64) {
        if self.p.len() < other.p.len() {
            self.p.resize(other.p.len(), 0.0);
        }
        for (a, b) in self.p.iter_mut().zip(&other.p) {
            *a += b * share;
        }
    }

    fn empty() -> Self {
        Self { p: Vec::new() }
    }

    pub fn mean(&self) -> f64 {
        self.p.iter().enumerate().map(|(i, p)| i as f64 * STEP * p).sum()
    }

    /// Probabilité de dépasser strictement `x`.
    pub fn above(&self, x: f64) -> f64 {
        let from = ((x / STEP).round() + 1.0).max(0.0) as usize;
        // « + 0.0 » : une somme vide vaut -0 en Rust.
        self.p.iter().skip(from).sum::<f64>().min(1.0) + 0.0
    }

    /// Gain moyen par rapport à `x`, en comptant zéro quand on fait moins bien.
    pub fn excess(&self, x: f64) -> f64 {
        self.p.iter().enumerate().map(|(i, p)| (i as f64 * STEP - x).max(0.0) * p).sum()
    }

    /// Valeur dépassée par une part `1 - q` des reliques.
    pub fn quantile(&self, q: f64) -> f64 {
        let mut sum = 0.0;
        for (i, p) in self.p.iter().enumerate() {
            sum += p;
            if sum >= q {
                return i as f64 * STEP;
            }
        }
        self.p.len().saturating_sub(1) as f64 * STEP
    }
}

/// Un jet sur une ligne d'intérêt `w`.
fn roll(w: f64, share: f64, out: &mut Vec<(usize, f64)>) {
    for q in QUALITY {
        let at = (w * q / STEP).round() as usize;
        match out.iter_mut().find(|r| r.0 == at) {
            Some(r) => r.1 += share / 3.0,
            None => out.push((at, share / 3.0)),
        }
    }
}

/// Une amélioration : tombe au hasard sur une des lignes.
fn upgrade(lines: &[f64]) -> Vec<(usize, f64)> {
    let mut out = Vec::with_capacity(12);
    for w in lines {
        roll(*w, 1.0 / lines.len() as f64, &mut out);
    }
    out
}

/// Probabilité de chaque groupe de quatre sous-stats, réuni par intérêts.
fn groups(weights: &[f64; 12], main: Option<usize>) -> HashMap<[u16; 4], f64> {
    fn walk(w: &[f64; 12], used: u16, left: f64, p: f64, got: &mut Vec<u16>, out: &mut HashMap<[u16; 4], f64>) {
        if got.len() == 4 {
            let mut key = [got[0], got[1], got[2], got[3]];
            key.sort_unstable();
            *out.entry(key).or_default() += p;
            return;
        }
        for i in (0..12).filter(|i| used & (1 << i) == 0) {
            got.push((w[i] * 1000.0).round() as u16);
            walk(w, used | 1 << i, left - LINE_WEIGHTS[i], p * LINE_WEIGHTS[i] / left, got, out);
            got.pop();
        }
    }
    let mut out = HashMap::new();
    let used = main.map_or(0, |m| 1 << m);
    let left = LINE_WEIGHTS.iter().sum::<f64>() - main.map_or(0.0, |m| LINE_WEIGHTS[m]);
    walk(weights, used, left, 1.0, &mut Vec::with_capacity(4), &mut out);
    out
}

type Key = ([u16; 12], u8);

/// Reliques 5★ neuves montées à +15, pour un intérêt donné de chaque
/// sous-stat. `main` : la stat principale, absente des sous-stats.
pub fn fresh(weights: &[f64; 12], main: Option<usize>) -> Arc<Dist> {
    static KNOWN: OnceLock<Mutex<HashMap<Key, Arc<Dist>>>> = OnceLock::new();
    let key = (weights.map(|w| (w * 1000.0).round() as u16), main.map_or(12, |m| m as u8));
    let known = KNOWN.get_or_init(Default::default);
    if let Some(d) = known.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return d.clone();
    }
    let mut out = Dist::empty();
    let mut all: Vec<_> = groups(weights, main).into_iter().collect();
    all.sort_unstable_by_key(|g| g.0);
    for (g, p) in all {
        let lines = g.map(|w| w as f64 / 1000.0);
        let mut d = Dist::at(0.0);
        for w in lines {
            let mut r = Vec::with_capacity(3);
            roll(w, 1.0, &mut r);
            d = d.plus(&r);
        }
        let up = upgrade(&lines);
        for _ in 0..4 {
            d = d.plus(&up);
        }
        out.add(&d, p * (1.0 - FOUR_LINES));
        out.add(&d.plus(&up), p * FOUR_LINES);
    }
    let out = Arc::new(out);
    known.lock().unwrap_or_else(|e| e.into_inner()).insert(key, out.clone());
    out
}

/// Probabilité de chaque sous-stat d'être la prochaine à apparaître.
pub fn next_line(lines: &[usize], main: Option<usize>) -> [f64; 12] {
    let mut p = LINE_WEIGHTS;
    for i in lines.iter().copied().chain(main) {
        p[i] = 0.0;
    }
    let total: f64 = p.iter().sum();
    p.map(|x| if total > 0.0 { x / total } else { 0.0 })
}

/// Suite possible d'une relique : `have` jets utiles déjà acquis, sous-stats
/// visibles `lines`, et `left` améliorations à venir. `scale` : taille d'un jet
/// par rapport à une relique 5★.
pub fn onward(weights: &[f64; 12], main: Option<usize>, lines: &[usize], have: f64, left: u32, scale: f64) -> Dist {
    let w = weights.map(|x| x * scale);
    if left == 0 {
        return Dist::at(have);
    }
    if lines.len() >= 4 {
        let up = upgrade(&lines.iter().map(|i| w[*i]).collect::<Vec<_>>());
        return (0..left).fold(Dist::at(have), |d, _| d.plus(&up));
    }
    // La prochaine amélioration révèle d'abord une sous-stat.
    let mut out = Dist::empty();
    for (i, p) in next_line(lines, main).into_iter().enumerate().filter(|(_, p)| *p > 0.0) {
        let mut more = lines.to_vec();
        more.push(i);
        for q in QUALITY {
            out.add(&onward(weights, main, &more, have + w[i] * q, left - 1, scale), p / 3.0);
        }
    }
    out
}
