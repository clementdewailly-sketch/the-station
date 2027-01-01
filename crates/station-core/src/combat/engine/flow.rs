//! Déroulé du combat.

use super::*;

impl<'a> Sim<'a> {
    /// Techniques utilisées avant le combat, puis celles qui reviennent à chaque vague.
    pub(super) fn techniques(&mut self, again: bool) {
        let fighters = self.fighters;
        // Une seule dimension et une seule attaque d'ouverture : la plus utile,
        // et à égalité celle de l'attaquant principal.
        let chosen = |kind: TechKind| {
            (0..self.n_chars)
                .filter(|&i| fighters[i].kit.techs.iter().any(|t| t.kind == kind))
                .max_by_key(|&i| {
                    let rank = fighters[i].kit.techs.iter().filter(|t| t.kind == kind).map(|t| t.rank).max();
                    (rank, i == self.carry, std::cmp::Reverse(i))
                })
        };
        let (zone, hit) = (chosen(TechKind::Zone), chosen(TechKind::Hit));
        self.gratis = true;
        self.sync_auras();
        for i in 0..self.n_chars {
            for t in &fighters[i].kit.techs {
                let used = match t.kind {
                    TechKind::Free => true,
                    TechKind::Zone => zone == Some(i),
                    TechKind::Hit => hit == Some(i),
                };
                if !used || (again && !t.each) || !self.units[i].active || self.over {
                    continue;
                }
                if !again {
                    self.mark("technique", i, 0.0);
                }
                let c = Ctx { tgt: self.main_foe(i), src: i, u: i, ..self.ctx(self.first_inst(i), i) };
                self.action.debuffed = false;
                self.run_block(&t.body, &c);
                self.sync_auras();
                if std::mem::take(&mut self.action.debuffed) {
                    self.fire(Event::Tainted, i, c.tgt, 1.0, 1.0, 0.0, 0);
                }
                self.bury(i);
            }
        }
        self.gratis = false;
    }

    pub fn run(mut self) -> Outcome {
        let total: f64 = self.fight.total_hp() * self.hp_scale;
        self.out.total_hp = total;
        self.film("start", NONE, String::new(), 0);
        self.load_wave();
        // Mesuré sur un combat filmé : 20 points de Banger absolu dès l'entrée.
        if self.aha != NONE {
            for i in (0..self.n_chars).filter(|&i| self.fighters[i].path == ELATION) {
                self.add_banger(i, 20.0, 2);
            }
            self.crowd();
        }
        let full: Vec<f64> = (0..self.n_chars).map(|i| self.max_hp(i)).collect();
        self.fire(Event::Start, NONE, NONE, 0.0, 1.0, 0.0, 0);
        // Un bonus de PV max reçu à l'entrée garde la part de PV : « Restes corrompus » en retire la moitié.
        for i in 0..self.n_chars {
            self.units[i].hp *= self.max_hp(i) / full[i].max(1.0);
        }
        self.bury(0);
        self.techniques(false);
        self.ults();
        self.stack.clear();
        let limit = self.fight.limit;
        let mut guard = 0u32;
        while !self.over && !self.lost && self.lap.counted(self.time) < limit {
            // Un combat gagné finit au plus tôt à son avant-dernier instant de dégâts.
            if self.slot.before > self.stop {
                self.out.clear_time = f64::MAX;
                return self.out;
            }
            guard += 1;
            if guard > 20_000 {
                self.out.snags.push("combat sans fin".into());
                break;
            }
            if let Some((u, free)) = (!self.extras.is_empty()).then(|| self.extras.remove(0)) {
                if self.units[u].active {
                    self.act(u, true, free);
                }
                continue;
            }
            self.sense();
            self.seal();
            let mut next = NONE;
            let mut dt = f64::MAX;
            let mut paces = std::mem::take(&mut self.paces);
            paces.clear();
            for u in 0..self.units.len() {
                let unit = &self.units[u];
                if !unit.active || unit.paused {
                    paces.push(0.0);
                    continue;
                }
                let pace = self.speed(u);
                paces.push(pace);
                if self.souls[u].leader != NONE && unit.foe {
                    continue;
                }
                let t = unit.rem / pace;
                let ahead = next != NONE && t < dt + 1e-9 && unit.rem <= 0.0 && unit.rush > self.units[next].rush;
                if t < dt - 1e-9 || ahead {
                    dt = t;
                    next = u;
                }
            }
            self.paces = paces;
            if next == NONE {
                self.out.snags.push("plus personne ne joue".into());
                break;
            }
            let cycle_at = self.lap.from + self.lap.len;
            if self.time + dt >= cycle_at && self.lap.counted(cycle_at) < limit {
                let step = cycle_at - self.time;
                self.advance(step);
                self.time = cycle_at;
                self.lap = Lap { from: cycle_at, counted: self.lap.counted(cycle_at), len: 100.0, rate: 1.0 };
                self.film("cycle", NONE, String::new(), 0);
                self.fire(Event::Cycle, NONE, NONE, 1.0, 1.0, 0.0, 0);
                self.cut();
                self.bury(0);
                continue;
            }
            self.advance(dt);
            self.time += dt;
            self.clock();
            if self.lap.counted(self.time) >= limit {
                break;
            }
            self.units[next].rush = 0;
            if self.units[next].foe {
                self.foe_turn(next);
            } else if next > self.foe0 {
                self.guest_turn(next);
            } else if next == self.aha {
                self.units[next].rem = GAUGE;
                if self.punch > 0.0 {
                    self.aha_instant(None, 1.0);
                    self.bury(0);
                    self.ults();
                }
            } else {
                self.act(next, false, false);
            }
        }
        self.seal();
        if self.fight.fiction {
            self.out.score = self.points();
        }
        self.out.stages = self.stages();
        let mut o = self.out;
        o.snags.extend(self.den.take().into_iter().flat_map(|d| d.snags));
        o.cleared = self.over;
        o.time = self.lap.counted(self.time).min(limit);
        o.broken_share = if self.time > 0.0 { self.broken_time / self.time } else { 0.0 };
        let done = o.done();
        o.clear_time = if o.cleared { self.slot.smooth() } else { (if self.lost { limit } else { o.time }) / done.max(1e-4) };
        o
    }

    /// Une avance vient d'agir sur `u` : à 0, il passe devant tous ceux qui y sont déjà.
    pub(super) fn rushed(&mut self, u: usize) {
        if self.units[u].rem <= 0.0 {
            let last = self.units.iter().map(|x| x.rush).max().unwrap_or(0);
            self.units[u].rush = last + 1;
        }
    }

    /// Fait passer `dt` pour tout le monde, aux vitesses de `paces` : rien ne
    /// bouge entre le choix du prochain à jouer et cet instant.
    pub(super) fn advance(&mut self, dt: f64) {
        if self.foes().any(|f| self.units[f].broken && (self.units[f].boss || self.units[f].elite)) {
            self.broken_time += dt;
        }
        for u in 0..self.units.len() {
            if self.units[u].active && !self.units[u].paused {
                self.units[u].rem = (self.units[u].rem - self.paces[u] * dt).max(0.0);
            }
        }
    }
}
