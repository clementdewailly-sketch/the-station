//! Morts et vagues.

use super::*;

impl<'a> Sim<'a> {
    /// Taux de sanction : au troisième niveau, le Gardien accélère et agit aussitôt.
    pub(super) fn sanction(&mut self, f: usize) {
        let u = &mut self.units[f];
        u.gauge += 1.0;
        if u.gauge >= 3.0 {
            u.lit = true;
            u.left = 2;
            u.gauge = 0.0;
            u.rem = 0.0;
            self.mark("sanction", f, 0.0);
        }
    }

    /// Retire les ennemis vaincus, passe à la phase ou à la vague suivante.
    pub(super) fn bury(&mut self, by: usize) {
        if self.scripted() {
            for f in self.foe0..self.foe0 + FIELD {
                self.claim(f);
            }
            self.reap(by);
            self.refill();
            return;
        }
        // Deux passes : la chute d'un ennemi peut en emporter un autre.
        for f in (self.foe0..self.foe0 + FIELD).chain(self.foe0..self.foe0 + FIELD) {
            if !self.units[f].active {
                continue;
            }
            self.claim(f);
            if self.units[f].hp > 0.0 {
                continue;
            }
            if self.units[f].phases > 1 {
                let u = &mut self.units[f];
                u.phases -= 1;
                u.hp = u.st.base_hp;
                u.tough = u.max_tough;
                u.broken = false;
                u.rem = GAUGE;
                self.souls[f].phase += 1;
                self.fire(Event::Phase, NONE, f, self.souls[f].phase as f64, 1.0, 0.0, 0);
                self.claim(f);
                continue;
            }
            self.units[f].active = false;
            if self.trace {
                if let Some(l) = self.out.film.last_mut() {
                    l.marks.push(("vaincu", f, 0.0));
                }
            }
            self.gone(f, by);
        }
        self.refill();
    }

    /// Dette d'allégresse : une part des PV max est réclamée, et les PV actuels qui s'y
    /// trouvent sont perdus. Elle grandit avec les PV perdus : elle ne prend donc rien
    /// dans la phase en cours, seulement au début de la suivante. À partir de 20 %
    /// (eidolon 6), elle vaut dès le départ.
    pub(super) fn claim(&mut self, f: usize) {
        if !self.units[f].active || self.units[f].hp <= 0.0 {
            return;
        }
        let debt = self.stat(f, Stat::Debt, &self.ctx(0, f));
        if debt <= 0.0 {
            return;
        }
        if self.souls[f].phase <= 1 && debt < 0.2 {
            return;
        }
        let extra = self.units[f].hp - (1.0 - debt) * self.top(f);
        if extra > 1e-6 {
            self.drain_foe(f, extra);
        }
    }

    /// Un ennemi vient de tomber.
    pub(super) fn gone(&mut self, f: usize, by: usize) {
        // Le coup fatal dit qui l'a vaincu, et comment : une attaque de suivi au milieu d'une autre action…
        let (by, tags) = self.units[f].slain.take().unwrap_or((by, 0));
        self.out.kills += 1;
        self.wave_left = self.wave_left.saturating_sub(1);
        let owner = self.units.get(by).map_or(NONE, |u| u.owner);
        self.give_energy(owner, if self.fight.fiction { 5.0 } else { 10.0 }, false);
        // `w` : 0 pour un ennemi emporté par la chute de l'élite, qui ne remplit pas la Ferveur.
        self.fire(Event::Kill, by, f, 1.0, if self.swept { 0.0 } else { 1.0 }, 0.0, tags);
        self.units[f].effects.clear();
        self.units[f].dots.clear();
        if self.souls[f].summoner != NONE {
            return;
        }
        // Fiction pure : vaincre un petit ennemi entame l'élite de la vague, et
        // vaincre l'élite emporte les autres.
        let Wave { chip, horde, .. } = self.fight.waves[self.wave];
        if self.units[f].elite && horde {
            self.queue.clear();
            self.swept = true;
            for g in self.foe0..self.foe0 + FIELD {
                if self.units[g].active && g != f {
                    if self.scripted() {
                        self.perish(g, NONE, true);
                    } else {
                        self.units[g].active = false;
                    }
                }
            }
            self.swept = false;
        } else if chip > 0.0 && !self.units[f].elite {
            for g in self.foe0..self.foe0 + FIELD {
                if self.units[g].active && self.units[g].elite {
                    self.drain_foe(g, chip * self.units[g].st.base_hp + 0.001);
                }
            }
        }
    }

    /// Score d'une Fiction pure, sur 40 000 : 400 par ennemi vaincu à la première vague (vingt
    /// au plus), puis 40 par 0,25 % de PV retirés à l'élite des deux suivantes.
    pub(super) fn points(&self) -> f64 {
        let mut n = 0.0;
        for (i, w) in self.fight.waves.iter().enumerate().take(self.wave + 1) {
            let done = if i < self.wave || self.over {
                1.0
            } else if i == 0 {
                let left = self.wave_left.saturating_sub(w.foes.len().saturating_sub(20));
                1.0 - left as f64 / 20.0
            } else {
                let elite = (self.foe0..self.foe0 + FIELD).find(|&f| self.units[f].active && self.units[f].elite);
                elite.map_or(0.0, |f| 1.0 - (self.units[f].hp / self.top(f)).clamp(0.0, 1.0))
            };
            n += if i == 0 { 8_000.0 * done } else { 40.0 * (400.0 * done).floor() };
        }
        n
    }

