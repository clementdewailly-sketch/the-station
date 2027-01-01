//! Tour des ennemis et dégâts reçus.

use super::*;

impl<'a> Sim<'a> {
    pub(super) fn foe_turn(&mut self, f: usize) {
        self.current = f;
        self.burst.iter_mut().for_each(|b| b.0 = 0.0);
        self.film("turn", f, String::new(), 0);
        self.units[f].rem = GAUGE;
        self.turn_begins(f);
        self.fire(Event::FoeTurn, f, f, 1.0, 1.0, 0.0, 0);
        let dots = self.units[f].dots.clone();
        for d in &dots {
            self.tick_dot(f, d, 1.0);
            if d.lasting() {
                self.ticking = d.id;
                self.fire(Event::DotTick, d.src, f, 1.0, 1.0, 0.0, tag::DOT | tag::element(d.el));
            }
        }
        self.units[f].dots.retain_mut(|d| {
            d.dur -= 1;
            d.dur > 0
        });
        self.tick_early(f);
        self.bury(dots.first().map_or(0, |d| d.src));
        if self.over || !self.units[f].active {
            self.current = NONE;
            self.cut();
            return;
        }
        let frozen = dots.iter().any(|d| d.scale == Scale::Break && d.el == 2 && d.mult >= 0.5);
        // Gel posé par un kit : même tour perdu que le gel d'une rupture.
        let frozen = frozen || self.units[f].effects.iter().any(|e| self.names.get(e.id).starts_with("gele"));
        if self.units[f].broken {
            self.fire(Event::Recover, f, f, 1.0, 1.0, 0.0, 0);
            self.bury(NONE);
            if self.over || !self.units[f].active {
                self.current = NONE;
                self.cut();
                return;
            }
        }
        let stay = self.units[f].stay.take();
        if self.units[f].broken && stay.is_none() {
            self.mend(f);
            self.units[f].guard = self.units[f].quirk == Quirk::Sam;
        }
        self.turn_opens(f);
        if let Some(x) = stay {
            self.units[f].rem = GAUGE * x;
        } else if frozen {
            self.units[f].rem = GAUGE * 0.5;
        } else if self.souls[f].beast.is_some() {
            self.beast_acts(f);
        } else {
            self.foe_play(f);
        }
        self.tick_holder(f);
        self.units[f].implants.retain_mut(|i| {
            i.1 -= 1;
            i.1 > 0
        });
        self.fire(Event::FoeTurnEnd, f, f, 1.0, 1.0, 0.0, 0);
        self.turn_ends(f);
        self.current = NONE;
        self.cut();
        self.bury(NONE);
        for g in self.followers(f).iter() {
            if !self.over && self.units[g].active && self.units[f].active {
                self.foe_turn(g);
            }
        }
        self.ults();
    }

    /// Actions d'un ennemi pendant son tour, dans l'ordre du jeu.
    pub(super) fn foe_play(&mut self, f: usize) {
        use Shape::{All, Blast, Single};
        let hit = |mult: f64, side: f64, shape: Shape, energy: f64| Attack { mult, side, shape, energy };
        match self.units[f].quirk {
            Quirk::None => {
                let list = self.units[f].attacks.clone();
                if list.is_empty() {
                    return;
                }
                let k = self.units[f].next_attack % list.len();
                self.units[f].next_attack += 1;
                self.foe_attack(f, list[k], "");
            }
            Quirk::Sam => {
                let n = if self.units[f].lit { 2 } else { 1 };
                for _ in 0..n {
                    if self.over || self.units[f].broken {
                        break;
                    }
                    let lit = self.units[f].lit;
                    if lit {
                        let u = &mut self.units[f];
                        let d = (0.01 * u.st.base_hp).min(u.hp - 1.0).max(0.0);
                        u.hp -= d;
                        self.out.useful += d;
                    }
                    let (step, a, name) = match (lit, self.units[f].step) {
                        (false, 1) => (2, hit(2.2, 1.6, Blast, 10.0), "Déluge de feu"),
                        (false, _) => {
                            self.film("state", f, "Combustion secondaire".into(), 0);
                            let u = &mut self.units[f];
                            let d = (0.03 * u.st.base_hp).min(u.hp - 1.0).max(0.0);
                            u.hp -= d;
                            u.lit = true;
                            u.guard = false;
                            u.gauge = 5.0;
                            u.step = 0;
                            self.out.useful += d;
                            self.cut();
                            break;
                        }
                        (true, 0 | 2) => (3, hit(2.4, 1.6, Blast, 10.0), "Déluge de feu"),
                        (true, 3) => (4, hit(2.0, 0.0, Single, 10.0), "Propulsion flamboyante"),
                        (true, 4) => (1, hit(2.7, 0.0, All, 20.0), "Surcharge supernova"),
                        (true, _) => (2, hit(1.8, 0.0, All, 15.0), "Terre brûlée"),
                    };
                    self.units[f].step = step;
                    self.foe_attack(f, a, name);
                    self.bury(0);
                }
            }
            Quirk::Warden => {
                if self.units[f].lit {
                    self.foe_attack(f, hit(3.0, 0.0, Single, 10.0), "Restriction");
                    self.foe_attack(f, hit(5.0, 0.0, Single, 15.0), "Enchaînement");
                    self.units[f].left -= 1;
                    if self.units[f].left == 0 {
                        self.units[f].lit = false;
                    }
                } else {
                    self.foe_attack(f, hit(1.5, 0.0, All, 5.0), "Dissuasion");
                    self.sanction(f);
                }
            }
            Quirk::Shell => {
                match self.units[f].step {
                    1 => {
                        self.units[f].step = 2;
                        self.foe_attack(f, hit(3.0, 0.0, Single, 10.0), "Vengeance mûrie");
                        self.units[f].gauge += 1.0;
                    }
                    2 => {
                        self.units[f].step = 3;
                        self.foe_attack(f, hit(1.8, 0.0, All, 10.0), "Vague de rancunes");
                        self.units[f].gauge += 1.0;
                    }
                    _ => {
                        self.units[f].step = 1;
                        self.film("state", f, "Pluie de réprimandes".into(), 0);
                        self.units[f].gauge += 3.0;
                        self.cut();
                    }
                }
                let u = &mut self.units[f];
                u.gauge = u.gauge.min(5.0);
                let n = 3 + u.gauge as u32;
                // Chaque coup vise au hasard, jamais deux fois de suite la même cible.
                self.last_aim = Some(NONE);
                for _ in 0..n {
                    self.foe_attack(f, hit(2.0, 0.0, Single, 5.0), "Douleur lancinante");
                }
                self.last_aim = None;
            }
        }
    }

