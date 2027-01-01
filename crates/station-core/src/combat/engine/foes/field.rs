//! Terrain : robustesse, arrivées, départs et phases.

use super::*;

impl<'a> Sim<'a> {
    /// Faille sans attaquant allié, ou provoquée par un script.
    pub(super) fn snap(&mut self, f: usize, by: usize) {
        let a = if by < self.n_chars { by } else { self.carry };
        let el = self.units[a].el;
        let c = self.ctx(0, a);
        self.units[f].tough = 0.0;
        self.shatter(a, f, el, true, &c);
    }

    pub(super) fn chip(&mut self, f: usize, n: f64, by: usize) {
        if !self.units[f].foe || self.units[f].broken || self.units[f].max_tough <= 0.0 {
            return;
        }
        self.units[f].tough = (self.units[f].tough - n).min(self.units[f].max_tough);
        if self.units[f].tough <= 0.0 {
            self.snap(f, by);
        }
    }

    /// La barre est vide : renvoie vrai si l'ennemi n'est pas encore en faille.
    pub(in crate::combat::engine) fn withstand(&mut self, f: usize, a: usize) -> bool {
        if self.den.is_none() {
            return false;
        }
        if self.flags(f) & flag::NO_BREAK != 0 {
            self.units[f].tough = 0.0;
            return true;
        }
        if self.souls[f].bars > 1 {
            self.souls[f].bars -= 1;
            self.units[f].tough = self.units[f].max_tough;
            self.mark("barre", f, self.souls[f].bars as f64);
            self.emit(On::RedStanceBeingBreak, f, Ev::of(a));
            if self.souls[f].bars == 1 {
                self.emit(On::EnterRedStance, f, Ev::of(a));
            }
            return true;
        }
        false
    }

    pub(in crate::combat::engine) fn broke(&mut self, f: usize, a: usize) {
        if self.den.is_none() {
            return;
        }
        self.den().who_broke = a;
        let ev = Ev { from: a, ..Ev::of(a) };
        self.emit(On::BeforeBeingBreak, f, ev);
        self.emit(On::BeingBreak, f, ev);
        self.tell(On::ListenBreak, Ev { second: a, ..Ev::of(f) });
    }

    /// Fin de la faille.
    pub(in crate::combat::engine) fn mend(&mut self, f: usize) {
        if !self.units[f].broken {
            return;
        }
        let x = &mut self.units[f];
        x.broken = false;
        x.tough = x.max_tough;
        x.exo = 0.0;
        x.open = false;
        if self.den.is_some() {
            self.souls[f].bars = self.souls[f].beast.map_or(1, |b| b.bars);
            self.emit(On::EndBreak, f, Ev::of(f));
            self.tell(On::ListenEndBreak, Ev::of(f));
        }
    }

    pub(super) fn queue_up(&mut self, u: usize, by: usize, spot: Spot) {
        let at = self.line.iter().position(|&x| x == by);
        let i = match (spot, at) {
            (Spot::First, _) => 0,
            (Spot::Before, Some(p)) => p,
            (Spot::After, Some(p)) => p + 1,
            // Aux deux bouts, à tour de rôle.
            (Spot::Edge, Some(p)) if p * 2 >= self.line.len() => 0,
            _ => self.line.len(),
        };
        self.line.insert(i, u);
    }

