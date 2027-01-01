//! Coups, PV et ressources.

use super::*;

impl<'a> Sim<'a> {
    /// Un coup d'un ennemi.
    pub(super) fn bite(&mut self, u: usize, h: &'a Hit, c: &Cx<'a>) {
        if u == NONE || !self.units[u].active || self.units[u].timer {
            return;
        }
        let a = c.caster;
        let base = match h.base {
            Base::Attack => self.prop(a, Prop::Attack),
            Base::SelfHp => self.prop(a, Prop::MaxHp),
            Base::TargetHp => self.top(u),
        };
        let power = base * self.val(&h.ratio, c) + self.val(&h.flat, c);
        let den = self.den();
        den.tune = Tune::NONE;
        let truth = h.kind == den.known.truth;
        let dot = h.kind == den.known.dot;
        let ev = Ev { el: h.el, kind: h.kind, from: a, to: u, ..Ev::of(a) };
        let out = Ev { param: u, list: Group::one(u), ..ev };
        self.emit(On::BeforeHitAll, a, out);
        self.emit(On::BeforeBeingHitAll, u, ev);
        self.emit(On::BeforeBeingHit, u, ev);
        let t = std::mem::replace(&mut self.den().tune, Tune::NONE);
        let split = self.val(&h.split, c);
        let mut dmg = power * split * t.scale;
        if !truth && !h.bare {
            let ca = self.ctx(0, a);
            let cu = Ctx { tgt: if self.is_abstract(a) { NONE } else { a }, ..self.ctx(0, u) };
            if !self.is_abstract(a) {
                dmg *= (1.0 - self.stat(a, Stat::DmgDown, &ca)).max(0.05) * self.souls[a].dealt;
                dmg *= 1.0 + self.stat(a, Stat::Dmg, &ca) + t.add[Stat::Dmg as usize];
            }
            let level = if self.is_abstract(a) { 80.0 } else { self.units[a].level };
            let def = if self.units[u].foe {
                1000.0
            } else {
                (self.total(u, Scale::Def, &cu) + t.add[Stat::Def as usize]).max(0.0)
            };
            dmg *= 1.0 - def / (def + 200.0 + 10.0 * level);
            dmg *= 1.0 + self.stat(u, Stat::Vuln, &cu) + t.add[Stat::Vuln as usize];
            dmg *= (1.0 - self.stat(u, Stat::Dr, &cu)).max(0.0) * self.souls[u].taken;
            dmg *= 1.0 - self.souls[u].res[h.el as usize];
            // Un ennemi ne fait de critique que si un de ses effets lui en donne la chance.
            let cr = if dot || self.is_abstract(a) { 0.0 } else { self.stat(a, Stat::Cr, &ca) + t.add[Stat::Cr as usize] };
            if cr > 0.0 {
                let cd = 0.2 + self.stat(a, Stat::Cd, &ca) + t.add[Stat::Cd as usize];
                dmg *= 1.0 + cd * if self.dice == 0 { cr.min(1.0) } else if self.fate() < cr { 1.0 } else { 0.0 };
            }
        }
        let dmg = t.fixed.unwrap_or(dmg).max(0.0);
        if self.units[u].foe {
            self.drain_foe(u, dmg);
        } else {
            let den = self.den();
            if !dot && !den.attack.has(u) {
                den.attack.push(u);
                self.emit(On::BeforeBeingAttacked, u, ev);
            }
            match self.den().volley.iter_mut().find(|v| v.0 == u) {
                Some(v) => v.1 += dmg,
                None => self.den().volley.push((u, dmg)),
            }
            self.mark("touche", u, dmg);
            self.hurt(u, dmg, 1.0);
            let e = self.den().energy * self.val(&h.energy, c);
            if e > 0.0 && !dot {
                self.give_energy(u, e, false);
            }
        }
        let ev = Ev { dmg, ..ev };
        let out = Ev { dmg, ..out };
        self.emit(On::AfterHit, a, out);
        self.emit(On::AfterBeingHit, u, ev);
        self.emit(On::AfterBeingHitAll, u, ev);
        self.tell(On::ListenAfterBeingHitAll, Ev { param: u, second: a, ..ev });
    }