    /// Attention de base (`AggroBase`) : celle de sa voie pour un personnage, la sienne pour un
    /// mnémesprit, soit 125 pour ceux d'Aglaé et d'Éverescence, 100 pour les autres.
    pub(super) fn taunt(&self, i: usize) -> f64 {
        if i < self.n_chars {
            return self.fighters[i].taunt;
        }
        match self.fighters.get(self.units[i].owner).map(|f| f.id) {
            Some(1402 | 1413) => 125.0,
            _ => 100.0,
        }
    }

    /// Allié qui a provoqué cet ennemi (effet dont le nom commence par `provoc`).
    pub(super) fn baited(&self, f: usize) -> Option<usize> {
        let e = self.units[f].effects.iter().rev().find(|e| e.debuff && self.names.get(e.id).starts_with("provoc"))?;
        self.units[e.src].active.then_some(e.src)
    }

    pub(super) fn foe_attack(&mut self, f: usize, a: Attack, name: &str) {
        let c = self.ctx(0, f);
        let power = self.units[f].st.base_atk * a.mult * (1.0 - self.stat(f, Stat::DmgDown, &c)).max(0.05);
        let level = self.units[f].level;
        let targets: Vec<usize> = (0..self.foe0).filter(|&i| self.units[i].active && !self.units[i].timer && !self.souls[i].hidden).collect();
        let mut aggro: Vec<f64> = targets
            .iter()
            .map(|&i| {
                let base = self.taunt(i);
                base * (1.0 + self.stat(i, Stat::Aggro, &self.ctx(0, i))).max(0.05)
            })
            .collect();
        if let Some(k) = self.baited(f).and_then(|u| targets.iter().position(|&t| t == u)) {
            aggro.iter_mut().enumerate().for_each(|(i, a)| *a = (i == k) as u8 as f64);
        }
        let sum: f64 = aggro.iter().sum();
        let n = targets.len();
        if self.trace {
            self.film("foe", f, name.to_string(), 0);
        }
        if a.mult <= 0.0 {
            self.cut();
            return;
        }
        let aim = if let (Some(last), true) = (self.last_aim, self.dice != 0) {
            let free: Vec<usize> = (0..n).filter(|&k| n == 1 || targets[k] != last).collect();
            let k = free.get((self.roll() * free.len() as f64) as usize).copied();
            self.last_aim = Some(k.map_or(NONE, |k| targets[k]));
            k
        } else if self.dice != 0 {
            let mut x = self.roll() * sum;
            (0..n).find(|&k| {
                x -= aggro[k];
                x < 0.0
            })
        } else {
            None
        };
        for k in 0..n {
            let u = targets[k];
            let single = aggro[k] / sum.max(1.0);
            let w = match a.shape {
                Shape::Single if aim.is_some() => (aim == Some(k)) as u8 as f64,
                Shape::Blast if aim.is_some() => (aim.unwrap().abs_diff(k) <= 1) as u8 as f64,
                Shape::Single => single,
                Shape::Blast => {
                    let near = [k.checked_sub(1), (k + 1 < n).then_some(k + 1)];
                    (single + near.iter().flatten().map(|&j| aggro[j] / sum).sum::<f64>()).min(1.0)
                }
                Shape::All => 1.0,
                Shape::Left => (k < 3) as u8 as f64,
                Shape::Right => (k + 3 >= n) as u8 as f64,
            };
            if w <= 0.0 {
                continue;
            }
            let c = Ctx { tgt: f, ..self.ctx(0, u) };
            let def = self.total(u, Scale::Def, &c);
            // Voisins d'une attaque de zone : dégâts réduits si le jeu le dit.
            let power = if a.side > 0.0 && aim.is_some_and(|k0| k0 != k) { power * a.side / a.mult } else { power };
            let dmg = power * (1.0 - def / (def + 200.0 + 10.0 * level)) * (1.0 - self.stat(u, Stat::Dr, &c)).max(0.0);
            self.mark("touche", u, dmg * w);
            self.hurt(u, dmg * w, w);
            self.fire(Event::Struck, u, f, dmg * w, w, 0.0, 0);
            self.fire(Event::AllyStruck, u, f, dmg * w, w, 0.0, 0);
            self.give_energy(u, a.energy * w, false);
        }
        self.fire(Event::FoeAttack, f, f, 1.0, 1.0, n as f64, 0);
        self.cut();
    }

