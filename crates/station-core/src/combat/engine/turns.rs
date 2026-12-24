//! Tours : choix, ultimes, fin de tour et instant d'Aha.

use super::*;

impl<'a> Sim<'a> {
    /// Ultimes disponibles : les soutiens d'abord, l'attaquant principal ensuite.
    pub(super) fn ults(&mut self) {
        for _ in 0..8 {
            if self.over {
                return;
            }
            let mut pick = NONE;
            for i in 0..self.n_chars {
                let (cap, _, _) = self.caps[i];
                if self.souls[i].no[0] || self.dazed(i) {
                    continue;
                }
                if cap <= 0.0 || !self.units[i].active || self.units[i].energy + 1e-6 < cap {
                    continue;
                }
                if self.units[i].paused && !self.fighters[i].kit.ult_paused {
                    continue;
                }
                if let Some(e) = &self.ult_if[i] {
                    let c = Ctx { tgt: self.main_foe(i), ..self.ctx(self.first_inst(i), i) };
                    self.foresee = self.horizon(i);
                    let ok = self.eval(e, &c) != 0.0;
                    self.foresee = None;
                    if !ok {
                        continue;
                    }
                }
                // Le tour attendu ne viendra pas si l'autre est tombé.
                if let Some(c) = self.style.cue.get(i).copied().flatten().map(usize::from) {
                    if self.current != c && self.units[c].active {
                        continue;
                    }
                }
                let support = !matches!(self.fighters[i].role, Role::Dps | Role::Sub);
                if support && self.style.hold && i != self.carry {
                    // Garder l'ultime de soutien pour juste avant le tour de l'attaquant.
                    let c = self.carry;
                    let soon = self.units[c].rem / self.speed(c) < 25.0 || self.units[c].paused;
                    if !soon && self.current != c {
                        continue;
                    }
                }
                let rank = |k: usize| (k == self.carry) as u8;
                if pick == NONE || rank(i) < rank(pick) {
                    pick = i;
                }
            }
            if pick == NONE {
                return;
            }
            let cap = self.caps[pick].0;
            let used = self.units[pick].energy.min(cap);
            self.units[pick].energy = (self.units[pick].energy - cap).max(0.0);
            let _ = used;
            let saved = self.ult_begins(pick);
            let tgt = self.main_foe_for(pick, tag::ULT);
            self.perform_named(pick, ULT, tgt, 0.0, 1.0);
            self.ult_ends(pick, saved);
        }
    }

    /// Délai avant le prochain tour d'un soigneur ; rien pour les autres.
    pub(super) fn horizon(&self, u: usize) -> Option<f64> {
        (self.den.is_some() && u < self.n_chars && self.fighters[u].role == Role::Sustain).then(|| GAUGE / self.speed(u).max(1.0))
    }

    /// Part de ses PV qu'un allié devrait perdre dans le délai donné, boucliers
    /// déduits : d'après les coups déjà reçus et la force des ennemis présents.
    pub(super) fn menace(&self, u: usize, delay: f64) -> f64 {
        // Avant les premiers coups, on se fie à l'attaque des ennemis.
        const TRUST: f64 = 100.0;
        let guess: f64 = self.foes().map(|f| 0.5 * self.units[f].st.base_atk * self.speed(f) / GAUGE).sum();
        let rate = (self.toll[u] + guess * TRUST) / (self.time + TRUST);
        let shield = self.units[u].shield.iter().map(|s| s.1).fold(0.0, f64::max);
        let peak = self.burst[u].1;
        ((rate * delay).max(peak) - shield).max(0.0) / self.max_hp(u).max(1.0)
    }

    /// Un allié risque de tomber avant le prochain tour du soigneur qui joue.
    pub(super) fn urgent(&self) -> bool {
        self.foresee.is_some_and(|h| {
            (0..self.n_chars).any(|i| self.units[i].active && self.units[i].hp / self.max_hp(i).max(1.0) < 1.5 * self.menace(i, h))
        })
    }

    pub(super) fn choose(&mut self, u: usize) -> Option<Ready> {
        self.foresee = self.horizon(u);
        let a = self.pick_play(u);
        self.foresee = None;
        a
    }

    pub(super) fn pick_play(&mut self, u: usize) -> Option<Ready> {
        let plays = self.plays[u].clone();
        let c = Ctx { tgt: self.main_foe(u), ..self.ctx(self.first_inst(self.units[u].owner), u) };
        for (name, cond) in &plays.uses {
            let Some(a) = plays.abilities.iter().rev().find(|a| a.name == *name) else { continue };
            if let Some(e) = cond {
                if self.eval(e, &c) == 0.0 {
                    continue;
                }
            }
            let no = self.souls[u].no;
            if (a.tags & tag::SKILL != 0 && no[1]) || (a.tags & tag::BASIC != 0 && no[2]) {
                continue;
            }
            let cost = -self.eval(&a.sp, &c);
            if cost > self.sp + 1e-9 {
                if u == self.carry {
                    self.out.sp_starved += 1;
                }
                continue;
            }
            return Some(a.clone());
        }
        plays.abilities.iter().find(|a| a.name == BASIC).cloned()
    }