    /// Place un ennemi sur le terrain. Ses capacités passives viennent ensuite.
    pub(in crate::combat::engine) fn admit(&mut self, f: &Foe, by: usize, spot: Spot, delay: Option<f64>) -> usize {
        // La place libérée depuis le plus longtemps : un ennemi tout juste vaincu a peut-être encore une action.
        let slot = (self.foe0..self.foe0 + FIELD)
            .filter(|&i| !self.units[i].active)
            .min_by(|&a, &b| self.souls[a].died.total_cmp(&self.souls[b].died));
        let Some(slot) = slot else { return NONE };
        self.place_foe(slot, f);
        self.line.retain(|&x| x != slot);
        self.queue_up(slot, by, spot);
        let born = self.souls[slot].born + 1;
        let beast = self.den.as_ref().and_then(|d| d.book.beasts.get(&f.id)).map(|b| &**b);
        let base_hp = self.units[slot].st.base_hp;
        let mut s = Soul { born, beast, base_hp, summoner: by, counted: by == NONE, ..Soul::new() };
        if let Some(b) = beast {
            s.vars = b.vars.clone();
            s.steps = vec![0; b.groups];
            s.bars = b.bars;
            self.units[slot].rem = GAUGE * delay.unwrap_or(b.delay);
            self.units[slot].guard = false;
            self.units[slot].quirk = Quirk::None;
            self.units[slot].phases = b.phases;
        } else if let Some(d) = delay {
            self.units[slot].rem = GAUGE * d;
        }
        self.souls[slot] = s;
        slot
    }

    /// Installe les capacités passives d'un ennemi.
    pub(in crate::combat::engine) fn awaken(&mut self, u: usize) {
        if u == NONE {
            return;
        }
        let Some(b) = self.souls[u].beast else { return };
        let skip = self.den().known.break_ability;
        for a in b.passives.iter().chain(&b.stock).filter(|a| **a != skip) {
            self.learn(u, *a, Some(b), false);
        }
        for a in b.passives.iter().filter(|a| **a != skip) {
            self.learn(u, *a, Some(b), true);
        }
    }

    pub(in crate::combat::engine) fn arrive(&mut self, new: Group) {
        for u in new.iter() {
            self.awaken(u);
        }
        for u in new.iter() {
            self.tell(On::ListenCharacterCreate, Ev::of(u));
            self.emit(On::EnterBattle, u, Ev::of(u));
        }
        self.auras();
        self.settle();
    }

    /// Fin d'un ennemi.
    pub(in crate::combat::engine) fn perish(&mut self, f: usize, by: usize, silent: bool) {
        let ev = Ev { second: by, from: by, ..Ev::of(by) };
        // Un script peut achever un ennemi déjà en train de tomber : il part alors sans rejouer sa mort.
        if !silent && !self.souls[f].dying {
            self.souls[f].dying = true;
            self.emit(On::BeforeDying, f, ev);
            if self.units[f].hp > 0.0 {
                self.souls[f].limbo = false;
                self.souls[f].dying = false;
                return;
            }
            self.emit(On::Deathrattle, f, ev);
            self.souls[f].dying = false;
        }
        if !self.units[f].active {
            return;
        }
        self.units[f].active = false;
        self.souls[f].died = self.time + 1e-6 * self.den().order as f64;
        self.mark("vaincu", f, 0.0);
        self.tell(On::ListenCharacterDie, Ev { second: by, ..Ev::of(f) });
        // PV communs : le reste du groupe tombe avec le principal.
        for u in self.foe0..self.foe0 + FIELD {
            if self.units[u].active && self.souls[u].main == f && self.souls[u].tied {
                self.units[u].hp = 0.0;
            }
        }
        self.drop_marks(f, |m| m.def.flags & (flag::KEEP_DEAD | flag::RATTLE) == 0);
        for u in 0..self.units.len() {
            if u != f {
                self.drop_marks(u, |m| m.caster == f && m.def.flags & (flag::WITH_CASTER | flag::WITH_CASTER_STAGE) != 0);
            }
        }
        for s in &mut self.souls {
            if s.leader == f {
                s.leader = NONE;
            }
        }
        self.gone(f, by);
    }

