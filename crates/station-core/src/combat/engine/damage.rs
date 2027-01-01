//! Dégâts, robustesse et faille.

use super::*;

/// Vulnérabilité la plus haute : le facteur entier s'arrête à 3,5 (`DamageTakenRatioMax`).
const VULN_MAX: f64 = 2.5;

impl<'a> Sim<'a> {
    /// Multiplicateurs communs : défense, résistance, vulnérabilité, robustesse.
    pub(super) fn common(&self, a: usize, f: usize, el: u8, c: &Ctx) -> f64 {
        self.factors(a, f, el, c).iter().product()
    }

    pub(super) fn factors(&self, a: usize, f: usize, el: u8, c: &Ctx) -> [f64; 5] {
        let foe = &self.units[f];
        let ign = self.stat(a, Stat::DefIgn, c) + self.stat(f, Stat::DefDown, c);
        let level = self.units[a].level;
        let soul = &self.souls[f];
        let def = foe.def / 10.0 * (1.0 - ign + soul.stats[Stat::DefP as usize]).max(0.0);
        let def = (level + 20.0) / (def + level + 20.0);
        let res = foe.res[el as usize] + soul.res[el as usize] - self.stat(f, Stat::ResDown, c) - self.stat(a, Stat::Pen, c);
        let res = 1.0 - res.clamp(-1.0, 0.9);
        let own = match foe.quirk {
            Quirk::Shell if foe.broken => 0.5,
            _ if foe.open => 0.5,
            _ => 0.0,
        };
        let vuln = 1.0 + (own + self.stat(f, Stat::Vuln, c)).clamp(-0.99, VULN_MAX);
        let shell = if foe.broken || foe.max_tough == 0.0 { 1.0 } else { 0.9 };
        let mult = 1.0 + self.stat(a, Stat::Mult, c);
        let truth = 1.0 + self.stat(a, Stat::True, c);
        let armor = if foe.quirk == Quirk::Shell && !foe.broken { 0.4 } else { 1.0 };
        let less = 1.0 - self.stat(f, Stat::Dr, c);
        [def, res, vuln, shell, mult * truth * armor * less.max(0.0) * soul.taken]
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn strike(&mut self, a: usize, f: usize, mult: f64, scale: Scale, el: u8, c: &Ctx, crit: Option<(f64, f64)>, punch: f64) {
        if mult <= 0.0 || !self.units[f].active {
            return;
        }
        let c = Ctx { tgt: f, u: a, src: a, tags: c.tags | tag::element(el), ..*c };
        let hit = self.den.as_ref().map_or(0, |d| d.hit_of(c.tags, scale));
        let tune = self.before_hit(a, f, el, hit);
        self.crits = None;
        self.parts = [1.0; 9];
        self.parts[1] = mult;
        let dmg = match scale {
            Scale::True => mult,
            Scale::Break | Scale::Super => {
                let be = self.stat(a, Stat::Be, &c);
                let base = BREAK_BASE * level_ratio(self.units[a].level);
                self.parts[0] = base;
                self.parts[2] = 1.0 + be;
                // Les effets laissés par une rupture ne prennent pas les bonus de dégâts de rupture.
                let more = if c.tags & tag::BREAK != 0 { 1.0 + self.stat(a, Stat::BrkDmg, &c) } else { 1.0 };
                mult * base * (1.0 + be) * more * self.common(a, f, el, &c)
            }
            _ => {
                let (cr, cd) =
                    crit.unwrap_or_else(|| (self.stat(a, Stat::Cr, &c).clamp(0.0, 1.0), self.stat(a, Stat::Cd, &c)));
                let cr = tune.crit.unwrap_or(cr);
                let crit = if c.tags & tag::DOT != 0 {
                    1.0
                } else if self.dice != 0 {
                    let hit = self.roll() < cr;
                    self.crits = Some(hit);
                    1.0 + if hit { cd } else { 0.0 }
                } else {
                    1.0 + cr * cd
                };
                self.parts[3] = crit;
                let raw = if scale == Scale::Ela {
                    if punch <= 0.0 {
                        return;
                    }
                    let ela = 1.0 + self.elation(a, &c).max(c.least);
                    let merry = 1.0 + self.stat(a, Stat::Merry, &c);
                    self.parts[0] = ELATION_BASE * level_ratio(self.units[a].level);
                    self.parts[2] = ela * merry * (1.0 + 5.0 * punch / (punch + 240.0));
                    ELATION_BASE * level_ratio(self.units[a].level) * mult * ela * merry
                        * (1.0 + 5.0 * punch / (punch + 240.0))
                } else {
                    let base = match scale {
                        Scale::Atk | Scale::Hp | Scale::Def => self.total(a, scale, &c),
                        _ => 1.0,
                    };
                    let dmg = 1.0 + self.stat(a, Stat::Dmg, &c) + self.units[a].st.elem[el as usize];
                    self.parts[0] = base;
                    // L'affaiblissement ne touche ni la rupture ni les comidégâts.
                    let weary = self.souls[a].dealt;
                    self.parts[2] = dmg * weary;
                    base * mult * dmg * weary
                };
                raw * crit * self.common(a, f, el, &c) * c.mult
            }
        };
        let dmg = self.tuned(dmg, &tune, a, f, el, scale, &c);
        if self.trace {
            if let Some(&i) = self.stack.last() {
                let mut parts = self.parts;
                if scale != Scale::True {
                    parts[4..].copy_from_slice(&self.factors(a, f, el, &c));
                    parts[8] *= c.mult;
                }
                let scale = match scale {
                    Scale::Atk => "atk",
                    Scale::Hp => "hp",
                    Scale::Def => "def",
                    Scale::Ela => "ela",
                    Scale::Break => "break",
                    Scale::Super => "super",
                    Scale::True => "true",
                    #[allow(unreachable_patterns)]
                    _ => "",
                };
                self.out.film[i].blows.push(Blow { from: a, to: f, dmg, el, crit: self.crits, scale, parts });
            }
        }
        self.wound(a, f, dmg, c.tags, scale);
        self.after_hit(a, f, el, hit, dmg);
    }

    /// Applique ce que les états de l'ennemi changent au coup en cours.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn tuned(&self, dmg: f64, t: &Tune, a: usize, f: usize, el: u8, scale: Scale, c: &Ctx) -> f64 {
        if let Some(x) = t.fixed {
            return x;
        }
        let mut dmg = dmg * t.scale;
        let (v, d) = (t.add[Stat::Vuln as usize], t.add[Stat::Dmg as usize]);
        if v != 0.0 && scale != Scale::True {
            let old = self.factors(a, f, el, c)[2];
            dmg *= (old + v).clamp(0.01, 1.0 + VULN_MAX) / old;
        }
        // Rupture et Allégresse ignorent les bonus de dégâts, comme dans `strike`.
        if d != 0.0 && !matches!(scale, Scale::Break | Scale::Super | Scale::Ela | Scale::True) {
            let old = 1.0 + self.stat(a, Stat::Dmg, c) + self.units[a].st.elem[el as usize];
            dmg *= (old + d).max(0.0) / old;
        }
        dmg
    }

