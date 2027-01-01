//! Lecture des formules.

use super::*;

impl Parser {
    // Expressions, par priorité croissante.
    pub(super) fn expr(&mut self) -> Result<Expr> {
        let c = self.or()?;
        if self.eat("?") {
            let a = self.expr()?;
            self.need(":")?;
            let b = self.expr()?;
            return Ok(Expr::If(c.into(), a.into(), b.into()));
        }
        Ok(c)
    }

    pub(super) fn or(&mut self) -> Result<Expr> {
        let mut a = self.and()?;
        while self.eat("||") {
            a = Expr::Bin(Op::Or, a.into(), self.and()?.into());
        }
        Ok(a)
    }

    pub(super) fn and(&mut self) -> Result<Expr> {
        let mut a = self.cmp()?;
        while self.eat("&&") {
            a = Expr::Bin(Op::And, a.into(), self.cmp()?.into());
        }
        Ok(a)
    }

    pub(super) fn cmp(&mut self) -> Result<Expr> {
        let a = self.sum()?;
        for (s, op) in
            [("<=", Op::Le), (">=", Op::Ge), ("==", Op::Eq), ("!=", Op::Ne), ("<", Op::Lt), (">", Op::Gt)]
        {
            if self.eat(s) {
                return Ok(Expr::Bin(op, a.into(), self.sum()?.into()));
            }
        }
        Ok(a)
    }

    pub(super) fn sum(&mut self) -> Result<Expr> {
        let mut a = self.product()?;
        loop {
            if self.eat("+") {
                a = Expr::Bin(Op::Add, a.into(), self.product()?.into());
            } else if self.eat("-") {
                a = Expr::Bin(Op::Sub, a.into(), self.product()?.into());
            } else {
                return Ok(a);
            }
        }
    }

    pub(super) fn product(&mut self) -> Result<Expr> {
        let mut a = self.unary()?;
        loop {
            if self.eat("*") {
                a = Expr::Bin(Op::Mul, a.into(), self.unary()?.into());
            } else if self.eat("/") {
                a = Expr::Bin(Op::Div, a.into(), self.unary()?.into());
            } else {
                return Ok(a);
            }
        }
    }

    pub(super) fn unary(&mut self) -> Result<Expr> {
        if self.eat("!") {
            return Ok(Expr::Not(self.unary()?.into()));
        }
        if self.eat("-") {
            return Ok(Expr::Bin(Op::Sub, Expr::Num(0.0).into(), self.unary()?.into()));
        }
        self.atom()
    }

    pub(super) fn who(&mut self) -> Result<Who> {
        let s = self.ident()?;
        Self::who_opt(&s).ok_or_else(|| self.fail(&format!("unité inconnue : {s}")))
    }

    pub(super) fn atom(&mut self) -> Result<Expr> {
        if self.eat("(") {
            let e = self.expr()?;
            self.need(")")?;
            return Ok(e);
        }
        match self.peek().cloned() {
            Some(Tok::Num(v)) => {
                self.pos += 1;
                Ok(Expr::Num(v))
            }
            Some(Tok::Param(s, i)) => {
                self.pos += 1;
                Ok(Expr::Param(s, i))
            }
            Some(Tok::Id(s)) => {
                self.pos += 1;
                if self.is_sym("(") {
                    return self.call(&s);
                }
                if let Some(v) = self.vars.iter().position(|x| x.0 == s) {
                    return Ok(Expr::Var(v as u16));
                }
                // qui.stat
                if let Some(w) = Self::who_opt(&s) {
                    self.need(".")?;
                    let f = self.ident()?;
                    let func = Self::unit_func(&f).ok_or_else(|| self.fail(&format!("propriété inconnue : {f}")))?;
                    return Ok(Expr::Call(func, w, 0));
                }
                Ok(match s.as_str() {
                    "n" => Expr::N,
                    "w" => Expr::W,
                    "nhit" => Expr::NHit,
                    "sp" => Expr::Sp,
                    "spare" => Expr::Spare,
                    "spmax" => Expr::SpMax,
                    "time" => Expr::Time,
                    "rand" => Expr::Rand,
                    "nready" => Expr::Call(Func::NReady, Who::Me, 0),
                    "nbroken" => Expr::Call(Func::NBroken, Who::Me, 0),
                    "nallies" => Expr::Call(Func::NAllies, Who::Me, 0),
                    "nshield" => Expr::Call(Func::NShield, Who::Me, 0),
                    "maxweak" => Expr::Call(Func::MaxWeak, Who::Me, 0),
                    "maxbanger" => Expr::Call(Func::MaxBanger, Who::Me, 0),
                    "teamhp" => Expr::Call(Func::TeamHp, Who::Me, 0),
                    "nfoes" => Expr::Call(Func::NFoes, Who::Me, 0),
                    "lowhp" => Expr::Call(Func::LowHp, Who::Me, 0),
                    "taken" => Expr::Call(Func::Taken, Who::Me, 0),
                    "dealt" => Expr::Call(Func::Dealt, Who::Me, 0),
                    "ahadmg" => Expr::Call(Func::AhaDmg, Who::Me, 0),
                    "punch" => Expr::Call(Func::Punch, Who::Me, 0),
                    _ => return Err(self.fail(&format!("valeur inconnue : {s}"))),
                })
            }
            other => Err(self.fail(&format!("valeur attendue, trouvé {other:?}"))),
        }
    }

