//! Répartition des reliques entre les personnages.
//!
//! Le nombre de répartitions possibles est immense. On part de la situation du
//! joueur et d'une distribution par ordre de priorité, puis on améliore chacune
//! par échanges jusqu'à ce que plus aucun échange n'en vaille la peine. Le
//! résultat n'est jamais moins bon que ce que le joueur porte déjà.

use super::value::{Profile, Rank, Rel};

/// Équipement d'un personnage : numéro de relique par emplacement.
pub type Worn = [Option<usize>; 6];

/// Gain minimal, en jets, pour déplacer une relique.
const MOVE: f64 = 0.5;
/// Coût, en jets, de chaque amélioration qu'il reste à payer sur une relique :
/// à valeur égale, celle qui est déjà montée est préférée.
const TO_LEVEL: f64 = 0.2;
/// Part de la perte des autres ajoutée au prix d'un échange : évite de
/// déshabiller un personnage pour un gain à peine supérieur.
const HARM: f64 = 0.15;
/// Reliques essayées par emplacement et par ensemble.
const KEEP: usize = 4;
const ROUNDS: usize = 12;

pub struct Pool<'a> {
    pub chars: &'a [Profile],
    pub rels: &'a [Rel],
    /// Valeur de chaque relique pour chaque personnage : `alone[c][r]`.
    alone: Vec<Vec<f64>>,
    /// Reliques par emplacement.
    by_slot: [Vec<usize>; 6],
}

#[derive(Clone)]
struct State {
    worn: Vec<Worn>,
    owner: Vec<Option<usize>>,
    value: Vec<f64>,
}

impl<'a> Pool<'a> {
    pub fn new(chars: &'a [Profile], rels: &'a [Rel]) -> Self {
        let alone = chars.iter().map(|c| rels.iter().map(|r| c.alone(r) - TO_LEVEL * r.left as f64).collect()).collect();
        let mut by_slot: [Vec<usize>; 6] = Default::default();
        for (i, r) in rels.iter().enumerate() {
            by_slot[r.slot].push(i);
        }
        Self { chars, rels, alone, by_slot }
    }

    pub fn value(&self, c: usize, worn: &Worn) -> f64 {
        let alone: f64 = worn.iter().flatten().map(|r| self.alone[c][*r]).sum();
        let p = &self.chars[c];
        alone
            + p.sets_value(&worn.map(|r| r.map(|r| self.rels[r].set)))
            + p.goals_value(&worn.map(|r| r.map(|r| &self.rels[r])))
    }

    fn state(&self, worn: Vec<Worn>) -> State {
        let mut owner = vec![None; self.rels.len()];
        for (c, w) in worn.iter().enumerate() {
            for r in w.iter().flatten() {
                owner[*r] = Some(c);
            }
        }
        let value = worn.iter().enumerate().map(|(c, w)| self.value(c, w)).collect();
        State { worn, owner, value }
    }

    /// Valeur d'ensemble, moins un petit coût par relique déplacée.
    fn worth(&self, s: &State, start: &[Worn]) -> f64 {
        let value: f64 = s.value.iter().zip(self.chars).map(|(v, c)| v * c.weight).sum();
        let moved = s.worn.iter().zip(start).flat_map(|(a, b)| a.iter().zip(b)).filter(|(a, b)| a != b && a.is_some()).count();
        value - MOVE * moved as f64
    }

