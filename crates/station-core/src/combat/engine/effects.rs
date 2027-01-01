//! Effets posés, invocations et ressources.

use super::*;

impl<'a> Sim<'a> {
    /// Relit les auras montrées comme affaiblissements. Une aura qui se déploie vaut un
    /// affaiblissement posé par l'action en cours ; un ennemi qui arrive dedans, non.
    pub(super) fn sync_auras(&mut self) {
        if self.auras.is_empty() {
            return;
        }
        for f in self.foe0..self.foe0 + FIELD {
            if !self.units[f].active {
                continue;
            }
            let mut now = 0u32;
            for (k, a) in self.auras.iter().enumerate() {
                let c = Ctx { u: f, ..self.ctx(a.inst, a.me) };
                let on = self.units[a.me].active
                    && self.covers(a.sel, a.me, f, &c)
                    && a.cond.as_ref().is_none_or(|x| self.eval(x, &c) != 0.0);
                now |= (on as u32) << k;
            }
            let new = self.units[f].auras.is_some_and(|old| now & !old != 0);
            self.units[f].auras = Some(now);
            self.action.debuffed |= new;
        }
    }

    /// Probabilité qu'un affaiblissement prenne.
    pub(super) fn land(&mut self, chance: f64, me: usize, u: usize) -> f64 {
        let p = self.odds(chance, me, u);
        if self.dice == 0 {
            return p;
        }
        (self.roll() < p) as u8 as f64
    }