    /// Fin d'une attaque : les kits des alliés réagissent une fois par allié touché.
    pub(super) fn land_volley(&mut self, f: usize) {
        let l = std::mem::take(&mut self.den().volley);
        if l.is_empty() {
            return;
        }
        let n = l.len() as f64;
        for (u, dmg) in l {
            if !self.units[u].active {
                continue;
            }
            self.emit(On::AfterBeingAttacked, u, Ev::of(f));
            self.emit(On::AfterBeingAttackedEnd, u, Ev::of(f));
            self.fire(Event::Struck, u, f, dmg, 1.0, 0.0, 0);
            self.fire(Event::AllyStruck, u, f, dmg, 1.0, 0.0, 0);
        }
        self.fire(Event::FoeAttack, f, f, 1.0, 1.0, n, 0);
    }

    /// Un allié tombe pour de bon.
    pub(in crate::combat::engine) fn fall(&mut self, u: usize) {
        self.mark("terre", u, 0.0);
        self.units[u].hp = 0.0;
        self.units[u].active = false;
        self.units[u].effects.clear();
        self.units[u].shield.clear();
        if self.den.is_some() {
            self.tell(On::ListenCharacterDie, Ev { second: self.current, ..Ev::of(u) });
            self.drop_marks(u, |_| true);
        }
        if u < self.n_chars {
            self.out.allies[u].lowest_hp = 0.0;
            let (by, label) = self.blame.map_or((0, String::new()), |(f, a)| (self.units[f].foe_id, self.label(f, a)));
            self.out.falls.push(Fall { ally: u, at: self.time, by, label });
            self.lost = (0..self.n_chars).all(|i| !self.units[i].active);
        }
    }

    /// Un allié n'a plus de PV : un état peut encore le sauver.
    pub(in crate::combat::engine) fn spare(&mut self, u: usize) -> bool {
        if self.den.is_none() {
            return false;
        }
        self.units[u].hp = 0.0;
        self.souls[u].limbo = true;
        let ev = Ev::of(self.current);
        self.emit(On::BeingLimbo, u, ev);
        self.emit(On::LimboWaitHeal, u, ev);
        self.souls[u].limbo = false;
        self.units[u].hp > 0.0
    }

    /// Unité dont les PV baissent quand celle-ci est touchée.
    pub(in crate::combat::engine) fn pool(&self, f: usize) -> usize {
        match self.souls[f].main {
            m if m != NONE && self.units[m].active => m,
            _ => f,
        }
    }

    /// Retire des PV à un ennemi en respectant ses seuils. Renvoie la perte réelle.
    pub(in crate::combat::engine) fn drain_foe(&mut self, f: usize, dmg: f64) -> f64 {
        let f = self.pool(f);
        let old = self.units[f].hp;
        let mut left = dmg;
        for m in self.souls[f].marks.iter_mut().filter(|m| m.shield > 0.0) {
            let n = left.min(m.shield);
            m.shield -= n;
            left -= n;
        }
        let mut hp = old - left;
        let (by, kind) = self.den.as_ref().map_or((NONE, 0), |d| d.striker);
        let ev = Ev { param: if by == NONE { f } else { by }, from: by, kind, ..Ev::of(f) };
        if hp <= 0.0 && old > 0.0 {
            // Peut encore poser ou retirer un seuil.
            self.emit(On::BeforeMortallyWonded, f, Ev { value: left, ..ev });
        }
        let s = &self.souls[f];
        let mut locked = false;
        if let Some(x) = s.lock {
            let low = (x * self.top(f)).max(if x > 0.0 { 1.0 } else { 0.0 });
            if hp <= low {
                hp = low.min(old);
                locked = true;
            }
        }
        if self.souls[f].flags & flag::ENDURE != 0 {
            hp = hp.max(1.0f64.min(old));
        }
        self.units[f].hp = hp;
        let lost = (old.max(0.0) - hp.max(0.0)).max(0.0);
        if self.souls[f].counted && (self.units[f].elite || !self.fight.waves[self.wave].horde) {
            self.out.useful += lost;
        }
        if self.den.is_some() && lost > 0.0 {
            let value = -lost;
            self.emit(On::HPChange, f, Ev { value, ..ev });
            self.tell(On::ListenHPChange, Ev { value, ..Ev::of(f) });
        }
        if locked {
            self.emit(On::LockHPThresholdReached, f, Ev::of(f));
        }
        lost
    }