    /// Ennemis sans PV : changement de phase, dernières actions, puis départ.
    pub(in crate::combat::engine) fn reap(&mut self, by: usize) {
        if self.den().reaping {
            return;
        }
        self.den().reaping = true;
        for _ in 0..60 {
            self.settle();
            let down: Vec<usize> = (self.foe0..self.foe0 + FIELD).filter(|&f| self.units[f].active && self.units[f].hp <= 0.0).collect();
            let mut fresh = false;
            for &f in &down {
                if !self.souls[f].limbo && self.units[f].active {
                    fresh = true;
                    self.souls[f].limbo = true;
                    self.emit(On::BeingLimbo, f, Ev::of(by));
                    self.emit(On::LimboWaitHeal, f, Ev::of(by));
                    self.tell(On::ListenCharacterLimbo, Ev { second: by, ..Ev::of(f) });
                }
            }
            if fresh {
                continue;
            }
            for &f in &down {
                if self.units[f].active && self.units[f].hp <= 0.0 {
                    self.perish(f, by, false);
                }
            }
            for f in self.foe0..self.foe0 + FIELD {
                if self.units[f].hp > 0.0 {
                    self.souls[f].limbo = false;
                }
            }
            if down.is_empty() && self.den().inserts.is_empty() {
                break;
            }
        }
        self.den().reaping = false;
    }

