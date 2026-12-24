//! Actions insérées entre deux tours.

use super::*;

impl<'a> Sim<'a> {
    pub(super) fn enqueue(&mut self, i: &'a Insert, c: &Cx<'a>) {
        let owners = match &i.who {
            Some(w) => self.aim(w, c),
            None => Group::one(if c.uid != 0 { c.owner } else { c.caster }),
        };
        let target = match &i.target {
            Some(t) => self.aim(t, c),
            None => c.targets,
        };
        let max = i.unused.as_ref().map(|v| self.val(v, c));
        for u in owners.iter() {
            let den = self.den();
            let n = den.inserts.iter().filter(|q| q.unit == u && q.what.ability == i.ability && q.what.act.is_none() == i.act.is_none()).count();
            if max.is_some_and(|m| n as f64 >= m.max(1.0)) || den.inserts.len() > 60 {
                continue;
            }
            den.order += 1;
            let order = den.order;
            let vars = i.vars.iter().map(|(k, v)| (*k, self.val(v, c))).collect();
            let born = self.souls[u].born;
            self.den().inserts.push(Queued { unit: u, born, what: i, target, cx: *c, vars, rank: (i.priority, order) });
        }
    }

    /// Joue les actions insérées, la plus prioritaire d'abord.
    pub(in crate::combat::engine) fn settle(&mut self) {
        if self.den.is_none() {
            return;
        }
        for _ in 0..80 {
            let l = &self.den().inserts;
            let Some(i) = (0..l.len()).min_by_key(|&i| l[i].rank) else {
                self.full_guests();
                if self.den().inserts.is_empty() {
                    return;
                }
                continue;
            };
            let q = self.den().inserts.remove(i);
            let u = q.unit;
            if self.souls[u].born != q.born || self.over {
                continue;
            }
            // Les râles d'agonie se jouent même vaincu.
            let last = q.what.priority <= 3;
            let ready = if self.there(u) { !self.souls[u].limbo || q.what.limbo || last } else { last };
            let ev = Ev { text: q.what.ability, ..Ev::of(u) };
            if !ready || self.flags(u) & q.what.abort != 0 || q.what.check.as_ref().is_some_and(|t| !self.test(t, &q.cx)) {
                self.emit(On::InsertAbilityAbort, u, ev);
                continue;
            }
            let den = self.den();
            let saved = (den.actor, den.inserted, den.kind, den.skill, den.targets, den.attack);
            (den.actor, den.inserted) = (u, true);
            den.targets = q.target;
            den.attack = Group::EMPTY;
            let label = if self.trace { self.label(u, q.what.ability) } else { String::new() };
            let blame = self.blame;
            if self.units[u].foe {
                self.blame = Some((u, q.what.ability));
            }
            self.look();
            self.tell(On::ListenInsertAbilityStart, ev);
            let shown = q.what.act.is_none() && (!label.is_empty() || self.units[u].foe);
            if shown {
                self.film("foe", u, label, 1);
            }
            if let Some(name) = q.what.act {
                for (k, x) in &q.vars {
                    write(&mut self.souls[u].vars, *k, *x);
                }
                self.extra_action(u, name);
            } else {
                self.cast(u, q.what.ability, q.cx.beast, q.target.get(0), q.target, &q.vars);
            }
            self.land_volley(u);
            if shown {
                self.cut();
            }
            self.emit(On::InsertAbilityFinish, u, ev);
            self.tell(On::ListenInsertAbilityFinish, ev);
            let den = self.den();
            (den.actor, den.inserted, den.kind, den.skill, den.targets, den.attack) = saved;
            self.blame = blame;
            self.look();
        }
        self.den().inserts.clear();
        self.den().snag(|| "trop d'actions insérées".into());
    }

    /// Nom de la compétence à laquelle appartient une capacité insérée.
    pub(super) fn label(&self, u: usize, ability: Sym) -> String {
        let n = self.book().name(ability);
        let Some(i) = n.find("_Skill") else { return String::new() };
        let k = &n[i + 1..(i + 8).min(n.len())];
        self.souls[u]
            .beast
            .and_then(|b| b.skills.iter().find(|s| self.book().name(s.name) == k))
            .map_or(String::new(), |s| s.label.clone())
    }
}