    /// Un allié subit des dégâts : les kits peuvent en absorber ou en reporter.
    pub(super) fn hurt(&mut self, u: usize, dmg: f64, w: f64) {
        let saved = std::mem::replace(&mut self.guard, 0.0);
        self.fire(Event::Hurting, u, NONE, dmg, w, 0.0, 0);
        let dmg = (dmg - self.guard).max(0.0);
        self.guard = saved;
        if dmg > 0.0 {
            self.bear(u, dmg, w);
        }
    }

    /// Ce qui reste d'une perte de PV une fois passés les blocages et les boucliers.
    pub(super) fn parry(&mut self, u: usize, n: f64) -> f64 {
        let saved = std::mem::replace(&mut self.guard, 0.0);
        self.fire(Event::Hurting, u, NONE, n, 1.0, 0.0, 0);
        let n = (n - self.guard).max(0.0);
        self.guard = saved;
        let best = self.units[u].shield.iter().map(|s| s.1).fold(0.0, f64::max);
        for s in &mut self.units[u].shield {
            s.1 -= n;
        }
        self.units[u].shield.retain(|s| s.1 > 0.0);
        (n - best).max(0.0)
    }

    /// Un coup fatal : un allié soigné à temps ne tombe pas.
    pub(super) fn rescued(&mut self, u: usize, w: f64) -> bool {
        self.units[u].hp = 0.0;
        self.fire(Event::Fatal, u, NONE, 0.0, w, 0.0, 0);
        self.units[u].hp > 0.0
    }

    pub(super) fn bear(&mut self, u: usize, dmg: f64, w: f64) {
        let owner = self.units[u].owner;
        let mut left = dmg;
        // Un seul bouclier actif compte : le plus épais absorbe, tous s'usent.
        let best = self.units[u].shield.iter().map(|s| s.1).fold(0.0, f64::max);
        for s in &mut self.units[u].shield {
            s.1 -= dmg;
        }
        self.units[u].shield.retain(|s| s.1 > 0.0);
        left = (left - best).max(0.0);
        if owner < self.n_chars && self.units[u].entity == 0 {
            self.out.allies[owner].taken += dmg;
            self.toll[owner] += dmg;
            let b = &mut self.burst[owner];
            b.0 += dmg;
            b.1 = b.1.max(b.0);
        }
        if left <= 0.0 {
            return;
        }
        let hp = self.units[u].hp;
        if left >= hp && self.souls[u].below {
            self.units[u].hp -= left;
        } else if left >= hp {
            if u < self.n_chars {
                self.out.allies[owner].overkill += left - hp;
            }
            if self.rescued(u, w) || self.spare(u) {
                return;
            }
            if self.dice != 0 && !self.units[u].timer {
                // Avec de vrais tirages, un allié sans PV tombe pour de bon.
                self.fall(u);
                return;
            }
            self.units[u].hp = 1.0;
        } else {
            self.units[u].hp -= left;
        }
        if u < self.n_chars {
            let r = self.units[u].hp / self.max_hp(u).max(1.0);
            let t = &mut self.out.allies[owner];
            t.lowest_hp = t.lowest_hp.min(r);
        }
        self.bled(u, left.min(hp - self.units[u].hp));
        self.fire(Event::HpLoss, u, NONE, left.min(hp.max(0.0)), w, 0.0, 0);
    }
}