    /// Retire les PV d'un ennemi et tient les comptes.
    pub(super) fn hurt_foe(&mut self, f: usize, dmg: f64) -> Option<f64> {
        if !(dmg.is_finite()) || dmg <= 0.0 {
            return None;
        }
        self.out.damage += dmg;
        let lost = self.drain_foe(f, dmg);
        let now = self.lap.counted(self.time);
        if now > self.slot.at {
            self.slot = Slot { before: self.slot.at, at: now, dealt: 0.0, useful: 0.0 };
        }
        self.slot.dealt += dmg;
        self.slot.useful += lost;
        Some(lost)
    }

    /// Dégâts infligés par un allié : retirés à l'ennemi et portés à son compte.
    pub(super) fn wound(&mut self, a: usize, f: usize, dmg: f64, tags: Mask, scale: Scale) {
        if let Some(d) = &mut self.den {
            d.striker = (a, d.hit_of(tags, scale));
        }
        let pool = self.pool(f);
        let alive = self.units[pool].hp > 0.0;
        let hit = self.hurt_foe(f, dmg);
        if alive && self.units[pool].hp <= 0.0 {
            self.units[pool].slain = Some((a, tags));
        }
        if let Some(d) = &mut self.den {
            d.striker = (NONE, 0);
        }
        let Some(lost) = hit else { return };
        // Un effet « x % des DGT totaux » ne compte jamais les DGT réels, ceux des autres compris.
        let truth = if scale == Scale::True { 1.0 } else { 1.0 + self.stat(a, Stat::True, &Ctx { tags, ..self.ctx(0, a) }) };
        if scale != Scale::True {
            self.pure += dmg / truth;
        }
        let owner = self.units[a].owner;
        if owner < self.n_chars {
            let t = &mut self.out.allies[owner];
            t.total += dmg;
            let k = if scale == Scale::True {
                9
            } else if tags & (tag::BREAK | tag::SUPER) != 0 {
                5
            } else if tags & tag::DOT != 0 {
                4
            } else if tags & tag::ELA != 0 {
                8
            } else if tags & tag::ADD != 0 {
                6
            } else if tags & tag::FUA != 0 {
                3
            } else if tags & tag::MEMO != 0 {
                7
            } else if tags & tag::ULT != 0 {
                2
            } else if tags & tag::SKILL != 0 {
                1
            } else {
                0
            };
            t.by_kind[k] += dmg;
        }
        if !self.handlers[Event::Harm as usize].is_empty() {
            self.fire(Event::Harm, a, f, lost / truth, (scale != Scale::True) as u8 as f64, dmg / truth, tags);
        }
    }

