//! Actions des alliés.

use super::*;

impl<'a> Sim<'a> {
    pub(super) fn perform_named(&mut self, u: usize, name: u16, tgt: usize, punch: f64, mult: f64) {
        if u == NONE || u >= self.foe0 {
            return;
        }
        let plays = self.plays[u].clone();
        if let Some(a) = plays.abilities.iter().rev().find(|a| a.name == name) {
            self.perform(u, a, tgt, punch, mult);
        }
    }

    pub(super) fn perform(&mut self, u: usize, a: &Ready, tgt: usize, punch: f64, mult: f64) {
        if self.depth >= MAX_DEPTH {
            self.too_deep();
            return;
        }
        if self.over || (u < self.n_chars && !self.units[u].active) {
            return;
        }
        self.depth += 1;
        let saved = std::mem::take(&mut self.action);
        self.action.single = a.tough[0];
        self.action.aoe = a.tough[1];
        self.action.spread = a.tough[2];
        let owner = self.units[u].owner;
        let c = Ctx { inst: self.first_inst(owner), tgt, tags: a.tags, punch, mult, ..self.ctx(0, u) };
        let before = self.pure;
        let kind = if a.tags & tag::ULT != 0 {
            "ult"
        } else if a.tags & tag::ELA != 0 {
            "ela"
        } else if a.tags & tag::FUA != 0 {
            "fua"
        } else if a.tags & tag::SKILL != 0 {
            "skill"
        } else if a.tags & tag::BASIC != 0 {
            "basic"
        } else {
            "ab"
        };
        self.film(kind, u, if self.trace { self.names.get(a.name).to_string() } else { String::new() }, 0);
        if self.units[u].entity == 0 {
            let t = &mut self.out.allies[owner];
            if a.tags & tag::ULT != 0 {
                t.ults += 1;
            } else if a.tags & tag::SKILL != 0 {
                t.skills += 1;
            } else if a.tags & tag::BASIC != 0 {
                t.basics += 1;
            }
        }
        if a.tags & tag::SKILL != 0 && u < self.n_chars {
            self.last_skill[u] = Some(a.clone());
        }
        let sort = self.den.as_ref().map_or(0, |d| d.kind_of(a.tags));
        let used = a.tags & tag::TAGS != 0;
        if used {
            self.skill_begins(u, sort, Group::one(tgt));
        }
        self.fire(Event::Before, u, tgt, 0.0, 1.0, 0.0, a.tags);
        self.fire(Event::AllyBefore, u, tgt, 0.0, 1.0, 0.0, a.tags);
        let sp = self.eval(&a.sp, &c);
        let sp = if self.gratis { sp.max(0.0) } else { sp };
        self.change_sp(sp, u);
        let sp_used = (-sp).max(0.0);
        let sam = (sp_used > 0.0)
            .then(|| self.foes().find(|&f| self.units[f].quirk == Quirk::Sam && self.units[f].lit))
            .flatten();
        if let Some(f) = sam {
            // Chaque compétence payée en points calcinés brûle son utilisateur.
            let who = if owner < self.n_chars { owner } else { u };
            let level = self.units[f].level;
            let def = self.total(who, Scale::Def, &self.ctx(0, who));
            let burn = self.units[f].st.base_atk * 1.6 * (1.0 - def / (def + 200.0 + 10.0 * level));
            let burn = burn.min(self.units[who].hp - 1.0).max(0.0);
            self.mark("calcine", who, burn);
            self.hurt(who, burn, 1.0);
        }
        self.run_block(&a.body, &c);
        self.super_break(&c);
        self.sync_auras();
        let nhit = self.action.hit_mask.count_ones() as f64;
        let (attack, debuffed) = (self.action.is_attack && nhit > 0.0, self.action.debuffed);
        self.dealt = self.pure - before;
        if let Some(f) = sam.filter(|&f| attack && self.units[f].active) {
            if saved_mask(&self.action, f - self.foe0) {
                let extra = 0.3 * self.dealt;
                self.mark("calciné", f, extra);
                self.wound(u, f, extra, tag::ADD, Scale::True);
                if self.units[f].lit {
                    self.units[f].gauge = (self.units[f].gauge - sp_used).max(0.0);
                    if self.units[f].gauge <= 0.0 && self.units[f].hp > 0.0 {
                        let el = self.units[u].el;
                        self.douse(f, u, el, &c);
                    }
                }
            }
        }
        if attack && a.tags & (tag::SKILL | tag::ULT) != 0 {
            for f in self.foe0..self.foe0 + FIELD {
                if self.units[f].active && self.units[f].quirk == Quirk::Warden && !self.units[f].lit && !self.units[f].broken {
                    self.sanction(f);
                }
            }
        }
        let e = self.eval(&a.energy, &c);
        self.give_energy(owner, e, false);
        // Un simple effet du kit (sans type ni dégâts) n'est pas une capacité utilisée.
        if attack || a.tags & tag::TAGS != 0 {
            self.fire(Event::Cast, u, tgt, sp_used, 1.0, nhit, a.tags);
            self.fire(Event::AllyCast, u, tgt, sp_used, 1.0, nhit, a.tags);
        }
        if attack {
            self.fire(Event::Attack, u, tgt, sp_used, 1.0, nhit, a.tags);
            self.fire(Event::AllyAttack, u, tgt, sp_used, 1.0, nhit, a.tags);
        }
        if attack {
            let mask = self.action.hit_mask;
            let hits = (0..FIELD).filter(|k| mask & (1 << k) != 0).map(|k| k + self.foe0).collect();
            self.after_attack(u, hits);
        }
        if used {
            self.skill_ends(u, Group::one(tgt));
        }
        if debuffed {
            self.fire(Event::Debuffed, u, tgt, 1.0, 1.0, nhit, a.tags);
        }
        self.sync_auras();
        // Relu à la fin : une réaction à l'attaque a pu poser le sien.
        if self.action.debuffed && a.tags & tag::TAGS != 0 {
            self.fire(Event::Tainted, u, tgt, 1.0, 1.0, nhit, a.tags);
        }
        // Robustesse retirée par une réaction à cette attaque.
        self.super_break(&c);
        // Un morceau de capacité (sans type) a posé un affaiblissement : c'est la capacité entière qui l'a fait.
        let posed = self.action.debuffed && a.tags & tag::TAGS == 0;
        self.action = saved;
        self.action.debuffed |= posed;
        self.depth -= 1;
        self.cut();
        if self.trace {
            let d = self.out.damage - before;
            let name = self.names.get(a.name).to_string();
            self.out.log.push((self.time, u, format!("{name} {d:.0}")));
        }
        if self.depth == 0 {
            self.bury(u);
        }
    }
}
