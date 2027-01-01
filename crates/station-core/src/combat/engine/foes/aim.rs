//! Qui un script vise.

use super::*;

impl<'a> Sim<'a> {
    pub(super) fn aim(&mut self, a: &'a Aim, c: &Cx<'a>) -> Group {
        match a {
            Aim::Caster => Group::one(c.caster),
            Aim::Here => Group::one(if c.uid != 0 { c.owner } else { c.caster }),
            Aim::Owner => Group::one(c.owner),
            Aim::Param => Group::one(c.ev.param),
            Aim::ParamList => c.ev.list,
            Aim::ParamAt(0) => Group::one(c.ev.param),
            Aim::ParamAt(_) => Group::one(c.ev.second),
            Aim::AbilityTarget => Group::one(c.target),
            Aim::SkillTargets => {
                if c.targets.len() > 0 {
                    c.targets
                } else {
                    self.den().targets
                }
            }
            Aim::SubTargets => {
                let t = c.target;
                c.targets.keep(|u| u != t)
            }
            Aim::AttackTargets => self.den().attack,
            Aim::Attacker => Group::one(c.ev.from),
            Aim::Defender => Group::one(c.ev.to),
            Aim::Light => Group::one(self.light()),
            Aim::Dark => Group::one(self.dark()),
            Aim::Level => Group::one(self.level()),
            Aim::TurnOwner => Group::one(self.current),
            Aim::TurnActor => {
                let a = self.den().actor;
                Group::one(if a == NONE { self.current } else { a })
            }
            Aim::LastSummons => self.den().last_summons,
            Aim::Unselectable => (0..self.foe0 + FIELD)
                .filter(|&u| self.units[u].active && !self.units[u].timer && (self.souls[u].out || self.souls[u].hidden || self.souls[u].away))
                .collect(),
            Aim::Events => self.guests().filter(|&u| self.units[u].active).collect(),
            Aim::Taunt => {
                let g = self.members(!self.is_dark(c.caster));
                Group::one(self.lure(g, c.caster))
            }
            Aim::Unique(n) => {
                let u = self.den().unique.iter().rev().find(|x| x.0 == *n).map_or(NONE, |x| x.1);
                if u != NONE && self.there(u) {
                    Group::one(u)
                } else {
                    Group::EMPTY
                }
            }
            Aim::MainMonster => {
                let g = self.members(true);
                Group::one(g.iter().max_by_key(|&f| (self.rank(f), std::cmp::Reverse(f))).unwrap_or(NONE))
            }
            Aim::None | Aim::Unknown(_) => Group::EMPTY,
            Aim::Concat(l) => {
                let mut g = Group::EMPTY;
                for a in l.iter() {
                    for u in self.aim(a, c).iter() {
                        g.push(u);
                    }
                }
                g
            }
            Aim::Minus(a, b) => {
                let (a, b) = (self.aim(a, c), self.aim(b, c));
                a.keep(|u| !b.has(u))
            }
            Aim::Named(n) => match self.book().alias(*n) {
                Some(a) => self.aim(a, c),
                None => Group::EMPTY,
            },
            Aim::Seq(l) => {
                let mut g = Group::EMPTY;
                for s in l.iter() {
                    g = self.step(s, g, c);
                }
                g
            }
        }
    }

    pub(super) fn rank(&self, u: usize) -> u8 {
        self.souls[u].beast.map_or(0, |b| b.rank)
    }

    pub(super) fn place(&self, u: usize) -> usize {
        let g = self.members(self.is_dark(u));
        let p = g.iter().position(|x| x == u);
        p.unwrap_or(NO as usize)
    }