    /// Réduit la robustesse ; déclenche la faille ou la super faille.
    pub(super) fn reduce(&mut self, a: usize, f: usize, raw: f64, el: u8, c: &Ctx) {
        self.erode(a, f, raw, el, c, false);
    }

    pub(super) fn erode(&mut self, a: usize, f: usize, raw: f64, el: u8, c: &Ctx, fixed: bool) {
        if raw <= 0.0 || self.units[f].max_tough <= 0.0 || !self.units[f].active || self.units[f].guard {
            return;
        }
        if self.souls[f].guard & (1 << el) != 0 {
            return;
        }
        let hc = Ctx { tgt: f, u: a, src: a, tags: c.tags | tag::element(el), ..*c };
        let amount = if fixed { raw } else { raw * (1.0 + self.stat(a, Stat::Wbe, &hc)).min(3.0) };
        let any = self.stat(a, Stat::NoWeak, &hc);
        let factor = if self.is_weak(f, el) { 1.0 } else { any.min(1.0) };
        if self.units[f].broken {
            if !fixed {
                // Coup par coup : Rappa et l'attaque de suivi du Dahlia seulement.
                let sb = self.stat(a, Stat::SbHit, &hc);
                if sb > 0.0 {
                    let sc = Ctx { tags: tag::BREAK | tag::SUPER, ..*c };
                    self.strike(a, f, sb * amount / 30.0, Scale::Super, el, &sc, None, 0.0);
                }
                self.spend(a, f, amount, el, c);
            }
            if self.units[f].exo > 0.0 && factor > 0.0 {
                self.units[f].exo -= amount * factor;
                if self.units[f].exo <= 0.0 {
                    self.units[f].exo = 0.0;
                    self.shatter(a, f, el, true, c);
                }
            }
        } else if factor > 0.0 {
            if !fixed && self.stat(a, Stat::SbAny, &hc) > 0.0 {
                self.spend(a, f, amount * factor, el, c);
            }
            self.units[f].tough -= amount * factor;
            if self.units[f].tough <= 0.0 {
                let bars = self.souls[f].bars;
                if !self.withstand(f, a) {
                    self.shatter(a, f, el, true, c);
                } else if self.souls[f].bars < bars {
                    // Une barre parmi plusieurs : les dégâts de rupture seuls, sans retard ni malus.
                    self.shatter(a, f, el, false, c);
                }
            }
        }
    }

