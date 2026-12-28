//! Conditions des scripts.

use super::*;

impl<'a> Sim<'a> {
    pub(super) fn prop(&self, u: usize, p: Prop) -> f64 {
        if u == NONE || self.is_abstract(u) {
            return 0.0;
        }
        let c = self.ctx(0, u);
        let x = &self.units[u];
        match p {
            Prop::Stat(s) => self.stat(u, s, &c),
            Prop::MaxHp => self.top(u),
            Prop::Hp => x.hp.max(0.0),
            Prop::Attack => self.total(u, Scale::Atk, &c),
            Prop::BaseAttack => x.st.base_atk,
            Prop::Defence => {
                if x.foe {
                    (x.level + 20.0) * 10.0
                } else {
                    self.total(u, Scale::Def, &c)
                }
            }
            Prop::Speed | Prop::SpeedIs => self.speed(u),
            Prop::BaseSpeed => x.st.base_spd,
            Prop::Stance => x.tough / 3.0,
            Prop::MaxStance => x.max_tough / 3.0,
            Prop::Delay => x.rem / self.speed(u),
            Prop::Energy => x.energy,
            Prop::MaxEnergy => self.caps.get(u).map_or(0.0, |c| c.0),
            Prop::Dirty => self.souls[u].dirty,
            Prop::Reduce => 1.0 - self.souls[u].taken,
            Prop::Fatigue => 1.0 - self.souls[u].dealt,
            Prop::Debt => (-self.units[u].hp).max(0.0),
            Prop::Res(e) => x.res[e as usize] + self.souls[u].res[e as usize],
            Prop::Gauge | Prop::MaxGauge => match self.caps.get(u) {
                Some((cap, _, true)) => if p == Prop::Gauge { x.energy } else { *cap },
                _ => 0.0,
            },
            Prop::Rally => self.souls[u].rally,
            Prop::CritIs | Prop::Other(_) => 0.0,
        }
    }

    /// PV max.
    pub(in crate::combat::engine) fn top(&self, u: usize) -> f64 {
        if self.units[u].foe {
            self.units[u].st.base_hp
        } else {
            self.max_hp(u)
        }
    }

    pub(super) fn has_mark(&self, u: usize, name: Sym, by: Option<Group>) -> bool {
        if name == self.den.as_ref().unwrap().known.broken {
            return self.units[u].broken;
        }
        by.is_none() && self.souls[u].brands.contains(&name)
            || self.souls[u].marks.iter().any(|m| m.def.name == name && !m.dying && by.is_none_or(|g| g.has(m.caster)))
    }

    pub(in crate::combat::engine) fn flags(&self, u: usize) -> Flags {
        self.souls[u].flags | if self.units[u].broken { flag::BREAK } else { 0 }
    }

    pub(super) fn slot_of(&self, m: &Mark<'a>, s: Slot) -> f64 {
        match s {
            Slot::Layer => m.layer,
            Slot::Life => m.life,
            Slot::MaxLayer => m.max,
            Slot::Count => m.count,
            Slot::Shield => m.shield,
        }
    }