    /// Terrain : ordre d'action, présence, phases et robustesse.
    pub(super) fn op_field(&mut self, op: &'a Op, c: &Cx<'a>) {
        let key = op as *const Op as usize;
        match op {
            Op::Delay { who, by } => {
                let x = self.val(by, c);
                for u in self.aim(who, c).iter() {
                    if self.on_track(u) && !(self.souls[u].held && u != c.caster) {
                        self.units[u].rem = (self.units[u].rem + x * GAUGE).max(0.0);
                        if x < 0.0 {
                            self.rushed(u);
                        }
                    }
                }
            }
            Op::RawDelay { who, by } => {
                let x = self.val(by, c);
                for u in self.aim(who, c).iter() {
                    if self.on_track(u) {
                        self.units[u].rem = (self.units[u].rem + x * self.speed(u)).max(0.0);
                    }
                }
            }
            Op::SetDelay { who, to, raw } => {
                let x = self.val(to, c);
                for u in self.aim(who, c).iter() {
                    if self.on_track(u) {
                        self.units[u].rem = if *raw { x * self.speed(u) } else { x * GAUGE }.max(0.0);
                        self.rushed(u);
                    }
                }
            }
            Op::Follow { who, lead } => {
                let m = self.aim(lead, c).get(0);
                if m != NONE && self.there(m) {
                    let t = self.units[m].rem / self.speed(m);
                    for u in self.aim(who, c).iter() {
                        if u != m && self.on_track(u) {
                            self.units[u].rem = t * self.speed(u);
                        }
                    }
                }
            }
            Op::TurnCost(v) => {
                let x = self.val(v, c);
                if self.current != NONE {
                    self.units[self.current].rem = x * GAUGE;
                }
            }
            Op::Link { main, follower } => {
                let m = self.aim(main, c).get(0);
                for u in self.aim(follower, c).iter() {
                    if u != m {
                        self.souls[u].leader = m;
                    }
                }
            }
            Op::LockDelay { who, on } => {
                for u in self.aim(who, c).iter() {
                    self.souls[u].held = *on;
                }
            }
            Op::Playable { who, on } => {
                for u in self.aim(who, c).iter() {
                    self.units[u].paused = !on || (self.is_guest(u) && self.units[u].st.base_spd <= 0.0);
                }
            }
            Op::Summon { list, delay } => {
                let d = delay.as_ref().map(|v| self.val(v, c));
                let mut new = Group::EMPTY;
                for (m, spot) in list.iter() {
                    let id = match m {
                        MonsterRef::Var(k) => self.var(*k, c),
                        MonsterRef::Id(v) => self.val(v, c),
                    } as u32;
                    let fight = self.fight;
                    if let Some(f) = fight.minions.iter().find(|f| f.id == id) {
                        let [atk, hp] = fight.waves[self.wave].boost;
                        let f = Foe { atk: f.atk * atk, hp: f.hp * hp, ..f.clone() };
                        let u = self.admit(&f, c.caster, *spot, d);
                        new.push(u);
                    } else {
                        if id != 0 {
                            self.den().snag(|| format!("ennemi {id} introuvable"));
                        }
                    }
                }
                self.den().last_summons = new;
                for u in new.iter() {
                    self.mark("invoque", u, 0.0);
                    self.awaken(u);
                }
                for u in new.iter() {
                    self.tell(On::ListenCharacterCreate, Ev::of(u));
                    self.emit(On::EnterBattle, u, Ev::of(u));
                }
                self.auras();
                self.reinforce(new);
            }
            Op::Kill { who, silent } => {
                for u in self.aim(who, c).iter() {
                    if self.is_guest(u) {
                        self.dismiss(u);
                    } else if self.there(u) && !self.is_abstract(u) {
                        if self.units[u].foe {
                            self.units[u].hp = 0.0;
                            self.souls[u].limbo = true;
                            self.perish(u, c.caster, *silent);
                        } else if self.dice != 0 && !self.units[u].timer {
                            self.fall(u);
                        }
                    }
                }
            }
            Op::Vanish(_) => {}
            Op::Phase { who, set } => {
                let x = set.as_ref().map(|v| self.val(v, c) as u32);
                for u in self.aim(who, c).iter() {
                    let old = self.souls[u].phase;
                    let new = x.unwrap_or(old + 1).max(1);
                    self.souls[u].phase = new;
                    if new != old && self.units[u].foe {
                        let n = self.souls[u].beast.map_or(1, |b| b.phases);
                        self.units[u].phases = (n + 1).saturating_sub(new).max(1);
                        // Chaque phase a sa part de PV et de robustesse.
                        let size = |p| self.souls[u].beast.map_or([1.0; 2], |b| b.size(p));
                        let (was, now) = (size(old), size(new));
                        if was != now {
                            self.souls[u].base_hp *= now[0] / was[0];
                            self.units[u].max_tough *= now[1] / was[1];
                            self.units[u].tough *= now[1] / was[1];
                            self.refresh(u);
                        }
                        self.mark("phase", u, new as f64);
                        self.fire(Event::Phase, NONE, u, new as f64, 1.0, 0.0, 0);
                        self.emit(On::MonsterPhaseChanged, u, Ev { value: new as f64, ..Ev::of(u) });
                    }
                }
            }
            Op::EndBreak(who) => {
                for u in self.aim(who, c).iter() {
                    self.mend(u);
                }
            }
            Op::Break(who) => {
                for u in self.aim(who, c).iter() {
                    if self.units[u].foe && !self.units[u].broken {
                        self.snap(u, c.caster);
                    }
                }
            }
            Op::ResetStance(who) => {
                for u in self.aim(who, c).iter() {
                    self.units[u].tough = self.units[u].max_tough;
                }
            }
            Op::Stance { who, value } => {
                let x = self.val(value, c) * 3.0;
                for u in self.aim(who, c).iter() {
                    self.chip(u, x, c.caster);
                }
            }
            Op::CutStance { who, ratio } => {
                let x = self.val(ratio, c);
                for u in self.aim(who, c).iter() {
                    let n = x * self.units[u].max_tough;
                    self.chip(u, n, c.caster);
                }
            }
            Op::Move { who, spot } => {
                for u in self.aim(who, c).iter() {
                    if self.units[u].foe {
                        self.line.retain(|&x| x != u);
                        self.queue_up(u, c.caster, *spot);
                    }
                }
            }
            Op::Leave(who) => {
                for u in self.aim(who, c).iter() {
                    self.souls[u].out = true;
                }
            }
            Op::Join(who) => {
                for u in self.aim(who, c).iter() {
                    self.souls[u].out = false;
                }
            }
            Op::Untargetable { who, when } => match (who, when) {
                (Some(who), _) => {
                    for u in self.aim(who, c).iter() {
                        self.hold(u, c.uid, key, Hold::Hide);
                    }
                }
                (None, Some(t)) => self.hold(c.owner, c.uid, key, Hold::HideFrom(t, *c)),
                _ => {}
            },
            _ => unreachable!("instruction d'un autre groupe"),
        }
    }
}