    pub(super) fn unit_func(s: &str) -> Option<Func> {
        Some(match s {
            "hpp" => Func::Hpp,
            "hp" => Func::MaxHp,
            "curhp" => Func::CurHp,
            "atk" => Func::Atk,
            "def" => Func::Def,
            "spd" => Func::Spd,
            "basespd" => Func::BaseSpd,
            "cr" => Func::Cr,
            "crbare" => Func::CrBare,
            "cd" => Func::Cd,
            "be" => Func::Be,
            "ehr" => Func::Ehr,
            "eres" => Func::Eres,
            "elation" => Func::Ela,
            "elabase" => Func::ElaBase,
            "ohb" => Func::Ohb,
            "energy" => Func::Energy,
            "maxenergy" => Func::MaxEnergy,
            "broken" => Func::Broken,
            "ndebuff" => Func::NDebuff,
            "mydebuff" => Func::MyDebuff,
            "nbuff" => Func::NBuff,
            "ndot" => Func::NDot,
            "slowed" => Func::Slowed,
            "nweak" => Func::NWeak,
            "defcut" => Func::DefCut,
            "tough" => Func::Tough,
            "givers" => Func::Givers,
            "active" => Func::Active,
            "ismemo" => Func::IsMemo,
            "isally" => Func::IsAlly,
            "banger" => Func::Banger,
            "matebanger" => Func::MateBanger,
            "aids" => Func::Aids,
            "lone" => Func::Lone,
            "maxtough" => Func::MaxTough,
            "baseatk" => Func::BaseAtk,
            "isdps" => Func::CarryRole,
            "rank" => Func::Rank,
            "hasmemo" => Func::HasMemo,
            "shieldhp" => Func::ShieldHp,
            "shielded" => Func::Shielded,
            _ => return None,
        })
    }

    pub(super) fn call(&mut self, f: &str) -> Result<Expr> {
        self.need("(")?;
        let e = match f {
            "min" | "max" => {
                let a = self.expr()?;
                self.need(",")?;
                let b = self.expr()?;
                Expr::Fn2(if f == "min" { Func::Min } else { Func::Max }, a.into(), b.into())
            }
            "floor" => Expr::Fn2(Func::Floor, self.expr()?.into(), Expr::Num(0.0).into()),
            "e" | "tr" => {
                let Some(Tok::Num(v)) = self.peek().cloned() else { return Err(self.fail("rang attendu")) };
                self.pos += 1;
                Expr::Call(if f == "e" { Func::Eidolon } else { Func::Trace }, Who::Me, v as u32)
            }
            "ex" => Expr::Call(Func::Ex, Who::Me, 0),
            "is" => {
                let mut m = 0;
                loop {
                    let t = self.ident()?;
                    m |= tag::by_name(&t).ok_or_else(|| self.fail(&format!("étiquette inconnue : {t}")))?;
                    if !self.eat("+") {
                        break;
                    }
                }
                Expr::Call(Func::Is, Who::Me, m)
            }
            "stk" | "has" => {
                let w = self.who()?;
                self.need(",")?;
                let id = self.name()?;
                Expr::Call(if f == "stk" { Func::Stk } else { Func::Has }, w, id as u32)
            }
            "ticked" => Expr::Call(Func::Ticked, Who::Me, self.name()? as u32),
            "maxstk" => Expr::Call(Func::MaxStk, Who::Me, self.name()? as u32),
            "path" => {
                let w = self.who()?;
                self.need(",")?;
                let p = self.ident()?;
                Expr::Call(Func::Path, w, path_index(&p).ok_or_else(|| self.fail("voie inconnue"))?)
            }
            "npath" => {
                let p = self.ident()?;
                Expr::Call(Func::NPath, Who::Me, path_index(&p).ok_or_else(|| self.fail("voie inconnue"))?)
            }
            "present" => {
                let Some(Tok::Num(v)) = self.peek().cloned() else { return Err(self.fail("numéro attendu")) };
                self.pos += 1;
                Expr::Call(Func::Present, Who::Me, v as u32)
            }
            "nelement" => Expr::Call(Func::NElement, Who::Me, self.element()? as u32),
            "el" | "weak" => {
                let w = self.who()?;
                self.need(",")?;
                Expr::Call(if f == "el" { Func::El } else { Func::Weak }, w, self.element()? as u32)
            }
            "dotof" => {
                let w = self.who()?;
                self.need(",")?;
                let mut m = tag::element(self.element()?);
                while self.eat("+") {
                    m |= tag::element(self.element()?);
                }
                Expr::Call(Func::DotOf, w, m)
            }
            "same" => {
                let a = self.who()?;
                self.need(",")?;
                let b = self.who()?;
                Expr::Call(Func::Same, a, b as u32)
            }
            "charid" => {
                let a = self.who()?;
                self.need(",")?;
                let Some(Tok::Num(v)) = self.peek().cloned() else { return Err(self.fail("identifiant attendu")) };
                self.pos += 1;
                Expr::Call(Func::Id, a, v as u32)
            }
            _ => return Err(self.fail(&format!("fonction inconnue : {f}"))),
        };
        self.need(")")?;
        Ok(e)
    }

    pub(super) fn who_opt(s: &str) -> Option<Who> {
        Some(match s {
            "self" => Who::Me,
            "owner" => Who::Owner,
            "mem" => Who::Memo,
            "carry" => Who::Carry,
            "cmem" => Who::CarryMemo,
            "sub" => Who::Sub,
            "src" => Who::Src,
            "tgt" | "one" => Who::Tgt,
            "u" => Who::U,
            _ => return None,
        })
    }
}