    /// Part des phases du boss vidées ; la phase en cours compte au prorata de ses PV.
    pub(super) fn stages(&self) -> f64 {
        if self.over {
            return 1.0;
        }
        let boss = (self.foe0..self.foe0 + FIELD).find(|&f| self.units[f].active && self.units[f].boss);
        boss.map_or(0.0, |f| {
            let all = self.fight.waves[self.wave].foes.iter().filter(|x| x.boss).map(|x| x.phases).max();
            let all = all.unwrap_or(1).max(self.units[f].phases).max(self.souls[f].beast.map_or(1, |b| b.phases)) as f64;
            let left = self.units[f].phases as f64 - 1.0 + (self.units[f].hp / self.top(f)).clamp(0.0, 1.0);
            (1.0 - left / all).clamp(0.0, 1.0)
        })
    }

    pub(super) fn refill(&mut self) {
        loop {
            self.fill_up(true);
            if (self.foe0..self.foe0 + FIELD).any(|f| self.units[f].active) || self.over {
                return;
            }
            // Vague finie.
            self.out.wave_times.push(self.time);
            if self.wave + 1 >= self.fight.waves.len() {
                self.over = true;
                return;
            }
            self.tell(crate::combat::book::On::BeforeWaveMonster, Ev::NOTHING);
            self.wave += 1;
            self.film("wave", NONE, String::new(), self.wave);
            self.cut();
            if self.fight.renew {
                self.lap = self.lap.renewed(self.time, self.fight.first);
                // Comme au début d'un combat : chacun attend un tour complet. Énergie, PV et points
                // de compétence restent ; les avances d'action de la nouvelle vague viennent après.
                // Aha et les autres comptes à rebours (`timer`) gardent leur place.
                for u in &mut self.units[..self.foe0] {
                    if u.active && !u.timer {
                        u.rem = GAUGE;
                    }
                }
            }
            self.load_wave();
            self.tell(crate::combat::book::On::WaveMonster, Ev::NOTHING);
            let debuffed = self.action.debuffed;
            self.fire(Event::Wave, NONE, NONE, self.wave as f64, 1.0, 0.0, 0);
            self.techniques(true);
            self.action.debuffed = debuffed;
        }
    }

    pub(super) fn load_wave(&mut self) {
        let w = &self.fight.waves[self.wave];
        self.queue = (0..w.foes.len()).collect();
        self.wave_left = w.foes.len();
        self.fill_up(false);
    }

    /// Des ennemis arrivent en renfort. Ce que les kits leur posent à l'entrée n'est pas dû à l'action en cours.
    pub(super) fn reinforce(&mut self, new: Group) {
        let debuffed = self.action.debuffed;
        for f in new.iter() {
            if self.units[f].active {
                self.fire(Event::Arrive, NONE, f, 1.0, 1.0, 0.0, 0);
            }
        }
        self.sync_auras();
        self.action.debuffed = debuffed;
    }

    /// Fait entrer les ennemis de la vague tant qu'il y a de la place.
    pub(super) fn fill_up(&mut self, late: bool) {
        let mut new = Group::EMPTY;
        while !self.queue.is_empty() {
            let slots = self.foe0..self.foe0 + FIELD;
            let front = slots.filter(|&i| self.units[i].active && !self.souls[i].out).count();
            if front >= FRONT {
                break;
            }
            let k = self.queue.remove(0);
            let fight = self.fight;
            let foe = &fight.waves[self.wave].foes[k];
            if self.scripted() {
                new.push(self.admit(foe, NONE, crate::combat::book::Spot::Last, None));
            } else if let Some(slot) = (self.foe0..self.foe0 + FRONT).find(|&i| !self.units[i].active) {
                self.place_foe(slot, foe);
                new.push(slot);
                if !self.line.contains(&slot) {
                    self.line.push(slot);
                    self.line.sort_unstable();
                }
            }
        }
        if self.scripted() && new.iter().next().is_some() {
            self.arrive(new);
        }
        if late {
            self.reinforce(new);
        }
    }

    pub(super) fn place_foe(&mut self, slot: usize, f: &Foe) {
        let mut u = Self::blank(0);
        u.foe = true;
        u.st.base_hp = f.hp * self.hp_scale;
        u.st.base_atk = f.atk;
        u.st.base_spd = f.speed;
        u.st.add[Stat::Eres as usize] = f.effect_res;
        u.st.add[Stat::Ehr as usize] = f.effect_hit;
        u.hp = u.st.base_hp;
        u.level = f.level;
        u.def = f.def;
        u.weak = f.weak;
        u.res = f.res;
        u.max_tough = f.toughness;
        u.tough = f.toughness;
        u.phases = f.phases.max(1);
        u.elite = f.elite;
        u.boss = f.boss;
        u.attacks = f.attacks.clone();
        u.foe_id = f.id;
        u.quirk = f.quirk;
        u.guard = f.quirk == Quirk::Sam;
        // Les ennemis n'arrivent pas tous prêts à jouer en même temps.
        u.rem = GAUGE * f.delay.unwrap_or(self.style.foe_delay);
        self.units[slot] = u;
        self.souls[slot].phase = 1;
    }
}