    /// Robustesse retirée, à rendre en rupture extrême : une fois par attaque et par cible, à la fin.
    fn spend(&mut self, a: usize, f: usize, amount: f64, el: u8, c: &Ctx) {
        match self.action.spent.iter_mut().find(|s| (s.0, s.1, s.2) == (a, f, el)) {
            Some(s) => s.3 += amount,
            None => self.action.spent.push((a, f, el, amount, c.tags)),
        }
        if self.depth == 0 {
            self.super_break(c);
        }
    }

    /// Rupture extrême de l'attaque qui se termine.
    pub(super) fn super_break(&mut self, c: &Ctx) {
        for (a, f, el, amount, tags) in std::mem::take(&mut self.action.spent) {
            if !self.units[f].active || self.units[f].hp <= 0.0 {
                continue;
            }
            let sb = self.stat(a, Stat::SBreak, &Ctx { tgt: f, u: a, src: a, tags: tags | tag::element(el), ..*c });
            if sb > 0.0 {
                let sc = Ctx { tags: tag::BREAK | tag::SUPER, ..*c };
                self.strike(a, f, sb * amount / 30.0, Scale::Super, el, &sc, None, 0.0);
            }
        }
    }

    /// Dégâts de rupture seuls. `k` vaut 1 pour une vraie rupture : seul un kit qui inflige
    /// lui-même des dégâts de rupture y met son propre multiplicateur, et parfois une limite
    /// à la robustesse max prise en compte.
    pub(super) fn burst(&mut self, a: usize, f: usize, el: u8, k: f64, most: f64, c: &Ctx) {
        const RATIO: [f64; 7] = [2.0, 2.0, 1.0, 1.0, 1.5, 0.5, 0.5];
        let size = 0.5 + self.units[f].max_tough.min(most) / 120.0;
        let bc = Ctx { tags: tag::BREAK, ..*c };
        self.strike(a, f, k * RATIO[el as usize] * size, Scale::Break, el, &bc, None, 0.0);
    }

    /// Faille : dégâts, retard et effet de l'élément.
    pub(super) fn shatter(&mut self, a: usize, f: usize, el: u8, real: bool, c: &Ctx) {
        let size = 0.5 + self.units[f].max_tough / 120.0;
        let bc = Ctx { tags: tag::BREAK, ..*c };
        self.burst(a, f, el, 1.0, f64::INFINITY, c);
        if !real {
            return;
        }
        let first = !self.units[f].broken;
        self.units[f].broken = true;
        self.units[f].tough = 0.0;
        self.out.breaks += 1;
        self.mark("faille", f, 0.0);
        self.out.first_break.get_or_insert(self.time);
        let be = self.stat(a, Stat::Be, &bc);
        let boss = self.units[f].boss || self.units[f].elite;
        let mut delay = 0.25;
        // L'effet de l'élément a 150 % de chances de base ; le retard de 25 %, lui, est sûr.
        let id = self.names.find(RUPTURES[el as usize]);
        let chance = 1.5 * self.shrug(f, el);
        let p = self.land(chance, a, f);
        if let Some(id) = id.filter(|_| p > 0.0) {
            // Saignement : une part des PV max, plafonnée.
            let part = if boss { 0.07 } else { 0.16 } * self.top(f) / (BREAK_BASE * level_ratio(self.units[a].level));
            let (mult, dur, stacks) = match el {
                0 => (part.min(2.0 * size), 2, 1.0),
                1 | 2 => (1.0, if el == 1 { 2 } else { 1 }, 1.0),
                3 => (2.0, 2, 1.0),
                4 => (1.0, 2, if boss { 3.0 } else { 1.0 }),
                // Un cumul de plus à chaque attaque reçue, voir `engage`.
                _ => (0.6 * size, 1, 1.0),
            };
            if el < 6 {
                let u = &mut self.units[f];
                u.dots.retain(|d| d.id != id);
                u.dots.push(Dot { id, src: a, el, mult: mult * p, scale: Scale::Break, dur, stacks });
            } else {
                self.apply(f, id, a, 1, Tick::Holder, 1.0, 1.0, false, true, vec![(Stat::SpdP, 0, -0.1 * p)]);
            }
            self.action.debuffed = true;
            self.fire(Event::Afflict, a, f, 1.0, 1.0, 0.0, 0);
            delay += match el {
                5 => 0.2 * (1.0 + be) * p,
                6 => 0.3 * (1.0 + be) * p,
                _ => 0.0,
            };
        }
        if self.units[f].quirk == Quirk::Shell {
            delay += 0.75;
            self.units[f].gauge = 0.0;
            self.units[f].step = 1;
        }
        self.units[f].rem += delay * GAUGE;
        if first {
            let exo = self.stat(f, Stat::Exo, &self.ctx(0, f));
            self.units[f].exo = exo * self.units[f].max_tough;
        }
        self.fire(Event::Break, a, f, 1.0, 1.0, 0.0, c.tags);
        if first {
            self.broke(f, a);
        }
        if self.units[f].quirk == Quirk::Sam && self.units[f].lit {
            self.douse(f, a, el, c);
        }
    }