    pub(super) fn step(&mut self, s: &'a Step, g: Group, c: &Cx<'a>) -> Group {
        match s {
            Step::From(a) => self.aim(a, c),
            Step::Members => {
                let mut out = Group::EMPTY;
                let mut done = [false; 2];
                for u in g.iter() {
                    let d = self.is_dark(u);
                    if !std::mem::replace(&mut done[d as usize], true) {
                        for x in self.members(d).iter() {
                            out.push(x);
                        }
                    }
                }
                out
            }
            Step::EnemyTeam => g.iter().map(|u| if self.is_dark(u) { self.light() } else { self.dark() }).collect(),
            Step::Team => g.iter().map(|u| if self.is_dark(u) { self.dark() } else { self.light() }).collect(),
            Step::Minions => self
                .line
                .iter()
                .copied()
                .filter(|&f| self.units[f].active && self.souls[f].summoner != NONE && g.has(self.souls[f].summoner))
                .collect(),
            Step::Summoner => g
                .iter()
                .map(|u| {
                    let x = &self.units[u];
                    if x.foe {
                        self.souls[u].summoner
                    } else if x.entity > 0 {
                        x.owner
                    } else {
                        NONE
                    }
                })
                .collect(),
            Step::Servants => g.iter().filter_map(|u| self.servant(u)).collect(),
            Step::WithServants => {
                let mut out = Group::EMPTY;
                for u in g.iter() {
                    out.push(u);
                    if u < self.n_chars {
                        out.push(self.servant(u).unwrap_or(NONE));
                    }
                }
                out
            }
            Step::NoServant => g.keep(|u| self.units[u].foe || self.units[u].entity == 0),
            Step::NoUnselectable => g.keep(|u| !self.souls[u].hidden && !self.souls[u].out && !self.souls[u].away),
            Step::WithUnselectable => g,
            Step::AliveOrLimbo => g.keep(|u| self.there(u)),
            Step::AliveOnly => g.keep(|u| self.there(u) && !self.souls[u].limbo),
            Step::Neighbours(side) => {
                let mut out = Group::EMPTY;
                for u in g.iter() {
                    let m = self.members(self.is_dark(u));
                    if let Some(p) = m.iter().position(|x| x == u) {
                        if *side <= 0 && p > 0 {
                            out.push(m.get(p - 1));
                        }
                        if *side >= 0 {
                            out.push(m.get(p + 1));
                        }
                    }
                }
                out
            }
            Step::Filter(t) => {
                let mut out = Group::EMPTY;
                for u in g.iter() {
                    if self.test(t, &with(c, u)) {
                        out.push(u);
                    }
                }
                out
            }
            Step::Index(v) => {
                let i = self.val(v, c);
                if i < 0.0 {
                    Group::EMPTY
                } else {
                    Group::one(g.get(i.round() as usize))
                }
            }
            Step::First => Group::one(g.get(0)),
            Step::Last => Group::one(g.get(g.len().wrapping_sub(1))),
            Step::Take(v) => {
                let n = self.val(v, c).max(0.0) as usize;
                g.iter().take(n).collect()
            }
            Step::SortLine(desc) => self.sorted(g, *desc, |s, u| s.place(u) as f64),
            Step::SortRank(desc) => self.sorted(g, *desc, |s, u| s.rank(u) as f64),
            Step::SortStat(p, desc) => self.sorted(g, *desc, |s, u| s.prop(u, *p)),
            Step::Shuffle => self.shuffled(g),
            Step::Aggro => Group::one(self.lure(g, c.caster)),
            Step::Actual => g.iter().map(|u| if self.units[u].foe { u } else { self.units[u].owner }).collect(),
            Step::SkillTargets => self.den().targets,
            Step::AttackTargets => self.den().attack,
            Step::Attacker => Group::one(c.ev.from),
        }
    }

    pub(super) fn sorted(&self, g: Group, desc: bool, by: impl Fn(&Self, usize) -> f64) -> Group {
        let mut l: Vec<(f64, usize)> = g.iter().map(|u| (by(self, u), u)).collect();
        l.sort_by(|a, b| if desc { b.0.total_cmp(&a.0) } else { a.0.total_cmp(&b.0) });
        l.into_iter().map(|x| x.1).collect()
    }

    pub(super) fn shuffled(&mut self, g: Group) -> Group {
        let mut l: Vec<usize> = g.iter().collect();
        for i in (1..l.len()).rev() {
            let j = (self.fate() * (i + 1) as f64) as usize;
            l.swap(i, j.min(i));
        }
        l.into_iter().collect()
    }

    /// Cible au hasard, selon l'attention qu'attire chacun ; une provocation l'emporte, puis un ordre d'attaque.
    pub(super) fn lure(&mut self, g: Group, by: usize) -> usize {
        if g.len() == 0 {
            return NONE;
        }
        let mut g = g;
        if by != NONE {
            let t = self.souls[by].marks.iter().find(|m| m.def.flags & flag::TAUNT != 0).map(|m| m.caster);
            if let Some(t) = t.filter(|&t| g.has(t)) {
                return t;
            }
            if let Some(t) = self.baited(by).filter(|&t| g.has(t)) {
                return t;
            }
            let orders: Vec<_> = self
                .souls
                .iter()
                .flat_map(|s| s.holds.iter())
                .filter_map(|h| if let Hold::Command(a, t, c) = &h.2 { Some((*a, *t, *c)) } else { None })
                .collect();
            for (who, on, c) in orders {
                if self.test(who, &with(&c, by)) {
                    let marked: Group = g.iter().filter(|&u| self.test(on, &with(&c, u))).collect();
                    if marked.len() > 0 {
                        g = marked;
                    }
                }
            }
        }
        let w: Vec<f64> = g
            .iter()
            .map(|i| {
                let base = self.taunt(i);
                base * (1.0 + self.stat(i, Stat::Aggro, &self.ctx(0, i))).max(0.05)
            })
            .collect();
        let mut x = self.fate() * w.iter().sum::<f64>();
        for (k, w) in w.iter().enumerate() {
            x -= w;
            if x < 0.0 {
                return g.get(k);
            }
        }
        g.get(g.len() - 1)
    }
}
