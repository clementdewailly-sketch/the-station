//! Instructions : enchaînements et capacités.

use super::*;

impl<'a> Sim<'a> {
    pub(super) fn go(&mut self, b: &'a Block, c: &Cx<'a>) {
        for op in b.iter() {
            let d = self.den();
            if d.fuel == 0 {
                d.snag(|| "boucle trop longue".into());
                return;
            }
            d.fuel -= 1;
            self.op(op, c);
        }
    }

    pub(super) fn scope_of(&mut self, u: usize, a: &'a Ability, beast: Option<&'a Beast>) -> usize {
        let born = self.souls[u].born;
        let l = &self.den().scopes;
        if let Some(i) = l.iter().position(|s| s.unit == u && s.born == born && s.ability == a.name) {
            return i;
        }
        let c = Cx {
            caster: u,
            owner: u,
            uid: 0,
            scope: NONE,
            beast,
            target: NONE,
            targets: Group::EMPTY,
            ev: Ev::NOTHING,
        };
        let vars = a
            .vars
            .iter()
            .map(|(k, r)| {
                let x = match r {
                    Read::Param(s, i) => beast.and_then(|b| b.params.get(s)).and_then(|p| p.get(*i)).copied().unwrap_or(0.0),
                    Read::Val(v) => self.val(v, &c),
                };
                (*k, x)
            })
            .collect();
        let l = &mut self.den().scopes;
        l.push(Vars { unit: u, born, ability: a.name, vars });
        l.len() - 1
    }

    /// Lance une capacité d'une unité.
    pub(super) fn cast(&mut self, u: usize, name: Sym, beast: Option<&'a Beast>, target: usize, targets: Group, vars: &[(i32, f64)]) {
        // Une capacité appartient à l'ennemi qui la lance, sinon à celui qui l'a donnée.
        let beast = self.souls[u].beast.filter(|b| self.book().ability(b, name).is_some()).or(beast);
        let Some(b) = beast else { return };
        let Some(a) = self.book().ability(b, name) else { return };
        let a: &'a Ability = a;
        if a.start.is_empty() {
            return;
        }
        let scope = self.scope_of(u, a, beast);
        for (k, x) in vars {
            write(&mut self.den().scopes[scope].vars, *k, *x);
        }
        let targets = match a.target {
            Reach::Enemies => self.members(!self.is_dark(u)),
            Reach::Allies => self.members(self.is_dark(u)),
            Reach::Light => self.members(false),
            Reach::Dark => self.members(true),
            _ => targets,
        };
        let target = if target != NONE { target } else { targets.get(0) };
        let ev = Ev { param: target, list: targets, ..Ev::NOTHING };
        self.go(&a.start, &Cx { caster: u, owner: u, uid: 0, scope, beast, target, targets, ev });
    }

    /// Donne une capacité passive à une unité.
    pub(super) fn learn(&mut self, u: usize, name: Sym, beast: Option<&'a Beast>, start: bool) {
        let Some(b) = beast else { return };
        let Some(a) = self.book().ability(b, name) else { return };
        let a: &'a Ability = a;
        let scope = self.scope_of(u, a, beast);
        let c = Cx {
            caster: u,
            owner: u,
            uid: 0,
            scope,
            beast,
            target: u,
            targets: Group::one(u),
            ev: Ev::of(u),
        };
        self.go(if start { &a.start } else { &a.add }, &c);
    }

    pub(super) fn picked(&mut self, who: &'a Aim, filter: &'a Option<Test>, max: &'a Option<Val>, random: bool, limbo: bool, c: &Cx<'a>) -> Group {
        let g = self.aim(who, c);
        let g = if random { self.shuffled(g) } else { g };
        let max = max.as_ref().map_or(f64::MAX, |m| self.val(m, c));
        let mut out = Group::EMPTY;
        for u in g.iter() {
            if out.len() as f64 >= max {
                break;
            }
            if !self.there(u) || (self.souls[u].limbo && !limbo) {
                continue;
            }
            if filter.as_ref().is_none_or(|t| self.test(t, &with(c, u))) {
                out.push(u);
            }
        }
        out
    }