    /// Avant un coup d'un allié : réglages demandés par les états.
    pub(in crate::combat::engine) fn before_hit(&mut self, a: usize, f: usize, el: u8, kind: Sym) -> Tune {
        if self.den.is_none() {
            return Tune::NONE;
        }
        const ASK: u128 = 1 << On::BeforeBeingHitAll as u32 | 1 << On::BeforeBeingHit as u32;
        let flags = self.souls[f].flags;
        let dot = kind == self.den().known.dot;
        let mut t = Tune::NONE;
        if self.souls[f].hears & ASK != 0 || self.souls[a].hears & On::BeforeHitAll.bit() != 0 {
            self.den().tune = Tune::NONE;
            let ev = Ev { el, kind, from: a, to: f, ..Ev::of(a) };
            self.emit(On::BeforeHitAll, a, Ev { param: f, list: Group::one(f), ..ev });
            self.emit(On::BeforeBeingHitAll, f, ev);
            self.emit(On::BeforeBeingHit, f, ev);
            t = std::mem::replace(&mut self.den().tune, Tune::NONE);
        }
        if flags & flag::BLOCK != 0 || (flags & flag::BLOCK_HIT != 0 && !dot) {
            t.fixed = Some(0.0);
        }
        t
    }

    pub(in crate::combat::engine) fn after_hit(&mut self, a: usize, f: usize, el: u8, kind: Sym, dmg: f64) {
        if self.den.is_none() {
            return;
        }
        let ev = Ev { el, kind, from: a, to: f, dmg, ..Ev::of(a) };
        self.emit(On::AfterHit, a, Ev { param: f, list: Group::one(f), ..ev });
        self.emit(On::AfterHitAll, a, Ev { param: f, list: Group::one(f), ..ev });
        self.emit(On::AfterBeingHit, f, ev);
        self.emit(On::AfterBeingHitAll, f, ev);
        self.tell(On::ListenAfterBeingHitAll, Ev { param: f, second: a, ..ev });
    }

    /// Premier coup d'une attaque sur cet ennemi.
    pub(in crate::combat::engine) fn before_attack(&mut self, a: usize, f: usize, first: bool) {
        if self.den.is_none() {
            return;
        }
        if first {
            self.den().attack = Group::EMPTY;
            self.emit(On::BeforeAttack, a, Ev::of(f));
            self.tell(On::ListenBeforeAttack, Ev { list: Group::one(f), second: f, ..Ev::of(a) });
        }
        self.den().attack.push(f);
        self.emit(On::BeforeBeingAttacked, f, Ev::of(a));
    }

    pub(in crate::combat::engine) fn after_attack(&mut self, a: usize, hits: Group) {
        if self.den.is_none() {
            return;
        }
        for f in hits.iter() {
            if self.units[f].active {
                self.emit(On::AfterBeingAttacked, f, Ev::of(a));
            }
        }
        for f in hits.iter() {
            if self.units[f].active {
                self.emit(On::AfterBeingAttackedEnd, f, Ev::of(a));
            }
        }
        let ev = Ev { list: hits, second: hits.get(0), ..Ev::of(a) };
        self.emit(On::AfterAttack, a, Ev { list: hits, param: hits.get(0), ..ev });
        self.emit(On::AfterAttackEnd, a, Ev { list: hits, param: hits.get(0), ..ev });
        self.tell(On::ListenAfterAttack, ev);
        self.tell(On::ListenAfterAttackEnd, ev);
    }

