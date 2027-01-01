//! Moments du combat, et états qui y réagissent.

use super::*;

impl<'a> Sim<'a> {
    pub(super) fn cx_of(&self, u: usize, uid: u32, ev: Ev) -> Option<Cx<'a>> {
        let m = self.mark_at(u, uid)?;
        Some(Cx { caster: m.caster, owner: u, uid, scope: m.scope, beast: m.beast, target: m.target, targets: Group::one(m.target), ev })
    }

    /// Un état que les scripts des boss cherchent, sur ces unités ou sur le niveau.
    pub(in crate::combat::engine) fn brand(&mut self, name: &str, who: Option<Group>) {
        let Some(name) = self.den.as_ref().map(|d| d.book.find(name)).filter(|n| *n != 0) else { return };
        for u in who.unwrap_or_else(|| Group::one(self.level())).iter() {
            self.souls[u].brands.push(name);
        }
    }

    /// Fait réagir les états d'une unité.
    pub(in crate::combat::engine) fn emit(&mut self, on: On, u: usize, ev: Ev) {
        if self.den.is_none() || u == NONE || self.souls[u].hears & on.bit() == 0 {
            return;
        }
        let mut l = self.heard.pop().unwrap_or_default();
        for m in &self.souls[u].marks {
            if m.def.hears & on.bit() != 0 && !m.dying {
                l.extend(m.def.on.iter().filter(|r| r.on == on).map(|r| (r.priority, m.uid, &r.body)));
            }
        }
        l.sort_by_key(|x| std::cmp::Reverse(x.0));
        for (_, uid, b) in l.drain(..) {
            if let Some(c) = self.cx_of(u, uid, ev) {
                self.go(b, &c);
            }
        }
        self.heard.push(l);
    }

    /// Fait réagir tout ce qui écoute ce moment, où que ce soit.
    pub(in crate::combat::engine) fn tell(&mut self, on: On, ev: Ev) {
        if self.den.is_none() || self.ears & on.bit() == 0 {
            return;
        }
        for u in 0..self.units.len() {
            if self.souls[u].hears & on.bit() != 0 && self.there(u) {
                self.emit(on, u, ev);
            }
        }
    }

    /// L'unité ignore-t-elle cet effet de contrôle ?
    pub(super) fn shrugs(&mut self, u: usize, name: Sym, c: &Cx<'a>) -> bool {
        if u >= self.foe0 || !self.is_dark(c.caster) {
            return false;
        }
        let Some(flags) = self.book().modifier(c.beast, name).map(|m| m.flags) else { return false };
        if flags & flag::DOT != 0 {
            let hardy = self.stat(u, Stat::Hardy, &self.ctx(0, u));
            return hardy > 0.0 && self.fate() < hardy;
        }
        if flags & flag::CTRL == 0 {
            return false;
        }
        let steady = self.stat(u, Stat::Steady, &self.ctx(0, u));
        if steady > 0.0 && self.fate() < steady {
            return true;
        }
        let s = &mut self.souls[u];
        if s.ward > 0.0 {
            s.ward -= 1.0;
            return true;
        }
        if s.shared_ward > 0.0 {
            self.den().warded = true;
            return true;
        }
        false
    }

    /// Un soigneur retire des affaiblissements, les plus récents d'abord.
    pub(in crate::combat::engine) fn cleanse(&mut self, u: usize, n: usize) {
        if self.den.is_none() || u >= self.foe0 {
            return;
        }
        for _ in 0..n {
            let last = self.souls[u].marks.iter().filter(|m| m.def.bad && !m.dying && self.is_dark(m.caster)).map(|m| m.uid).max();
            let Some(uid) = last else { return };
            self.fire_mark(u, uid, On::Dispel, Ev::of(u));
            self.detach(u, uid);
        }
    }

    pub(in crate::combat::engine) fn boons(&self, f: usize) -> usize {
        self.souls[f].marks.iter().filter(|m| m.def.good && !m.dying).count()
    }

    /// Une capacité dissipe des bonus d'un ennemi, les plus récents d'abord.
    pub(in crate::combat::engine) fn strip(&mut self, f: usize, n: usize) {
        for _ in 0..n {
            let last = self.souls[f].marks.iter().filter(|m| m.def.good && !m.dying).map(|m| m.uid).max();
            let Some(uid) = last else { return };
            self.fire_mark(f, uid, On::Dispel, Ev::of(f));
            self.detach(f, uid);
        }
    }

    /// Des états vont être dissipés.
    pub(super) fn dispelled(&mut self, u: usize, flags: Flags) {
        if self.souls[u].hears & On::Dispel.bit() == 0 {
            return;
        }
        let l: Vec<u32> = self.souls[u].marks.iter().filter(|m| m.def.flags & flags != 0).map(|m| m.uid).collect();
        for uid in l {
            self.fire_mark(u, uid, On::Dispel, Ev::of(u));
        }
    }

    pub(super) fn fire_mark(&mut self, u: usize, uid: u32, on: On, ev: Ev) {
        let Some(m) = self.mark_at(u, uid) else { return };
        let def = m.def;
        if def.hears & on.bit() == 0 {
            return;
        }
        for r in def.on.iter().filter(|r| r.on == on) {
            if let Some(c) = self.cx_of(u, uid, ev) {
                self.go(&r.body, &c);
            }
        }
    }
}