    /// Ce qu'un ennemi laisse passer d'un effet de rupture, selon ses résistances propres.
    pub(super) fn shrug(&self, f: usize, el: u8) -> f64 {
        const FLAGS: [&[&str]; 7] = [
            &["STAT_DOT_Bleed"],
            &["STAT_DOT_Burn"],
            &["STAT_CTRL", "STAT_CTRL_Frozen"],
            &["STAT_DOT_Electric"],
            &["STAT_DOT_Poison"],
            &["STAT_CTRL", "STAT_Entangle"],
            &["STAT_CTRL", "STAT_Confine"],
        ];
        let (Some(d), Some(b)) = (&self.den, self.souls[f].beast) else { return 1.0 };
        let mask = FLAGS[el as usize].iter().fold(0, |a, n| a | d.book.flag(n));
        b.resist.iter().filter(|(r, _)| r & mask != 0).map(|(_, x)| (1.0 - x).max(0.0)).product()
    }

    pub(super) fn tick_dot(&mut self, f: usize, d: &Dot, frac: f64) {
        // Le gel et l'enchevêtrement laissés par une rupture donnent des DGT supplémentaires.
        let tags = if d.lasting() { tag::DOT } else { tag::ADD };
        let c = Ctx { tags, ..self.ctx(0, d.src) };
        if d.scale == Scale::Break {
            self.strike(d.src, f, d.mult * d.stacks * frac, Scale::Break, d.el, &c, None, 0.0);
        } else {
            self.strike(d.src, f, d.mult * d.stacks * frac, d.scale, d.el, &c, None, 0.0);
        }
    }

    /// Une attaque touche cet ennemi.
    pub(super) fn engage(&mut self, a: usize, f: usize) {
        let bit = 1 << (f - self.foe0);
        let first = !std::mem::replace(&mut self.action.is_attack, true);
        if self.action.hit_mask & bit == 0 {
            self.action.hit_mask |= bit;
            if !self.units[a].foe {
                self.fire(Event::Touch, a, f, first as u8 as f64, 1.0, 1.0, 0);
            }
            self.before_attack(a, f, first);
            if let Some(d) = self.units[f].dots.iter_mut().find(|d| d.scale == Scale::Break && d.el == 5) {
                d.stacks = (d.stacks + 1.0).min(5.0);
            }
        }
    }

    /// Fin de la Combustion secondaire : points rendus, faille immédiate et
    /// dégâts subis augmentés jusqu'à la fin de la faille.
    pub(super) fn douse(&mut self, f: usize, a: usize, el: u8, c: &Ctx) {
        self.units[f].lit = false;
        self.units[f].gauge = 0.0;
        self.units[f].step = 1;
        self.units[f].open = true;
        self.mark("eteint", f, 0.0);
        self.change_sp(self.sp_max - self.sp, 0);
        if !self.units[f].broken {
            self.shatter(a, f, el, true, c);
        }
    }
}
