//! Essaie un changement à la fois, et garde ceux qui font gagner du temps.

use serde::Deserialize;

use super::*;

/// Garde les meilleurs conseils : un seul par sujet et par personnage.
pub(super) fn tidy(all: Vec<Advice>) -> Vec<Advice> {
    let mut seen = HashSet::new();
    let mut per: HashMap<u32, u32> = HashMap::new();
    let mut swaps = 0;
    let mut out = Vec::new();
    for a in all {
        let topic = match &a.change {
            Change::Level { .. } => "level".to_string(),
            Change::Trace { skill, .. } => format!("trace{skill}"),
            Change::Major { index, .. } => format!("major{index}"),
            Change::ConeLevel { .. } => "conelevel".into(),
            Change::Cone { owner, .. } => format!("cone{}", owner.is_some()),
            Change::RelicLevel { slot, .. } => format!("rl{slot}"),
            Change::MainStat { slot, .. } => format!("main{slot}"),
            Change::Set { planar, .. } => format!("set{planar}"),
            Change::Relic { .. } => "relic".into(),
            Change::Rolls { .. } | Change::Speed { .. } => "rolls".into(),
            Change::Swap { .. } => {
                swaps += 1;
                if swaps <= 3 && seen.insert((a.character, "swap".to_string())) {
                    out.push(a);
                }
                continue;
            }
        };
        if !seen.insert((a.character, topic)) {
            continue;
        }
        let n = per.entry(a.character).or_insert(0);
        *n += 1;
        if *n > 6 {
            continue;
        }
        out.push(a);
        if out.len() >= 18 {
            break;
        }
    }
    out
}

/// Applique un changement qui prend l'équipement d'un autre personnage, ou un
/// cône à obtenir ; faux pour les autres.
pub(super) fn lend(roster: &[Build], b: &mut Build, c: &Change) -> bool {
    let of = |id: &u32| roster.iter().find(|r| r.character == *id);
    match c {
        Change::Cone { to, owner: Some(o), .. } => {
            let Some(cone) = of(o).and_then(|r| r.cone.clone()).filter(|c| c.id == *to) else { return false };
            b.cone = Some(cone);
        }
        Change::Cone { to, owner: None, .. } => {
            let level = b.cone.as_ref().map_or(80, |c| c.level.max(70));
            b.cone = Some(ConeRef { id: *to, level, promotion: 6, rank: 1 });
        }
        Change::Relic { slot, owner, .. } => {
            let Some(r) = of(owner).and_then(|o| o.relics.iter().find(|r| r.slot == *slot)) else { return false };
            let Some(mine) = b.relics.iter_mut().find(|r| r.slot == *slot) else { return false };
            *mine = r.clone();
        }
        _ => return false,
    }
    true
}

/// Applique un changement à un build ; faux s'il ne s'applique pas.
pub(super) fn apply(d: &Data, b: &mut Build, c: &Change) -> bool {
    match c {
        Change::Level { to, .. } => {
            b.level = *to;
            b.promotion = 6;
        }
        Change::Trace { skill, to, .. } => {
            let ids = skill_points(d, b.character, b.original, skill);
            let Some(t) = b.traces.as_mut() else { return false };
            for id in ids {
                t.insert(id, *to);
            }
        }
        Change::Major { point, .. } => {
            let Some(t) = b.traces.as_mut() else { return false };
            t.insert(*point, 1);
        }
        Change::ConeLevel { to, .. } => {
            let Some(k) = b.cone.as_mut() else { return false };
            k.level = *to;
            k.promotion = 6;
        }
        Change::RelicLevel { slot, to, .. } => {
            let Some(r) = b.relics.iter_mut().find(|r| r.slot == *slot) else { return false };
            grow(d, r, *to);
        }
        Change::MainStat { slot, to, .. } => {
            let Some(r) = b.relics.iter_mut().find(|r| r.slot == *slot) else { return false };
            let Some(v) = slot_of(slot).and_then(|s| main_value(d.catalogue, s, r.rarity, r.level, to))
            else {
                return false;
            };
            r.main = (to.clone(), v);
        }
        Change::Set { to, planar } => set_change(b, to, *planar),
        Change::Rolls { property, rolls, .. } => spread(d.catalogue, &mut b.relics, property, *rolls as f64),
        Change::Speed { from, to } => {
            let n = (to - from) / roll(d.catalogue, "SpeedDelta");
            spread(d.catalogue, &mut b.relics, "SpeedDelta", n);
        }
        _ => return false,
    }
    true
}

