//! Tours des ennemis et choix de leurs attaques.

use super::*;

impl<'a> Sim<'a> {
    pub(in crate::combat::engine) fn turn_begins(&mut self, u: usize) {
        if self.den.is_none() {
            return;
        }
        let d = self.den();
        d.fuel = FUEL;
        (d.actor, d.turn_start) = (u, true);
        self.look();
        self.tell(On::ListenTurnBegin, Ev::of(u));
        self.emit(On::Phase1, u, Ev::of(u));
        self.tell(On::ListenTurnPhase1Begin, Ev::of(u));
    }

    /// Fin de la première partie du tour : les dégâts continus sont passés.
    pub(in crate::combat::engine) fn turn_opens(&mut self, u: usize) {
        if self.den.is_none() {
            return;
        }
        self.age(u, true);
        self.tell(On::ListenBeforeTurnPhase1End, Ev::of(u));
        self.den().turn_start = false;
        self.emit(On::Phase2, u, Ev::of(u));
        self.tell(On::ListenTurnPhase2Begin, Ev::of(u));
    }

    /// Une unité contrôlée passe son tour.
    pub(in crate::combat::engine) fn dazed(&self, u: usize) -> bool {
        self.souls[u].flags & (flag::IDLE | flag::FORCE_IDLE) != 0
    }

    pub(in crate::combat::engine) fn action_begins(&mut self, u: usize) {
        if self.den.is_none() {
            return;
        }
        let ev = Ev::of(u);
        self.emit(On::ActionPhaseBegin, u, ev);
        self.tell(On::ListenActionPhaseBegin, ev);
        self.emit(On::AllowAction, u, ev);
        self.tell(On::ListenAllowAction, ev);
    }

    pub(in crate::combat::engine) fn turn_ends(&mut self, u: usize) {
        if self.den.is_none() {
            return;
        }
        if std::mem::take(&mut self.den().warded) {
            self.souls.iter_mut().for_each(|s| s.shared_ward = 0.0);
        }
        self.age(u, false);
        self.tell(On::ListenTurnEnd, Ev::of(u));
        self.den().actor = NONE;
        self.auras();
    }

    pub(in crate::combat::engine) fn skill_begins(&mut self, u: usize, kind: Sym, targets: Group) {
        if self.den.is_none() {
            return;
        }
        let d = self.den();
        (d.kind, d.targets) = (kind, targets);
        let ev = Ev { list: targets, ..Ev::of(u) };
        self.emit(On::BeforeAction, u, ev);
        self.tell(On::ListenBeforeAction, ev);
        self.emit(On::BeforeSkillUse, u, ev);
        self.tell(On::ListenBeforeSkillUse, ev);
    }

    pub(in crate::combat::engine) fn skill_ends(&mut self, u: usize, targets: Group) {
        if self.den.is_none() {
            return;
        }
        let ev = Ev { list: targets, ..Ev::of(u) };
        self.emit(On::AfterSkillUse, u, ev);
        self.tell(On::ListenAfterSkillUse, ev);
        self.emit(On::AfterAction, u, ev);
        self.tell(On::ListenAfterAction, ev);
    }

    /// Ultime d'un allié : une action insérée.
    pub(in crate::combat::engine) fn ult_begins(&mut self, u: usize) -> (bool, usize) {
        if self.den.is_none() {
            return (false, NONE);
        }
        let ev = Ev::of(u);
        let d = self.den();
        let saved = (d.inserted, d.actor);
        (d.inserted, d.actor) = (true, u);
        self.look();
        self.emit(On::BeforeUltraSkillPrepare, u, ev);
        self.emit(On::UltraSkillPrepare, u, ev);
        self.tell(On::ListenUltraSkillPrepare, ev);
        self.tell(On::ListenInsertActionStart, ev);
        saved
    }