    /// Meilleur équipement pour `c`, chaque relique ayant un prix (`None` :
    /// indisponible).
    fn best(&self, c: usize, price: &[Option<f64>]) -> (f64, Worn) {
        let p = &self.chars[c];
        let w = p.weight.max(1e-6);
        let net = |r: usize| price[r].map(|x| self.alone[c][r] - x / w);
        let pays = |worn: &Worn| {
            worn.iter().flatten().map(|r| price[*r].unwrap_or(0.0)).sum::<f64>() / w
        };
        // Les meilleures par emplacement, tous ensembles confondus puis par
        // ensemble utile.
        let mut any: [Vec<(f64, usize)>; 6] = Default::default();
        let mut sets: [Vec<(u32, Vec<(f64, usize)>)>; 6] = Default::default();
        for slot in 0..6 {
            let mut all: Vec<(f64, usize)> = self.by_slot[slot].iter().filter_map(|r| Some((net(*r)?, *r))).collect();
            all.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            any[slot] = all.iter().take(KEEP).copied().collect();
            for x in &all {
                let set = self.rels[x.1].set;
                if !p.wanted.contains(&set) {
                    continue;
                }
                match sets[slot].iter_mut().find(|s| s.0 == set) {
                    Some(s) if s.1.len() < KEEP => s.1.push(*x),
                    Some(_) => {}
                    None => sets[slot].push((set, vec![*x])),
                }
            }
        }
        let from = |slot: usize, set: Option<u32>| -> &[(f64, usize)] {
            match set {
                None => &any[slot],
                Some(id) => sets[slot].iter().find(|s| s.0 == id).map_or(&[], |s| s.1.as_slice()),
            }
        };

        // Façons de réunir les ensembles.
        let mut cavern: Vec<[Option<u32>; 4]> = vec![[None; 4]];
        const SPLITS: [[bool; 4]; 6] = [
            [true, true, false, false],
            [true, false, true, false],
            [true, false, false, true],
            [false, true, true, false],
            [false, true, false, true],
            [false, false, true, true],
        ];
        let mut push = |x: [Option<u32>; 4]| {
            if !cavern.contains(&x) {
                cavern.push(x);
            }
        };
        for (s, _) in &p.sets {
            if let [one] = s.as_slice() {
                push([Some(*one); 4]);
            }
            for (i, a) in s.iter().enumerate() {
                for split in SPLITS {
                    push(split.map(|x| x.then_some(*a)));
                    for b in &s[i + 1..] {
                        push(split.map(|x| Some(if x { *a } else { *b })));
                    }
                }
            }
        }
        let mut planar: Vec<Option<u32>> = vec![None];
        planar.extend(p.ornaments.iter().map(|o| Some(o.0)));

        let mut plans: Vec<(f64, [Option<u32>; 6])> = Vec::with_capacity(cavern.len() * planar.len());
        for a in &cavern {
            for b in &planar {
                let plan = [a[0], a[1], a[2], a[3], *b, *b];
                let mut sum = 0.0;
                let mut worn: Worn = [None; 6];
                let mut ok = true;
                for slot in 0..6 {
                    match from(slot, plan[slot]).first() {
                        Some(x) => {
                            sum += x.0;
                            worn[slot] = Some(x.1);
                        }
                        None => ok &= plan[slot].is_none(),
                    }
                }
                if ok {
                    // Majorant : les stats visées ne peuvent que retirer.
                    plans.push((sum + p.sets_value(&worn.map(|r| r.map(|r| self.rels[r].set))), plan));
                }
            }
        }
        plans.sort_by(|a, b| b.0.total_cmp(&a.0));

        let mut best = (f64::MIN, [None; 6]);
        for (bound, plan) in plans {
            if bound <= best.0 {
                break;
            }
            let mut worn: Worn = std::array::from_fn(|s| from(s, plan[s]).first().map(|x| x.1));
            let mut value = self.value(c, &worn) - pays(&worn);
            // Corrige pas à pas, surtout pour atteindre la vitesse visée.
            loop {
                let mut better = None;
                for slot in 0..6 {
                    for x in from(slot, plan[slot]).iter().skip(1) {
                        let mut w2 = worn;
                        w2[slot] = Some(x.1);
                        let v = self.value(c, &w2) - pays(&w2);
                        if v > value + 1e-9 {
                            value = v;
                            better = Some(w2);
                        }
                    }
                }
                match better {
                    Some(w2) => worn = w2,
                    None => break,
                }
            }
            if value > best.0 {
                best = (value, worn);
            }
        }
        best
    }

    fn movable(&self, c: usize) -> bool {
        self.chars[c].rank != Rank::Locked
    }