pub(super) fn slot_of(name: &str) -> Option<Slot> {
    SLOTS.into_iter().find(|s| s.as_str() == name)
}

/// Points de trace d'une compétence, par nom simple.
pub(super) fn skill_points(d: &Data, character: u32, original: bool, skill: &str) -> Vec<u32> {
    let Some(s) = d.sheets.character(character) else { return Vec::new() };
    let v = s.version(original);
    v.skills
        .iter()
        .filter(|k| skill_name(&k.kind) == Some(skill))
        .map(|k| k.point)
        .filter(|p| *p != 0)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect()
}

/// Nom simple d'un type de compétence du jeu.
pub(super) fn skill_name(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "Normal" => "basic",
        "BPSkill" => "skill",
        "Ultra" => "ult",
        "Talent" => "talent",
        "ElationDamage" => "elation",
        k if k.starts_with("Memosprite") || k.starts_with("Servant") => "memo",
        _ => return None,
    })
}

/// Monte une relique : la stat principale grandit, les jets se répartissent au hasard.
pub(super) fn grow(d: &Data, r: &mut RelicRef, to: u32) {
    let jets = (to / 3).saturating_sub(r.level / 3) as f64;
    if let Some(v) =
        slot_of(&r.slot).and_then(|s| main_value(d.catalogue, s, r.rarity, to, &r.main.0))
    {
        r.main.1 = v;
    }
    let n = r.subs.len().max(1) as f64;
    let k = if r.rarity >= 5 { 1.0 } else { 0.8 };
    for s in &mut r.subs {
        s.1 += roll(d.catalogue, &s.0) * k * jets / n;
    }
    r.level = to;
}

/// Change l'ensemble porté, sans toucher aux stats.
pub(super) fn set_change(b: &mut Build, to: &[u32], planar: bool) {
    let cavern = ["head", "hands", "body", "feet"];
    let mut k = 0;
    for r in &mut b.relics {
        if cavern.contains(&r.slot.as_str()) == planar {
            continue;
        }
        let i = if to.len() > 1 { k / 2 } else { 0 };
        r.set_id = to[i.min(to.len() - 1)];
        k += 1;
    }
}

/// Atelier : l'équipe de départ et tous les essais à faire dessus.
pub(super) struct Lab<'a> {
    pub(super) ctx: &'a Context<'a>,
    pub(super) bench: &'a Bench<'a>,
    pub(super) builds: &'a [Build],
    pub(super) team: Vec<Fighter>,
    pub(super) styles: Vec<Style>,
    pub(super) base: Played,
    pub(super) jobs: Vec<Job>,
    pub(super) advices: Vec<Advice>,
}

/// Temps moyen, et part des variantes qui confirment.
type Verdict = Option<(f64, f64)>;

/// Une part d'une analyse, jouée à l'avance : un téléphone la partage entre
/// plusieurs moteurs. Chaque résultat est noté avec son rang.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Share {
    /// Essais d'un changement de build, avec le nombre de combats comparés.
    pub(super) tries: Vec<(usize, Verdict, u32)>,
    /// Remplacements d'équipiers.
    pub(super) swaps: Vec<(usize, Verdict)>,
    /// Point de départ des chances de victoire.
    pub(super) start: Option<Start>,
}

/// Réunit des résultats notés avec leur rang ; rien s'il en manque.
fn gather<T: Clone>(shares: &[Share], n: usize, list: impl Fn(&Share) -> Vec<(usize, T)>) -> Option<Vec<T>> {
    let mut all: Vec<Option<T>> = vec![None; n];
    for (i, x) in shares.iter().flat_map(list) {
        *all.get_mut(i)? = Some(x);
    }
    all.into_iter().collect()
}