    pub(super) fn op(&mut self, op: &'a Op, c: &Cx<'a>) {
        match op {
            Op::Unknown { .. } | Op::Block { .. } | Op::If { .. } | Op::Each { .. } | Op::List { .. }
            | Op::OnMod { .. } | Op::Loop { .. } | Op::While { .. } | Op::Switch { .. }
            | Op::SwitchElement { .. } | Op::Random { .. } | Op::Template { .. } | Op::Cast { .. }
            | Op::Learn { .. } | Op::Passive { .. } | Op::Insert { .. } | Op::Event { .. } | Op::Again { .. }
            | Op::Aha { .. } | Op::AbortInsert { .. } | Op::Pick { .. } | Op::Use { .. }
            | Op::UseSequence { .. } => self.op_flow(op, c),
            Op::Set { .. } | Op::AddVar { .. } | Op::ReadProp { .. } | Op::ReadHp { .. } | Op::ReadCount { .. }
            | Op::ReadMod { .. } | Op::ReadVar { .. } | Op::ReadWave { .. } | Op::ReadClock { .. }
            | Op::ReadParam { .. } | Op::ReadPhases { .. } | Op::ReadId { .. } | Op::ReadPlace { .. }
            | Op::ReadDamage { .. } | Op::ReadSp { .. } | Op::ReadSpMax { .. } | Op::ReadChange { .. }
            | Op::ReadPunch { .. } | Op::SetModVar { .. } | Op::SetModSlot { .. } | Op::Custom { .. } => self.op_value(op, c),
            Op::Add { .. } | Op::Remove { .. } | Op::RemoveSelf { .. } | Op::RemoveFlag { .. }
            | Op::Dispel { .. } | Op::Prefer { .. } | Op::Property { .. } | Op::Resist { .. }
            | Op::FlagResist { .. } | Op::Command { .. } | Op::LockStance { .. } | Op::NoSkill { .. }
            | Op::Unique { .. } | Op::Weak { .. } | Op::Guard { .. } | Op::Unweak { .. } | Op::Unguard { .. } => self.op_state(op, c),
            Op::Damage { .. } | Op::LoseHp { .. } | Op::LoseFlat { .. } | Op::LockUnit { .. } | Op::Heal { .. }
            | Op::SetHp { .. } | Op::BelowZero { .. } | Op::LockHp { .. } | Op::ShareHp { .. }
            | Op::UnshareHp { .. } | Op::Energy { .. } | Op::Sp { .. } | Op::SpMax { .. } | Op::Punch { .. }
            | Op::Shield { .. } | Op::ScaleHit { .. } | Op::FinalHit { .. } | Op::ScaleHeal { .. } => self.op_life(op, c),
            Op::Delay { .. } | Op::RawDelay { .. } | Op::SetDelay { .. } | Op::Follow { .. }
            | Op::TurnCost { .. } | Op::Link { .. } | Op::LockDelay { .. } | Op::Playable { .. }
            | Op::Summon { .. } | Op::Kill { .. } | Op::Vanish { .. } | Op::Phase { .. } | Op::EndBreak { .. }
            | Op::Break { .. } | Op::ResetStance { .. } | Op::Stance { .. } | Op::CutStance { .. }
            | Op::Move { .. } | Op::Leave { .. } | Op::Join { .. } | Op::Untargetable { .. } => self.op_field(op, c),
        }
    }