    pub(super) fn act(&mut self, u: usize, extra: bool) {
        let saved = self.current;
        if !self.units[u].active {
            return;
        }
        self.current = u;
        self.film("turn", u, String::new(), extra as usize);
        if !extra {
            self.units[u].rem = GAUGE;
        }
        let owner = self.units[u].owner;
        if self.units[u].entity == 0 && u < self.n_chars {
            self.out.allies[owner].turns += 1;
        }
        let real = !self.units[u].timer && !extra;
        if real {
            self.turn_begins(u);
            self.turn_opens(u);
            if self.units[u].hp <= 0.0 && !self.units[u].active {
                self.current = saved;
                self.cut();
                self.bury(NONE);
                return;
            }
        }
        self.fire(Event::Turn, u, NONE, extra as u8 as f64, 1.0, 0.0, 0);
        if !self.units[u].timer {
            if !extra {
                self.tick_source(u);
            }
            self.fire(Event::AllyTurn, u, NONE, extra as u8 as f64, 1.0, 0.0, 0);
        }
        self.bury(u);
        self.ults();
        if self.over {
            self.current = saved;
            self.cut();
            return;
        }
        let dazed = self.dazed(u);
        if dazed {
            self.mark("entrave", u, 0.0);
        }
        if self.units[u].active && !dazed && !(self.units[u].paused && u < self.n_chars) {
            self.action_begins(u);
            if let Some(a) = self.choose(u) {
                let tgt = self.main_foe(u);
                self.perform(u, &a, tgt, 0.0, 1.0);
            }
        }
        if !self.units[u].timer {
            self.fire(Event::TurnEnd, u, NONE, 0.0, 1.0, 0.0, 0);
            self.fire(Event::AllyTurnEnd, u, NONE, 0.0, 1.0, 0.0, 0);
            if !extra {
                self.tick_holder(u);
            }
        }
        if real {
            self.turn_ends(u);
        }
        self.current = saved;
        self.bury(u);
        self.ults();
        self.cut();
    }

    pub(super) fn tick_holder(&mut self, u: usize) {
        let unit = &mut self.units[u];
        unit.effects.retain_mut(|e| {
            if e.tick != Tick::Holder || e.dur < 0 {
                return true;
            }
            if e.fresh {
                e.fresh = false;
                return true;
            }
            e.dur -= 1;
            e.dur > 0
        });
        unit.shield.retain_mut(|s| {
            s.2 -= 1;
            s.2 > 0 && s.1 > 0.0
        });
        let mut lost = 0.0;
        unit.bangers.retain_mut(|b| {
            b.1 -= 1;
            if b.1 <= 0 {
                lost += b.0;
            }
            b.1 > 0
        });
        if !unit.foe {
            let max = self.max_hp(u);
            self.units[u].hp = self.units[u].hp.min(max);
        }
    }

    pub(super) fn tick_source(&mut self, src: usize) {
        for u in &mut self.units {
            u.effects.retain_mut(|e| {
                if e.tick != Tick::Source || e.src != src || e.dur < 0 {
                    return true;
                }
                e.dur -= 1;
                e.dur > 0
            });
        }
    }

    pub(super) fn aha_instant(&mut self, fixed: Option<f64>, mult: f64) {
        if self.aha == NONE {
            return;
        }
        self.fire(Event::AhaStart, 0, NONE, 0.0, 0.0, 0.0, 0);
        let p = match fixed {
            Some(n) => n,
            None => {
                let n = std::mem::take(&mut self.punch);
                self.punched(n, 0.0);
                n
            }
        };
        self.aha_from = self.out.damage;
        self.tell(crate::combat::book::On::ListenElationTimeStart, Ev::NOTHING);
        self.film("aha", self.aha, String::new(), p as usize);
        let mut order: Vec<usize> = (0..self.n_chars).filter(|&i| self.fighters[i].path == ELATION).collect();
        order.sort_by_key(|&i| (self.fighters[i].id == AHA, self.fighters[i].els_priority));
        for i in order.iter().copied() {
            let saved = self.comic_begins(i);
            let tgt = self.main_foe(i);
            if tgt != NONE {
                self.perform_named(i, ELS, tgt, p.max(0.01), mult);
            }
            self.ult_ends(i, saved);
            self.bury(i);
            if self.over {
                self.cut();
                return;
            }
        }
        for i in order {
            self.add_banger(i, p, 2);
        }
        self.crowd();
        self.tell(crate::combat::book::On::ListenElationTimeEnd, Ev::NOTHING);
        self.fire(Event::AhaEnd, 0, NONE, p, fixed.is_none() as u8 as f64, 0.0, 0);
        self.cut();
    }
}
