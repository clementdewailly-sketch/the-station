//! Tours : choix, ultimes, fin de tour et instant d'Aha.

use super::*;

impl<'a> Sim<'a> {
    /// Ultimes disponibles : les soutiens d'abord, l'attaquant principal ensuite.
    pub(super) fn ults(&mut self) {
        self.ults_of(None);
    }

    /// Lance les ultimes prêts ; `only` : ceux d'une seule unité.
    fn ults_of(&mut self, only: Option<usize>) {
        /// Occasions laissées passer, au plus, en attendant l'ultime d'un équipier.
        const LINGER: u8 = 12;
        // Une occasion de plus passée pour les ultimes qu'on garde.
        for i in 0..self.n_chars.min(4) {
            let ready = self.caps[i].0 > 0.0 && self.units[i].energy + 1e-6 >= self.caps[i].0;
            self.steps[i].held = if ready { self.steps[i].held.saturating_add(1) } else { 0 };
        }
        for _ in 0..8 {
            if self.over {
                return;
            }
            let mut pick = NONE;
            for i in 0..self.n_chars {
                let (cap, _, _) = self.caps[i];
                if self.souls[i].no[0] || self.dazed(i) || only.is_some_and(|u| u != i) {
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
                if !self.moment(i) {
                    continue;
                }
                let order = self.order(i, true);
                if order.is_some_and(|o| self.steps[i].held <= o.wait) {
                    continue;
                }
                if i < 4 && self.style.wait[i].get(self.steps[i].ults as usize).is_some_and(|w| self.steps[i].held < *w) {
                    continue;
                }
                // Le tour attendu ne viendra pas si l'autre est tombé.
                if let Some(c) = self.style.cue.get(i).copied().flatten().map(usize::from) {
                    let late = match c.checked_sub(4) {
                        None => self.current != c && self.units[c].active,
                        // Juste après l'ultime d'un équipier, sans l'attendre indéfiniment.
                        Some(j) => j != i && self.units[j].active && self.steps[j].ults == self.steps[i].seen[j] && self.steps[i].held <= LINGER,
                    };
                    if late {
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
            let aim = self.order(pick, true).and_then(|o| self.aimed(o));
            if pick < 4 {
                self.steps[pick].ults += 1;
                self.steps[pick].held = 0;
                self.steps[pick].seen = std::array::from_fn(|j| self.steps[j].ults);
            }
            let tgt = aim.unwrap_or_else(|| self.main_foe_for(pick, tag::ULT));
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

    /// Décision du plan pour le tour ou l'ultime à venir de ce personnage.
    pub(super) fn order(&self, u: usize, ult: bool) -> Option<Order> {
        let p = self.plan?;
        let s = self.steps.get(u)?;
        let (list, n) = if ult { (&p.ults, s.ults) } else { (&p.turns, s.turns) };
        list.get(&(u as u8, n)).copied()
    }

    /// Le moment voulu pour cet ultime est-il venu ? Une attente trop longue s'arrête.
    fn moment(&self, u: usize) -> bool {
        const PATIENCE: u8 = 24;
        let Some(when) = self.plan.and_then(|p| *p.when.get(u)?) else { return true };
        let f = self.main_foe(u);
        if f == NONE || self.steps[u].held > PATIENCE {
            return true;
        }
        let foe = &self.units[f];
        match when {
            When::Broken => foe.broken || foe.max_tough <= 0.0,
            When::Whole => !foe.broken,
            When::Above(part) => foe.hp > self.max_hp(f) * part as f64 / 100.0,
            When::Own => self.current == u,
        }
    }

    fn aimed(&self, o: Order) -> Option<usize> {
        self.foes().nth(o.aim? as usize)
    }

    pub(super) fn choose(&mut self, u: usize) -> Option<Ready> {
        self.foresee = self.horizon(u);
        let wish = self.order(u, false).map_or(Play::Free, |o| o.play);
        let forced = match wish {
            Play::Free => {
                let floor = self.plan.and_then(|p| *p.spend.get(u)?);
                floor.filter(|&n| self.sp + 1e-9 >= n as f64).and_then(|_| self.forced(u, tag::SKILL))
            }
            Play::Basic => self.forced(u, tag::BASIC),
            Play::Skill => self.forced(u, tag::SKILL),
        };
        let a = forced.or_else(|| self.pick_play(u));
        self.foresee = None;
        a
    }

    /// Attaque normale ou compétence voulue par le joueur, si elle est permise :
    /// celle que le kit jouerait dans cet état, sinon sa forme de base.
    fn forced(&mut self, u: usize, kind: Mask) -> Option<Ready> {
        let no = self.souls[u].no;
        if (kind == tag::SKILL && no[1]) || (kind == tag::BASIC && no[2]) {
            return None;
        }
        let plays = self.plays[u].clone();
        let c = Ctx { tgt: self.main_foe(u), ..self.ctx(self.first_inst(self.units[u].owner), u) };
        let mut last = None;
        for (name, cond) in &plays.uses {
            let Some(a) = plays.abilities.iter().rev().find(|a| a.name == *name).filter(|a| a.tags & kind != 0) else { continue };
            if -self.eval(&a.sp, &c) > self.sp + 1e-9 {
                continue;
            }
            last = Some(a);
            if cond.as_ref().is_none_or(|e| self.eval(e, &c) != 0.0) {
                break;
            }
        }
        last.cloned()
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

    pub(super) fn act(&mut self, u: usize, extra: bool, free: bool) {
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
        // La VIT d'un compte à rebours se relit à chaque tour (Phaïnon, eidolon 1 : ennemis vaincus).
        if !extra && self.units[u].timer && self.units[u].entity > 0 {
            let fighters = self.fighters;
            if let Some(e) = fighters[owner].kit.memos[self.units[u].entity - 1].spd.as_ref() {
                let c = Ctx { me: u, ..self.ctx(self.first_inst(owner), u) };
                self.units[u].st.base_spd = self.eval(e, &c);
            }
        }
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
        // Dans les scripts, un tour supplémentaire n'a pas de début de tour (`OnPhase1`) : rien ne s'y
        // décompte et rien ne s'y recharge.
        if !extra {
            self.fire(Event::Turn, u, NONE, 0.0, 1.0, 0.0, 0);
        }
        if !self.units[u].timer {
            if !extra {
                self.tick_source(u);
            }
            self.fire(Event::AllyTurn, u, NONE, extra as u8 as f64, 1.0, 0.0, 0);
            if !extra {
                self.tick_early(u);
            }
        }
        self.bury(u);
        // Aucun ultime ne part pendant un tour supplémentaire : il attend la fin, sauf celui de
        // l'unité quand son kit le permet (Astra Yao, Ellen E6).
        if !extra {
            self.ults();
        } else if free {
            self.ults_of(Some(u));
        }
        if self.over {
            self.current = saved;
            self.cut();
            return;
        }
        let dazed = self.dazed(u);
        if dazed {
            self.mark("entrave", u, 0.0);
        }
        let used = std::mem::take(&mut self.units[u].used);
        if self.units[u].active && !dazed && !used && !(self.units[u].paused && u < self.n_chars) {
            self.action_begins(u);
            let aim = self.order(u, false).and_then(|o| self.aimed(o));
            let a = self.choose(u);
            if u < self.n_chars.min(4) {
                self.steps[u].turns += 1;
            }
            if let Some(a) = a {
                let tgt = aim.unwrap_or_else(|| self.main_foe(u));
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

    /// Effets dont la durée baisse au début du tour du porteur.
    pub(super) fn tick_early(&mut self, u: usize) {
        self.units[u].effects.retain_mut(|e| {
            if e.tick != Tick::Early || e.dur < 0 {
                return true;
            }
            e.dur -= 1;
            e.dur > 0
        });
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
