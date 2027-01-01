//! Instructions des kits.

use super::*;

impl<'a> Sim<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fire(&mut self, ev: Event, src: usize, tgt: usize, n: f64, w: f64, nhit: f64, tags: Mask) {
        if self.depth >= MAX_DEPTH {
            if !self.handlers[ev as usize].is_empty() {
                self.too_deep();
            }
            return;
        }
        let own = matches!(
            ev,
            Event::Turn | Event::TurnEnd | Event::Before | Event::Cast | Event::Attack | Event::Struck
        );
        self.depth += 1;
        for i in 0..self.handlers[ev as usize].len() {
            let h = &self.handlers[ev as usize][i];
            if (own && h.me != src) || !self.units[h.me].active {
                continue;
            }
            let c = Ctx {
                inst: h.inst,
                me: h.me,
                src,
                tgt,
                u: src,
                n,
                w,
                nhit,
                tags,
                depth: 0,
                bare: false,
                punch: 0.0,
                least: f64::NEG_INFINITY,
                mult: 1.0,
            };
            if let Some(cond) = &h.cond {
                if self.eval(cond, &c) == 0.0 {
                    continue;
                }
            }
            let body = h.body.clone();
            self.run_block(&body, &c);
        }
        self.depth -= 1;
    }

    pub(super) fn run_block(&mut self, b: &Block, c: &Ctx) {
        for s in b.iter() {
            self.stmt(s, c);
        }
    }

    pub(super) fn set_var(&mut self, inst: usize, var: u16, v: f64, c: &Ctx) {
        let max = self.insts[inst].max[var as usize].clone().map(|m| self.eval(&m, c));
        self.insts[inst].vars[var as usize] = max.map_or(v, |m| v.min(m)).max(0.0);
    }

    pub(super) fn passes(&self, filter: &Option<Expr>, u: usize, c: &Ctx) -> bool {
        filter.as_ref().is_none_or(|f| self.eval(f, &Ctx { u, ..*c }) != 0.0)
    }

    pub(super) fn stmt(&mut self, s: &Stmt, c: &Ctx) {
        match s {
            Stmt::If { .. } | Stmt::Repeat { .. } | Stmt::Bounce { .. } | Stmt::Each { .. } | Stmt::Do { .. } | Stmt::Set { .. } | Stmt::Extra { .. } | Stmt::Used { .. }
            | Stmt::Again { .. } | Stmt::Aha { .. } | Stmt::AhaAdv { .. } | Stmt::Els { .. }
            | Stmt::FreeUlt { .. } | Stmt::Summon { .. } | Stmt::Dismiss { .. } | Stmt::Away { .. }
            | Stmt::Pause { .. } | Stmt::Stage { .. } => self.stmt_flow(s, c),
            Stmt::Hit { .. } | Stmt::Dot { .. } | Stmt::Proc { .. } | Stmt::Quake { .. } | Stmt::Implant { .. } | Stmt::Unplant { .. }
            | Stmt::Tough { .. } | Stmt::Shatter { .. } | Stmt::EndAttack => self.stmt_hit(s, c),
            Stmt::Buff { .. } | Stmt::Drop { .. } | Stmt::Extend { .. } | Stmt::Stay { .. } | Stmt::Adv { .. } | Stmt::Energy { .. }
            | Stmt::Sp { .. } | Stmt::SpMax { .. } | Stmt::Spent { .. } | Stmt::Mend { .. } | Stmt::Heal { .. } | Stmt::Shield { .. }
            | Stmt::Absorb { .. } | Stmt::Suffer { .. } | Stmt::Cleanse { .. } | Stmt::Strip { .. } | Stmt::Ward { .. }
            | Stmt::Lose { .. } | Stmt::Punch { .. } | Stmt::Banger { .. } => self.stmt_support(s, c),
        }
    }

    /// Enchaînements : conditions, boucles, actions en plus.
    pub(super) fn stmt_flow(&mut self, s: &Stmt, c: &Ctx) {
        match s {
            Stmt::Set { var, op, value } => {
                let v = self.eval(value, c);
                let old = self.insts[c.inst].vars[*var as usize];
                let v = match op {
                    SetOp::Set => v,
                    SetOp::Add => old + v,
                    SetOp::Sub => old - v,
                };
                self.set_var(c.inst, *var, v, c);
            }
            Stmt::If { cond, yes, no } => {
                let b = if self.eval(cond, c) != 0.0 { yes } else { no };
                self.run_block(b, c);
            }
            Stmt::Repeat { n, body } => {
                let n = self.eval(n, c).round().clamp(0.0, 60.0) as u32;
                for _ in 0..n {
                    self.run_block(body, c);
                }
            }
            Stmt::Bounce { n, sel, body } => {
                let n = self.eval(n, c).round().clamp(0.0, 60.0) as u32;
                for _ in 0..n {
                    // Un ennemi à terre n'est plus visé tant qu'il en reste un debout.
                    let all = self.select(*sel, c);
                    let mut up: Vec<usize> = all.iter().filter(|&f| self.units[f].hp > 0.0).collect();
                    if up.is_empty() {
                        up = all.iter().collect();
                    }
                    if up.is_empty() {
                        return;
                    }
                    let f = up[((self.luck() * up.len() as f64) as usize).min(up.len() - 1)];
                    self.run_block(body, &Ctx { tgt: f, u: f, ..*c });
                }
            }
            Stmt::Each { sel, body } => {
                for f in self.select(*sel, c).iter() {
                    self.run_block(body, &Ctx { tgt: f, u: f, ..*c });
                }
            }
            Stmt::Do { ab, by } => {
                let tgt = if c.tgt != NONE && self.units[c.tgt].foe && self.units[c.tgt].active {
                    c.tgt
                } else {
                    self.main_foe(c.me)
                };
                // Un compte à rebours fait agir son propriétaire.
                let me = self.who(*by, c);
                if me == NONE {
                    return;
                }
                let who = if self.units[me].timer { self.units[me].owner } else { me };
                self.perform_named(who, *ab, tgt, 0.0, 1.0);
            }
            Stmt::Extra { sel, free } => {
                for u in self.select(*sel, c).iter() {
                    if self.extras.len() < 6 {
                        self.extras.push((u, *free));
                    }
                }
            }
            Stmt::Used { sel } => {
                for u in self.select(*sel, c).iter() {
                    self.units[u].used = true;
                }
            }
            Stmt::Summon { memo } => self.summon(c, *memo),
            Stmt::Stage { name, on } => {
                let who = on.map(|s| self.select(s, c).iter().collect());
                self.brand(self.names.get(*name), who);
            }
            Stmt::Dismiss { memo } => {
                if let Some(u) = self.entity(self.units[c.me].owner, *memo) {
                    if self.units[u].active {
                        self.units[u].active = false;
                        self.units[u].effects.clear();
                        self.units[u].shield.clear();
                        let o = self.units[u].owner;
                        self.fire(Event::MemoGone, o, NONE, 1.0, 1.0, 0.0, 0);
                    }
                }
            }
            Stmt::Away { sel, on } => {
                for u in self.select(*sel, c).iter() {
                    self.units[u].paused = *on;
                    self.souls[u].away = *on;
                }
            }
            Stmt::Pause { sel, on } => {
                for u in self.select(*sel, c).iter() {
                    self.units[u].paused = *on;
                }
            }
            Stmt::Again { sel } => {
                for u in self.select(*sel, c).iter() {
                    if let Some(a) = self.last_skill.get(u).cloned().flatten() {
                        let a = Ready { sp: Expr::Num(0.0), energy: Expr::Num(0.0), ..a };
                        let tgt = self.main_foe(u);
                        self.perform(u, &a, tgt, 0.0, 1.0);
                    }
                }
            }
            Stmt::Aha { n, mult } => {
                let (n, mult) = (self.eval(n, c), self.eval(mult, c));
                self.aha_instant(Some(n), mult);
            }
            Stmt::AhaAdv(n) => {
                let n = self.eval(n, c);
                if self.aha != NONE {
                    let u = &mut self.units[self.aha];
                    u.rem = (u.rem - n * GAUGE).max(0.0);
                    self.rushed(self.aha);
                }
            }
            Stmt::Els { sel, filter, n } => {
                let n = self.eval(n, c);
                for u in self.select(*sel, c).iter() {
                    if !self.passes(filter, u, c) {
                        continue;
                    }
                    let tgt = self.main_foe(u);
                    self.perform_named(u, ELS, tgt, n.max(0.01), 1.0);
                }
            }
            Stmt::FreeUlt { sel } => {
                for u in self.select(*sel, c).iter() {
                    if u < self.n_chars && u != c.me {
                        self.units[u].energy = self.units[u].energy.max(self.caps[u].0);
                    }
                }
            }
            _ => unreachable!("instruction d'un autre groupe"),
        }
    }

    /// Coups, dégâts continus et robustesse.
    pub(super) fn stmt_hit(&mut self, s: &Stmt, c: &Ctx) {
        match s {
            Stmt::Hit { sel, mult, scale, tags, element, tough, crit, by, punch, times, among, least, parts } => {
                // Des DGT supplémentaires ne prennent pas les bonus du type d'attaque qui les déclenche.
                let kind = if tags & tag::ADD != 0 { 0 } else { c.tags };
                let mut c = Ctx { tags: kind | tags, ..*c };
                let from = self.who(*by, &c);
                if c.tgt == NONE || !self.units[c.tgt].foe || !self.units[c.tgt].active {
                    c.tgt = self.main_foe(c.me);
                }
                // Un effet sans auteur (`by tgt`) part de l'ennemi visé, même choisi ici.
                let a = if from == NONE { self.who(*by, &c) } else { from };
                if a == NONE {
                    return;
                }
                if self.units[a].entity > 0 {
                    c.tags |= tag::MEMO;
                }
                if *scale == Scale::Ela {
                    c.tags = (c.tags | tag::ELA) & !(tag::BASIC | tag::SKILL | tag::ULT | tag::FUA);
                    c.tags |= tags;
                }
                if matches!(scale, Scale::Super | Scale::Break) {
                    c.tags = tag::BREAK | if *scale == Scale::Super { tag::SUPER } else { 0 };
                }
                let el = element.unwrap_or(self.units[a].el);
                let mut targets = self.select(*sel, &c);
                if *among {
                    let mut hit = Set16::new();
                    let mask = self.action.hit_mask;
                    targets.iter().filter(|&f| mask & (1 << (f - self.foe0)) != 0).for_each(|f| hit.push(f));
                    targets = hit;
                }
                if targets.n == 0 {
                    return;
                }
                if let Some(e) = least {
                    c.least = self.eval(e, &c);
                }
                let times = times.as_ref().map_or(1.0, |t| self.eval(t, &c));
                if self.dice != 0 && *sel == Sel::Rnd {
                    let whole = times.floor() + (self.roll() < times.fract()) as u8 as f64;
                    let crit = crit.as_ref().map(|(r, d)| (self.eval(r, &c), self.eval(d, &c)));
                    let p = match punch {
                        Some(p) => self.eval(p, &c),
                        None if c.punch > 0.0 => c.punch,
                        None => self.units[self.units[a].owner.min(self.foe0)].bangers.iter().map(|b| b.0).sum(),
                    };
                    let quiet = c.tags & (tag::ADD | tag::DOT) != 0
                        || matches!(scale, Scale::True | Scale::Super | Scale::Break);
                    for _ in 0..whole as u32 {
                        // Un ennemi à terre n'est plus visé tant qu'il en reste un debout.
                        let mut up: Vec<usize> = targets.iter().filter(|&f| self.units[f].hp > 0.0).collect();
                        if up.is_empty() {
                            up = targets.iter().collect();
                        }
                        let f = up[((self.roll() * up.len() as f64) as usize).min(up.len() - 1)];
                        let m = self.eval(mult, &Ctx { u: f, ..c });
                        let t = match tough {
                            Some(t) => self.eval(t, &c) * 3.0,
                            None if quiet => 0.0,
                            None => self.action.single,
                        };
                        if !quiet {
                            self.engage(a, f);
                        }
                        self.strike(a, f, m, *scale, el, &c, crit, p);
                        if t > 0.0 {
                            self.reduce(a, f, t, el, &c);
                        }
                    }
                    return;
                }
                // En moyenne aussi, un rebond ne vise que des ennemis encore debout, relus à chaque rebond.
                if *sel == Sel::Rnd && times > 1.0 && targets.n > 1 {
                    let mut left = times;
                    while left > 1e-9 {
                        let mut one = s.clone();
                        if let Stmt::Hit { times, .. } = &mut one {
                            *times = Some(Expr::Num(left.min(1.0)));
                        }
                        self.stmt_hit(&one, &c);
                        left -= 1.0;
                    }
                    return;
                }
                // Un total à partager ne l'est qu'entre les ennemis encore debout.
                if matches!(sel, Sel::Rnd | Sel::Split) {
                    let mut up = Set16::new();
                    targets.iter().filter(|&f| self.units[f].hp > 0.0).for_each(|f| up.push(f));
                    if up.n > 0 {
                        targets = up;
                    }
                }
                let share = match sel {
                    Sel::Rnd | Sel::Split => 1.0 / targets.n as f64,
                    _ => 1.0,
                };
                let m = self.eval(mult, &c) * times * share;
                let crit = crit.as_ref().map(|(r, d)| (self.eval(r, &c), self.eval(d, &c)));
                let p = match punch {
                    Some(p) => self.eval(p, &c),
                    None if c.punch > 0.0 => c.punch,
                    None => self.units[self.units[a].owner.min(self.foe0)].bangers.iter().map(|b| b.0).sum(),
                };
                // Robustesse : celle de la compétence, une seule fois par portée.
                let quiet = c.tags & (tag::ADD | tag::DOT) != 0 || matches!(scale, Scale::True | Scale::Super | Scale::Break);
                let t = match tough {
                    Some(t) => self.eval(t, &c) * 3.0 * times * share,
                    None if quiet => 0.0,
                    None => match sel {
                        Sel::Rnd => self.action.single * times * share,
                        Sel::Foes | Sel::Split => std::mem::take(&mut self.action.aoe),
                        Sel::Adj | Sel::Rest => std::mem::take(&mut self.action.spread),
                        _ => std::mem::take(&mut self.action.single),
                    },
                };
                let beside = *sel == Sel::Blast && tough.is_none() && t > 0.0;
                let side = if beside { std::mem::take(&mut self.action.spread) } else { 0.0 };
                // Coup par coup : chacun porte sa part des dégâts et de la robustesse. La rupture
                // peut donc venir en cours de route, et chaque coup a son propre critique.
                for part in parts.as_deref().unwrap_or(&[1.0]) {
                    for f in targets.iter() {
                        let mc = Ctx { u: f, ..c };
                        // Un multiplicateur peut dépendre de la cible touchée.
                        let m = if matches!(sel, Sel::Foes | Sel::Adj | Sel::Rest | Sel::Blast | Sel::Rnd | Sel::Split) {
                            self.eval(mult, &mc) * times * share
                        } else {
                            m
                        };
                        if !quiet {
                            self.engage(a, f);
                        }
                        self.strike(a, f, m * part, *scale, el, &c, crit, p);
                        // Les voisins ont leur propre part de robustesse.
                        let t = if beside && f != c.tgt { side } else { t };
                        if t > 0.0 {
                            self.reduce(a, f, t * part, el, &c);
                        }
                    }
                }
            }
            Stmt::Dot { sel, id, element, mult, scale, dur, chance, max, add } => {
                let mut c = *c;
                if c.tgt == NONE || !self.units[c.tgt].foe || !self.units[c.tgt].active {
                    c.tgt = self.main_foe(c.me);
                }
                let targets = self.select(*sel, &c);
                let share = if *sel == Sel::Rnd { 1.0 / targets.n.max(1) as f64 } else { 1.0 };
                let el = element.unwrap_or(self.units[c.me].el);
                let dur = self.eval(dur, &c) as i32;
                for u in targets.iter() {
                    let uc = Ctx { u, ..c };
                    // Une résistance propre à ce malus (brûlure…) s'ajoute à la RÉS aux effets.
                    let known = if matches!(el, 0 | 1 | 3 | 4) { self.shrug(u, el) } else { 1.0 };
                    let p = share * chance.as_ref().map_or(1.0, |ch| self.land(self.eval(ch, &uc) * known, c.me, u));
                    if p <= 0.0 {
                        continue;
                    }
                    let max = self.eval(max, &uc);
                    let add = self.eval(add, &uc);
                    // La probabilité porte sur les cumuls s'il y en a, sinon sur les dégâts.
                    let (m, add) = if max > 1.0 { (self.eval(mult, &uc), add * p) } else { (self.eval(mult, &uc) * p, add) };
                    self.action.debuffed = true;
                    let unit = &mut self.units[u];
                    if let Some(d) = unit.dots.iter_mut().find(|d| d.id == *id && d.src == c.me) {
                        d.dur = d.dur.max(dur);
                        d.mult = m;
                        d.stacks = (d.stacks + if max > 1.0 { add } else { 0.0 }).min(max);
                    } else {
                        unit.dots.push(Dot { id: *id, src: c.me, el, mult: m, scale: *scale, dur, stacks: add.min(max) });
                    }
                    self.fire(Event::Afflict, c.me, u, 1.0, 1.0, 0.0, 0);
                }
            }
            Stmt::Proc { sel, frac, id } => {
                let mut c = *c;
                if c.tgt == NONE || !self.units[c.tgt].foe || !self.units[c.tgt].active {
                    c.tgt = self.main_foe(c.me);
                }
                let targets = self.select(*sel, &c);
                let share = if *sel == Sel::Rnd { 1.0 / targets.n.max(1) as f64 } else { 1.0 };
                for u in targets.iter() {
                    let k = self.eval(frac, &Ctx { u, ..c }) * share;
                    if k <= 0.0 {
                        continue;
                    }
                    let dots = self.units[u].dots.clone();
                    for d in dots.iter().filter(|d| d.lasting() && id.is_none_or(|i| i == d.id)) {
                        self.tick_dot(u, d, k);
                        self.ticking = d.id;
                        self.fire(Event::DotTick, d.src, u, 0.0, share, 0.0, tag::DOT | tag::element(d.el));
                    }
                }
            }
            Stmt::Quake { n, times } => {
                let times = self.eval(times, c).round() as u32;
                for _ in 0..times {
                    let up: Vec<usize> = self.foes().filter(|&f| self.units[f].hp > 0.0).collect();
                    if up.is_empty() {
                        return;
                    }
                    if self.dice != 0 {
                        let f = up[((self.roll() * up.len() as f64) as usize).min(up.len() - 1)];
                        let n = self.eval(n, &Ctx { u: f, ..*c });
                        self.hurt_foe(f, n);
                    } else {
                        for &f in &up {
                            let n = self.eval(n, &Ctx { u: f, ..*c }) / up.len() as f64;
                            self.hurt_foe(f, n);
                        }
                    }
                }
            }
            Stmt::Implant { sel, element, dur } => {
                let own = element.unwrap_or(self.units[c.me].el);
                let dur = self.eval(dur, c) as i32;
                let mut c = *c;
                if c.tgt == NONE || !self.units[c.tgt].foe || !self.units[c.tgt].active {
                    c.tgt = self.main_foe(c.me);
                }
                for u in self.select(*sel, &c).iter() {
                    let el = if own == 254 {
                        let fresh: Vec<u8> = (0..7).filter(|&el| !self.is_weak(u, el)).collect();
                        let all: Vec<u8> = (0..7).collect();
                        let from = if fresh.is_empty() { &all } else { &fresh };
                        from[((self.luck() * from.len() as f64) as usize).min(from.len() - 1)]
                    } else {
                        own
                    };
                    let me = c.me;
                    let imp = &mut self.units[u].implants;
                    match imp.iter_mut().find(|i| i.0 == el) {
                        Some(i) => i.1 = i.1.max(dur),
                        None => imp.push((el, dur, me)),
                    }
                    self.fire(Event::Implant, c.me, u, 1.0, 1.0, 0.0, tag::element(el));
                }
            }
            Stmt::Unplant { sel } => {
                let mut c = *c;
                if c.tgt == NONE || !self.units[c.tgt].foe || !self.units[c.tgt].active {
                    c.tgt = self.main_foe(c.me);
                }
                for u in self.select(*sel, &c).iter() {
                    self.units[u].implants.retain(|i| i.2 != c.me);
                }
            }
            Stmt::Tough { sel, filter, n, fixed } => {
                let mut c = *c;
                if c.tgt == NONE || !self.units[c.tgt].foe || !self.units[c.tgt].active {
                    c.tgt = self.main_foe(c.me);
                }
                let el = self.units[c.me].el;
                for u in self.select(*sel, &c).iter() {
                    if !self.passes(filter, u, &c) {
                        continue;
                    }
                    let n = self.eval(n, &Ctx { u, ..c }) * 3.0;
                    let a = if *fixed && c.src != NONE && !self.units[c.src].foe { c.src } else { c.me };
                    let el = if *fixed { self.units[a].el } else { el };
                    self.erode(a, u, n, el, &c, *fixed);
                }
            }
            Stmt::EndAttack => self.super_break(c),
            Stmt::Shatter { sel, mult, upto } => {
                let mut c = *c;
                if c.tgt == NONE || !self.units[c.tgt].foe || !self.units[c.tgt].active {
                    c.tgt = self.main_foe(c.me);
                }
                let el = self.units[c.me].el;
                for u in self.select(*sel, &c).iter() {
                    let k = self.eval(mult, &Ctx { u, ..c });
                    let most = upto.as_ref().map_or(f64::INFINITY, |x| self.eval(x, &c) * 3.0);
                    self.burst(c.me, u, el, k, most, &c);
                }
            }
            _ => unreachable!("instruction d'un autre groupe"),
        }
    }

    /// Effets, PV, boucliers et ressources.
    pub(super) fn stmt_support(&mut self, s: &Stmt, c: &Ctx) {
        match s {
            Stmt::Buff { sel, filter, mods, dur, tick, id, max, add, chance, own, debuff } => {
                let mut c = *c;
                if *debuff && (c.tgt == NONE || !self.units[c.tgt].foe || !self.units[c.tgt].active) {
                    c.tgt = self.main_foe(c.me);
                }
                let dur = dur.as_ref().map_or(-1, |d| self.eval(d, &c).round() as i32);
                if dur == 0 {
                    return;
                }
                let max = max.as_ref().map_or(1.0, |m| self.eval(m, &c));
                let targets = self.select(*sel, &c);
                let share = if *sel == Sel::Rnd { 1.0 / targets.n.max(1) as f64 } else { 1.0 };
                for u in targets.iter() {
                    if self.units[u].timer || !self.passes(filter, u, &c) {
                        continue;
                    }
                    let uc = Ctx { u, ..c };
                    let add = add.as_ref().map_or(1.0, |a| self.eval(a, &uc));
                    let mut p = share;
                    if let Some(ch) = chance {
                        let hold = control(self.names.get(*id));
                        let known = hold.map_or(1.0, |el| self.shrug(u, el));
                        p *= self.land(self.eval(ch, &uc) * known, c.me, u);
                        // Combat moyen : un contrôle a lieu en entier ou pas du tout.
                        if hold.is_some() {
                            p = p.round();
                        } else if self.dice == 0 && mods.iter().all(|m| m.stat == Stat::Mark) {
                            // Une marque est posée ou non : tirage régulier, aussi souvent que dans le jeu.
                            p = (self.luck() < p) as u8 as f64;
                        }
                    }
                    if add < 0.0 {
                        // Un nombre négatif retire des cumuls.
                        self.shed(u, *id, -add);
                        continue;
                    }
                    if p <= 0.0 || add == 0.0 {
                        continue;
                    }
                    let vals: Vec<_> = mods.iter().map(|m| (m.stat, m.mask, self.eval(&m.value, &uc) * p)).collect();
                    self.apply(u, *id, c.me, dur, *tick, add, max, *own, *debuff, vals);
                    if *debuff {
                        if !self.names.silent(*id) {
                            self.action.debuffed = true;
                            self.fire(Event::Afflict, c.me, u, 1.0, 1.0, 0.0, 0);
                        }
                    }
                }
            }
            Stmt::Drop { sel, id } => {
                for u in self.select(*sel, c).iter() {
                    self.units[u].effects.retain(|e| e.id != *id);
                    self.units[u].dots.retain(|e| e.id != *id);
                }
            }
            Stmt::Extend { sel, id, n } => {
                let n = self.eval(n, c) as i32;
                for u in self.select(*sel, c).iter() {
                    let foe = self.units[u].foe;
                    for e in &mut self.units[u].effects {
                        if e.dur > 0 && e.debuff == foe && id.is_none_or(|i| i == e.id) {
                            e.dur += n;
                        }
                    }
                }
            }
            Stmt::Stay { sel, by } => {
                for u in self.select(*sel, c).iter() {
                    self.units[u].stay = Some(self.eval(by, &Ctx { u, ..*c }));
                }
            }
            Stmt::Adv { sel, filter, by } => {
                for u in self.select(*sel, c).iter() {
                    if u == NONE || !self.passes(filter, u, c) {
                        continue;
                    }
                    let by = self.eval(by, &Ctx { u, ..*c });
                    self.units[u].rem = (self.units[u].rem - by * GAUGE).max(0.0);
                    if by > 0.0 {
                        self.rushed(u);
                    }
                }
            }
            Stmt::Energy { sel, filter, n, raw } => {
                for u in self.select(*sel, c).iter() {
                    if self.passes(filter, u, c) {
                        let n = self.eval(n, &Ctx { u, ..*c });
                        self.give_energy(u, n, *raw);
                    }
                }
            }
            Stmt::Sp(n) => {
                let n = self.eval(n, c);
                self.change_sp(n, c.me);
            }
            Stmt::SpMax(n) => self.sp_max += self.eval(n, c),
            Stmt::Spent(n) => {
                let n = self.eval(n, c);
                self.fire(Event::SpUsed, c.me, NONE, n, 1.0, 0.0, 0);
            }
            Stmt::Mend { sel, n } => {
                for u in self.select(*sel, c).iter() {
                    let n = self.eval(n, &Ctx { u, ..*c }).max(0.0);
                    let max = self.max_hp(u) * (1.0 - self.souls[u].dirty);
                    self.units[u].hp = (self.units[u].hp + n).min(max).max(self.units[u].hp);
                }
            }
            Stmt::Heal { sel, n } => {
                for u in self.select(*sel, c).iter() {
                    if !self.units[u].timer {
                        let n = self.eval(n, &Ctx { u, ..*c });
                        self.heal(c.me, u, n);
                    }
                }
            }
            Stmt::Shield { sel, n, dur, id, cap, now } => {
                let dur = self.eval(dur, c) as i32;
                for u in self.select(*sel, c).iter() {
                    if self.units[u].timer {
                        continue;
                    }
                    let more = 1.0 + self.stat(c.me, Stat::ShieldB, c);
                    let n = self.eval(n, &Ctx { u, ..*c }) * more;
                    let cap = cap.as_ref().map(|x| self.eval(x, &Ctx { u, ..*c }) * more);
                    let owner = self.units[c.me].owner;
                    if owner < self.n_chars {
                        self.out.allies[owner].shielding += n;
                    }
                    let fresh = (u == self.current && !now) as i32;
                    let sh = &mut self.units[u].shield;
                    match sh.iter_mut().find(|s| s.0 == *id) {
                        Some(s) => {
                            s.1 = cap.map_or(s.1.max(n), |x| (s.1 + n).min(x.max(s.1)));
                            s.2 = dur + fresh;
                        }
                        None => sh.push((*id, n, dur + fresh)),
                    }
                    self.fire(Event::Shielded, c.me, u, n, 1.0, 0.0, 0);
                }
            }
            Stmt::Absorb(n) => self.guard += self.eval(n, c).max(0.0),
            Stmt::Suffer { sel, n } => {
                for u in self.select(*sel, c).iter() {
                    let n = self.eval(n, &Ctx { u, ..*c });
                    if n > 0.0 && !self.units[u].timer {
                        self.bear(u, n, c.w);
                    }
                }
            }
            Stmt::Cleanse { sel, n } => {
                for u in self.select(*sel, c).iter() {
                    let n = self.eval(n, &Ctx { u, ..*c });
                    self.cleanse(u, n as usize);
                }
            }
            Stmt::Strip { sel, n } => {
                let foe0 = self.foe0;
                for u in self.select(*sel, c).iter().filter(|&u| u >= foe0) {
                    let n = self.eval(n, &Ctx { u, ..*c });
                    self.strip(u, n as usize);
                }
            }
            Stmt::Ward { sel, n, team } => {
                for u in self.select(*sel, c).iter() {
                    let n = self.eval(n, &Ctx { u, ..*c });
                    let soul = &mut self.souls[u];
                    *if *team { &mut soul.shared_ward } else { &mut soul.ward } = n;
                }
            }
            Stmt::Lose { sel, n } => {
                for u in self.select(*sel, c).iter() {
                    if self.units[u].timer {
                        continue;
                    }
                    let n = self.eval(n, &Ctx { u, ..*c }).min(self.units[u].hp - 1.0).max(0.0);
                    self.units[u].hp -= n;
                    if n > 0.0 {
                        self.fire(Event::HpLoss, u, NONE, n, 1.0, 0.0, 0);
                    }
                }
            }
            Stmt::Punch(n) => {
                let n = self.eval(n, c);
                self.add_punch(n, c.me);
            }
            Stmt::Banger { sel, filter, n, dur } => {
                let dur = self.eval(dur, c) as i32;
                for u in self.select(*sel, c).iter() {
                    if !self.passes(filter, u, c) {
                        continue;
                    }
                    let n = self.eval(n, &Ctx { u, ..*c });
                    self.add_banger(u, n, dur);
                }
            }
            _ => unreachable!("instruction d'un autre groupe"),
        }
    }
}

/// Contrôle posé par un kit, reconnu à son nom (`gele…`, `prison…`) : élément dont il
/// partage la résistance avec l'effet de rupture.
pub(super) fn control(name: &str) -> Option<u8> {
    match name {
        n if n.starts_with("gele") => Some(2),
        n if n.starts_with("prison") => Some(6),
        // Les Charbons ardents de Jiaoqiu comptent comme une brûlure.
        n if n.starts_with("roti") => Some(1),
        _ => None,
    }
}