    pub(in crate::combat::engine) fn ult_ends(&mut self, u: usize, saved: (bool, usize)) {
        if self.den.is_none() {
            return;
        }
        self.emit(On::InsertActionFinish, u, Ev::of(u));
        self.tell(On::ListenInsertActionFinish, Ev::of(u));
        let d = self.den();
        (d.inserted, d.actor) = saved;
        d.comic = false;
        self.look();
        self.settle();
    }

    /// Comicompétence jouée pendant l'Instant Aha : une action insérée elle aussi.
    pub(in crate::combat::engine) fn comic_begins(&mut self, u: usize) -> (bool, usize) {
        if self.den.is_none() {
            return (false, NONE);
        }
        let ev = Ev::of(u);
        let d = self.den();
        let saved = (d.inserted, d.actor);
        (d.inserted, d.actor, d.comic) = (true, u, true);
        self.emit(On::BeforeInsertActionPrepare, u, ev);
        self.look();
        self.tell(On::ListenInsertActionStart, ev);
        saved
    }

    pub(in crate::combat::engine) fn sp_changed(&mut self, n: f64, who: usize) {
        if self.den.is_none() {
            return;
        }
        self.den().sp_change = n;
        self.tell(On::ListenBpChange, Ev { value: n, ..Ev::of(who) });
    }

    /// Actions d'un ennemi pendant son tour.
    pub(in crate::combat::engine) fn beast_acts(&mut self, f: usize) {
        for _ in 0..4 {
            if self.over || !self.units[f].active || self.dazed(f) || self.units[f].hp <= 0.0 {
                return;
            }
            self.souls[f].acts += 1;
            self.den().fuel = FUEL;
            self.action_begins(f);
            self.decide(f);
            self.emit(On::ActionEnd, f, Ev::of(f));
            // « Une action de plus » vaut pour l'action qui vient de finir.
            let more = self.den().known.one_more;
            let again = self.has_mark(f, more, None);
            if again {
                self.drop_marks(f, |m| m.def.name == more);
            }
            self.settle();
            self.bury(NONE);
            if !again || self.units[f].broken {
                return;
            }
        }
    }

    pub(super) fn decide(&mut self, f: usize) {
        let Some(b) = self.souls[f].beast else { return };
        let c = Cx {
            caster: f,
            owner: f,
            uid: 0,
            scope: NONE,
            beast: Some(b),
            target: NONE,
            targets: Group::EMPTY,
            ev: Ev::of(f),
        };
        let mut l: Vec<(f64, usize)> = (0..b.ai.len()).map(|i| (self.score(&b.ai[i], &c), i)).filter(|x| x.0 > 0.0).collect();
        l.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for (_, i) in l {
            if self.follow(&b.ai[i], &c) {
                return;
            }
        }
        // Aucune décision possible : la première compétence offensive.
        if b.ai.is_empty() {
            let k = self.den().known.normal;
            if !b.sequence.is_empty() {
                let i = self.souls[f].seq;
                self.souls[f].seq += 1;
                self.use_skill(f, b.sequence[i % b.sequence.len()]);
            } else if let Some(s) = b.skills.iter().find(|s| s.kind == k && s.ability != 0) {
                self.use_skill(f, s.name);
            }
        }
    }

    pub(super) fn score(&mut self, d: &'a Choice, c: &Cx<'a>) -> f64 {
        let mut s = d.weight;
        for (t, x) in d.score.iter() {
            if s <= 0.0 {
                return 0.0;
            }
            s *= if self.test(t, c) { *x } else { 0.0 };
        }
        s
    }

    pub(super) fn follow(&mut self, d: &'a Choice, c: &Cx<'a>) -> bool {
        match &d.what {
            Plan::Do(b) => {
                self.go(b, c);
                true
            }
            Plan::Steps(k, l) => {
                let at = self.souls[c.caster].steps.get(*k).copied().unwrap_or(0);
                for i in 0..l.len() {
                    let j = (at + i) % l.len();
                    if self.score(&l[j], c) > 0.0 {
                        if let Some(s) = self.souls[c.caster].steps.get_mut(*k) {
                            *s = j + 1;
                        }
                        return self.follow(&l[j], c);
                    }
                }
                false
            }
        }
    }

