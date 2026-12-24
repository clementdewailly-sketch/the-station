//! Variables des scripts et formules.

use super::*;

impl<'a> Sim<'a> {
    pub(super) fn mark_at(&self, u: usize, uid: u32) -> Option<&Mark<'a>> {
        if uid == 0 || u == NONE {
            return None;
        }
        self.souls[u].marks.iter().find(|m| m.uid == uid)
    }

    pub(super) fn var(&self, key: i32, c: &Cx<'a>) -> f64 {
        if let Some(x) = self.mark_at(c.owner, c.uid).and_then(|m| read(&m.vars, key)) {
            return x;
        }
        if c.scope != NONE {
            if let Some(x) = read(&self.den.as_ref().unwrap().scopes[c.scope].vars, key) {
                return x;
            }
        }
        let (a, b) = if c.uid != 0 { (c.owner, c.caster) } else { (c.caster, c.owner) };
        for u in [a, b, self.level()] {
            if u != NONE {
                if let Some(x) = read(&self.souls[u].vars, key) {
                    return x;
                }
            }
        }
        0.0
    }

    pub(super) fn get(&self, who: usize, key: i32, scope: Scope, c: &Cx<'a>) -> f64 {
        let unit = |u: usize| if u == NONE { 0.0 } else { read(&self.souls[u].vars, key).unwrap_or(0.0) };
        match scope {
            Scope::Unit => unit(who),
            Scope::Caster => unit(c.caster),
            Scope::Owner => unit(c.owner),
            Scope::Mod => self.var(key, c),
            Scope::Auto if who == c.owner || who == c.caster => self.var(key, c),
            Scope::Auto => unit(who),
        }
    }

    pub(super) fn put(&mut self, who: usize, key: i32, scope: Scope, x: f64, c: &Cx<'a>) {
        let who = match scope {
            Scope::Caster => c.caster,
            Scope::Owner => c.owner,
            _ => who,
        };
        if who == NONE {
            return;
        }
        let local = scope == Scope::Mod || (scope == Scope::Auto && (who == c.owner || who == c.caster));
        if local {
            if c.uid != 0 {
                if let Some(m) = self.souls[c.owner].marks.iter_mut().find(|m| m.uid == c.uid) {
                    if scope == Scope::Mod || read(&m.vars, key).is_some() {
                        let old = read(&m.vars, key).unwrap_or(0.0);
                        write(&mut m.vars, key, x);
                        let (def, uid) = (m.def, m.uid);
                        self.watch(def, c.owner, uid, key, false, old, x);
                        return;
                    }
                }
            }
            if c.scope != NONE {
                let v = &mut self.den().scopes[c.scope].vars;
                if read(v, key).is_some() {
                    write(v, key, x);
                    return;
                }
            }
            // Une variable que personne n'a déclarée appartient à l'altération qui l'écrit :
            // elle disparaît avec elle, et se lit chez elle depuis une compétence.
            if c.uid != 0 && who == c.owner && read(&self.souls[who].vars, key).is_none() {
                if let Some(m) = self.souls[who].marks.iter_mut().find(|m| m.uid == c.uid) {
                    write(&mut m.vars, key, x);
                    let def = m.def;
                    self.watch(def, who, c.uid, key, false, 0.0, x);
                    return;
                }
            }
        }
        let old = read(&self.souls[who].vars, key).unwrap_or(0.0);
        write(&mut self.souls[who].vars, key, x);
        if (x - old).abs() > 1e-9 {
            let l: Vec<_> = self.souls[who].marks.iter().filter(|m| !m.def.watch.is_empty()).map(|m| (m.def, m.uid)).collect();
            for (def, uid) in l {
                self.watch(def, who, uid, key, true, old, x);
            }
        }
    }

    /// Réactions au changement d'une variable.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn watch(&mut self, def: &'a Modifier, u: usize, uid: u32, key: i32, unit: bool, old: f64, new: f64) {
        for w in def.watch.iter().filter(|w| w.key == key && (w.unit || !unit || w.unit == unit)) {
            let Some(c) = self.cx_of(u, uid, Ev::of(u)) else { return };
            self.range(w, old, new, &c);
        }
    }

    /// Réactions au changement d'une propriété, relevées entre deux actions.
    pub(in crate::combat::engine) fn sense(&mut self) {
        if self.den.is_none() || !self.den().senses {
            return;
        }
        for u in 0..self.units.len() {
            let l: Vec<_> = self.souls[u].marks.iter().filter(|m| !m.def.sense.is_empty()).map(|m| (m.def, m.uid)).collect();
            for (def, uid) in l {
                let now: Vec<f64> = def.sense.iter().map(|(p, _)| self.prop(u, *p)).collect();
                let Some(m) = self.souls[u].marks.iter_mut().find(|m| m.uid == uid) else { continue };
                let old = std::mem::replace(&mut m.sensed, now.clone());
                for (i, (_, w)) in def.sense.iter().enumerate() {
                    let Some(&was) = old.get(i) else { break };
                    if (was - now[i]).abs() < 1e-9 {
                        continue;
                    }
                    let Some(c) = self.cx_of(u, uid, Ev::of(u)) else { break };
                    self.range(w, was, now[i], &c);
                }
            }
        }
    }

    pub(super) fn range(&mut self, w: &'a crate::combat::book::Watch, old: f64, new: f64, c: &Cx<'a>) {
        let (lo, hi) = (self.val(&w.min, c), self.val(&w.max, c));
        let within = |x: f64| x >= lo - 1e-6 && x <= hi + 1e-6;
        match (within(old), within(new)) {
            (false, true) => {
                self.go(&w.enter, c);
                self.go(&w.change, c);
            }
            (true, true) => self.go(&w.change, c),
            (true, false) => self.go(&w.exit, c),
            _ => {}
        }
    }

    /// L'ordre d'action vient d'avancer.
    pub(in crate::combat::engine) fn clock(&mut self) {
        if self.den.is_some() {
            self.tell(On::ListenGlobalActionDelayChanged, Ev::NOTHING);
        }
    }

    /// Le Panache vient de passer de `old` à `new`.
    pub(in crate::combat::engine) fn punched(&mut self, old: f64, new: f64) {
        if self.den.is_none() || old == new {
            return;
        }
        for u in 0..self.units.len() {
            let l: Vec<_> = self.souls[u].marks.iter().filter(|m| m.def.watch.iter().any(|w| w.key == PUNCH)).map(|m| (m.def, m.uid)).collect();
            for (def, uid) in l {
                self.den().change = new - old;
                self.watch(def, u, uid, PUNCH, true, old, new);
            }
        }
    }

    pub(super) fn val(&self, v: &Val, c: &Cx<'a>) -> f64 {
        match v {
            Val::K(k) => *k,
            Val::X(l) => {
                let mut s = [0.0f64; 16];
                let mut n = 0;
                for t in l.iter() {
                    match *t {
                        Tok::K(k) => {
                            s[n] = k;
                            n += 1;
                        }
                        Tok::V(k) => {
                            s[n] = self.var(k, c);
                            n += 1;
                        }
                        Tok::Neg if n >= 1 => s[n - 1] = -s[n - 1],
                        Tok::Floor if n >= 1 => s[n - 1] = s[n - 1].floor(),
                        Tok::Ceil if n >= 1 => s[n - 1] = s[n - 1].ceil(),
                        Tok::Round if n >= 1 => s[n - 1] = s[n - 1].round(),
                        Tok::Trunc if n >= 1 => s[n - 1] = s[n - 1].trunc(),
                        Tok::Abs if n >= 1 => s[n - 1] = s[n - 1].abs(),
                        Tok::Clamp if n >= 3 => {
                            n -= 2;
                            s[n - 1] = s[n - 1].max(s[n]).min(s[n + 1]);
                        }
                        _ if n >= 2 => {
                            let (a, b) = (s[n - 2], s[n - 1]);
                            n -= 1;
                            s[n - 1] = match *t {
                                Tok::Add => a + b,
                                Tok::Sub => a - b,
                                Tok::Mul => a * b,
                                Tok::Div if b != 0.0 => a / b,
                                Tok::Mod if b != 0.0 => a % b,
                                Tok::Max => a.max(b),
                                Tok::Min => a.min(b),
                                Tok::Pow => a.powf(b),
                                _ => 0.0,
                            };
                        }
                        _ => {}
                    }
                    if n >= 16 {
                        break;
                    }
                }
                s[0]
            }
        }
    }
}