    /// Enchaînements : conditions, boucles, capacités lancées.
    pub(super) fn op_flow(&mut self, op: &'a Op, c: &Cx<'a>) {
        match op {
            Op::Unknown(_) => {}
            Op::Block(b) => self.go(b, c),
            Op::If { test, yes, no } => {
                let b = if self.test(test, c) { yes } else { no };
                self.go(b, c);
            }
            Op::Each { who, filter, max, random, limbo, body, none } => {
                let g = self.picked(who, filter, max, *random, *limbo, c);
                for u in g.iter() {
                    self.go(body, &with(c, u));
                }
                if g.len() == 0 {
                    self.go(none, c);
                }
            }
            Op::List { who, filter, max, random, body, none } => {
                let g = self.picked(who, filter, max, *random, false, c);
                if g.len() == 0 {
                    self.go(none, c);
                } else {
                    let mut c = *c;
                    (c.ev.list, c.ev.param) = (g, g.get(0));
                    self.go(body, &c);
                }
            }
            Op::OnMod { who, name, by, filter, max, body, none } => {
                let by = by.as_ref().map(|b| self.aim(b, c));
                let max = max.as_ref().map_or(f64::MAX, |m| self.val(m, c));
                let g = self.aim(who, c);
                let mut n = 0.0;
                for u in g.iter() {
                    let l: Vec<(u32, Flags)> = self.souls[u]
                        .marks
                        .iter()
                        .filter(|m| m.def.name == *name && !m.dying && by.is_none_or(|g| g.has(m.caster)))
                        .map(|m| (m.uid, m.def.flags))
                        .collect();
                    for (uid, flags) in l {
                        let mut c = with(c, u);
                        (c.ev.md, c.ev.md_uid, c.ev.md_on, c.ev.md_flags) = (*name, uid, u, flags);
                        if n >= max || filter.as_ref().is_some_and(|t| !self.test(t, &c)) {
                            continue;
                        }
                        n += 1.0;
                        self.go(body, &c);
                    }
                }
                if n == 0.0 {
                    self.go(none, c);
                }
            }
            Op::Loop { n, body } => {
                for _ in 0..self.val(n, c).round().clamp(0.0, 50.0) as u32 {
                    self.go(body, c);
                }
            }
            Op::While { test, body } => {
                for _ in 0..50 {
                    if !self.test(test, c) {
                        break;
                    }
                    self.go(body, c);
                }
            }
            Op::Switch { on, cases, other } => {
                let x = self.val(on, c);
                let b = cases.iter().find(|k| (self.val(&k.0, c) - x).abs() < 1e-6).map_or(other, |k| &k.1);
                self.go(b, c);
            }
            Op::SwitchElement { cases } => {
                if let Some(k) = cases.iter().find(|k| k.0 == c.ev.el) {
                    self.go(&k.1, c);
                }
            }
            Op::Random { odds, bodies, n } => {
                let n = n.as_ref().map_or(1.0, |v| self.val(v, c)).max(0.0) as usize;
                let mut w: Vec<f64> = (0..bodies.len()).map(|i| odds.get(i).map_or(1.0, |v| self.val(v, c)).max(0.0)).collect();
                for _ in 0..n.min(w.len()) {
                    let mut x = self.fate() * w.iter().sum::<f64>();
                    let Some(k) = w.iter().position(|w| {
                        x -= w;
                        *w > 0.0 && x < 0.0
                    }) else {
                        break;
                    };
                    w[k] = 0.0;
                    self.go(&bodies[k], c);
                }
            }
            Op::Template { name, param, vars } => {
                let Some(b) = self.book().template(c.beast, *name) else { return };
                let mut c = *c;
                if let Some(p) = param {
                    let g = self.aim(p, &c);
                    (c.ev.list, c.ev.param) = (g, g.get(0));
                }
                for (k, v) in vars.iter() {
                    let x = self.val(v, &c);
                    self.store(*k, Scope::Auto, x, &c);
                }
                self.go(b, &c);
            }
            Op::Cast { who, target, ability, vars } => {
                let v: Vec<_> = vars.iter().map(|(k, v)| (*k, self.val(v, c))).collect();
                let t = match target {
                    Some(t) => self.aim(t, c),
                    None => c.targets,
                };
                let first = if target.is_some() { t.get(0) } else { c.target };
                for u in self.aim(who, c).iter() {
                    self.cast(u, *ability, c.beast, first, t, &v);
                }
            }
            Op::Learn(a) => {
                self.learn(c.owner, *a, c.beast, false);
            }
            Op::Passive(a) => {
                let l = self.level();
                self.learn(l, *a, c.beast, false);
                self.learn(l, *a, c.beast, true);
            }
            Op::Insert(i) => self.enqueue(i, c),
            Op::Event { id, vars, then } => {
                let vars = vars.iter().map(|(k, v)| (*k, self.val(v, c))).collect();
                let u = self.invite(*id, vars, c);
                if u != NONE {
                    self.go(then, &Cx { ev: Ev::of(u), ..*c });
                }
            }
            Op::Again => self.den().again = true,
            Op::Aha(v) => {
                let x = self.val(v, c);
                self.aha_instant((x > 0.0).then_some(x), 1.0);
            }
            Op::AbortInsert { who, ability } => {
                let g = self.aim(who, c);
                self.den().inserts.retain(|q| !(g.has(q.unit) && (*ability == 0 || q.what.ability == *ability)));
            }
            Op::Pick { skill, by } => {
                let l = &mut self.souls[c.caster].picks;
                l.retain(|p| p.0 != *skill);
                l.push((*skill, by));
            }
            Op::Use(s) => self.use_skill(c.caster, *s),
            Op::UseSequence => {
                let s = &mut self.souls[c.caster];
                let Some(b) = s.beast else { return };
                if !b.sequence.is_empty() {
                    let k = b.sequence[s.seq % b.sequence.len()];
                    s.seq += 1;
                    self.use_skill(c.caster, k);
                }
            }
            _ => unreachable!("instruction d'un autre groupe"),
        }
    }

    pub(super) fn store(&mut self, key: i32, scope: Scope, x: f64, c: &Cx<'a>) {
        let u = if c.uid != 0 { c.owner } else { c.caster };
        self.put(u, key, scope, x, c);
    }
}
