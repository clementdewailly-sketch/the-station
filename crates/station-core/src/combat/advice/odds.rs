//! Conseils pour gagner plus souvent, et conseils à appliquer ensemble.

use serde::Deserialize;

use super::*;

/// Façon de jouer retenue avec de vrais tirages, et les combats qui la mesurent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Start {
    style: Style,
    /// La même, avec le moment des ultimes affiné pour cet équipement : celle des combats montrés.
    tuned: Style,
    bouts: Vec<Bout>,
}

impl Start {
    pub(super) fn play(duel: &Duel) -> Self {
        let (style, cost) = duel.style();
        let many = |style| duel.many(style, FIRST..=FIRST + PROOF - 1);
        let bouts = many(style);
        // Déjà sûre de gagner : ces conseils-là ne regardent pas la vitesse.
        if bouts.iter().filter(|b| b.won).count() as f64 >= SAFE * PROOF as f64 {
            return Self { style, tuned: style, bouts };
        }
        let tuned = duel.polish(style, cost);
        Self { style, tuned, bouts: if tuned == style { bouts } else { many(tuned) } }
    }
}

/// Premier tirage des combats de mesure.
const FIRST: u64 = 5001;

impl Context<'_> {
    /// Chances de victoire, et changements qui les améliorent nettement. Les
    /// essais partent de ce qui fait perdre : les personnages qui tombent, le
    /// soigneur, puis le manque de dégâts.
    pub(super) fn odds(&self, bench: &Bench, builds: &[Build], team: &[Fighter], advices: &[Advice], roster: &[Build], start: Option<Start>) -> (Odds, u32) {
        let (d, fight) = (self.data, bench.fight);
        let start = start.filter(|s| s.bouts.len() as u64 == PROOF);
        let Start { style, tuned, bouts: base } = start.unwrap_or_else(|| Start::play(&Duel { fight, lib: d.library, team }));
        let seeds: Vec<u64> = (FIRST..FIRST + PROOF).collect();
        let share = |l: &[Bout]| l.iter().filter(|b| b.won).count() as f64 / l.len().max(1) as f64;
        let wins = share(&base);
        let mut odds = Odds { wins, done: base.iter().map(|b| b.done).sum::<f64>() / base.len() as f64, rescues: Vec::new() };
        let mut count = 400 + PROOF as u32;
        if wins >= SAFE {
            return (odds, count);
        }
        let mut jobs: Vec<Job> = Vec::new();
        let mut push = |ally: usize, change: Change, effort: Effort| {
            let mut b = builds[ally].clone();
            if !jobs.iter().any(|j| j.ally == ally && j.change == change) && (lend(roster, &mut b, &change) || apply(d, &mut b, &change)) {
                jobs.push(Job { ally, build: b, change, effort });
            }
        };
        for a in advices.iter().take(8) {
            if let Some(i) = builds.iter().position(|b| b.character == a.character) {
                push(i, a.change.clone(), a.effort);
            }
        }
        for (i, b) in builds.iter().enumerate() {
            let falls = base.iter().filter(|x| x.falls.iter().any(|f| f.ally == i)).count() as f64 / base.len() as f64;
            let sustain = team[i].role == Role::Sustain;
            if falls < 0.1 && !sustain || b.assumed {
                continue;
            }
            for r in &b.relics {
                let full = if r.rarity >= 5 { 15 } else { 12 };
                if r.level < full {
                    push(i, Change::RelicLevel { slot: r.slot.clone(), from: r.level, to: full }, Effort::Materials);
                }
                let wants: &[&str] = match (r.slot.as_str(), sustain) {
                    ("body", true) => &["HealRatioBase", "HPAddedRatio", "DefenceAddedRatio"],
                    ("feet", true) => &["SpeedDelta", "HPAddedRatio", "DefenceAddedRatio"],
                    ("rope", true) => &["SPRatioBase", "HPAddedRatio", "DefenceAddedRatio"],
                    ("body" | "feet" | "sphere" | "rope", _) => &["HPAddedRatio", "DefenceAddedRatio"],
                    _ => &[],
                };
                for to in wants.iter().filter(|to| **to != r.main.0) {
                    let change = Change::MainStat { slot: r.slot.clone(), from: r.main.0.clone(), to: to.to_string() };
                    push(i, change, Effort::Farm);
                }
            }
            for p in ["HPAddedRatio", "DefenceAddedRatio", "SpeedDelta"] {
                let amount = roll(d.catalogue, p) * 4.0;
                push(i, Change::Rolls { property: p.into(), rolls: 4, amount }, Effort::Farm);
            }
        }
        // Un autre équipier : un second protecteur, ou un protecteur différent.
        let role = |id: u32| d.library.scripts.get(&(crate::combat::lang::Kind::Character, id)).map(|s| s.role);
        let ids: HashSet<u32> = builds.iter().map(|b| b.character).collect();
        for (i, old) in builds.iter().enumerate().filter(|(i, _)| *i != style.carry) {
            let others: HashSet<u32> = ids.iter().copied().filter(|x| *x != old.character).collect();
            let known = advices.iter().filter_map(|a| match a.change {
                Change::Swap { out, r#in } if out == old.character => Some(r#in),
                _ => None,
            });
            let known: HashSet<u32> = known.collect();
            for b in roster.iter().filter(|b| b.level >= 60 && !ids.contains(&b.character) && !twin(&others, b.character)) {
                if role(b.character) == Some(Role::Sustain) || known.contains(&b.character) {
                    let change = Change::Swap { out: old.character, r#in: b.character };
                    jobs.push(Job { ally: i, build: b.clone(), change, effort: Effort::Now });
                }
            }
        }
        let teams: Vec<Option<Vec<Fighter>>> = jobs
            .iter()
            .map(|j| {
                let mut all = builds.to_vec();
                all[j.ally] = j.build.clone();
                self.team(&all).filter(|t| t.iter().all(|f| f.covered))
            })
            .collect();
        let play = |k: usize, style: Style, seeds: &[u64]| -> Vec<Bout> {
            let Some(team) = &teams[k] else { return Vec::new() };
            let duel = Duel { fight, lib: d.library, team };
            seeds.iter().map(|&s| Bout::new(s, duel.run(style, s, false))).collect()
        };
        // D'abord un tri rapide : victoires, puis dégâts infligés. Le moment affiné des ultimes ne
        // convient pas toujours au nouvel équipement : chaque essai garde la façon qui lui va le mieux.
        let ways = if tuned == style { vec![style] } else { vec![tuned, style] };
        let all: Vec<(usize, Style)> = (0..jobs.len()).filter(|&k| teams[k].is_some()).flat_map(|k| ways.iter().map(move |w| (k, *w))).collect();
        let score = |l: &[Bout]| l.iter().map(|b| if b.won { 2.0 } else { b.done }).sum::<f64>();
        let heat = &seeds[..TRY as usize];
        let floor = score(&base[..TRY as usize]);
        let tried = parallel(&all, |&(k, w)| play(k, w, heat));
        count += all.len() as u32 * TRY as u32;
        let mut left: Vec<(usize, f64, Vec<bool>, Style)> = all
            .into_iter()
            .zip(tried)
            .map(|((k, w), l)| (k, score(&l), l.iter().map(|b| b.won).collect(), w))
            .filter(|x: &(usize, f64, Vec<bool>, Style)| x.1 > floor)
            .collect();
        left.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut seen = HashSet::new();
        left.retain(|x| seen.insert(x.0));
        left.truncate(10);
        // Les combats du tri servent encore : il ne reste qu'à jouer les autres.
        let rest = &seeds[TRY as usize..];
        let pairs: Vec<(usize, Style, u64)> = left.iter().flat_map(|x| rest.iter().map(move |s| (x.0, x.3, *s))).collect();
        let played = parallel(&pairs, |&(k, w, s)| play(k, w, &[s]).pop().is_some_and(|b| b.won));
        count += pairs.len() as u32;
        for (x, more) in left.iter().zip(played.chunks(rest.len())) {
            let won: Vec<bool> = x.2.iter().chain(more).copied().collect();
            let now = won.iter().filter(|w| **w).count() as f64 / won.len() as f64;
            // Mêmes tirages avant et après : seuls comptent les combats qui changent d'issue.
            let up = won.iter().zip(&base).filter(|(w, b)| **w && !b.won).count() as f64;
            let down = won.iter().zip(&base).filter(|(w, b)| !**w && b.won).count() as f64;
            if now - wins >= MIN_WINS && (up - down).powi(2) >= 6.0 * (up + down) {
                let j = &jobs[x.0];
                odds.rescues.push(Rescue {
                    character: builds[j.ally].character,
                    change: j.change.clone(),
                    effort: j.effort,
                    wins: now,
                });
            }
        }
        let worth = |r: &Rescue| (r.wins - wins) / r.effort.cost();
        odds.rescues.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
        // Une seule idée par personnage et par genre, deux équipiers au plus.
        let mut seen: HashMap<(u32, std::mem::Discriminant<Change>), u32> = HashMap::new();
        let mut swaps = 0;
        odds.rescues.retain(|r| {
            if matches!(r.change, Change::Swap { .. }) {
                swaps += 1;
                return swaps <= 2;
            }
            let n = seen.entry((r.character, std::mem::discriminant(&r.change))).or_insert(0);
            *n += 1;
            *n == 1
        });
        odds.rescues.truncate(4);
        (odds, count)
    }

    /// Cumule les premiers conseils tant qu'ils continuent d'aider.
    pub(super) fn plan(&self, bench: &Bench, builds: &[Build], advices: &[Advice], styles: &[Style]) -> Option<Plan> {
        let mut now: Vec<Build> = builds.to_vec();
        let mut steps = Vec::new();
        let mut clear = f64::MAX;
        for (i, a) in advices.iter().enumerate() {
            if steps.len() >= 3 {
                break;
            }
            if matches!(a.change, Change::Swap { .. } | Change::Relic { .. } | Change::Cone { .. }) {
                continue;
            }
            let Some(k) = now.iter().position(|b| b.character == a.character) else { continue };
            let mut next = now.clone();
            if !apply(self.data, &mut next[k], &a.change) {
                continue;
            }
            let team = self.team(&next)?;
            let p = bench.best(&team, styles)?;
            if p.clear < clear.min(a.clear * 1.0001) {
                clear = p.clear;
                now = next;
                steps.push(i);
            }
        }
        (steps.len() >= 2).then_some(Plan { steps, clear })
    }
}
