//! Instructions : variables.

use super::*;

impl<'a> Sim<'a> {
    /// Variables : écrites, ou relevées sur le combat.
    pub(super) fn op_value(&mut self, op: &'a Op, c: &Cx<'a>) {
        match op {
            Op::Set { who, key, scope, value } => {
                let x = self.val(value, c);
                for u in self.aim(who, c).iter() {
                    self.put(u, *key, *scope, x, c);
                }
            }
            Op::AddVar { who, key, scope, value, min, max } => {
                let x = self.val(value, c);
                let (lo, hi) = (min.as_ref().map(|v| self.val(v, c)), max.as_ref().map(|v| self.val(v, c)));
                for u in self.aim(who, c).iter() {
                    let mut y = self.get(u, *key, *scope, c) + x;
                    y = hi.map_or(y, |h| y.min(h));
                    y = lo.map_or(y, |l| y.max(l));
                    self.put(u, *key, *scope, y, c);
                }
            }
            Op::ReadProp { who, key, scope, prop } => {
                let u = self.aim(who, c).get(0);
                let x = self.prop(u, *prop);
                self.store(*key, *scope, x, c);
            }
            Op::ReadHp { who, key } => {
                let u = self.aim(who, c).get(0);
                let x = if u == NONE { 0.0 } else { self.units[u].hp.max(0.0) / self.top(u).max(1.0) };
                self.store(*key, Scope::Auto, x, c);
            }
            Op::ReadCount { who, key, scope, alive, filter } => {
                let g = self.aim(who, c);
                let mut n = 0.0;
                for u in g.iter() {
                    if self.there(u) && !(*alive && self.souls[u].limbo) && filter.as_deref().is_none_or(|t| self.test(t, &with(c, u))) {
                        n += 1.0;
                    }
                }
                self.store(*key, *scope, n, c);
            }
            Op::ReadMod { who, name, key, slot, k } => {
                let u = self.aim(who, c).get(0);
                let x = if u == NONE { 0.0 } else { self.find_mark(u, *name, c).map_or(0.0, |m| self.slot_of(m, *slot)) };
                let x = x * self.val(k, c);
                self.store(*key, Scope::Auto, x, c);
            }
            Op::ReadVar { from, key, name, to, into } => {
                let u = self.aim(from, c).get(0);
                let x = match name {
                    Some(n) if u != NONE => self.find_mark(u, Some(*n), c).and_then(|m| read(&m.vars, *key)).unwrap_or(0.0),
                    _ => self.get(u, *key, Scope::Auto, c),
                };
                for v in self.aim(to, c).iter() {
                    self.put(v, *into, Scope::Auto, x, c);
                }
            }
            Op::ReadWave(k) => self.store(*k, Scope::Auto, self.wave as f64 + 1.0, c),
            Op::ReadClock(k) => self.store(*k, Scope::Auto, self.time, c),
            Op::ReadParam(k) => self.store(*k, Scope::Auto, c.ev.value, c),
            Op::ReadPhases { who, key } => {
                let u = self.aim(who, c).get(0);
                let x = if u == NONE { 1 } else { self.souls[u].beast.map_or(1, |b| b.phases) };
                self.store(*key, Scope::Auto, x as f64, c);
            }
            Op::ReadId { who, key } => {
                let u = self.aim(who, c).get(0);
                let x = self.fighters.get(u).map_or(0, |f| f.id);
                self.store(*key, Scope::Auto, x as f64, c);
            }
            Op::ReadPlace { who, key } => {
                let u = self.aim(who, c).get(0);
                let x = if u == NONE { 0 } else { self.place(u) + 1 };
                self.store(*key, Scope::Auto, x as f64, c);
            }
            Op::ReadDamage { key, scope } => self.store(*key, *scope, c.ev.dmg, c),
            Op::ReadSp { key, scope } => {
                let x = self.den().sp_change;
                self.store(*key, *scope, x, c);
            }
            Op::ReadSpMax(k) => self.store(*k, Scope::Auto, self.sp_max, c),
            Op::ReadChange(k) => {
                let x = self.den().change;
                self.store(*k, Scope::Auto, x, c);
            }
            Op::ReadPunch { key, scope } => self.store(*key, *scope, self.punch, c),
            Op::SetModVar { who, name, key, value, add } => {
                let x = self.val(value, c);
                for u in self.aim(who, c).iter() {
                    if let Some(m) = self.souls[u].marks.iter_mut().find(|m| m.def.name == *name && !m.dying) {
                        let old = read(&m.vars, *key).unwrap_or(0.0);
                        let new = if *add { old + x } else { x };
                        write(&mut m.vars, *key, new);
                        let (def, uid) = (m.def, m.uid);
                        self.watch(def, u, uid, *key, false, old, new);
                    }
                }
            }
            Op::SetModSlot { who, name, slot, value, add } => {
                let x = self.val(value, c);
                let g = if name.is_none() && c.uid != 0 { Group::one(c.owner) } else { self.aim(who, c) };
                for u in g.iter() {
                    let Some(uid) = self.find_mark(u, *name, c).map(|m| m.uid) else { continue };
                    let Some(m) = self.souls[u].marks.iter_mut().find(|m| m.uid == uid) else { continue };
                    let f = |old: f64| if *add { old + x } else { x };
                    let gone = match slot {
                        Slot::Layer => {
                            m.layer = f(m.layer).clamp(0.0, m.max);
                            false
                        }
                        Slot::MaxLayer => {
                            m.max = f(m.max);
                            m.layer = m.layer.min(m.max);
                            false
                        }
                        Slot::Life => {
                            m.life = f(m.life);
                            m.life <= 0.0
                        }
                        Slot::Count => {
                            m.count = f(m.count);
                            m.count <= 0.0
                        }
                        Slot::Shield => {
                            m.shield = f(m.shield).max(0.0);
                            false
                        }
                    };
                    if gone {
                        self.detach(u, uid);
                    } else if *slot == Slot::Layer {
                        self.fire_mark(u, uid, On::Stack, c.ev);
                    }
                }
            }
            Op::Custom { who, kind, key, value } => {
                let x = match (value, key) {
                    (Some(v), _) => self.val(v, c),
                    (None, Some(k)) => self.var(*k, c),
                    _ => 0.0,
                };
                for u in self.aim(who, c).iter() {
                    let ev = Ev { value: x, signal: *kind, ..Ev::of(u) };
                    // Le signal 1 fait agir les effets sur la durée ; les autres annoncent un changement de phase.
                    let l: Vec<u32> = self.souls[u]
                        .marks
                        .iter()
                        .filter(|m| !m.dying && m.def.hears & On::CustomEvent.bit() != 0 && (m.def.flags & flag::DOT != 0) == (*kind == 1))
                        .map(|m| m.uid)
                        .collect();
                    for uid in l {
                        self.fire_mark(u, uid, On::CustomEvent, ev);
                    }
                }
            }
            _ => unreachable!("instruction d'un autre groupe"),
        }
    }
}
