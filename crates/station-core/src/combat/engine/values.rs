//! Valeurs : formules, statistiques et cibles.

use super::*;

impl<'a> Sim<'a> {
    pub(super) fn who(&self, w: Who, c: &Ctx) -> usize {
        match w {
            Who::Me => c.me,
            Who::Owner => self.units.get(c.me).map_or(NONE, |u| u.owner),
            Who::Memo => self.memo_of(self.units.get(c.me).map_or(NONE, |u| u.owner)),
            Who::Carry => self.carry,
            Who::CarryMemo => self.memo_of(self.carry),
            Who::Sub => self.sub,
            Who::Src => c.src,
            Who::Tgt => c.tgt,
            Who::U => c.u,
        }
    }

    /// Mémosprite présent d'un personnage.
    pub(super) fn memo_of(&self, owner: usize) -> usize {
        let find = |timer: bool| {
            self.units[..self.foe0].iter().position(|u| u.active && u.timer == timer && u.entity > 0 && u.owner == owner)
        };
        find(false).or_else(|| find(true)).unwrap_or(NONE)
    }

    /// Tirage d'un kit (tuiles, cadeaux…). Sans vrais tirages, une suite régulière qui couvre
    /// également l'intervalle : le combat « moyen » l'est aussi pour ces kits.
    pub(super) fn luck(&self) -> f64 {
        let (seed, n) = (self.fortune.0, self.fortune.1.get() + 1);
        self.fortune.1.set(n);
        if seed == 0 {
            return (0.5 + n as f64 * 0.618_033_988_749_894_9).fract();
        }
        let mut z = seed.wrapping_add(n.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    pub(super) fn eval(&self, e: &Expr, c: &Ctx) -> f64 {
        match e {
            Expr::Num(v) => *v,
            Expr::Param(..) => 0.0,
            Expr::Var(i) => self.insts[c.inst].vars.get(*i as usize).copied().unwrap_or(0.0),
            Expr::N => c.n,
            Expr::W => c.w,
            Expr::NHit => c.nhit,
            Expr::Sp => self.sp,
            Expr::SpMax => self.sp_max,
            Expr::Spare => {
                if c.me == self.carry || self.urgent() {
                    self.sp
                } else {
                    self.sp - self.style.reserve
                }
            }
            Expr::Time => self.time,
            Expr::Rand => self.luck(),
            Expr::Bin(op, a, b) => {
                let x = self.eval(a, c);
                match op {
                    Op::And => return ((x != 0.0) && self.eval(b, c) != 0.0) as u8 as f64,
                    Op::Or => return ((x != 0.0) || self.eval(b, c) != 0.0) as u8 as f64,
                    _ => {}
                }
                let y = self.eval(b, c);
                match op {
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
                    Op::Lt => (x < y) as u8 as f64,
                    Op::Le => (x <= y + 1e-9) as u8 as f64,
                    Op::Gt => (x > y) as u8 as f64,
                    Op::Ge => (x + 1e-9 >= y) as u8 as f64,
                    Op::Eq => ((x - y).abs() < 1e-9) as u8 as f64,
                    Op::Ne => ((x - y).abs() >= 1e-9) as u8 as f64,
                    Op::And | Op::Or => unreachable!(),
                }
            }
            Expr::Not(a) => (self.eval(a, c) == 0.0) as u8 as f64,
            Expr::If(a, b, d) => {
                if self.eval(a, c) != 0.0 {
                    self.eval(b, c)
                } else {
                    self.eval(d, c)
                }
            }
            Expr::Fn2(f, a, b) => {
                let x = self.eval(a, c);
                match f {
                    Func::Min => x.min(self.eval(b, c)),
                    Func::Max => x.max(self.eval(b, c)),
                    _ => (x + 1e-9).floor(),
                }
            }
            Expr::Call(f, w, arg) => self.call(*f, *w, *arg, c),
        }
    }

    pub(super) fn call(&self, f: Func, w: Who, arg: u32, c: &Ctx) -> f64 {
        match f {
            Func::NReady => {
                return self.foes().filter(|&f| self.units[f].rem <= 0.0 && !self.units[f].paused && self.souls[f].leader == NONE).count() as f64
            }
            Func::Ticked => return (self.ticking as u32 == arg) as u8 as f64,
            Func::NBroken => return self.foes().filter(|&f| self.units[f].broken).count() as f64,
            Func::MaxStk => return self.foes().map(|f| self.call(Func::Stk, Who::U, arg, &Ctx { u: f, ..*c })).fold(0.0, f64::max),
            Func::NAllies => return self.units[..self.foe0].iter().filter(|x| x.active && !x.timer).count() as f64,
            Func::NShield => return (0..self.n_chars).filter(|&i| self.units[i].active && !self.units[i].shield.is_empty()).count() as f64,
            Func::MaxWeak => return self.foes().map(|f| self.nweak(f)).max().unwrap_or(0) as f64,
            Func::MaxBanger => {
                return (0..self.n_chars).map(|i| self.units[i].bangers.iter().map(|b| b.0).sum()).fold(0.0, f64::max)
            }
            Func::TeamHp => {
                let deep = Ctx { depth: c.depth + 1, tags: 0, ..*c };
                return (0..self.n_chars).filter(|&i| self.units[i].active).map(|i| self.total(i, Scale::Hp, &deep)).sum();
            }
            Func::NFoes => return self.foes().count() as f64,
            Func::Is => return (c.tags & arg != 0) as u8 as f64,
            Func::Punch => return self.punch,
            Func::Taken => return c.punch,
            Func::Dealt => return self.dealt,
            Func::AhaDmg => return self.out.damage - self.aha_from,
            Func::LowHp => {
                return (0..self.n_chars)
                    .filter(|&i| (self.units[i].active || self.units[i].paused) && !self.souls[i].away)
                    .map(|i| self.units[i].hp / self.max_hp(i).max(1.0) - self.foresee.map_or(0.0, |h| self.menace(i, h)))
                    .fold(1.0, f64::min)
            }
            Func::NPath => return self.fighters.iter().filter(|f| f.path == arg).count() as f64,
            Func::Present => return self.fighters.iter().any(|f| f.id == arg) as u8 as f64,
            Func::NElement => return self.fighters.iter().filter(|f| f.element as u32 == arg).count() as f64,
            Func::Same => {
                let b = self.who(Who::ALL[arg as usize], c);
                return (self.who(w, c) == b && b != NONE) as u8 as f64;
            }
            _ => {}
        }
        let u = self.who(w, c);
        if u == NONE {
            return 0.0;
        }
        let unit = &self.units[u];
        let nested = Ctx { depth: c.depth + 1, tags: 0, ..*c };
        match f {
            Func::Hpp => {
                if unit.foe {
                    unit.hp / unit.st.base_hp.max(1.0)
                } else {
                    unit.hp / self.max_hp(u).max(1.0)
                }
            }
            Func::MaxHp => self.total(u, Scale::Hp, &nested),
            Func::CurHp => unit.hp,
            Func::Atk => self.total(u, Scale::Atk, &nested),
            Func::Def => self.total(u, Scale::Def, &nested),
            Func::Spd => self.speed_ctx(u, &nested),
            Func::BaseSpd => unit.st.base_spd,
            Func::Cr => self.stat(u, Stat::Cr, &nested),
            Func::CrBare => self.stat(u, Stat::Cr, &Ctx { bare: true, ..nested }),
            Func::Cd => self.stat(u, Stat::Cd, &nested),
            Func::Be => self.stat(u, Stat::Be, &nested),
            Func::Ehr => self.stat(u, Stat::Ehr, &nested),
            Func::Eres => self.stat(u, Stat::Eres, &nested),
            Func::Ela => self.elation(u, &nested),
            Func::ElaBase => self.stat(u, Stat::Ela, &nested),
            Func::Ohb => self.stat(u, Stat::Ohb, &nested),
            Func::Energy => unit.energy,
            Func::MaxEnergy => self.caps.get(u).map_or(0.0, |c| c.0),
            Func::Broken => unit.broken as u8 as f64,
            Func::NBuff => self.boons(u) as f64,
            Func::NDebuff => {
                (unit.effects.iter().filter(|e| e.debuff && !self.names.silent(e.id)).count()
                    + unit.dots.len()
                    + unit.auras.unwrap_or(0).count_ones() as usize) as f64
            }
            Func::MyDebuff => {
                let mine = |s: usize| s == c.me || self.units[s].owner == c.me;
                let n = unit.effects.iter().filter(|e| e.debuff && mine(e.src) && !self.names.silent(e.id)).count();
                let worn = unit.auras.unwrap_or(0);
                let n = n + (0..self.auras.len()).filter(|&k| worn >> k & 1 != 0 && mine(self.auras[k].me)).count();
                (n + unit.dots.iter().filter(|d| mine(d.src)).count()) as f64
            }
            Func::NDot => unit.dots.iter().filter(|d| d.lasting()).count() as f64,
            Func::DotOf => unit.dots.iter().any(|d| d.lasting() && tag::element(d.el) & arg != 0) as u8 as f64,
            Func::NWeak => self.nweak(u) as f64,
            Func::Slowed => unit.cut(|s, x| matches!(s, Stat::Spd | Stat::SpdP) && x < 0.0) as u8 as f64,
            Func::DefCut => unit.cut(|s, x| s == Stat::DefDown && x > 0.0 || s == Stat::DefP && x < 0.0) as u8 as f64,
            Func::Tough => unit.tough,
            Func::Givers => self.givers(u, c) as f64,
            Func::Stk | Func::Has => {
                let mut n: f64 = unit.effects.iter().filter(|e| e.id as u32 == arg).map(|e| e.stacks).sum();
                n += unit.dots.iter().filter(|e| e.id as u32 == arg).map(|e| e.stacks).sum::<f64>();
                if f == Func::Has {
                    (n > 0.0) as u8 as f64
                } else {
                    n
                }
            }
            Func::Path => (u < self.n_chars && self.fighters[u].path == arg) as u8 as f64,
            Func::El => (!unit.foe && !unit.timer && unit.el as u32 == arg) as u8 as f64,
            Func::Weak => (unit.foe && self.is_weak(u, arg as u8)) as u8 as f64,
            Func::Id => (u < self.n_chars && self.fighters[u].id == arg) as u8 as f64,
            Func::Active => unit.active as u8 as f64,
            Func::IsMemo => (unit.entity > 0 && !unit.timer) as u8 as f64,
            Func::IsAlly => (!unit.foe) as u8 as f64,
            Func::HasMemo => self.units[..self.foe0].iter().any(|x| x.active && x.entity > 0 && !x.timer && x.owner == u) as u8 as f64,
            Func::Banger => unit.bangers.iter().map(|b| b.0).sum(),
            Func::MateBanger => (0..self.n_chars).filter(|&i| i != u).flat_map(|i| &self.units[i].bangers).map(|b| b.0).sum(),
            Func::Aids | Func::Lone => {
                let aims = self.fighters.get(unit.owner).map_or([0; 2], |f| f.kit.aims);
                let aim = match c.tags {
                    t if t & tag::ULT != 0 => aims[1],
                    t if t & tag::SKILL != 0 => aims[0],
                    _ => 0,
                };
                if f == Func::Lone { (aim == 2) as u8 as f64 } else { (aim > 0) as u8 as f64 }
            }
            Func::MaxTough => unit.max_tough,
            Func::BaseAtk => unit.st.base_atk,
            Func::Rank => unit.boss as u8 as f64 + (unit.elite || unit.boss) as u8 as f64,
            Func::CarryRole => (u < self.n_chars && self.fighters[u].role == Role::Dps) as u8 as f64,
            Func::ShieldHp => unit.shield.iter().map(|s| s.1).fold(0.0, f64::max),
            Func::Shielded => (!unit.shield.is_empty()) as u8 as f64,
            _ => 0.0,
        }
    }

    /// Un effet passif de `me` visant `sel` concerne-t-il `u` ?
    pub(super) fn covers(&self, sel: Sel, me: usize, u: usize, c: &Ctx) -> bool {
        let unit = &self.units[u];
        match sel {
            Sel::One(Who::Me) => u == me,
            Sel::One(w) => self.who(w, &Ctx { me, ..*c }) == u,
            Sel::Allies => !unit.foe && !unit.timer,
            Sel::Others => !unit.foe && !unit.timer && u != me,
            Sel::Chars => u < self.n_chars,
            Sel::Mates => u < self.n_chars && u != me,
            Sel::Memos => !unit.foe && !unit.timer && unit.entity > 0,
            Sel::Pair => !unit.foe && !unit.timer && unit.owner == self.units[me].owner,
            Sel::Foes => unit.foe,
            _ => false,
        }
    }

    pub(super) fn matches(mask: Mask, tags: Mask) -> bool {
        let t = mask & tag::TAGS;
        let e = mask & tag::ELEMENTS;
        (t == 0 || t & tags != 0) && (e == 0 || e & tags != 0)
    }

    /// Nombre d'alliés dont au moins un bonus agit sur `u` : effets posés ou passifs actifs.
    fn givers(&self, u: usize, c: &Ctx) -> usize {
        let mut from = 0u64;
        for e in self.units[u].effects.iter().filter(|e| !e.debuff && e.src < 64) {
            from |= 1 << e.src;
        }
        let busy = self.busy.get();
        for (s, list) in self.passives.iter().enumerate() {
            for (k, p) in list.iter().enumerate() {
                let id = ((s as u32) << 16) | (k as u32 + 1);
                if p.me == u || p.me >= 64 || from & 1 << p.me != 0 || !self.units[p.me].active || !self.covers(p.sel, p.me, u, c) {
                    continue;
                }
                let depth = c.depth as usize + 1;
                if p.dynamic && (depth >= busy.len() || busy.contains(&id)) {
                    continue;
                }
                if p.dynamic {
                    let mut now = busy;
                    now[depth] = id;
                    self.busy.set(now);
                }
                let pc = Ctx { inst: p.inst, me: p.me, u, depth: c.depth + 1, ..*c };
                if p.cond.as_ref().is_none_or(|cond| self.eval(cond, &pc) != 0.0) && self.eval(&p.value, &pc) > 0.0 {
                    from |= 1 << p.me;
                }
                self.busy.set(busy);
            }
        }
        (0..self.foe0.min(64)).filter(|&i| i != u && from & 1 << i != 0 && self.units[i].active && !self.units[i].timer).count()
    }

    /// Somme d'une stat : équipement, effets temporaires et effets passifs.
    pub(super) fn stat(&self, u: usize, s: Stat, c: &Ctx) -> f64 {
        let unit = &self.units[u];
        let mut v = unit.st.add[s as usize] + self.souls[u].stats[s as usize];
        // Les réductions de dégâts se multiplient entre elles ; tout le reste s'ajoute.
        let mix = |v: f64, x: f64| if s == Stat::Dr { 1.0 - (1.0 - v) * (1.0 - x) } else { v + x };
        for e in unit.effects.iter().filter(|e| e.stats & 1 << s as u32 != 0) {
            for m in &e.mods {
                if m.0 == s && Self::matches(m.1, c.tags) {
                    v = mix(v, m.2 * e.stacks);
                }
            }
        }
        for (k, p) in self.passives[s as usize].iter().enumerate() {
            // Une conversion lit la stat complète, sauf ce qu'elle apporte elle-même.
            let id = ((s as u32) << 16) | (k as u32 + 1);
            let busy = self.busy.get();
            if c.bare && p.fills_cr {
                continue;
            }
            if (c.depth > 0 && p.dynamic && (c.depth as usize > busy.len() || busy.contains(&id))) || !Self::matches(p.mask, c.tags) || !self.covers(p.sel, p.me, u, c) {
                continue;
            }
            if !self.units[p.me].active {
                continue;
            }
            let pc = Ctx { inst: p.inst, me: p.me, u, ..*c };
            if p.dynamic {
                let mut now = busy;
                now[(c.depth as usize).min(busy.len() - 1)] = id;
                self.busy.set(now);
            }
            if p.cond.as_ref().is_none_or(|cond| self.eval(cond, &pc) != 0.0) {
                v = mix(v, self.eval(&p.value, &pc));
            }
            if p.dynamic {
                self.busy.set(busy);
            }
        }
        v
    }

    /// Toute l'Allégresse : la part convertie compte pour les dégâts, mais ne se convertit pas à son tour.
    pub(super) fn elation(&self, u: usize, c: &Ctx) -> f64 {
        self.stat(u, Stat::Ela, c) + self.stat(u, Stat::ElaConv, c)
    }

    pub(super) fn total(&self, u: usize, s: Scale, c: &Ctx) -> f64 {
        let st = &self.units[u].st;
        let (base, p, f) = match s {
            Scale::Atk => (st.base_atk, Stat::AtkP, Stat::Atk),
            Scale::Hp => (st.base_hp, Stat::HpP, Stat::Hp),
            _ => (st.base_def, Stat::DefP, Stat::Def),
        };
        base * (1.0 + self.stat(u, p, c)) + self.stat(u, f, c)
    }

    pub(super) fn max_hp(&self, u: usize) -> f64 {
        self.total(u, Scale::Hp, &self.ctx(0, u))
    }

    pub(super) fn speed_ctx(&self, u: usize, c: &Ctx) -> f64 {
        if u == self.aha {
            return self.aha_speed();
        }
        let soul = &self.souls[u];
        if let Some(v) = soul.speed_is {
            return v.max(1.0);
        }
        let base = soul.base_speed.unwrap_or(self.units[u].st.base_spd);
        let (pct, flat) = match self.units[u].quirk {
            Quirk::Sam if self.units[u].lit => (0.5, 0.0),
            Quirk::Warden if self.units[u].lit => (0.0, 30.0),
            _ => (0.0, 0.0),
        };
        (base * (1.0 + pct + self.stat(u, Stat::SpdP, c)) + flat + self.stat(u, Stat::Spd, c)).max(1.0)
    }

    pub(super) fn speed(&self, u: usize) -> f64 {
        self.speed_ctx(u, &self.ctx(0, u))
    }

    /// Vitesse d'Aha : une base, plus une part de celle des personnages
    /// d'Allégresse (20 % du plus rapide, 10 % du suivant, 5 %, 2,5 %).
    pub(super) fn aha_speed(&self) -> f64 {
        let mut v: Vec<f64> =
            (0..self.n_chars).filter(|&i| self.fighters[i].path == ELATION).map(|i| self.speed(i)).collect();
        v.sort_by(|a, b| b.total_cmp(a));
        let base = self.fighters.iter().find(|f| f.id == AHA).map(|f| f.statics.base_spd);
        let base = base.unwrap_or_else(|| self.fighters.iter().map(|f| f.aha_spd).fold(80.0, f64::max));
        let c = self.ctx(0, 0);
        base + v.iter().zip([0.2, 0.1, 0.05, 0.025]).map(|(s, k)| s * k).sum::<f64>()
            + self.stat(0, Stat::AhaSpd, &c)
    }

    pub(super) fn foes(&self) -> impl Iterator<Item = usize> + '_ {
        self.line.iter().copied().filter(|&i| self.units[i].active && !self.souls[i].out && !self.souls[i].hidden)
    }

    pub(super) fn is_weak(&self, u: usize, el: u8) -> bool {
        let unit = &self.units[u];
        (unit.weak | self.souls[u].weak) & (1 << el) != 0 || unit.implants.iter().any(|i| i.0 == el || i.0 == 255)
    }

    /// Nombre de types de faiblesse d'un ennemi, sept au plus.
    pub(super) fn nweak(&self, u: usize) -> usize {
        (0..7).filter(|&el| self.is_weak(u, el)).count()
    }

    pub(super) fn select(&self, sel: Sel, c: &Ctx) -> Set16 {
        let mut out = Set16::new();
        let foe = c.tgt != NONE && self.units[c.tgt].foe;
        match sel {
            // Voisins d'un allié : ceux qui se tiennent à côté de lui dans l'équipe.
            Sel::Adj if c.tgt < self.n_chars => {
                for i in 0..self.n_chars {
                    if i.abs_diff(c.tgt) == 1 && self.units[i].active {
                        out.push(i);
                    }
                }
            }
            Sel::One(w) => {
                let u = self.who(w, c);
                if u != NONE && self.units[u].active {
                    out.push(u);
                }
            }
            Sel::Adj | Sel::Rest | Sel::Blast if foe => {
                for i in self.foes() {
                    let near = i.abs_diff(self.slot_near(c.tgt, i)) == 0;
                    let ok = match sel {
                        Sel::Adj => near && i != c.tgt,
                        Sel::Rest => i != c.tgt,
                        _ => near || i == c.tgt,
                    };
                    if ok {
                        out.push(i);
                    }
                }
            }
            Sel::Foes | Sel::Rnd | Sel::Split => self.foes().for_each(|i| out.push(i)),
            Sel::Low => {
                let low = (0..self.n_chars)
                    .filter(|&i| self.units[i].active)
                    .min_by(|&a, &b| {
                        (self.units[a].hp / self.max_hp(a)).total_cmp(&(self.units[b].hp / self.max_hp(b)))
                    })
                    .unwrap_or(0);
                out.push(low);
            }
            Sel::FastTwo => {
                let mut order: Vec<usize> = (0..self.n_chars).collect();
                order.sort_by(|a, b| self.speed(*b).total_cmp(&self.speed(*a)));
                order.into_iter().take(2).for_each(|u| out.push(u));
            }
            Sel::Fast | Sel::Slow => {
                let by = |a: &usize, b: &usize| self.speed(*a).total_cmp(&self.speed(*b));
                let who = if sel == Sel::Fast { (0..self.n_chars).max_by(by) } else { (0..self.n_chars).min_by(by) };
                out.push(who.unwrap_or(0));
            }
            _ => {
                for i in 0..self.foe0 {
                    if self.units[i].active && self.covers(sel, c.me, i, c) {
                        out.push(i);
                    }
                }
            }
        }
        out
    }

    /// Renvoie `i` s'il est voisin de `tgt` parmi les ennemis présents, sinon `tgt`.
    pub(super) fn slot_near(&self, tgt: usize, i: usize) -> usize {
        let (mut p, mut q) = (None, None);
        for (k, f) in self.foes().enumerate() {
            if f == tgt {
                p = Some(k);
            }
            if f == i {
                q = Some(k);
            }
        }
        match (p, q) {
            (Some(p), Some(q)) if p.abs_diff(q) <= 1 => i,
            _ => tgt,
        }
    }

    /// Cible principale de `by` : l'ennemi le plus solide, au centre en cas d'égalité.
    pub(super) fn main_foe(&self, by: usize) -> usize {
        self.main_foe_for(by, 0)
    }

    /// La même, pour une capacité donnée : certaines brisent sans la bonne faiblesse.
    pub(super) fn main_foe_for(&self, by: usize, tags: Mask) -> usize {
        let mid = (self.foes().count() as f64 - 1.0) / 2.0;
        // Boss à la robustesse verrouillée : un joueur brise d'abord ceux qui l'entament en tombant.
        let el = self.units[by].el;
        let any = tags != 0 && self.stat(by, Stat::NoWeak, &Ctx { tags, ..self.ctx(self.first_inst(by), by) }) > 0.0;
        let shut = |f: usize| self.souls[f].guard == 0x7f;
        let lever = |f: usize| {
            let u = &self.units[f];
            let hit = !shut(f) && u.max_tough > 0.0 && !u.broken && (any || el < 7 && self.is_weak(f, el));
            hit && self.souls[f].beast.is_some_and(|b| b.lever)
        };
        let detour = self.foes().any(shut) && self.foes().any(lever);
        self.foes()
            .enumerate()
            .filter(|x| !detour || lever(x.1))
            .max_by(|a, b| {
                let sign = if self.style.finish { -1.0 } else { 1.0 };
                let k = |x: &(usize, usize)| {
                    sign * self.units[self.pool(x.1)].hp * (1.0 - sign * 1e-6 * (x.0 as f64 - mid).abs())
                };
                k(a).total_cmp(&k(b))
            })
            .map_or(NONE, |x| x.1)
    }
}
