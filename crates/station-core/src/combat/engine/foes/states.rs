//! États : poser, faire vieillir, retirer.

use super::*;

impl<'a> Sim<'a> {
    /// Refait le résumé des états d'une unité.
    pub(super) fn refresh(&mut self, u: usize) {
        let s = &mut self.souls[u];
        s.flags = 0;
        s.hears = 0;
        for m in s.marks.iter().filter(|m| !m.dying) {
            s.flags |= m.def.flags;
            s.hears |= m.def.hears;
            self.ears |= m.def.hears;
        }
        s.stats = [0.0; N_STATS];
        s.res = [0.0; 7];
        (s.taken, s.dealt, s.weak, s.guard, s.hidden, s.dirty) = (1.0, 1.0, 0, 0, s.untouchable, 0.0);
        (s.base_speed, s.speed_is, s.lock, s.no, s.below) = (None, None, None, [false; 3], false);
        s.rally = 0.0;
        let mut from = false;
        for (_, _, h) in &s.holds {
            match h {
                Hold::Prop(Prop::Stat(p), x) => s.stats[*p as usize] += x,
                Hold::Prop(Prop::Reduce, x) => s.taken *= (1.0 - x).max(0.0),
                Hold::Prop(Prop::Fatigue, x) => s.dealt *= (1.0 - x).max(0.0),
                Hold::Prop(Prop::Dirty, x) => s.dirty += x,
                Hold::Prop(Prop::Rally, x) => s.rally += x,
                Hold::Prop(Prop::BaseSpeed, x) => s.base_speed = Some(*x),
                Hold::Prop(Prop::SpeedIs, x) => s.speed_is = Some(*x),
                Hold::Prop(Prop::Res(e), x) => s.res[*e as usize] += x,
                Hold::Prop(..) | Hold::Resist(..) | Hold::Command(..) => {}
                Hold::LockStance => s.guard |= 0x7f,
                Hold::Weak(w) => s.weak |= w,
                Hold::Guard(w) => s.guard |= w,
                Hold::Hide => s.hidden = true,
                Hold::HideFrom(..) => from = true,
                Hold::BelowZero => s.below = true,
                Hold::Lock(x) => s.lock = Some(s.lock.map_or(*x, |y| y.max(*x))),
                Hold::No(n) => (0..3).for_each(|i| s.no[i] |= n[i]),
            }
        }
        for (_, x) in &s.locks {
            s.lock = Some(s.lock.map_or(*x, |y| y.max(*x)));
        }
        s.dirty = s.dirty.clamp(0.0, 0.95);
        if from {
            self.hide(u);
        }
        if self.is_abstract(u) {
            return;
        }
        if self.units[u].foe {
            // PV max d'un ennemi : les PV actuels suivent en proportion.
            let s = &self.souls[u];
            let max = (s.base_hp * (1.0 + s.stats[Stat::HpP as usize]) + s.stats[Stat::Hp as usize]).max(1.0);
            let x = &mut self.units[u];
            if s.beast.is_some() && (max - x.st.base_hp).abs() > 1e-6 * max {
                x.hp *= max / x.st.base_hp.max(1.0);
                x.st.base_hp = max;
            }
        } else if u < self.n_chars || self.units[u].active {
            let max = self.max_hp(u) * (1.0 - self.souls[u].dirty);
            if self.units[u].hp > max {
                self.units[u].hp = max;
            }
        }
    }

    /// Une unité peut n'être visible que d'une partie du camp d'en face.
    pub(super) fn hide(&mut self, u: usize) {
        let actor = self.den.as_ref().filter(|d| d.inserted).map_or(self.current, |d| d.actor);
        let foe = self.is_dark(u);
        let viewer = if actor != NONE && self.is_dark(actor) != foe {
            actor
        } else if foe {
            self.carry
        } else {
            NONE
        };
        let l: Vec<_> = self.souls[u]
            .holds
            .iter()
            .filter_map(|h| if let Hold::HideFrom(t, c) = &h.2 { Some((*t, *c)) } else { None })
            .collect();
        let plain = self.souls[u].holds.iter().any(|h| matches!(h.2, Hold::Hide));
        self.souls[u].hidden = plain || self.souls[u].untouchable || (viewer != NONE && l.iter().any(|(t, c)| self.test(t, &with(c, viewer))));
    }

