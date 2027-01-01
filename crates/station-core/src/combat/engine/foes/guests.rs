//! Intervenants, ni alliés ni ennemis.

use super::*;

impl<'a> Sim<'a> {
    /// Fait entrer un intervenant, sauf s'il est déjà là.
    pub(super) fn invite(&mut self, id: u32, vars: Vec<(i32, f64)>, c: &Cx<'a>) -> usize {
        let Some(b) = self.book().events.get(&id) else { return NONE };
        if self.guests().any(|u| self.units[u].active && self.units[u].foe_id == id) {
            return NONE;
        }
        let Some(u) = self.guests().find(|&u| !self.units[u].active) else {
            self.den().snag(|| "trop d'intervenants".into());
            return NONE;
        };
        let mut unit = Self::blank(0);
        unit.foe_id = id;
        unit.active = true;
        unit.hp = 1.0;
        unit.st.base_hp = 1.0;
        unit.st.base_atk = b.base[0] * self.fight.guest_atk;
        unit.st.base_spd = b.base[1] * self.fight.guest_spd;
        unit.paused = b.base[1] <= 0.0;
        unit.rem = GAUGE;
        self.units[u] = unit;
        let mut s = Soul { born: self.souls[u].born + 1, beast: Some(&**b), summoner: c.caster, counted: false, ..Soul::new() };
        s.vars = b.vars.clone();
        for (k, x) in vars {
            write(&mut s.vars, k, x);
        }
        self.souls[u] = s;
        self.awaken(u);
        self.tell(On::ListenCharacterCreate, Ev::of(u));
        u
    }

    pub(super) fn dismiss(&mut self, u: usize) {
        self.units[u].active = false;
        self.drop_marks(u, |_| true);
    }

    /// Tour d'un intervenant placé sur l'ordre d'action.
    pub(in crate::combat::engine) fn guest_turn(&mut self, u: usize) {
        let label = self.souls[u].beast.map_or(String::new(), |b| b.name.clone());
        self.current = u;
        self.film("event", u, label, 0);
        self.units[u].rem = GAUGE;
        self.turn_begins(u);
        self.turn_opens(u);
        self.settle();
        if self.units[u].active {
            self.action_begins(u);
            if self.souls[u].beast.is_some_and(|b| b.joins) {
                self.extra_action(u, 0);
            }
            self.emit(On::ActionEnd, u, Ev::of(u));
            self.turn_ends(u);
        }
        self.current = NONE;
        self.cut();
        self.bury(NONE);
        self.ults();
    }

    /// Action offerte à une unité ; un intervenant suit les choix du jeu automatique.
    pub(super) fn extra_action(&mut self, u: usize, name: Sym) {
        let Some(b) = self.souls[u].beast else {
            if u < self.n_chars {
                self.act(u, true, false);
            }
            return;
        };
        let mut want = if name == 0 { self.souls[u].next } else { name };
        for _ in 0..20 {
            self.den().again = false;
            // S'il n'y a plus de bon choix, ce qui reste permis.
            let allowed = |strict: bool| {
                b.skills.iter().find(|s| {
                    let k = self.den.as_ref().unwrap().known;
                    let barred = |n: Sym, i: usize| s.kind == n && self.souls[u].no[i];
                    let v = |key: i32| self.den.as_ref().and_then(|d| d.scopes.iter().filter(|x| x.unit == u).find_map(|x| read(&x.vars, key)));
                    !(barred(k.ultra, 0) || barred(k.skill, 1) || barred(k.normal, 2))
                        && (want == 0 || s.kind != k.ultra)
                        && (!strict
                            || s.when.iter().all(|w| {
                                (v(w.0).or_else(|| read(&self.souls[u].vars, w.0)).unwrap_or(0.0) == w.1) == w.2
                            }))
                })
            };
            let pick = b.skills.iter().find(|s| s.name == want).or_else(|| allowed(true)).or_else(|| allowed(false));
            let Some(s) = pick else { return };
            self.use_skill(u, s.name);
            if !self.den().again || !self.units[u].active || self.over {
                return;
            }
            // Choix suivant : plus celui qui a ouvert le jeu.
            want = Sym::MAX;
        }
    }

    /// Jauges pleines : l'intervenant se déclenche aussitôt.
    pub(super) fn full_guests(&mut self) {
        for u in self.guests() {
            let Some(b) = self.souls[u].beast else { continue };
            let cap = b.base[2];
            if self.units[u].active && cap > 0.0 && self.units[u].energy >= cap {
                self.units[u].energy = 0.0;
                if let Some(s) = b.skills.first() {
                    self.use_skill(u, s.name);
                }
            }
        }
    }

    /// Ceux qui jouent juste après cet ennemi.
    pub(in crate::combat::engine) fn followers(&self, f: usize) -> Group {
        (self.foe0..self.foe0 + FIELD).filter(|&u| self.units[u].active && self.souls[u].leader == f && !self.units[u].paused).collect()
    }

    /// États visibles d'une unité, pour l'affichage.
    pub(in crate::combat::engine) fn shown(&self, u: usize) -> Vec<(String, f64, i32, bool)> {
        let Some(d) = &self.den else { return Vec::new() };
        self.souls[u]
            .marks
            .iter()
            .filter(|m| !m.dying)
            .map(|m| {
                let bad = m.caster != u && !self.is_abstract(m.caster) && self.is_dark(m.caster) != self.is_dark(u);
                (d.book.name(m.def.name).to_string(), m.layer, m.life as i32, bad)
            })
            .collect()
    }
}
