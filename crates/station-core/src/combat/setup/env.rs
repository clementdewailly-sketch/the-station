//! Applique un build à un script : valeurs, eidolons, traces.

use super::*;

/// Valeurs qui remplacent les paramètres d'un script.
pub(super) struct Env<'a> {
    pub param: &'a dyn Fn(u32, u8) -> Option<f64>,
    /// Compétence en cours (suffixe), pour `$1`.
    pub skill: u32,
    pub eidolon: u32,
    pub ex: bool,
    pub traces: [bool; 3],
    pub pieces: u8,
}

impl Env<'_> {
    fn open(&self, g: Gate) -> bool {
        match g {
            Gate::Always => true,
            Gate::Eidolon(n) => self.eidolon >= n as u32,
            Gate::Ex => self.ex,
            Gate::Trace(n) => self.traces[(n as usize - 1).min(2)],
            Gate::Pieces(n) => self.pieces >= n,
        }
    }

    fn expr(&self, e: &Expr) -> Expr {
        let fold2 = |op: Op, a: Expr, b: Expr| {
            if let (Expr::Num(x), Expr::Num(y)) = (&a, &b) {
                let (x, y) = (*x, *y);
                let t = |b: bool| b as u8 as f64;
                return Expr::Num(match op {
                    Op::Add => x + y,
                    Op::Sub => x - y,
                    Op::Mul => x * y,
                    Op::Div => {
                        if y == 0.0 {
                            0.0
                        } else {
                            x / y
                        }
                    }
                    Op::Lt => t(x < y),
                    Op::Le => t(x <= y + 1e-9),
                    Op::Gt => t(x > y),
                    Op::Ge => t(x + 1e-9 >= y),
                    Op::Eq => t((x - y).abs() < 1e-9),
                    Op::Ne => t((x - y).abs() >= 1e-9),
                    Op::And => t(x != 0.0 && y != 0.0),
                    Op::Or => t(x != 0.0 || y != 0.0),
                });
            }
            Expr::Bin(op, a.into(), b.into())
        };
        match e {
            Expr::Param(s, i) => {
                let s = if *s == 0 { self.skill } else { *s };
                let v = (self.param)(s, *i);
                if cfg!(debug_assertions) && v.is_none() {
                    MISSING.with(|m| m.borrow_mut().push((s, *i)));
                }
                Expr::Num(v.unwrap_or(0.0))
            }
            Expr::Call(Func::Eidolon, _, n) => Expr::Num((self.eidolon >= *n) as u8 as f64),
            Expr::Call(Func::Ex, ..) => Expr::Num(self.ex as u8 as f64),
            Expr::Call(Func::Trace, _, n) => {
                Expr::Num(self.traces[(*n as usize).clamp(1, 3) - 1] as u8 as f64)
            }
            Expr::Bin(op, a, b) => {
                let (a, b) = (self.expr(a), self.expr(b));
                match (op, &a, &b) {
                    (Op::And, Expr::Num(0.0), _) | (Op::And, _, Expr::Num(0.0)) => Expr::Num(0.0),
                    (Op::Mul, Expr::Num(0.0), _) | (Op::Mul, _, Expr::Num(0.0)) => Expr::Num(0.0),
                    (Op::Add, Expr::Num(0.0), _) => b,
                    (Op::Add | Op::Sub, _, Expr::Num(0.0)) => a,
                    _ => fold2(*op, a, b),
                }
            }
            Expr::Fn2(f, a, b) => {
                let (a, b) = (self.expr(a), self.expr(b));
                if let (Expr::Num(x), Expr::Num(y)) = (&a, &b) {
                    return Expr::Num(match f {
                        Func::Min => x.min(*y),
                        Func::Max => x.max(*y),
                        _ => (x + 1e-9).floor(),
                    });
                }
                Expr::Fn2(*f, a.into(), b.into())
            }
            Expr::Not(a) => match self.expr(a) {
                Expr::Num(x) => Expr::Num((x == 0.0) as u8 as f64),
                a => Expr::Not(a.into()),
            },
            Expr::If(c, a, b) => match self.expr(c) {
                Expr::Num(x) => self.expr(if x != 0.0 { a } else { b }),
                c => Expr::If(c.into(), self.expr(a).into(), self.expr(b).into()),
            },
            e => e.clone(),
        }
    }

    fn opt(&self, e: &Option<Expr>) -> Option<Expr> {
        e.as_ref().map(|e| self.expr(e))
    }

    fn mods(&self, m: &[Mod]) -> Vec<Mod> {
        m.iter().map(|m| Mod { stat: m.stat, mask: m.mask, value: self.expr(&m.value) }).collect()
    }

    fn block(&self, b: &Block) -> Block {
        let mut out = Vec::with_capacity(b.len());
        for s in b.iter() {
            self.stmt(s, &mut out);
        }
        out.into()
    }

    fn stmt(&self, s: &Stmt, out: &mut Vec<Stmt>) {
        let x = |e: &Expr| self.expr(e);
        let o = |e: &Option<Expr>| self.opt(e);
        out.push(match s {
            Stmt::Hit { sel, mult, scale, tags, element, tough, crit, by, punch, times, among, least, parts } => Stmt::Hit {
                sel: *sel,
                mult: x(mult),
                scale: *scale,
                tags: *tags,
                element: *element,
                tough: o(tough),
                crit: crit.as_ref().map(|(a, b)| (x(a), x(b))),
                by: *by,
                punch: o(punch),
                times: o(times),
                among: *among,
                least: o(least),
                parts: parts.clone(),
            },
            Stmt::Buff { sel, filter, mods, dur, tick, id, max, add, chance, own, debuff } => Stmt::Buff {
                sel: *sel,
                filter: o(filter),
                mods: self.mods(mods),
                dur: o(dur),
                tick: *tick,
                id: *id,
                max: o(max),
                add: o(add),
                chance: o(chance),
                own: *own,
                debuff: *debuff,
            },
            Stmt::Dot { sel, id, element, mult, scale, dur, chance, max, add } => Stmt::Dot {
                sel: *sel,
                id: *id,
                element: *element,
                mult: x(mult),
                scale: *scale,
                dur: x(dur),
                chance: o(chance),
                max: x(max),
                add: x(add),
            },
            Stmt::Proc { sel, frac, id } => Stmt::Proc { sel: *sel, frac: x(frac), id: *id },
            Stmt::Extend { sel, id, n } => Stmt::Extend { sel: *sel, id: *id, n: x(n) },
            Stmt::Set { var, op, value } => Stmt::Set { var: *var, op: *op, value: x(value) },
            Stmt::If { cond, yes, no } => match x(cond) {
                Expr::Num(v) => {
                    for s in if v != 0.0 { yes } else { no }.iter() {
                        self.stmt(s, out);
                    }
                    return;
                }
                cond => Stmt::If { cond, yes: self.block(yes), no: self.block(no) },
            },
            Stmt::Repeat { n, body } => Stmt::Repeat { n: x(n), body: self.block(body) },
            Stmt::Bounce { n, sel, body } => Stmt::Bounce { n: x(n), sel: *sel, body: self.block(body) },
            Stmt::EndAttack => Stmt::EndAttack,
            Stmt::Used { sel } => Stmt::Used { sel: *sel },
            Stmt::Each { sel, body } => Stmt::Each { sel: *sel, body: self.block(body) },
            Stmt::Stay { sel, by } => Stmt::Stay { sel: *sel, by: x(by) },
            Stmt::Adv { sel, filter, by } => Stmt::Adv { sel: *sel, filter: o(filter), by: x(by) },
            Stmt::Energy { sel, filter, n, raw } => {
                Stmt::Energy { sel: *sel, filter: o(filter), n: x(n), raw: *raw }
            }
            Stmt::Sp(n) => Stmt::Sp(x(n)),
            Stmt::SpMax(n) => Stmt::SpMax(x(n)),
            Stmt::Spent(n) => Stmt::Spent(x(n)),
            Stmt::Mend { sel, n } => Stmt::Mend { sel: *sel, n: x(n) },
            Stmt::Heal { sel, n } => Stmt::Heal { sel: *sel, n: x(n) },
            Stmt::Shield { sel, n, dur, id, cap, now } => {
                Stmt::Shield { sel: *sel, n: x(n), dur: x(dur), id: *id, cap: o(cap), now: *now }
            }
            Stmt::Absorb(n) => Stmt::Absorb(x(n)),
            Stmt::Suffer { sel, n } => Stmt::Suffer { sel: *sel, n: x(n) },
            Stmt::Strip { sel, n } => Stmt::Strip { sel: *sel, n: x(n) },
            Stmt::Cleanse { sel, n } => Stmt::Cleanse { sel: *sel, n: x(n) },
            Stmt::Ward { sel, n, team } => Stmt::Ward { sel: *sel, n: x(n), team: *team },
            Stmt::Lose { sel, n } => Stmt::Lose { sel: *sel, n: x(n) },
            Stmt::Quake { n, times } => Stmt::Quake { n: x(n), times: x(times) },
            Stmt::Punch(n) => Stmt::Punch(x(n)),
            Stmt::Banger { sel, filter, n, dur } => Stmt::Banger { sel: *sel, filter: o(filter), n: x(n), dur: x(dur) },
            Stmt::Implant { sel, element, dur } => Stmt::Implant { sel: *sel, element: *element, dur: x(dur) },
            Stmt::Aha { n, mult } => Stmt::Aha { n: x(n), mult: x(mult) },
            Stmt::AhaAdv(n) => Stmt::AhaAdv(x(n)),
            Stmt::Els { sel, filter, n } => Stmt::Els { sel: *sel, filter: o(filter), n: x(n) },
            Stmt::Tough { sel, filter, n, fixed } => {
                Stmt::Tough { sel: *sel, filter: o(filter), n: x(n), fixed: *fixed }
            }
            Stmt::Shatter { sel, mult, upto } => Stmt::Shatter { sel: *sel, mult: x(mult), upto: upto.as_ref().map(x) },
            s => s.clone(),
        });
    }

    fn entity(&self, e: &Entity) -> Entity {
        Entity {
            name: e.name,
            timer: e.timer,
            now: e.now,
            hp: self.opt(&e.hp),
            spd: self.opt(&e.spd),
            abilities: e
                .abilities
                .iter()
                .map(|a| {
                    let env = Env { skill: a.skill, ..*self };
                    Ability { sp: env.opt(&a.sp), energy: env.opt(&a.energy), body: env.block(&a.body), ..a.clone() }
                })
                .collect(),
            uses: e
                .uses
                .iter()
                .filter(|u| self.open(u.gate))
                .map(|u| Use { gate: Gate::Always, ab: u.ab, cond: self.opt(&u.cond) })
                .collect(),
            passives: e
                .passives
                .iter()
                .filter(|p| self.open(p.gate))
                .map(|p| Passive { gate: Gate::Always, mods: self.mods(&p.mods), sel: p.sel, cond: self.opt(&p.cond), shown: p.shown })
                .filter(|p| !matches!(p.cond, Some(Expr::Num(0.0))))
                .collect(),
            handlers: e
                .handlers
                .iter()
                .filter(|h| self.open(h.gate))
                .map(|h| Handler {
                    gate: Gate::Always,
                    event: h.event,
                    cond: self.opt(&h.cond),
                    body: self.block(&h.body),
                })
                .filter(|h| !h.body.is_empty() && !matches!(h.cond, Some(Expr::Num(0.0))))
                .collect(),
        }
    }

    pub fn script(&self, s: &Script) -> Arc<Script> {
        Arc::new(Script {
            id: s.id,
            role: s.role,
            main: self.entity(&s.main),
            memos: s.memos.iter().map(|m| self.entity(m)).collect(),
            vars: s.vars.iter().map(|(n, a, b)| (n.clone(), self.expr(a), self.opt(b))).collect(),
            special: s.special,
            cap: self.opt(&s.cap),
            overflow: self.opt(&s.overflow),
            ult_if: self.opt(&s.ult_if),
            ult_paused: s.ult_paused,
            aims: s.aims,
            techs: s.techs.iter().map(|t| Tech { body: self.block(&t.body), ..t.clone() }).collect(),
            notes: s.notes.clone(),
        })
    }
}