    /// Revoit qui est visible quand une autre unité s'apprête à agir.
    pub(in crate::combat::engine) fn look(&mut self) {
        if self.den.is_none() {
            return;
        }
        for u in 0..self.foe0 + FIELD {
            if self.units[u].active && self.souls[u].holds.iter().any(|h| matches!(h.2, Hold::HideFrom(..))) {
                self.hide(u);
            }
        }
    }

    pub(super) fn hold(&mut self, u: usize, uid: u32, key: usize, h: Hold<'a>) {
        let l = &mut self.souls[u].holds;
        match l.iter_mut().find(|x| x.0 == uid && x.1 == key) {
            Some(x) => x.2 = h,
            None => l.push((uid, key, h)),
        }
        self.refresh(u);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn attach(&mut self, u: usize, name: Sym, a: Option<&'a AddMod>, parent: u32, c: &Cx<'a>) {
        let known = self.den().known;
        if known.native.contains(&name) {
            return;
        }
        if name == known.broken {
            if self.units[u].foe && !self.units[u].broken {
                self.snap(u, c.caster);
            }
            return;
        }
        let Some(def) = self.book().modifier(c.beast, name) else { return };
        let def: &'a Modifier = def;
        // Celui qui pose un état est l'auteur de la règle, sauf si l'état doit appartenir à sa cible.
        let caster = if a.is_some_and(|a| a.inherit == Some(true)) { u } else { c.caster };
        let one = |me: &Self, x: Option<&Val>, y: &Option<Val>| x.or(y.as_ref()).map(|v| me.val(v, c));
        let life = one(self, a.and_then(|a| a.life.as_ref()), &def.life).unwrap_or(-1.0);
        let layers = one(self, a.and_then(|a| a.layers.as_ref()), &def.layers);
        let max = one(self, a.and_then(|a| a.max.as_ref()), &def.max).filter(|m| *m > 0.0).unwrap_or(f64::MAX);
        let count = one(self, a.and_then(|a| a.count.as_ref()), &def.count);
        let given: Vec<(i32, f64)> = a.map_or(Vec::new(), |a| a.vars.iter().map(|(k, v)| (*k, self.val(v, c))).collect());
        let fresh = self.current == u && !a.is_some_and(|a| a.now) && def.flags & flag::LIFE_NOW == 0;
        let old = match def.stacking {
            Stacking::Many => None,
            Stacking::PerCaster => self.souls[u].marks.iter().position(|m| m.def.name == def.name && m.caster == caster && !m.dying),
            _ => self.souls[u].marks.iter().position(|m| m.def.name == def.name && !m.dying),
        };
        if def.stacking == Stacking::OnlyOne {
            for v in 0..self.units.len() {
                if v != u {
                    let l: Vec<u32> = self.souls[v].marks.iter().filter(|m| m.def.name == def.name).map(|m| m.uid).collect();
                    for uid in l {
                        self.detach(v, uid);
                    }
                }
            }
        }
        let ev = |uid: u32| Ev {
            param: u,
            list: Group::one(u),
            second: caster,
            md: def.name,
            md_flags: def.flags,
            md_uid: uid,
            md_on: u,
            ..Ev::NOTHING
        };
        if let Some(i) = old {
            let m = &mut self.souls[u].marks[i];
            let uid = m.uid;
            if def.stacking != Stacking::Keep {
                if max < f64::MAX {
                    m.max = max;
                }
                m.layer = (m.layer + layers.unwrap_or(0.0)).clamp(0.0, m.max);
                m.caster = caster;
                m.target = c.target;
                m.scope = c.scope;
                m.beast = c.beast;
            }
            match def.stacking {
                Stacking::Keep | Stacking::KeepLife => {}
                Stacking::Prolong if m.life >= 0.0 => m.life += life.max(0.0),
                _ => {
                    m.life = life;
                    m.fresh = fresh;
                }
            }
            if let Some(n) = count {
                m.count = n;
            }
            for (k, x) in given {
                write(&mut m.vars, k, x);
            }
            self.fire_mark(u, uid, On::Stack, ev(uid));
            self.emit(On::ModifierOnStack, u, ev(uid));
            self.tell(On::ListenModifierOnStack, ev(uid));
            return;
        }
        let den = self.den();
        den.uid += 1;
        let uid = den.uid;
        let mut vars = Vec::with_capacity(def.vars.len() + given.len());
        for (k, r) in def.vars.iter() {
            let x = match r {
                Read::Param(s, i) => c.beast.and_then(|b| b.params.get(s)).and_then(|p| p.get(*i)).copied().unwrap_or(0.0),
                Read::Val(v) => self.val(v, c),
            };
            write(&mut vars, *k, x);
        }
        for (k, x) in given {
            write(&mut vars, k, x);
        }
        self.souls[u].marks.push(Mark {
            uid,
            def,
            caster,
            target: c.target,
            beast: c.beast,
            scope: c.scope,
            parent,
            vars,
            layer: layers.unwrap_or(1.0).min(max),
            max: if max < f64::MAX { max } else if layers.is_some() { 99.0 } else { 1.0 },
            life,
            count: count.unwrap_or(0.0),
            fresh,
            shield: 0.0,
            dying: false,
            sensed: Vec::new(),
        });
        if !def.sense.is_empty() {
            self.den().senses = true;
        }
        self.refresh(u);
        self.fire_mark(u, uid, On::Create, ev(uid));
        self.fire_mark(u, uid, On::Stack, ev(uid));
        if !def.aura.is_empty() {
            self.radiate(u, uid);
        }
        self.emit(On::ModifierAdd, u, ev(uid));
        self.tell(On::ListenModifierAdd, ev(uid));
    }

    /// Pose autour d'un état ceux qu'il maintient chez les autres.
    pub(super) fn radiate(&mut self, u: usize, uid: u32) {
        let Some(c) = self.cx_of(u, uid, Ev::of(u)) else { return };
        let Some(def) = self.mark_at(u, uid).map(|m| m.def) else { return };
        for a in def.aura.iter() {
            let g = self.aim(&a.who, &c);
            for v in g.iter() {
                let there = self.souls[v].marks.iter().any(|m| m.def.name == a.name && m.parent == uid);
                if !there && self.there(v) {
                    self.attach(v, a.name, Some(a), uid, &c);
                }
            }
        }
    }

    /// Les nouveaux venus entrent dans les auras en place.
    pub(super) fn auras(&mut self) {
        let l: Vec<(usize, u32)> = (0..self.units.len())
            .filter(|&u| self.there(u))
            .flat_map(|u| self.souls[u].marks.iter().filter(|m| !m.def.aura.is_empty()).map(move |m| (u, m.uid)))
            .collect();
        for (u, uid) in l {
            self.radiate(u, uid);
        }
    }

    pub(super) fn detach(&mut self, u: usize, uid: u32) {
        let Some(i) = self.souls[u].marks.iter().position(|m| m.uid == uid && !m.dying) else { return };
        let m = &self.souls[u].marks[i];
        let (def, caster) = (m.def, m.caster);
        let ev = Ev {
            param: u,
            list: Group::one(u),
            second: caster,
            md: def.name,
            md_flags: def.flags,
            md_uid: uid,
            md_on: u,
            ..Ev::NOTHING
        };
        self.souls[u].marks[i].dying = true;
        if def.hears & On::Destroy.bit() != 0 {
            for r in def.on.iter().filter(|r| r.on == On::Destroy) {
                if let Some(c) = self.cx_of(u, uid, ev) {
                    self.go(&r.body, &c);
                }
            }
        }
        self.souls[u].marks.retain(|m| m.uid != uid);
        for v in 0..self.units.len() {
            let n = self.souls[v].holds.len();
            self.souls[v].holds.retain(|h| h.0 != uid);
            if v == u || self.souls[v].holds.len() != n {
                self.refresh(v);
            }
            if !def.aura.is_empty() {
                let l: Vec<u32> = self.souls[v].marks.iter().filter(|m| m.parent == uid).map(|m| m.uid).collect();
                for uid in l {
                    self.detach(v, uid);
                }
            }
        }
        self.emit(On::ModifierRemove, u, ev);
        self.tell(On::ListenModifierRemove, ev);
    }

    pub(super) fn drop_marks(&mut self, u: usize, f: impl Fn(&Mark<'a>) -> bool) {
        let l: Vec<u32> = self.souls[u].marks.iter().filter(|m| !m.dying && f(m)).map(|m| m.uid).collect();
        for uid in l {
            self.detach(u, uid);
        }
    }

    /// Les états d'une unité vieillissent d'un tour. `at_start` : ceux qui
    /// comptent au début du tour ; sinon, ceux qui comptent à la fin.
    pub(super) fn age(&mut self, u: usize, at_start: bool) {
        let mut out = Vec::new();
        for m in &mut self.souls[u].marks {
            if m.life < 0.0 || m.def.at_start != at_start || m.dying {
                continue;
            }
            if m.fresh && !at_start {
                m.fresh = false;
                continue;
            }
            m.life -= 1.0;
            if m.life <= 0.0 {
                out.push(m.uid);
            }
        }
        for uid in out {
            self.detach(u, uid);
        }
    }

    /// États posés ou retirés, et ce qu'ils changent chez leur porteur.
    pub(super) fn op_state(&mut self, op: &'a Op, c: &Cx<'a>) {
        let key = op as *const Op as usize;
        match op {
            Op::Add(a) => {
                let g = self.aim(&a.who, c);
                let mut hit = false;
                for u in g.iter() {
                    if !(self.there(u) || a.any_state && u < self.units.len()) {
                        continue;
                    }
                    if self.souls[u].flags & flag::RATTLE == 0 && self.souls[u].limbo && !a.any_state && self.units[u].hp <= 0.0 {
                        continue;
                    }
                    if let Some(p) = &a.chance {
                        let mut p = self.val(p, c);
                        if self.is_dark(c.caster) != self.is_dark(u) && !self.is_abstract(u) {
                            // Celles de l'ennemi montent avec le niveau de l'étage (36 % au niveau 95).
                            let hit = if self.units.get(c.caster).is_some_and(|x| x.foe) {
                                self.stat(c.caster, Stat::Ehr, &self.ctx(0, c.caster)).max(0.0)
                            } else {
                                0.0
                            };
                            p *= (1.0 + hit) * (1.0 - self.stat(u, Stat::Eres, &self.ctx(0, u))).clamp(0.0, 1.0);
                        }
                        let f = self.book().modifier(c.beast, a.name).map_or(0, |m| m.flags);
                        if let Some(b) = self.souls[u].beast {
                            for (r, x) in &b.resist {
                                if f & r != 0 {
                                    p *= 1.0 - x;
                                }
                            }
                        }
                        for h in &self.souls[u].holds {
                            if let Hold::Resist(r, x) = h.2 {
                                if f & r != 0 {
                                    p *= (1.0 - x).max(0.0);
                                }
                            }
                        }
                        if self.fate() >= p {
                            continue;
                        }
                    }
                    if self.shrugs(u, a.name, c) {
                        continue;
                    }
                    hit = true;
                    self.attach(u, a.name, Some(a), 0, c);
                }
                self.go(if hit { &a.done } else { &a.failed }, c);
            }
            Op::Remove { who, name, mine } => {
                let g = self.aim(who, c);
                let known = self.den().known;
                for u in g.iter() {
                    if *name == known.callback {
                        self.detach(u, c.ev.md_uid);
                    } else if *name == known.broken {
                        self.mend(u);
                    } else {
                        let by = c.caster;
                        self.drop_marks(u, |m| m.def.name == *name && (!mine || m.caster == by));
                    }
                }
            }
            Op::RemoveSelf => {
                if c.uid != 0 {
                    self.detach(c.owner, c.uid);
                }
            }
            Op::RemoveFlag { who, flags } => {
                let g = self.aim(who, c);
                for u in g.iter() {
                    self.drop_marks(u, |m| m.def.flags & flags != 0);
                }
            }
            Op::Dispel { who, flags } => {
                let g = self.aim(who, c);
                for u in g.iter() {
                    if *flags != 0 {
                        self.dispelled(u, *flags);
                        self.drop_marks(u, |m| m.def.flags & flags != 0);
                    } else {
                        // Changement de phase : les effets des alliés s'en vont.
                        self.drop_marks(u, |m| m.caster != u && m.caster < NO as usize && m.life >= 0.0);
                        if self.units[u].foe {
                            self.units[u].effects.retain(|e| !e.debuff);
                            self.units[u].dots.clear();
                        }
                    }
                }
            }
            Op::Prefer { who, name } => {
                for u in self.aim(who, c).iter() {
                    self.souls[u].next = *name;
                }
            }
            Op::Property { who, prop, value } => {
                let x = self.val(value, c);
                for u in self.aim(who, c).iter() {
                    self.hold(u, c.uid, key, Hold::Prop(*prop, x));
                }
            }
            Op::Resist { who, list } => {
                for u in self.aim(who, c).iter() {
                    for (i, (e, v)) in list.iter().enumerate() {
                        let x = self.val(v, c);
                        self.hold(u, c.uid, key + i, Hold::Prop(Prop::Res(*e), x));
                    }
                }
            }
            Op::FlagResist { who, flag, value } => {
                let x = self.val(value, c);
                for u in self.aim(who, c).iter() {
                    self.hold(u, c.uid, key, Hold::Resist(*flag, x));
                }
            }
            Op::Command { by, on } => self.hold(c.owner, c.uid, key, Hold::Command(by, on, *c)),
            Op::LockStance => self.hold(c.owner, c.uid, key, Hold::LockStance),
            Op::Weak { who, els } => {
                for u in self.aim(who, c).iter() {
                    self.hold(u, c.uid, key, Hold::Weak(*els));
                }
            }
            Op::Guard { who, els } => {
                for u in self.aim(who, c).iter() {
                    self.hold(u, c.uid, key, Hold::Guard(*els));
                }
            }
            Op::Unweak { who, .. } => {
                for u in self.aim(who, c).iter() {
                    self.souls[u].holds.retain(|h| !matches!(h.2, Hold::Weak(_)));
                    self.refresh(u);
                }
            }
            Op::Unguard { who, .. } => {
                for u in self.aim(who, c).iter() {
                    self.souls[u].holds.retain(|h| !matches!(h.2, Hold::Guard(_)));
                    self.refresh(u);
                }
            }
            Op::NoSkill { who, ult, skill, basic } => {
                for u in self.aim(who, c).iter() {
                    self.hold(u, c.uid, key, Hold::No([*ult, *skill, *basic]));
                }
            }
            Op::Unique { who, name } => {
                let u = self.aim(who, c).get(0);
                if u != NONE {
                    let l = &mut self.den().unique;
                    l.retain(|x| x.0 != *name);
                    l.push((*name, u));
                }
            }
            _ => unreachable!("instruction d'un autre groupe"),
        }
    }
}