/// Un essai : l'équipe, avec un seul build changé.
pub(super) struct Job {
    pub(super) ally: usize,
    pub(super) build: Build,
    pub(super) change: Change,
    pub(super) effort: Effort,
}

/// Part des variantes qui confirment un gain.
fn agree(p: &Played, base: &Played) -> f64 {
    let ok = p.runs.iter().zip(&base.runs).filter(|(a, b)| holds(**a, **b)).count();
    ok as f64 / p.runs.len().max(1) as f64
}

impl Lab<'_> {
    pub(super) fn gain(&self, clear: f64) -> f64 {
        1.0 - clear / self.base.clear
    }

    pub(super) fn keep(&mut self, i: usize, change: Change, effort: Effort, r: (f64, f64)) {
        let gain = self.gain(r.0);
        if gain >= MIN_GAIN && r.1 >= AGREE {
            self.advices.push(Advice {
                character: self.builds[i].character,
                change,
                effort,
                clear: r.0,
                gain,
                agree: r.1,
            });
        }
    }

    pub(super) fn push(&mut self, ally: usize, build: Build, change: Change, effort: Effort) {
        self.jobs.push(Job { ally, build, change, effort });
    }

    /// Prévoit l'essai d'un changement du build d'un équipier.
    pub(super) fn attempt(&mut self, i: usize, change: Change, effort: Effort) {
        let mut b = self.builds[i].clone();
        if apply(self.ctx.data, &mut b, &change) {
            self.push(i, b, change, effort);
        }
    }

    /// Prévoit tous les essais, toujours dans le même ordre.
    pub(super) fn prepare(&mut self, roster: &[Build]) {
        for i in 0..self.builds.len() {
            self.levels(i);
            self.cones(i, roster);
            self.relics(i, roster);
        }
    }

    /// Joue les essais de rang `part`, `part + of`, `part + 2 × of`…
    pub(super) fn tries(&self, part: usize, of: usize) -> Vec<(usize, Verdict, u32)> {
        let (ctx, builds, jobs, styles) = (self.ctx, self.builds, &self.jobs, &self.styles);
        let (fight, base) = (self.bench.fight, &self.base);
        let mine: Vec<usize> = (part..jobs.len()).step_by(of).collect();
        parallel(&mine, |&k| {
            let j = &jobs[k];
            let mut all = builds.to_vec();
            all[j.ally] = j.build.clone();
            let bench = Bench::new(fight, ctx.data.library);
            let p = ctx.team(&all).and_then(|t| bench.rival(&t, styles, base));
            (k, p.map(|p| (p.clear, agree(&p, base))), bench.count.get())
        })
    }

    /// Tire les conseils des essais. Rend les sous-stats les plus rentables de
    /// chacun. `shares` : ce qui a déjà été joué ailleurs.
    pub(super) fn run(&mut self, roster: &[Build], shares: &[Share]) -> Vec<Vec<(String, f64)>> {
        self.prepare(roster);
        let known = gather(shares, self.jobs.len(), |s| s.tries.iter().map(|t| (t.0, (t.1, t.2))).collect());
        let done = known.unwrap_or_else(|| self.tries(0, 1).into_iter().map(|t| (t.1, t.2)).collect());
        let (jobs, builds) = (std::mem::take(&mut self.jobs), self.builds);
        self.bench.count.set(self.bench.count.get() + done.iter().map(|d| d.1).sum::<u32>());

        let mut wants: Vec<Vec<(String, f64)>> = vec![Vec::new(); builds.len()];
        let mut speed: Vec<Option<(f64, Change, (f64, f64))>> = vec![None; builds.len()];
        for (j, (r, _)) in jobs.into_iter().zip(done) {
            let Some(r) = r else { continue };
            let g = self.gain(r.0);
            match &j.change {
                Change::Rolls { property, .. } => {
                    if g >= 0.005 && r.1 >= 0.6 {
                        wants[j.ally].push((property.clone(), g));
                    }
                    // La vitesse se conseille par palier, plus bas.
                    if builds[j.ally].assumed || property == "SpeedDelta" {
                        continue;
                    }
                }
                Change::Speed { from, to } => {
                    // Plus petit palier qui rapporte : temps gagné par point de vitesse.
                    let score = g / (to - from + 2.0);
                    let better = speed[j.ally].as_ref().is_none_or(|b| score > b.0);
                    if g >= MIN_GAIN && r.1 >= AGREE && better {
                        speed[j.ally] = Some((score, j.change, r));
                    }
                    continue;
                }
                _ => {}
            }
            self.keep(j.ally, j.change, j.effort, r);
        }
        for (i, s) in speed.into_iter().enumerate() {
            if let Some((_, c, r)) = s {
                self.keep(i, c, Effort::Farm, r);
            }
        }
        for w in &mut wants {
            w.sort_by(|a, b| b.1.total_cmp(&a.1));
        }
        self.swaps(roster, shares);
        wants
    }

    pub(super) fn levels(&mut self, i: usize) {
        let b = self.builds[i].clone();
        if b.level < 80 {
            self.attempt(i, Change::Level { from: b.level, to: 80 }, Effort::Materials);
        }
        if let Some(c) = b.cone.as_ref().filter(|c| c.level < 80) {
            self.attempt(i, Change::ConeLevel { from: c.level, to: 80 }, Effort::Materials);
        }
        let Some(traces) = &b.traces else { return };
        let Some(sheet) = self.ctx.data.sheets.character(b.character) else { return };
        let v = sheet.version(b.original);
        for (name, goal) in [("basic", 6), ("skill", 10), ("ult", 10), ("talent", 10), ("elation", 10), ("memo", 6)] {
            let points = skill_points(self.ctx.data, b.character, b.original, name);
            let Some(from) = points
                .iter()
                .map(|p| {
                    let max = v.points.iter().find(|x| x.id == *p).map_or(1, |x| x.max_level);
                    b.point_level(*p, max, (0, 0)).min(max)
                })
                .min()
            else {
                continue;
            };
            let max = points
                .iter()
                .filter_map(|p| v.points.iter().find(|x| x.id == *p))
                .map(|x| x.max_level)
                .min()
                .unwrap_or(goal)
                .min(goal);
            if from < max {
                self.attempt(i, Change::Trace { skill: name.into(), from, to: max }, Effort::Materials);
            }
        }
        let base = sheet.prefix(b.original);
        for index in 1..=3 {
            let id = base * 1000 + 100 + index;
            if v.points.iter().any(|p| p.id == id) && !has_point(traces, id) {
                self.attempt(i, Change::Major { index, point: id }, Effort::Materials);
            }
        }
    }

    pub(super) fn cones(&mut self, i: usize, roster: &[Build]) {
        let b = self.builds[i].clone();
        let Some(path) = self.ctx.data.catalogue.character(b.character).map(|c| c.path.clone()) else { return };
        let same = |id: u32| self.ctx.data.catalogue.light_cone(id).is_some_and(|c| c.path == path);
        let now = b.cone.as_ref().map(|c| c.id);
        let team: HashSet<u32> = self.builds.iter().map(|b| b.character).collect();
        // Cônes déjà possédés, portés par un personnage hors de l'équipe.
        let mut owned: Vec<(ConeRef, u32)> = roster
            .iter()
            .filter(|r| !team.contains(&r.character) && !r.assumed)
            .filter_map(|r| r.cone.clone().map(|c| (c, r.character)))
            .filter(|(c, _)| same(c.id) && Some(c.id) != now)
            .collect();
        owned.sort_by_key(|(c, _)| (c.id, std::cmp::Reverse(c.level)));
        owned.dedup_by_key(|(c, _)| c.id);
        let have: HashSet<u32> = owned.iter().map(|(c, _)| c.id).collect();
        for (c, owner) in owned {
            let mut n = b.clone();
            let to = c.id;
            n.cone = Some(c);
            self.push(i, n, Change::Cone { from: now, to, owner: Some(owner) }, Effort::Now);
        }
        let wanted: HashSet<u32> = self
            .ctx
            .kits
            .character(b.character)
            .map(|k| k.kits.iter().flat_map(|k| k.cones.iter().copied()).collect())
            .unwrap_or_default();
        let mut wanted: Vec<u32> = wanted.into_iter().filter(|c| Some(*c) != now && !have.contains(c)).collect();
        wanted.sort_unstable();
        for id in wanted {
            let mut n = b.clone();
            // Un cône à obtenir : au niveau du cône actuel, sans superposition.
            let level = b.cone.as_ref().map_or(80, |c| c.level.max(70));
            n.cone = Some(ConeRef { id, level, promotion: 6, rank: 1 });
            self.push(i, n, Change::Cone { from: now, to: id, owner: None }, Effort::Cone);
        }
    }

    pub(super) fn relics(&mut self, i: usize, roster: &[Build]) {
        let b = self.builds[i].clone();
        if b.relics.is_empty() {
            return;
        }
        let cat = self.ctx.data.catalogue;
        let element = cat.character(b.character).map(|c| c.element.clone()).unwrap_or_default();
        if !b.assumed {
            for r in &b.relics {
                let full = if r.rarity >= 5 { 15 } else { 12 };
                if r.level < full {
                    self.attempt(
                        i,
                        Change::RelicLevel { slot: r.slot.clone(), from: r.level, to: full },
                        Effort::Materials,
                    );
                }
            }
            // Stats principales : seulement celles qui ont un sens pour l'élément.
            for r in b.relics.iter().filter(|r| !matches!(r.slot.as_str(), "head" | "hands")) {
                let Some(slot) = slot_of(&r.slot) else { continue };
                for to in main_choices(cat, slot) {
                    let other = crate::combat::builds::sphere_element(&to).is_some() && to != format!("{element}AddedRatio");
                    if to != r.main.0 && !other {
                        self.attempt(
                            i,
                            Change::MainStat { slot: r.slot.clone(), from: r.main.0.clone(), to },
                            Effort::Farm,
                        );
                    }
                }
            }
            self.sets(i);
            self.swap_relics(i, roster);
        }
        // Sensibilité aux sous-stats, quatre jets de plus à chaque fois.
        for p in [
            "SpeedDelta",
            "CriticalChanceBase",
            "CriticalDamageBase",
            "AttackAddedRatio",
            "HPAddedRatio",
            "DefenceAddedRatio",
            "BreakDamageAddedRatioBase",
            "StatusProbabilityBase",
        ] {
            let amount = roll(cat, p) * 4.0;
            self.attempt(i, Change::Rolls { property: p.into(), rolls: 4, amount }, Effort::Farm);
        }
        if !b.assumed {
            let st = &self.team[i].statics;
            let from = st.base_spd * (1.0 + st.add[crate::combat::lang::Stat::SpdP as usize])
                + st.add[crate::combat::lang::Stat::Spd as usize];
            for add in [2.0, 4.0, 6.0, 9.0, 12.0] {
                self.attempt(i, Change::Speed { from, to: from + add }, Effort::Farm);
            }
        }
    }

    pub(super) fn sets(&mut self, i: usize) {
        let b = self.builds[i].clone();
        let Some(k) = self.ctx.kits.character(b.character) else { return };
        let mine = b.sets();
        let mut caves: Vec<Vec<u32>> = Vec::new();
        let mut planar: Vec<u32> = Vec::new();
        for kit in &k.kits {
            for s in &kit.sets {
                if !caves.contains(s) {
                    caves.push(s.clone());
                }
            }
            for o in &kit.ornaments {
                if !planar.contains(o) {
                    planar.push(*o);
                }
            }
        }
        for s in caves.into_iter().take(8) {
            let need = if s.len() > 1 { 2 } else { 4 };
            if !s.is_empty() && s.iter().any(|x| mine.get(x).copied().unwrap_or(0) < need) {
                self.attempt(i, Change::Set { to: s, planar: false }, Effort::Farm);
            }
        }
        for o in planar.into_iter().take(6) {
            if mine.get(&o).copied().unwrap_or(0) < 2 {
                self.attempt(i, Change::Set { to: vec![o], planar: true }, Effort::Farm);
            }
        }
    }

    /// Reliques portées par des personnages hors de l'équipe.
    pub(super) fn swap_relics(&mut self, i: usize, roster: &[Build]) {
        let b = self.builds[i].clone();
        let team: HashSet<u32> = self.builds.iter().map(|b| b.character).collect();
        let sets = b.sets();
        for slot in SLOTS {
            let slot = slot.as_str();
            let Some(k) = b.relics.iter().position(|r| r.slot == slot) else { continue };
            for o in roster.iter().filter(|o| !team.contains(&o.character) && !o.assumed) {
                let Some(r) = o.relics.iter().find(|r| r.slot == slot) else { continue };
                // Inutile d'essayer une relique qui n'a aucune chance.
                if r.rarity < b.relics[k].rarity || r.level + 3 < b.relics[k].level {
                    continue;
                }
                let kept = sets.get(&r.set_id).is_some() || sets.get(&b.relics[k].set_id).is_some_and(|n| *n != 2 && *n != 4);
                if !kept && r.subs.len() < 4 {
                    continue;
                }
                let mut n = b.clone();
                n.relics[k] = r.clone();
                let c = Change::Relic { slot: slot.into(), set_id: r.set_id, owner: o.character, main: r.main.0.clone() };
                self.push(i, n, c, Effort::Now);
            }
        }
    }

    /// Équipiers à essayer à la place d'un autre, les plus prometteurs d'abord.
    /// Rend aussi le nombre de combats joués pour les trier.
    fn rivals<'r>(&self, roster: &'r [Build]) -> (Vec<(usize, &'r Build)>, u32) {
        let (ctx, builds, fight) = (self.ctx, self.builds, self.bench.fight);
        let ids: HashSet<u32> = builds.iter().map(|b| b.character).collect();
        let role = |id: u32| ctx.data.library.scripts.get(&(crate::combat::lang::Kind::Character, id)).map(|s| s.role);
        let mut jobs: Vec<(usize, &Build)> = Vec::new();
        for (i, old) in builds.iter().enumerate() {
            let sustain = role(old.character) == Some(Role::Sustain);
            for b in roster {
                let Some(r) = role(b.character) else { continue };
                // La survie n'est qu'estimée : jamais de conseil qui retire le soigneur.
                let fits = (r == Role::Sustain) == sustain && b.level >= 60;
                let others: HashSet<u32> = ids.iter().copied().filter(|x| *x != old.character).collect();
                if fits && !ids.contains(&b.character) && !twin(&others, b.character) {
                    jobs.push((i, b));
                }
            }
        }
        let times = parallel(&jobs, |j| {
            ctx.with(builds, j).map_or(f64::MAX, |t| Bench::new(fight, ctx.data.library).quick(&t))
        });
        let mut order: Vec<usize> = (0..jobs.len()).filter(|&k| times[k] < f64::MAX).collect();
        order.sort_by(|a, b| times[*a].total_cmp(&times[*b]));
        order.truncate(8);
        (order.into_iter().map(|k| jobs[k]).collect(), jobs.len() as u32 * 4)
    }

    /// Joue à fond les remplacements de rang `part`, `part + of`…
    pub(super) fn duos(&self, rivals: &[(usize, &Build)], part: usize, of: usize) -> Vec<(usize, Verdict)> {
        let (ctx, builds, fight, base) = (self.ctx, self.builds, self.bench.fight, &self.base);
        let mine: Vec<usize> = (part..rivals.len()).step_by(of).collect();
        parallel(&mine, |&k| {
            let p = ctx.with(builds, &rivals[k]).and_then(|t| Bench::new(fight, ctx.data.library).play(&t));
            (k, p.map(|p| (p.clear, agree(&p, base))))
        })
    }

    /// Remplacements d'équipiers par d'autres personnages du joueur.
    fn swaps(&mut self, roster: &[Build], shares: &[Share]) {
        let (rivals, sorted) = self.rivals(roster);
        let known = gather(shares, rivals.len(), |s| s.swaps.clone());
        let played = known.unwrap_or_else(|| self.duos(&rivals, 0, 1).into_iter().map(|x| x.1).collect());
        self.bench.count.set(self.bench.count.get() + sorted + rivals.len() as u32 * 50);
        for ((i, b), r) in rivals.into_iter().zip(played) {
            // Changer d'équipier demande un gain net : 5 % au moins.
            if let Some(r) = r.filter(|r| self.gain(r.0) >= 0.05) {
                self.keep(i, Change::Swap { out: self.builds[i].character, r#in: b.character }, Effort::Now, r);
            }
        }
    }

    /// Une part de l'analyse, pour la partager. La première s'occupe aussi du
    /// point de départ des chances de victoire.
    pub(super) fn share(&mut self, roster: &[Build], part: usize, of: usize) -> Share {
        self.prepare(roster);
        let start = (part == 0).then(|| Start::play(&Duel { fight: self.bench.fight, lib: self.ctx.data.library, team: &self.team }));
        let rivals = self.rivals(roster).0;
        Share { tries: self.tries(part, of), swaps: self.duos(&rivals, part, of), start }
    }

    pub(super) fn findings(&mut self, node: &Node) -> Vec<Finding> {
        let mut out = Vec::new();
        let o = &self.base.outcome;
        let carry = self.base.style.carry;
        let id = self.builds[carry].character;
        let el = self.team[carry].element as usize;
        // Élément : comparé aux ennemis qui ont le plus de PV.
        let mut total = 0.0;
        let mut hard = 0.0;
        for f in node.waves.iter().flat_map(|w| &w.foes) {
            if let Some(m) = self.ctx.rotations.monsters.get(&f.0) {
                let hp = self.ctx.rotations.life(f);
                total += hp;
                if !m.weak.contains(&(el as u8)) && m.res[el] > 0.0 {
                    hard += hp;
                }
            }
        }
        let share = hard / f64::max(total, 1.0);
        if share >= 0.5 {
            out.push(Finding::Element { character: id, resisted: share });
        }
        let t = &o.allies[carry];
        if o.sp_starved * 4 > t.turns.max(1) {
            out.push(Finding::Starved { character: id, turns: o.sp_starved, of: t.turns });
        }
        if !self.team.iter().any(|f| f.role == Role::Sustain) {
            out.push(Finding::Unprotected);
        }
        if o.breaks > 0 {
            out.push(Finding::Broken { share: o.broken_share, breaks: o.breaks });
        }
        // Façon de jouer : comparée à l'inverse, toutes choses égales.
        let s = self.base.style;
        if s.hold {
            let alt = self.bench.with(&self.team, Style { hold: false, ..s });
            let gain = 1.0 - self.base.clear / alt.clear;
            if gain >= 0.02 {
                out.push(Finding::HoldUltimates { character: id, gain });
            }
        }
        if s.reserve > 0.0 {
            let alt = self.bench.with(&self.team, Style { reserve: 0.0, ..s });
            let gain = 1.0 - self.base.clear / alt.clear;
            if gain >= 0.02 {
                out.push(Finding::SavePoints { character: id, points: s.reserve as u32, gain });
            }
        } else {
            let o = &self.base.outcome;
            let turns: u32 = o.allies.iter().map(|a| a.turns).sum();
            if o.sp_wasted > 0.35 * turns as f64 && o.sp_wasted > 5.0 {
                out.push(Finding::Wasted { points: o.sp_wasted });
            }
        }
        out
    }
}

pub(super) fn has_point(traces: &HashMap<u32, u32>, id: u32) -> bool {
    [id, id % 10_000_000, id + 10_000_000].iter().any(|k| traces.get(k).is_some_and(|v| *v > 0))
}

/// Le Pionnier et les deux Mars ne peuvent pas doubler dans une équipe.
pub(super) fn twin(ids: &HashSet<u32>, id: u32) -> bool {
    let person = |i: u32| match i {
        8001..=8099 => 8000,
        1001 | 1224 => 1001,
        i => i,
    };
    ids.iter().any(|i| person(*i) == person(id))
}