    pub(super) fn odds(&self, chance: f64, me: usize, u: usize) -> f64 {
        if !self.units[u].foe {
            return chance.min(1.0);
        }
        let c = self.ctx(0, me);
        let ehr = self.stat(me, Stat::Ehr, &c);
        let res = self.stat(u, Stat::Eres, &Ctx { u, ..c });
        (chance * (1.0 + ehr) * (1.0 - res).max(0.0)).clamp(0.0, 1.0)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply(
        &mut self,
        u: usize,
        id: u16,
        src: usize,
        dur: i32,
        tick: Tick,
        add: f64,
        max: f64,
        own: bool,
        debuff: bool,
        mods: Vec<(Stat, Mask, f64)>,
    ) {
        let hp_before = if mods.iter().any(|m| matches!(m.0, Stat::Hp | Stat::HpP)) && !self.units[u].foe {
            Some(self.max_hp(u))
        } else {
            None
        };
        let fresh = u == self.current && tick == Tick::Holder;
        let tick = if tick == Tick::Now { Tick::Holder } else { tick };
        let effects = &mut self.units[u].effects;
        match effects.iter_mut().find(|e| e.id == id && (!own || e.src == src)) {
            Some(e) => {
                e.dur = if dur < 0 || e.dur < 0 { dur } else { dur.max(e.dur) };
                e.stacks = (e.stacks + if max > 1.0 { add } else { 0.0 }).min(max);
                e.fresh = fresh;
                e.tick = tick;
                e.src = src;
                // Un effet refait garde la valeur la plus forte.
                if mods.iter().map(|m| m.2.abs()).sum::<f64>() >= e.mods.iter().map(|m| m.2.abs()).sum::<f64>() * 0.999 || max <= 1.0 {
                    e.stats = mods.iter().fold(0, |a, m| a | 1 << m.0 as u32);
                    e.mods = mods;
                }
            }
            None => {
                let stats = mods.iter().fold(0, |a, m| a | 1 << m.0 as u32);
                effects.push(Effect { id, src, dur, tick, stacks: add.min(max), debuff, fresh, mods, stats })
            }
        }
        if let Some(before) = hp_before {
            // L'augmentation des PV max augmente d'autant les PV actuels.
            let gain = self.max_hp(u) - before;
            if gain > 0.0 {
                self.units[u].hp += gain;
            }
        }
    }

    /// Retire des cumuls d'un effet ; à zéro, il s'en va.
    pub(super) fn shed(&mut self, u: usize, id: u16, n: f64) {
        self.units[u].effects.retain_mut(|e| {
            if e.id == id {
                e.stacks -= n;
            }
            e.id != id || e.stacks > 1e-9
        });
    }

    pub(super) fn entity(&self, owner: usize, name: u16) -> Option<usize> {
        let k = self.fighters.get(owner)?.kit.memos.iter().position(|m| m.name == name)? + 1;
        self.units[..self.foe0].iter().position(|u| u.owner == owner && u.entity == k)
    }

    pub(super) fn summon(&mut self, c: &Ctx, name: u16) {
        let owner = self.units[c.me].owner;
        let Some(u) = self.entity(owner, name) else { return };
        if self.units[u].active {
            return;
        }
        let ent = &self.fighters[owner].kit.memos[self.units[u].entity - 1];
        let oc = Ctx { me: u, inst: self.first_inst(owner), depth: 0, ..*c };
        let hp = ent.hp.as_ref().map_or(0.0, |e| self.eval(e, &oc));
        let spd = ent.spd.as_ref().map_or(0.0, |e| self.eval(e, &oc));
        let mut st = self.units[owner].st.clone();
        for s in [Stat::Hp, Stat::HpP, Stat::Spd, Stat::SpdP] {
            st.add[s as usize] = 0.0;
        }
        if ent.timer {
            st = Statics::default();
        }
        st.base_hp = hp;
        st.base_spd = spd;
        let unit = &mut self.units[u];
        unit.st = st;
        unit.active = true;
        unit.rem = if ent.now { 0.0 } else { GAUGE };
        unit.effects.clear();
        unit.paused = spd <= 0.0;
        unit.hp = 1.0;
        // Pollux et le Démiurge sont hors d'atteinte des ennemis.
        let far = matches!(self.fighters[owner].id, 1407 | 1415);
        (self.souls[u].hidden, self.souls[u].untouchable) = (far, far);
        self.units[u].hp = self.max_hp(u);
        if !self.units[u].timer {
            self.fire(Event::MemoCome, owner, NONE, 1.0, 1.0, 0.0, 0);
        }
    }

    pub(super) fn give_energy(&mut self, u: usize, n: f64, raw: bool) {
        if u >= self.n_chars || n == 0.0 || !self.units[u].active {
            return;
        }
        let (cap, mut over, special) = self.caps[u];
        // Une réserve qui grandit en cours de combat (Ascension de l'Allégresse, Cyrène) se relit.
        if let Some(e) = self.fighters[u].kit.overflow.as_ref().filter(|e| !matches!(e, Expr::Num(_))) {
            over = self.eval(e, &self.ctx(self.first_inst(u), u));
        }
        if special && !raw {
            return;
        }
        let k = if raw { 1.0 } else { 1.0 + self.stat(u, Stat::Err, &self.ctx(0, u)) };
        let e = self.units[u].energy + n * k;
        let lim = cap + over;
        if e > lim {
            self.out.allies[u].energy_wasted += e - lim;
        }
        self.units[u].energy = e.min(lim).max(0.0);
        if n > 0.0 {
            self.fire(Event::EnergyGain, u, NONE, n * k, 1.0, 0.0, 0);
        }
    }

    pub(super) fn change_sp(&mut self, n: f64, who: usize) {
        if n == 0.0 {
            return;
        }
        self.sp_changed(n, who);
        let v = self.sp + n;
        if n < 0.0 {
            self.sp = v.max(0.0);
            self.out.sp_used -= n;
            self.fire(Event::SpUsed, who, NONE, -n, 1.0, 0.0, 0);
        } else {
            if v > self.sp_max {
                self.out.sp_wasted += v - self.sp_max;
            }
            self.sp = v.min(self.sp_max);
            self.fire(Event::SpGain, who, NONE, n, 1.0, 0.0, 0);
        }
    }

    pub(super) fn add_punch(&mut self, n: f64, who: usize) {
        if n == 0.0 || (self.aha == NONE && self.den.is_none()) {
            return;
        }
        let old = self.punch;
        self.punch = (old + n).max(0.0);
        self.punched(old, self.punch);
        if n < 0.0 || self.aha == NONE {
            return;
        }
        self.units[self.aha].active = true;
        self.fire(Event::PunchGain, who, NONE, n, 1.0, 0.0, 0);
    }

    /// Au début du combat et après chaque Moment d'Aha, chaque personnage
    /// d'Allégresse apporte un point de Panache.
    pub(super) fn crowd(&mut self) {
        let n = self.fighters.iter().filter(|f| f.path == ELATION).count();
        self.add_punch(n as f64, 0);
    }

    pub(super) fn add_banger(&mut self, u: usize, n: f64, dur: i32) {
        if u >= self.n_chars || n == 0.0 {
            return;
        }
        if n < 0.0 {
            // Dépensé : les plus anciens partent d'abord.
            let mut left = -n;
            for b in &mut self.units[u].bangers {
                let x = left.min(b.0);
                b.0 -= x;
                left -= x;
            }
            self.units[u].bangers.retain(|b| b.0 > 1e-6);
            return;
        }
        let fresh = (u == self.current) as i32;
        self.units[u].bangers.push((n, dur + fresh));
        self.fire(Event::BangerGain, u, NONE, n, 1.0, 0.0, 0);
    }

    pub(super) fn heal(&mut self, by: usize, u: usize, n: f64) {
        if self.units[u].foe || n <= 0.0 || !self.units[u].active {
            return;
        }
        // `tgt` : l'allié soigné (un bonus peut dépendre de ses PV).
        let c = Ctx { tgt: u, ..self.ctx(0, by) };
        let n = n * (1.0 + self.stat(by, Stat::Ohb, &c)) * (1.0 + self.stat(u, Stat::InHeal, &Ctx { u, ..c }));
        let burnt = self.units[by].owner != self.units[u].owner
            && self.foes().any(|f| self.units[f].quirk == Quirk::Sam && self.units[f].lit);
        let n = if burnt { n * 0.1 } else { n } * self.before_heal(by, u);
        let max = self.max_hp(u) * (1.0 - self.souls[u].dirty);
        let owner = self.units[by].owner;
        if owner < self.n_chars {
            self.out.allies[owner].healing += n;
        }
        let got = n.min(max - self.units[u].hp).max(0.0);
        self.mark("soin", u, got);
        self.units[u].hp = (self.units[u].hp + n).min(max).max(self.units[u].hp);
        self.healed(u, got);
        self.fire(Event::Healed, by, u, n, 1.0, 0.0, 0);
    }
}