    pub(super) fn find_mark(&self, u: usize, name: Option<Sym>, c: &Cx<'a>) -> Option<&Mark<'a>> {
        match name {
            None => self.mark_at(c.owner, c.uid),
            Some(n) if n == self.den.as_ref().unwrap().known.callback => self.mark_at(c.ev.md_on, c.ev.md_uid),
            Some(n) => self.souls[u].marks.iter().find(|m| m.def.name == n && !m.dying),
        }
    }

    pub(super) fn test(&mut self, t: &'a Test, c: &Cx<'a>) -> bool {
        let first = |me: &mut Self, a: &'a Aim| me.aim(a, c).get(0);
        match t {
            Test::Const(b) => *b,
            Test::All(l) => l.iter().all(|t| self.test(t, c)),
            Test::Any(l) => l.iter().any(|t| self.test(t, c)),
            Test::Not(t) => !self.test(t, c),
            // Une règle inconnue ne bloque pas l'ennemi.
            Test::Unknown(_) => true,
            Test::Has { who, name, by } => {
                let by = by.as_ref().map(|b| self.aim(b, c));
                let g = self.aim(who, c);
                let known = self.den().known;
                if *name == known.callback {
                    return g.iter().any(|u| self.mark_at(u, c.ev.md_uid).is_some());
                }
                g.iter().any(|u| self.has_mark(u, *name, by))
            }
            Test::Flag { who, flags, all } => {
                let g = self.aim(who, c);
                g.iter().any(|u| {
                    let f = self.flags(u);
                    if *all {
                        f & flags == *flags
                    } else {
                        f & flags != 0
                    }
                })
            }
            Test::Var { who, key, scope, cmp, value } => {
                let u = first(self, who);
                cmp.test(self.get(u, *key, *scope, c), self.val(value, c))
            }
            Test::Custom { who, key } => {
                let u = first(self, who);
                u != NONE && read(&self.souls[u].vars, *key).unwrap_or(0.0) != 0.0
            }
            Test::Phase { who, cmp, value } => {
                let u = first(self, who);
                u != NONE && cmp.test(self.souls[u].phase as f64, self.val(value, c))
            }
            Test::Rank { who, cmp, value } => {
                let u = first(self, who);
                u != NONE && self.units[u].foe && cmp.test(self.rank(u) as f64, self.val(value, c))
            }
            Test::Template(who, id) => {
                let u = first(self, who);
                u != NONE && self.souls[u].beast.is_some_and(|b| b.template == *id)
            }
            Test::Monster(who, id) => {
                let u = first(self, who);
                u != NONE && self.units[u].foe && self.units[u].foe_id == *id
            }
            Test::IsEvent(w) => self.aim(w, c).iter().any(|u| self.is_guest(u)),
            Test::Group(who, id) => {
                let u = first(self, who);
                u != NONE && self.souls[u].beast.is_some_and(|b| b.group == *id || b.template / 10 == *id)
            }
            Test::Character(who, id) => {
                let u = first(self, who);
                u < self.n_chars && self.fighters[u].id == *id
            }
            Test::HpRatio { who, cmp, value } => {
                let u = first(self, who);
                u != NONE && !self.is_abstract(u) && {
                    let r = self.units[u].hp.max(0.0) / self.top(u).max(1.0);
                    cmp.test(r, self.val(value, c))
                }
            }
            Test::Hp { who, cmp, value } => {
                let u = first(self, who);
                u != NONE && cmp.test(self.units[u].hp.max(0.0), self.val(value, c))
            }
            Test::Prop { who, prop, cmp, value } => {
                let u = first(self, who);
                u != NONE && cmp.test(self.prop(u, *prop), self.val(value, c))
            }
            Test::Wounded => c.ev.kind != 0,
            Test::Extreme { who, among, prop, max } => {
                let u = first(self, who);
                if u == NONE {
                    return false;
                }
                let mine = self.prop(u, *prop);
                let g = self.aim(among, c);
                let best = g.iter().all(|o| {
                    let v = self.prop(o, *prop);
                    !self.there(o) || if *max { v <= mine } else { v >= mine }
                });
                best
            }
            Test::Count { who, alive, filter, cmp, value } => {
                let g = self.aim(who, c);
                let mut n = 0;
                for u in g.iter() {
                    if (*alive && (!self.there(u) || self.souls[u].limbo))
                        || !self.there(u)
                        || filter.as_deref().is_some_and(|t| !self.test(t, &with(c, u)))
                    {
                        continue;
                    }
                    n += 1;
                }
                cmp.test(n as f64, self.val(value, c))
            }
            Test::Valid(who) => {
                let g = self.aim(who, c);
                g.iter().any(|u| self.there(u))
            }
            Test::Team(who, light) => {
                let u = first(self, who);
                u != NONE && u != self.level() && self.is_dark(u) != *light
            }
            Test::Life(who, l) => {
                let u = first(self, who);
                u != NONE && {
                    let (up, limbo) = (self.there(u), self.souls[u].limbo);
                    match l {
                        Life::Alive => up && !limbo,
                        Life::Limbo => up && limbo,
                        Life::AliveOrLimbo => up,
                        Life::Deathrattle => !up,
                        Life::Any => true,
                    }
                }
            }
            Test::Same(a, b) => {
                let (a, b) = (first(self, a), first(self, b));
                a == b && a != NONE
            }
            Test::Meets(a, b) => {
                let (a, b) = (self.aim(a, c), self.aim(b, c));
                a.iter().any(|u| b.has(u))
            }
            Test::AnyOf(who, t) => {
                let g = self.aim(who, c);
                g.iter().any(|u| self.test(t, &with(c, u)))
            }
            Test::ModIs(n) => c.ev.md == *n,
            Test::ModFlag(f) => c.ev.md_flags & f != 0,
            Test::ModVar { key, cmp, value } => {
                let x = self.mark_at(c.ev.md_on, c.ev.md_uid).and_then(|m| read(&m.vars, *key)).unwrap_or(0.0);
                cmp.test(x, self.val(value, c))
            }
            Test::ModLayer { cmp, value } => {
                let x = self.mark_at(c.ev.md_on, c.ev.md_uid).map_or(0.0, |m| m.layer);
                cmp.test(x, self.val(value, c))
            }
            Test::ModValue { who, name, slot, cmp, value } => {
                let u = first(self, who);
                let x = if u == NONE { 0.0 } else { self.find_mark(u, *name, c).map_or(0.0, |m| self.slot_of(m, *slot)) };
                cmp.test(x, self.val(value, c))
            }
            Test::Wave { cmp, value } => cmp.test(self.wave as f64 + 1.0, self.val(value, c)),
            Test::Stage(_) => false,
            Test::Chance(v) => {
                let p = self.val(v, c);
                self.fate() < p
            }
            Test::Place { who, light, at } => {
                let u = first(self, who);
                let g = self.members(!*light);
                match (g.iter().position(|x| x == u), at) {
                    (None, _) => false,
                    (Some(p), Place::Left) => p == 0,
                    (Some(p), Place::Right | Place::Max) => p + 1 == g.len(),
                    (Some(p), Place::Pos(k)) => p + 1 == *k,
                }
            }
            Test::SkillKind(k) => self.den().kind == *k,
            Test::SkillName(k) => self.den().skill == *k,
            Test::Param { cmp, value } => cmp.test(c.ev.value, self.val(value, c)),
            Test::ParamText(s) => c.ev.text == *s,
            Test::Summoned { by, who } => {
                let by = self.aim(by, c);
                let g = self.aim(who, c);
                g.iter().any(|u| {
                    let s = if self.units[u].foe { self.souls[u].summoner } else { self.units[u].owner };
                    s != NONE && s != u && by.has(s)
                })
            }
            Test::TurnOwner(who) => {
                let u = first(self, who);
                u != NONE && u == self.current
            }
            Test::TurnActor(who) => {
                let u = first(self, who);
                let a = self.den().actor;
                u != NONE && u == if a == NONE { self.current } else { a }
            }
            Test::Inserted => self.den().inserted,
            Test::Comic => self.den().comic,
            Test::TurnStart => self.den().turn_start,
            Test::Kind(who, k) => {
                let u = first(self, who);
                u != NONE && !self.is_abstract(u) && {
                    let x = &self.units[u];
                    match k {
                        Kind::Avatar => !x.foe && x.entity == 0,
                        Kind::Servant => !x.foe && x.entity > 0,
                        Kind::Monster => x.foe,
                        Kind::BattleEvent => false,
                    }
                }
            }
            Test::Element(who, e) => {
                let u = first(self, who);
                u != NONE && !self.units[u].foe && self.units[u].el == *e
            }
            Test::HitElement(m) => m & (1 << c.ev.el) != 0,
            Test::HitKind(l) => l.contains(&c.ev.kind),
            Test::Bars { who, cmp, value } => {
                let u = first(self, who);
                u != NONE && cmp.test(self.souls[u].bars as f64 - 1.0, self.val(value, c))
            }
            Test::Hidden(who) => {
                let u = first(self, who);
                u != NONE && self.souls[u].hidden
            }
            Test::Rested { skill, every } => {
                let s = &self.souls[c.caster];
                s.dates.iter().find(|x| x.0 == *skill).is_none_or(|x| self.time - x.1 >= *every - 1e-6)
            }
            Test::Able(who) => {
                let u = first(self, who);
                u != NONE && self.there(u) && !self.souls[u].limbo && !self.units[u].broken && !self.dazed(u)
            }
            Test::Mate(who) => {
                let u = first(self, who);
                u != NONE && u != c.caster && self.is_dark(u) == self.is_dark(c.caster)
            }
            Test::Signal(k) => c.ev.signal == *k,
            Test::Usable { skill, first, every } => {
                let s = &self.souls[c.caster];
                match s.used.iter().find(|x| x.0 == *skill) {
                    Some(x) => (s.acts - x.1) as f64 >= *every,
                    None => s.acts as f64 >= *first,
                }
            }
        }
    }
}
