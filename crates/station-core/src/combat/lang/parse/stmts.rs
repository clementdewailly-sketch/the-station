//! Lecture des instructions.

use super::*;

impl Parser {
    pub(super) fn sel(&mut self) -> Result<Sel> {
        let s = self.ident()?;
        Ok(match s.as_str() {
            "allies" => Sel::Allies,
            "others" => Sel::Others,
            "chars" => Sel::Chars,
            "mates" => Sel::Mates,
            "memos" => Sel::Memos,
            "pair" => Sel::Pair,
            "low" => Sel::Low,
            "fast" => Sel::Fast,
            "fasttwo" => Sel::FastTwo,
            "slow" => Sel::Slow,
            "foes" => Sel::Foes,
            "adj" => Sel::Adj,
            "rest" => Sel::Rest,
            "blast" => Sel::Blast,
            "rnd" => Sel::Rnd,
            "split" => Sel::Split,
            s => Sel::One(Self::who_opt(s).ok_or_else(|| self.fail(&format!("cible inconnue : {s}")))?),
        })
    }

    pub(super) fn filter(&mut self) -> Result<Option<Expr>> {
        if self.word("where") {
            Ok(Some(self.expr()?))
        } else {
            Ok(None)
        }
    }

    pub(super) fn element(&mut self) -> Result<u8> {
        let e = self.ident()?;
        tag::element_index(&e).ok_or_else(|| self.fail(&format!("élément inconnu : {e}")))
    }

    pub(super) fn scale(&mut self) -> Result<Scale> {
        let s = self.ident()?;
        Ok(match s.as_str() {
            "atk" => Scale::Atk,
            "hp" => Scale::Hp,
            "def" => Scale::Def,
            "ela" => Scale::Ela,
            "brk" => Scale::Break,
            "sb" => Scale::Super,
            "flat" => Scale::Flat,
            "true" => Scale::True,
            s => return Err(self.fail(&format!("échelle inconnue : {s}"))),
        })
    }