/// Donne à chaque attaque d'une compétence la part de ses coups.
///
/// La n-ième attaque du kit sur une sorte de cible prend la n-ième répartition que le
/// script du jeu montre pour cette sorte de cible, ou la dernière. Un rebond ou un dégât
/// ajouté est déjà un coup entier.
pub(super) fn spread(b: &Block, hits: &Hits) -> Block {
    spread_from(b, hits, &mut [0; 3])
}

fn spread_from(b: &Block, hits: &Hits, seen: &mut [usize; 3]) -> Block {
    b.iter()
        .map(|s| {
            let mut s = s.clone();
            match &mut s {
                Stmt::Hit { sel, scale, tags, times: None, parts, .. } if *tags & tag::ADD == 0 && *scale != Scale::True => {
                    let (n, lists) = match sel {
                        Sel::One(_) => (0, [&hits.one, &hits.any, &hits.all]),
                        Sel::Adj | Sel::Rest => (1, [&hits.adj, &hits.any, &hits.one]),
                        Sel::Foes | Sel::Split | Sel::Blast => (2, [&hits.all, &hits.any, &hits.one]),
                        _ => return s,
                    };
                    if let Some(l) = lists.into_iter().find(|l| !l.is_empty()) {
                        let p = &l[seen[n].min(l.len() - 1)];
                        *parts = (p.len() > 1).then(|| p.as_slice().into());
                        seen[n] += 1;
                    }
                }
                Stmt::If { yes, no, .. } => {
                    // Deux branches qui s'excluent partent du même point.
                    let mut other = *seen;
                    *yes = spread_from(yes, hits, seen);
                    *no = spread_from(no, hits, &mut other);
                    for (a, b) in seen.iter_mut().zip(other) {
                        *a = (*a).max(b);
                    }
                }
                Stmt::Repeat { body, .. } | Stmt::Bounce { body, .. } | Stmt::Each { body, .. } => *body = spread_from(body, hits, seen),
                _ => {}
            }
            s
        })
        .collect()
}