    pub(super) fn fits(&mut self, s: &'a Selector, u: usize, c: &Cx<'a>) -> bool {
        match s {
            Selector::Has { name, not } => self.has_mark(u, *name, None) != *not,
            Selector::In { who, not } => self.aim(who, c).has(u) != *not,
            Selector::Ids { ids, not } => ids.contains(&self.units[u].foe_id) != *not,
            Selector::All(l) => l.iter().all(|s| self.fits(s, u, c)),
            Selector::Any(l) => l.iter().any(|s| self.fits(s, u, c)),
            Selector::Rank | Selector::Free => true,
        }
    }

    pub(super) fn use_skill(&mut self, f: usize, name: Sym) {
        let Some(b) = self.souls[f].beast else { return };
        let Some(s) = b.skills.iter().find(|s| s.name == name) else { return };
        let acts = self.souls[f].acts;
        let used = &mut self.souls[f].used;
        used.retain(|x| x.0 != name);
        used.push((name, acts));
        let now = self.time;
        self.souls[f].dates.retain(|x| x.0 != name);
        self.souls[f].dates.push((name, now));
        let pool = match s.reach {
            SkillReach::Enemy | SkillReach::Enemies => self.members(!self.is_dark(f)),
            SkillReach::Friend | SkillReach::Friends => self.members(self.is_dark(f)),
            SkillReach::Caster => Group::one(f),
        };
        let c = Cx {
            caster: f,
            owner: f,
            uid: 0,
            scope: NONE,
            beast: Some(b),
            target: NONE,
            targets: Group::EMPTY,
            ev: Ev::of(f),
        };
        let pick = self.souls[f].picks.iter().find(|p| p.0 == name).map(|p| p.1);
        let mut near = pool;
        if let Some(a) = &s.filter {
            near = self.aim(a, &c);
        }
        if let Some(sel) = pick {
            let mut g = Group::EMPTY;
            for u in pool.iter() {
                if self.fits(sel, u, &c) {
                    g.push(u);
                }
            }
            if g.len() > 0 {
                near = g;
            }
        }
        let target = match s.reach {
            // Un choix du joueur : son attaquant principal s'il doit désigner un allié.
            SkillReach::Enemy | SkillReach::Friend if self.is_guest(f) => {
                if near.has(self.carry) {
                    self.carry
                } else {
                    near.get(0)
                }
            }
            SkillReach::Enemy => self.lure(near, f),
            SkillReach::Friend => self.shuffled(near).get(0),
            _ => near.get(0),
        };
        let targets = match s.reach {
            SkillReach::Enemy | SkillReach::Friend => Group::one(target),
            _ => pool,
        };
        let label = if self.trace { s.label.clone() } else { String::new() };
        self.film("foe", f, label, 0);
        self.blame = self.units[f].foe.then_some((f, s.ability));
        let d = self.den();
        let saved = (d.skill, d.energy);
        (d.skill, d.energy) = (name, s.energy);
        d.attack = Group::EMPTY;
        let debuffed = std::mem::replace(&mut self.action.debuffed, false);
        self.skill_begins(f, s.kind, targets);
        self.cast(f, s.ability, Some(b), target, targets, &[]);
        let hits = self.den().attack;
        self.land_volley(f);
        if hits.len() > 0 {
            self.after_attack(f, Group::EMPTY);
        }
        self.skill_ends(f, targets);
        self.sync_auras();
        if std::mem::replace(&mut self.action.debuffed, debuffed) {
            self.fire(Event::Tainted, f, f, 1.0, 1.0, 0.0, 0);
        }
        self.blame = None;
        let d = self.den();
        (d.skill, d.energy) = saved;
        self.cut();
    }
}