    /// Ordre dans lequel les personnages sont servis.
    fn order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.chars.len()).filter(|c| self.movable(*c)).collect();
        order.sort_by(|a, b| self.chars[*b].weight.total_cmp(&self.chars[*a].weight).then(a.cmp(b)));
        order
    }

    /// Distribution par ordre de priorité, sans regarder qui porte quoi.
    fn greedy(&self, start: &[Worn]) -> State {
        let mut free = vec![Some(0.0); self.rels.len()];
        let mut worn: Vec<Worn> = vec![[None; 6]; self.chars.len()];
        for c in (0..self.chars.len()).filter(|c| !self.movable(*c)) {
            worn[c] = start[c];
            for r in start[c].iter().flatten() {
                free[*r] = None;
            }
        }
        for c in self.order() {
            worn[c] = self.best(c, &free).1;
            for r in worn[c].iter().flatten() {
                free[*r] = None;
            }
        }
        self.state(worn)
    }

    /// Essaie de donner `want` à `c` ; les reliques prises sont remplacées par
    /// celles qu'il quitte. Garde l'échange s'il vaut la peine.
    fn trade(&self, s: &mut State, c: usize, want: &Worn, start: &[Worn]) -> bool {
        let mut touched: Vec<(usize, Worn)> = vec![(c, *want)];
        let mut freed: Vec<usize> = Vec::new();
        for slot in 0..6 {
            if want[slot] == s.worn[c][slot] {
                continue;
            }
            let old = s.worn[c][slot];
            let from = want[slot].and_then(|r| s.owner[r]);
            match from {
                Some(d) => {
                    if !self.movable(d) || d == c {
                        return false;
                    }
                    if !touched.iter().any(|t| t.0 == d) {
                        touched.push((d, s.worn[d]));
                    }
                    let t = touched.iter_mut().find(|t| t.0 == d).expect("ajouté juste avant");
                    t.1[slot] = old;
                }
                None => freed.extend(old),
            }
        }
        // Une relique libérée peut encore servir à celui qui a perdu la sienne.
        let taken: Vec<usize> = want.iter().flatten().copied().collect();
        for t in touched.iter_mut().skip(1) {
            for slot in 0..6 {
                if t.1[slot] == s.worn[t.0][slot] {
                    continue;
                }
                let spare = self.by_slot[slot]
                    .iter()
                    .filter(|r| s.owner[**r].is_none() && !taken.contains(r))
                    .max_by(|a, b| self.alone[t.0][**a].total_cmp(&self.alone[t.0][**b]))
                    .copied();
                if let Some(r) = spare {
                    let mut other = t.1;
                    other[slot] = Some(r);
                    if self.value(t.0, &other) > self.value(t.0, &t.1) {
                        t.1 = other;
                    }
                }
            }
        }
        // Deux personnages ne prennent pas la même relique libre.
        let mut seen: Vec<usize> = touched.iter().flat_map(|t| t.1.iter().flatten().copied()).collect();
        let n = seen.len();
        seen.sort_unstable();
        seen.dedup();
        if seen.len() != n {
            return false;
        }

        let (mut gain, mut harm) = (0.0, 0.0);
        let mut moved = 0i32;
        let mut values = Vec::with_capacity(touched.len());
        for (d, w) in &touched {
            let v = self.value(*d, w);
            let delta = (v - s.value[*d]) * self.chars[*d].weight;
            gain += delta;
            harm += (-delta).max(0.0);
            values.push(v);
            for slot in 0..6 {
                moved += (w[slot].is_some() && w[slot] != start[*d][slot]) as i32;
                moved -= (s.worn[*d][slot].is_some() && s.worn[*d][slot] != start[*d][slot]) as i32;
            }
        }
        if gain <= MOVE * moved as f64 + HARM * harm + 1e-6 {
            return false;
        }
        for (d, _) in &touched {
            for r in s.worn[*d].iter().flatten() {
                s.owner[*r] = None;
            }
        }
        for ((d, w), v) in touched.into_iter().zip(values) {
            for r in w.iter().flatten() {
                s.owner[*r] = Some(d);
            }
            s.worn[d] = w;
            s.value[d] = v;
        }
        true
    }

    fn improve(&self, mut s: State, start: &[Worn]) -> State {
        let order = self.order();
        for _ in 0..ROUNDS {
            let mut changed = false;
            for &c in &order {
                // Prix d'une relique : ce que perd son porteur en recevant à la
                // place celle que `c` laisse.
                let price: Vec<Option<f64>> = (0..self.rels.len())
                    .map(|r| match s.owner[r] {
                        None => Some(MOVE * 0.5),
                        Some(d) if d == c => Some(0.0),
                        Some(d) if !self.movable(d) => None,
                        Some(d) => {
                            let slot = self.rels[r].slot;
                            let mut w = s.worn[d];
                            w[slot] = s.worn[c][slot];
                            let loss = (s.value[d] - self.value(d, &w)) * self.chars[d].weight;
                            Some(loss + MOVE)
                        }
                    })
                    .collect();
                let (_, want) = self.best(c, &price);
                if want != s.worn[c] && self.trade(&mut s, c, &want, start) {
                    changed = true;
                }
            }
            // Échanges deux à deux et reliques libres, un emplacement à la fois.
            for &c in &order {
                for slot in 0..6 {
                    for &r in &self.by_slot[slot] {
                        if s.owner[r] == Some(c) {
                            continue;
                        }
                        // Sans intérêt pour `c`, même avec un effet d'ensemble.
                        let have = s.worn[c][slot].map_or(0.0, |o| self.alone[c][o]);
                        if self.alone[c][r] + super::value::SET4 < have {
                            continue;
                        }
                        let mut want = s.worn[c];
                        want[slot] = Some(r);
                        changed |= self.trade(&mut s, c, &want, start);
                    }
                }
            }
            if !changed {
                break;
            }
        }
        s
    }

    /// Meilleure répartition trouvée à partir de `start`.
    pub fn solve(&self, start: &[Worn]) -> Vec<Worn> {
        let now = self.state(start.to_vec());
        let here = self.improve(now.clone(), start);
        let there = self.improve(self.greedy(start), start);
        let mut best = now;
        for s in [here, there] {
            if self.worth(&s, start) > self.worth(&best, start) + 1e-6 {
                best = s;
            }
        }
        self.settle(best, start)
    }

    /// Annule les échanges qui, une fois tout en place, n'apportent rien.
    fn settle(&self, mut s: State, start: &[Worn]) -> Vec<Worn> {
        for _ in 0..3 {
            let mut changed = false;
            for c in self.order() {
                for slot in 0..6 {
                    let Some(old) = start[c][slot].filter(|o| s.worn[c][slot] != Some(*o)) else { continue };
                    // Rendre sa relique à `c` si l'ensemble n'y perd presque rien.
                    let mut want = s.worn[c];
                    want[slot] = Some(old);
                    changed |= self.trade(&mut s, c, &want, start);
                }
            }
            if !changed {
                break;
            }
        }
        s.worn
    }
}