    pub(super) fn stmt(&mut self) -> Result<Stmt> {
        let w = self.ident()?;
        Ok(match w.as_str() {
            "hit" => {
                let sel = self.sel()?;
                let mult = self.expr()?;
                let scale = self.scale()?;
                let (mut tags, mut element, mut tough, mut crit, mut by, mut punch, mut times) =
                    (0, None, None, None, Who::Me, None, None);
                let (mut among, mut least) = (false, None);
                loop {
                    if self.word("as") {
                        loop {
                            let t = self.ident()?;
                            tags |= tag::by_name(&t).ok_or_else(|| self.fail(&format!("étiquette inconnue : {t}")))?;
                            if !self.eat("+") {
                                break;
                            }
                        }
                    } else if self.word("el") {
                        element = Some(self.element()?);
                    } else if self.word("t") {
                        tough = Some(self.expr()?);
                    } else if self.word("crit") {
                        let r = self.expr()?;
                        self.need(",")?;
                        crit = Some((r, self.expr()?));
                    } else if self.word("by") {
                        let s = self.ident()?;
                        by = Self::who_opt(&s).ok_or_else(|| self.fail("unité attendue après by"))?;
                    } else if self.word("punch") {
                        punch = Some(self.expr()?);
                    } else if self.word("x") {
                        times = Some(self.expr()?);
                    } else if self.word("among") {
                        among = true;
                    } else if self.word("elation") {
                        least = Some(self.expr()?);
                    } else {
                        break;
                    }
                }
                Stmt::Hit { sel, mult, scale, tags, element, tough, crit, by, punch, times, among, least, parts: None }
            }
            "buff" | "debuff" => {
                let sel = self.sel()?;
                let filter = self.filter()?;
                let line = self.line();
                let mods = self.mods()?;
                let (mut dur, mut tick, mut id, mut max, mut add, mut chance) =
                    (None, Tick::Holder, None, None, None, None);
                let mut own = false;
                loop {
                    if self.word("dur") {
                        dur = Some(self.expr()?);
                    } else if self.word("own") {
                        own = true;
                    } else if self.word("srctick") {
                        tick = Tick::Source;
                    } else if self.word("now") {
                        tick = Tick::Now;
                    } else if self.word("early") {
                        tick = Tick::Early;
                    } else if self.word("id") {
                        id = Some(self.name()?);
                    } else if self.word("max") {
                        max = Some(self.expr()?);
                    } else if self.word("add") {
                        add = Some(self.expr()?);
                    } else if self.word("chance") {
                        chance = Some(self.expr()?);
                    } else {
                        break;
                    }
                }
                let id = match id {
                    Some(i) => i,
                    None => self.names.id(&format!("_{line}_{}", self.pos)),
                };
                Stmt::Buff { sel, filter, mods, dur, tick, id, max, add, chance, own, debuff: w == "debuff" }
            }
            "dot" => {
                let sel = self.sel()?;
                let id = self.name()?;
                let mult = self.expr()?;
                let scale = self.scale()?;
                let (mut element, mut dur, mut chance, mut max, mut add) =
                    (None, Expr::Num(2.0), None, Expr::Num(1.0), Expr::Num(1.0));
                loop {
                    if self.word("el") {
                        element = Some(self.element()?);
                    } else if self.word("dur") {
                        dur = self.expr()?;
                    } else if self.word("chance") {
                        chance = Some(self.expr()?);
                    } else if self.word("max") {
                        max = self.expr()?;
                    } else if self.word("add") {
                        add = self.expr()?;
                    } else {
                        break;
                    }
                }
                Stmt::Dot { sel, id, element, mult, scale, dur, chance, max, add }
            }
            "proc" => {
                let sel = self.sel()?;
                let frac = self.expr()?;
                let id = if self.word("id") { Some(self.name()?) } else { None };
                Stmt::Proc { sel, frac, id }
            }
            "drop" => Stmt::Drop { sel: self.sel()?, id: self.name()? },
            "extend" => {
                let sel = self.sel()?;
                let id = if self.word("id") { Some(self.name()?) } else { None };
                Stmt::Extend { sel, id, n: self.expr()? }
            }
            "if" => {
                let cond = self.expr()?;
                let yes = self.block()?;
                let no = if self.word("else") {
                    if self.is_word("if") {
                        vec![self.stmt()?].into()
                    } else {
                        self.block()?
                    }
                } else {
                    Vec::new().into()
                };
                Stmt::If { cond, yes, no }
            }
            "repeat" => Stmt::Repeat { n: self.expr()?, body: self.block()? },
            "linger" => Stmt::Stay { sel: self.sel()?, by: self.expr()? },
            "bounce" => {
                let n = self.expr()?;
                let sel = if self.is_sym("{") { Sel::Foes } else { self.sel()? };
                Stmt::Bounce { n, sel, body: self.block()? }
            }
            "endattack" => Stmt::EndAttack,
            "each" => Stmt::Each { sel: self.sel()?, body: self.block()? },
            "do" => {
                let ab = self.name()?;
                Stmt::Do { ab, by: if self.word("by") { self.who()? } else { Who::Me } }
            }
            "spent" => Stmt::Spent(self.expr()?),
            "adv" => {
                let sel = self.sel()?;
                let filter = self.filter()?;
                Stmt::Adv { sel, filter, by: self.expr()? }
            }
            "energy" => {
                let sel = self.sel()?;
                let filter = self.filter()?;
                let n = self.expr()?;
                Stmt::Energy { sel, filter, n, raw: self.word("raw") }
            }
            "sp" => Stmt::Sp(self.expr()?),
            "spmax" => Stmt::SpMax(self.expr()?),
            "mend" => Stmt::Mend { sel: self.sel()?, n: self.expr()? },
            "heal" => Stmt::Heal { sel: self.sel()?, n: self.expr()? },
            "shield" => {
                let sel = self.sel()?;
                let n = self.expr()?;
                let dur = if self.word("dur") { self.expr()? } else { Expr::Num(2.0) };
                let cap = if self.word("cap") { Some(self.expr()?) } else { None };
                Stmt::Shield { sel, n, dur, cap, now: self.word("now"), id: self.names.id(&format!("bouclier{}", self.err_id)) }
            }
            "absorb" => Stmt::Absorb(self.expr()?),
            "suffer" => Stmt::Suffer { sel: self.sel()?, n: self.expr()? },
            "strip" => Stmt::Strip { sel: self.sel()?, n: self.expr()? },
            "cleanse" => Stmt::Cleanse { sel: self.sel()?, n: self.expr()? },
            "ward" => Stmt::Ward { sel: self.sel()?, n: self.expr()?, team: self.word("team") },
            "quake" => {
                let n = self.expr()?;
                Stmt::Quake { n, times: if self.word("x") { self.expr()? } else { Expr::Num(1.0) } }
            }
            "lose" => Stmt::Lose { sel: self.sel()?, n: self.expr()? },
            "punch" => Stmt::Punch(self.expr()?),
            "banger" => {
                let sel = self.sel()?;
                let filter = self.filter()?;
                let n = self.expr()?;
                let dur = if self.word("dur") { self.expr()? } else { Expr::Num(2.0) };
                Stmt::Banger { sel, filter, n, dur }
            }
            "passtour" => Stmt::Used { sel: self.sel()? },
            "extra" => Stmt::Extra { sel: self.sel()?, free: self.word("free") },
            "summon" => Stmt::Summon { memo: self.name()? },
            "dismiss" => Stmt::Dismiss { memo: self.name()? },
            "pause" => Stmt::Pause { sel: self.sel()?, on: true },
            "retire" => Stmt::Away { sel: self.sel()?, on: true },
            "rejoin" => Stmt::Away { sel: self.sel()?, on: false },
            "resume" => Stmt::Pause { sel: self.sel()?, on: false },
            "again" => Stmt::Again { sel: self.sel()? },
            "unplant" => Stmt::Unplant { sel: self.sel()? },
            "implant" => {
                let sel = self.sel()?;
                // « any » : faiblesse à tous les éléments.
                let element = match self.word("el") {
                    true if self.word("any") => Some(255),
                    // « new » : une faiblesse au hasard, que la cible n'a pas encore si possible.
                    true if self.word("new") => Some(254),
                    true => Some(self.element()?),
                    false => None,
                };
                let dur = if self.word("dur") { self.expr()? } else { Expr::Num(2.0) };
                Stmt::Implant { sel, element, dur }
            }
            "aha" => {
                let n = self.expr()?;
                let mult = if self.word("mult") { self.expr()? } else { Expr::Num(1.0) };
                Stmt::Aha { n, mult }
            }
            "ahaadv" => Stmt::AhaAdv(self.expr()?),
            "useels" => Stmt::Els { sel: self.sel()?, filter: self.filter()?, n: self.expr()? },
            "freeult" => Stmt::FreeUlt { sel: self.sel()? },
            "tough" => Stmt::Tough { sel: self.sel()?, filter: self.filter()?, n: self.expr()?, fixed: self.word("fixed") },
            "stage" => {
                let name = self.name()?;
                Stmt::Stage { name, on: if self.word("on") { Some(self.sel()?) } else { None } }
            }
            "shatter" => Stmt::Shatter {
                sel: self.sel()?,
                mult: self.expr()?,
                upto: if self.word("upto") { Some(self.expr()?) } else { None },
            },
            v => {
                let Some(var) = self.vars.iter().position(|x| x.0 == v) else {
                    return Err(self.fail(&format!("instruction ou variable inconnue : {v}")));
                };
                let op = if self.eat("=") {
                    SetOp::Set
                } else if self.eat("+=") {
                    SetOp::Add
                } else if self.eat("-=") {
                    SetOp::Sub
                } else {
                    return Err(self.fail("affectation attendue"));
                };
                Stmt::Set { var: var as u16, op, value: self.expr()? }
            }
        })
    }
}