    /// Un allié soigne : renvoie le soin permis par les états.
    pub(in crate::combat::engine) fn before_heal(&mut self, by: usize, u: usize) -> f64 {
        if self.den.is_none() || self.souls[u].hears & On::BeforeBeingHeal.bit() == 0 {
            return 1.0;
        }
        self.den().tune = Tune::NONE;
        self.emit(On::BeforeBeingHeal, u, Ev::of(by));
        (1.0 + std::mem::replace(&mut self.den().tune, Tune::NONE).heal).max(0.0)
    }

    /// Un allié vient de perdre des PV.
    pub(in crate::combat::engine) fn bled(&mut self, u: usize, lost: f64) {
        if self.den.is_some() && lost > 0.0 {
            let ev = Ev { value: -lost, ..Ev::of(u) };
            self.emit(On::HPChange, u, ev);
            self.tell(On::ListenHPChange, ev);
        }
    }

    pub(in crate::combat::engine) fn healed(&mut self, u: usize, got: f64) {
        if got > 0.0 && self.den.is_some() {
            let ev = Ev { value: got, ..Ev::of(u) };
            self.emit(On::HPChange, u, ev);
            self.tell(On::ListenHPChange, ev);
        }
    }

    /// Dégâts, PV, énergie et ressources de l'équipe.
    pub(super) fn op_life(&mut self, op: &'a Op, c: &Cx<'a>) {
        let key = op as *const Op as usize;
        match op {
            Op::Damage { who, hit } => {
                let g = self.aim(who, c);
                for u in g.iter() {
                    self.bite(u, hit, c);
                }
            }
            Op::LoseHp { who, ratio, floor, blocked } => {
                let r = self.val(ratio, c);
                let floor = floor.as_ref().map(|f| self.val(f, c));
                for u in self.aim(who, c).iter() {
                    if !self.there(u) || self.is_abstract(u) {
                        continue;
                    }
                    let n = r * self.top(u);
                    self.emit(On::BeforeBeingLoseHP, u, Ev::of(c.caster));
                    if self.units[u].foe {
                        let low = floor.map_or(0.0, |f| if f < 1.0 { f * self.top(u) } else { f });
                        let n = n.min(self.units[u].hp - low).max(0.0);
                        self.drain_foe(u, n);
                    } else {
                        // Jamais plus que ses PV max, même quand le tir en annonce 200 %.
                        let n = n.min(self.top(u));
                        let n = if *blocked { self.parry(u, n) } else { n };
                        let n = n.min(self.units[u].hp - 1.0).max(0.0);
                        self.units[u].hp -= n;
                        self.mark("touche", u, n);
                        self.fire(Event::HpLoss, u, NONE, n, 1.0, 0.0, 0);
                    }
                }
            }
            Op::LoseFlat { who, by, value } => {
                let by = self.aim(by, c).get(0);
                let n = self.val(value, c);
                for u in self.aim(who, c).iter() {
                    if n <= 0.0 || !self.units[u].foe || !self.there(u) {
                        continue;
                    }
                    let old = std::mem::replace(&mut self.den().striker, (by, 0));
                    self.drain_foe(u, n);
                    self.den().striker = old;
                }
            }
            Op::LockUnit { who, key, floor } => {
                let x = floor.as_ref().map(|v| self.val(v, c));
                for u in self.aim(who, c).iter() {
                    let l = &mut self.souls[u].locks;
                    l.retain(|k| k.0 != *key);
                    // Un seuil nul garde tout de même l'unité debout.
                    l.extend(x.map(|x| (*key, x.max(1e-12))));
                    self.refresh(u);
                }
            }
            Op::Heal { who, ratio, flat, by_healer } => {
                let (r, x) = (self.val(ratio, c), self.val(flat, c));
                for u in self.aim(who, c).iter() {
                    if !self.there(u) || self.is_abstract(u) {
                        continue;
                    }
                    let base = if *by_healer { self.top(c.caster) } else { self.top(u) };
                    let n = r * base + x;
                    if self.units[u].foe {
                        let max = self.top(u) * (1.0 - self.souls[u].dirty);
                        let got = n.min(max - self.units[u].hp).max(0.0);
                        self.units[u].hp += got;
                        if self.souls[u].counted {
                            self.out.useful -= got;
                        }
                        self.mark("soin", u, got);
                    } else {
                        self.heal(u, u, n);
                    }
                }
            }
            Op::SetHp { who, ratio, value } => {
                let (r, x) = (ratio.as_ref().map(|v| self.val(v, c)), value.as_ref().map(|v| self.val(v, c)));
                for u in self.aim(who, c).iter() {
                    if self.is_abstract(u) {
                        continue;
                    }
                    let n = r.map(|r| r * self.top(u)).or(x).unwrap_or(1.0).max(0.0);
                    self.units[u].hp = n.min(self.top(u));
                    if n > 0.0 {
                        self.souls[u].limbo = false;
                    }
                }
            }
            Op::BelowZero => self.hold(c.owner, c.uid, key, Hold::BelowZero),
            Op::LockHp { floor } => {
                let x = self.val(floor, c);
                self.hold(c.owner, c.uid, key, Hold::Lock(x));
            }
            Op::ShareHp { main, subs, tied } => {
                let m = self.aim(main, c).get(0);
                for u in self.aim(subs, c).iter() {
                    if u != m && m != NONE {
                        self.souls[u].main = m;
                        self.souls[u].tied = *tied;
                        self.souls[u].counted = false;
                    }
                }
            }
            Op::UnshareHp(main) => {
                let m = self.aim(main, c).get(0);
                for s in &mut self.souls {
                    if s.main == m {
                        s.main = NONE;
                    }
                }
            }
            Op::Energy { who, value, share, set } => {
                let x = self.val(value, c);
                for u in self.aim(who, c).iter() {
                    if self.is_guest(u) {
                        let cap = self.souls[u].beast.map_or(0.0, |b| b.base[2]);
                        let n = if *share { x * cap } else { x };
                        let e = &mut self.units[u].energy;
                        *e = if *set { n } else { *e + n }.clamp(0.0, cap);
                    } else if u < self.n_chars && self.units[u].active {
                        // Une jauge propre au personnage n'est pas de l'énergie.
                        if self.caps[u].2 {
                            continue;
                        }
                        let n = if *share { x * self.caps[u].0 } else { x };
                        if *set {
                            self.units[u].energy = n;
                        } else {
                            self.give_energy(u, n, true);
                        }
                    }
                }
            }
            Op::Sp(v) => {
                let x = self.val(v, c);
                self.change_sp(x, c.caster);
            }
            Op::SpMax(v) => self.sp_max = (self.sp_max + self.val(v, c)).max(1.0),
            Op::Punch(v) => {
                let x = self.val(v, c);
                self.add_punch(x, 0);
            }
            Op::Shield { who, value, add } => {
                let x = self.val(value, c);
                for u in self.aim(who, c).iter() {
                    let uid = if c.uid != 0 && c.owner == u { c.uid } else { 0 };
                    if let Some(m) = self.souls[u].marks.iter_mut().find(|m| m.uid == uid || (uid == 0 && m.shield > 0.0)) {
                        m.shield = if *add { m.shield + x } else { x }.max(0.0);
                    }
                }
            }
            Op::ScaleHit(l) => {
                for (p, v) in l.iter() {
                    let x = self.val(v, c);
                    let t = &mut self.den().tune;
                    match p {
                        Prop::Stat(s) => t.add[*s as usize] += x,
                        Prop::Fatigue | Prop::Reduce => t.scale *= (1.0 - x).max(0.0),
                        Prop::CritIs => t.crit = Some(x),
                        _ => {}
                    }
                }
            }
            Op::FinalHit(v) => {
                let x = self.val(v, c);
                self.den().tune.fixed = Some(x);
            }
            Op::ScaleHeal(v) => {
                let x = self.val(v, c);
                self.den().tune.heal += x;
            }
            _ => unreachable!("instruction d'un autre groupe"),
        }
    }
}
