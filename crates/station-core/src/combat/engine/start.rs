//! Mise en place : équipe, passifs et déroulé filmé.

use super::*;

impl<'a> Sim<'a> {
    pub(super) fn roll(&mut self) -> f64 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        (self.dice >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Fige l'état de la dernière étape filmée.
    pub(super) fn seal(&mut self) {
        if !self.trace || self.out.film.last().is_none_or(|f| !f.state.is_empty()) {
            return;
        }
        let state = (0..self.units.len())
            .filter(|&i| self.units[i].active)
            .map(|i| {
                let u = &self.units[i];
                let c = self.ctx(0, i);
                let v = self.speed(i);
                Shot {
                    unit: i,
                    owner: u.owner,
                    foe: u.foe_id,
                    hp: if u.active { u.hp } else { u.hp.max(0.0) },
                    max_hp: if u.foe { u.st.base_hp } else { self.max_hp(i) },
                    shield: u.shield.iter().map(|s| s.1).fold(0.0, f64::max),
                    energy: u.energy,
                    cap: self.caps.get(i).map_or(0.0, |c| c.0),
                    tough: u.tough.max(0.0),
                    max_tough: u.max_tough,
                    broken: u.broken,
                    lit: u.lit,
                    gauge: u.gauge,
                    guard: u.guard,
                    open: u.open,
                    speed: v,
                    wait: u.rem / v,
                    paused: u.paused,
                    effects: u
                        .effects
                        .iter()
                        .map(|e| (self.names.get(e.id).to_string(), e.stacks, e.dur, e.debuff))
                        .chain(self.shown(i))
                        .chain(u.dots.iter().map(|d| (self.names.get(d.id).to_string(), d.stacks, d.dur, true)))
                        .collect(),
                    stats: if u.foe {
                        [0.0; 5]
                    } else {
                        [
                            self.total(i, Scale::Atk, &c),
                            self.stat(i, Stat::Cr, &c),
                            self.stat(i, Stat::Cd, &c),
                            self.stat(i, Stat::Be, &c),
                            self.elation(i, &c),
                        ]
                    },
                }
            })
            .collect();
        let (sp, sp_max, punch) = (self.sp, self.sp_max, self.punch);
        let f = self.out.film.last_mut().unwrap();
        (f.sp, f.sp_max, f.punch, f.state) = (sp, sp_max, punch, state);
    }

    pub(super) fn film(&mut self, kind: &'static str, who: usize, label: String, attack: usize) {
        if !self.trace {
            return;
        }
        self.seal();
        self.stack.push(self.out.film.len());
        self.out.film.push(Frame {
            at: self.time,
            kind,
            who,
            label,
            attack,
            blows: Vec::new(),
            marks: Vec::new(),
            sp: 0.0,
            sp_max: 0.0,
            punch: 0.0,
            state: Vec::new(),
        });
    }

    pub(super) fn mark(&mut self, what: &'static str, u: usize, n: f64) {
        if self.trace {
            if let Some(&i) = self.stack.last() {
                self.out.film[i].marks.push((what, u, n));
            }
        }
    }

    pub(super) fn cut(&mut self) {
        if self.trace {
            self.stack.pop();
        }
    }

    pub(super) fn blank(el: u8) -> Unit {
        Unit {
            active: true,
            foe: false,
            timer: false,
            owner: NONE,
            entity: 0,
            el,
            st: Statics::default(),
            rem: GAUGE,
            rush: 0,
            hp: 0.0,
            shield: Vec::new(),
            energy: 0.0,
            paused: false,
            effects: Vec::new(),
            dots: Vec::new(),
            bangers: Vec::new(),
            level: 80.0,
            def: 1000.0,
            weak: 0,
            implants: Vec::new(),
            res: [0.0; 7],
            tough: 0.0,
            max_tough: 0.0,
            broken: false,
            exo: 0.0,
            phases: 1,
            elite: false,
            boss: false,
            attacks: Vec::new().into(),
            next_attack: 0,
            foe_id: 0,
            quirk: Quirk::None,
            step: 1,
            lit: false,
            gauge: 0.0,
            left: 0,
            guard: false,
            stay: None,
            slain: None,
            auras: None,
            used: false,
            open: false,
        }
    }

    pub(super) fn populate(&mut self) {
        let fighters = self.fighters;
        // Personnages d'abord : leurs indices sont ceux de l'équipe.
        for (i, f) in fighters.iter().enumerate() {
            let mut u = Self::blank(f.element);
            u.owner = i;
            u.st = f.statics.clone();
            u.level = f.level;
            self.units.push(u);
            self.plays.push(f.plays_of(0));
            self.ult_if.push(f.kit.ult_if.clone());
        }
        for (i, f) in fighters.iter().enumerate() {
            for (k, m) in f.kit.memos.iter().enumerate() {
                let mut u = Self::blank(f.element);
                u.active = false;
                u.owner = i;
                u.entity = k + 1;
                u.timer = m.timer;
                u.level = f.level;
                self.units.push(u);
                self.plays.push(f.plays_of(k + 1));
            }
        }
        let aha = |s: &Arc<Script>| s.main.handlers.iter().any(|h| starts_aha(&h.body));
        if fighters.iter().any(|f| f.path == ELATION) || self.fight.modes.iter().any(aha) {
            let mut u = Self::blank(0);
            u.timer = true;
            u.active = false;
            self.aha = self.units.len();
            self.units.push(u);
            self.plays.push(Arc::new(Plays { abilities: Vec::new(), uses: Vec::new() }));
        }
        self.foe0 = self.units.len();
        for _ in 0..FIELD {
            let mut u = Self::blank(0);
            u.foe = true;
            u.active = false;
            self.units.push(u);
        }
        // Le niveau et les deux équipes peuvent porter des états.
        for _ in 0..3 + GUESTS {
            let mut u = Self::blank(0);
            u.active = false;
            self.units.push(u);
        }
        self.souls = vec![Soul::new(); self.units.len()];
        // Scripts : kit, cône, reliques, puis effets du mode.
        for (i, f) in fighters.iter().enumerate() {
            for s in f.scripts() {
                self.install(s, i);
            }
        }
        for s in &self.fight.modes {
            self.install(s, 0);
        }
        for i in 0..self.n_chars {
            let f = &fighters[i];
            let ctx = self.ctx(self.first_inst(i), i);
            let cap = f.kit.cap.as_ref().map_or(f.energy, |e| self.eval(e, &ctx));
            let over = f.kit.overflow.as_ref().map_or(0.0, |e| self.eval(e, &ctx));
            self.caps.push((cap, over, f.kit.special));
            self.units[i].energy = if f.kit.special { 0.0 } else { cap * 0.5 };
            self.units[i].hp = self.max_hp(i);
        }
    }

    pub(super) fn first_inst(&self, unit: usize) -> usize {
        self.insts.iter().position(|i| i.unit == unit).unwrap_or(0)
    }

    pub(super) fn install(&mut self, s: &Arc<Script>, unit: usize) {
        let inst = self.insts.len();
        self.insts.push(Inst {
            unit,
            vars: Vec::with_capacity(s.vars.len()),
            max: s.vars.iter().map(|v| v.2.clone()).collect(),
        });
        for v in &s.vars {
            let ctx = self.ctx(inst, unit);
            let x = self.eval(&v.1, &ctx);
            self.insts[inst].vars.push(x);
        }
        let memo_of = |k: usize| {
            self.units.iter().position(|u| !u.foe && u.owner == unit && u.entity == k).unwrap_or(unit)
        };
        let mut ents: Vec<(&Entity, usize)> = vec![(&s.main, unit)];
        for (k, m) in s.memos.iter().enumerate() {
            ents.push((m, memo_of(k + 1)));
        }
        for (e, me) in ents {
            for p in &e.passives {
                if p.shown {
                    self.auras.push(Aura { inst, me, sel: p.sel, cond: p.cond.clone() });
                }
                for m in &p.mods {
                    self.passives[m.stat as usize].push(PRef {
                        inst,
                        me,
                        sel: p.sel,
                        cond: p.cond.clone(),
                        mask: m.mask,
                        value: m.value.clone(),
                        dynamic: is_dynamic(&m.value) || p.cond.as_ref().is_some_and(is_dynamic),
                        fills_cr: m.stat == Stat::Cr && reads(&m.value, Func::Cr),
                    });
                }
            }
            for h in &e.handlers {
                self.handlers[h.event as usize].push(HRef { inst, me, cond: h.cond.clone(), body: h.body.clone() });
            }
        }
    }

    pub(super) fn ctx(&self, inst: usize, me: usize) -> Ctx {
        Ctx {
            inst,
            me,
            src: me,
            tgt: NONE,
            u: me,
            n: 0.0,
            w: 1.0,
            nhit: 0.0,
            tags: 0,
            depth: 0,
            bare: false,
            punch: 0.0,
            least: f64::NEG_INFINITY,
            mult: 1.0,
        }
    }
}

/// Un effet de mode qui donne un Moment d'Aha le fait pour toute équipe, même sans Allégresse.
fn starts_aha(b: &Block) -> bool {
    b.iter().any(|s| match s {
        Stmt::Aha { .. } => true,
        Stmt::If { yes, no, .. } => starts_aha(yes) || starts_aha(no),
        _ => false,
    })
}
