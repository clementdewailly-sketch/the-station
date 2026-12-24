//! Répartition des équipes du compte entre les combats d'un mode.

use serde::Deserialize;

use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamResult {
    pub team: Vec<u32>,
    pub clear: f64,
    pub choice: Option<u32>,
    /// Part des combats gagnés avec de vrais tirages, parmi les équipes les plus rapides.
    pub wins: Option<f64>,
    /// Ce qui classe les équipes : temps moyen, alourdi par les défaites.
    cost: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodePlan {
    /// Meilleures équipes pour ce combat, sans tenir compte des autres combats.
    pub ranked: Vec<TeamResult>,
    /// Équipe retenue pour que chaque personnage ne serve qu'une fois.
    pub pick: Option<usize>,
}

impl Context<'_> {
    /// Équipes jouables avec les personnages du joueur : celles des guides, et
    /// celles qu'il joue déjà.
    pub fn candidates(&self, roster: &[Build], played: &[Vec<u32>]) -> Vec<Vec<u32>> {
        let have: HashSet<u32> = roster.iter().map(|b| b.character).collect();
        let role = |id: u32| {
            self.data.library.scripts.get(&(crate::combat::lang::Kind::Character, id)).map(|s| s.role).unwrap_or_default()
        };
        let mut sustains: Vec<&Build> = roster.iter().filter(|b| role(b.character) == Role::Sustain).collect();
        sustains.sort_by_key(|b| std::cmp::Reverse(b.level));
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let mut add = |t: Vec<u32>| {
            let mut k = t.clone();
            k.sort_unstable();
            k.dedup();
            if k.len() == 4 && seen.insert(k) {
                out.push(t);
            }
        };
        for t in played {
            if t.iter().all(|i| have.contains(i)) {
                add(t.clone());
            }
        }
        for t in self.kits.pack.characters.iter().flat_map(|c| &c.teams) {
            let ids: Vec<u32> = t.iter().map(|m| m.id).collect();
            let missing: Vec<usize> = (0..ids.len()).filter(|&i| !have.contains(&ids[i])).collect();
            match missing.as_slice() {
                [] => add(ids),
                // Un seul absent : on essaie les personnages du joueur au même rôle.
                [i] => {
                    let r = role(ids[*i]);
                    for b in roster.iter().filter(|b| {
                        let x = role(b.character);
                        b.level >= 60 && (x == r || (r == Role::Sub && x == Role::Support))
                    }) {
                        let mut t = ids.clone();
                        t[*i] = b.character;
                        add(t);
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Classe les équipes sur chaque combat d'une rotation, puis les répartit.
    /// `distinct` : nombre de combats, au début, qui se partagent les personnages.
    /// `ranked` : le classement de chaque combat, s'il a été fait à part.
    pub fn assign(&self, nodes: &[Node], roster: &[Build], played: &[Vec<u32>], distinct: usize, ranked: Option<Vec<NodePlan>>) -> Vec<NodePlan> {
        let ranked = ranked.filter(|r| r.len() == nodes.len());
        let mut plans = ranked.unwrap_or_else(|| self.rank(nodes, roster, &self.candidates(roster, played)));
        settle(&mut plans, distinct);
        for p in &mut plans {
            let keep = p.pick.map_or(5, |i| (i + 1).max(5));
            p.ranked.truncate(keep);
        }
        plans
    }

    /// Joue ces équipes sur chaque combat et les classe, sans les répartir.
    pub fn rank(&self, nodes: &[Node], roster: &[Build], teams: &[Vec<u32>]) -> Vec<NodePlan> {
        let by_id: HashMap<u32, &Build> = roster.iter().map(|b| (b.character, b)).collect();
        let build = |t: &[u32]| -> Option<Vec<Build>> { t.iter().map(|i| by_id.get(i).map(|b| (*b).clone())).collect() };
        // Premier tri rapide de toutes les équipes, réparti sur les cœurs.
        // Les attaques simplifiées des ennemis suffisent à ce stade.
        let plain = Rotations { book: None, ..self.rotations.clone() };
        let fights: Vec<Fight> =
            nodes.iter().map(|n| plain.fight(n, n.choices.first().copied(), self.data.library)).collect();
        let quick: Vec<Vec<f64>> = parallel(teams, |t| {
            let f = build(t).and_then(|b| self.team(&b));
            fights
                .iter()
                .map(|x| f.as_ref().map_or(f64::MAX, |f| Bench::new(x, self.data.library).quick(f)))
                .collect()
        });
        let jobs = self.shortlist(teams, &quick, nodes.len(), 30);
        let done = parallel(&jobs, |&(n, t)| {
            let (p, choice, _) = self.play(&nodes[n], &build(&teams[t])?)?;
            Some((TeamResult { team: teams[t].clone(), clear: p.clear, choice, wins: None, cost: p.clear }, p.style))
        });
        let mut found: Vec<Vec<(TeamResult, Style)>> = nodes.iter().map(|_| Vec::new()).collect();
        for ((n, _), r) in jobs.iter().zip(done) {
            found[*n].extend(r);
        }
        // Enfin de vrais tirages pour les plus rapides : gagner compte avant tout.
        let mut finals: Vec<(usize, usize)> = Vec::new();
        for (n, l) in found.iter_mut().enumerate() {
            l.sort_by(|a, b| a.0.clear.total_cmp(&b.0.clear));
            // Sans le comportement des ennemis, un tirage n'apprendrait rien de plus.
            if self.rotations.book.is_some() {
                finals.extend((0..l.len().min(FINALISTS)).map(|i| (n, i)));
            }
        }
        let tried = parallel(&finals, |&(n, i)| {
            let (r, style) = &found[n][i];
            let fight = self.rotations.fight(&nodes[n], r.choice, self.data.library);
            let team = self.team(&build(&r.team)?)?;
            Some(Duel { fight: &fight, lib: self.data.library, team: &team }.trial(*style, 24))
        });
        for (&(n, i), t) in finals.iter().zip(tried) {
            if let Some((wins, cost)) = t {
                (found[n][i].0.wins, found[n][i].0.cost) = (Some(wins), cost);
            }
        }
        found
            .into_iter()
            .map(|l| {
                let (mut a, b): (Vec<_>, Vec<_>) = l.into_iter().map(|(r, _)| r).partition(|r| r.wins.is_some());
                a.sort_by(|a, b| a.cost.total_cmp(&b.cost));
                // Les autres équipes restent derrière, au mieux à égalité.
                let worst = a.last().map_or(0.0, |r| r.cost);
                a.extend(b.into_iter().map(|r| TeamResult { cost: r.cost.max(worst), ..r }));
                NodePlan { ranked: a, pick: None }
            })
            .collect()
    }
}

impl Context<'_> {
    /// Équipes à essayer vraiment sur chaque combat, d'après le tri rapide. Elles
    /// restent variées : trois au plus autour du même attaquant.
    fn shortlist(&self, teams: &[Vec<u32>], quick: &[Vec<f64>], nodes: usize, keep: usize) -> Vec<(usize, usize)> {
        let role = |id: &u32| {
            self.data.library.scripts.get(&(crate::combat::lang::Kind::Character, *id)).map(|s| s.role).unwrap_or_default()
        };
        let mut jobs = Vec::new();
        for n in 0..nodes {
            let mut q: Vec<usize> = (0..teams.len()).filter(|&t| quick[t][n] < f64::MAX).collect();
            q.sort_by(|a, b| quick[*a][n].total_cmp(&quick[*b][n]));
            let mut seen: HashMap<Vec<u32>, u32> = HashMap::new();
            let mut kept = 0;
            for t in q {
                let mut core: Vec<u32> = teams[t].iter().filter(|i| role(i) == Role::Dps).copied().collect();
                core.sort_unstable();
                let k = seen.entry(core).or_insert(0);
                *k += 1;
                if *k <= 3 {
                    jobs.push((n, t));
                    kept += 1;
                }
                if kept >= keep {
                    break;
                }
            }
        }
        jobs
    }

    /// Comme `rank`, pour comparer des dizaines de personnages : moins d'équipes
    /// essayées à fond, sur le seul effet au choix qui leur va le mieux. `fights` :
    /// chaque combat, avec chacun de ses effets ; `bar` : le temps à battre.
    pub fn scout(&self, fights: &[Vec<(Option<u32>, Fight)>], bar: &[f64], roster: &[Build], teams: &[Vec<u32>]) -> Vec<NodePlan> {
        let by_id: HashMap<u32, Option<Fighter>> =
            roster.iter().map(|b| (b.character, fighter(self.data, b))).collect();
        let build = |t: &[u32]| -> Option<Vec<Fighter>> { t.iter().map(|i| by_id.get(i).cloned().flatten()).collect() };
        let built: Vec<Option<Vec<Fighter>>> = teams.iter().map(|t| build(t)).collect();
        let seen: Vec<Vec<Option<(f64, Style)>>> = parallel(&built, |f| {
            fights
                .iter()
                .zip(bar)
                .map(|(x, b)| f.as_ref().and_then(|f| Bench::new(&x[0].1, self.data.library).glance(f, b * HOPELESS)))
                .collect()
        });
        // Bien plus lente que ce que le joueur a déjà : inutile d'aller plus loin.
        let quick: Vec<Vec<f64>> = seen
            .iter()
            .map(|t| t.iter().zip(bar).map(|(x, b)| x.map_or(f64::MAX, |(q, _)| if q > b * HOPELESS { f64::MAX } else { q })).collect())
            .collect();
        let jobs = self.shortlist(teams, &quick, fights.len(), SCOUTED);
        let done = parallel(&jobs, |&(n, t)| {
            let (team, (_, style)) = (built[t].as_ref()?, seen[t][n]?);
            let (choice, fight) = match fights[n].as_slice() {
                [one] => one,
                many => {
                    let mut top = (f64::INFINITY, many.first()?);
                    for x in many {
                        let t = Bench::new(&x.1, self.data.library).once(team, style, top.0);
                        if t < top.0 {
                            top = (t, x);
                        }
                    }
                    top.1
                }
            };
            let (choice, bench) = (*choice, Bench::new(fight, self.data.library));
            let ways = bench.quickest(team, styles(team), 2, f64::INFINITY);
            // La moyenne des variantes ne sert qu'aux équipes qui peuvent compter.
            let clear = if ways[0].0 > bar[n] * CLOSE {
                ways[0].0
            } else {
                bench.best(team, &[ways[0].1, ways[ways.len() - 1].1])?.clear
            };
            Some(TeamResult { team: teams[t].clone(), clear, choice, wins: None, cost: clear })
        });
        let mut plans: Vec<NodePlan> = fights.iter().map(|_| NodePlan { ranked: Vec::new(), pick: None }).collect();
        for ((n, _), r) in jobs.iter().zip(done) {
            plans[*n].ranked.extend(r);
        }
        plans
    }
}

/// Retient une équipe par combat ; les `distinct` premiers se partagent les personnages.
pub fn settle(plans: &mut [NodePlan], distinct: usize) {
    pick(&mut plans[..distinct]);
    for p in &mut plans[distinct..] {
        p.pick = (!p.ranked.is_empty()).then_some(0);
    }
}

/// Répartition qui minimise le temps total, sans personnage en double.
fn pick(plans: &mut [NodePlan]) {
    fn go(plans: &[NodePlan], n: usize, used: &mut Vec<u32>, cost: f64, now: &mut Vec<Option<usize>>, best: &mut (f64, Vec<Option<usize>>)) {
        if cost >= best.0 {
            return;
        }
        if n == plans.len() {
            *best = (cost, now.clone());
            return;
        }
        for (i, t) in plans[n].ranked.iter().enumerate() {
            if t.team.iter().any(|c| used.contains(c)) {
                continue;
            }
            let k = used.len();
            used.extend(&t.team);
            now.push(Some(i));
            go(plans, n + 1, used, cost + t.cost, now, best);
            now.pop();
            used.truncate(k);
        }
        // Aucune équipe : très coûteux, seulement en dernier recours.
        now.push(None);
        go(plans, n + 1, used, cost + 100_000.0, now, best);
        now.pop();
    }
    let mut best = (f64::MAX, vec![None; plans.len()]);
    go(plans, 0, &mut Vec::new(), 0.0, &mut Vec::new(), &mut best);
    for (p, i) in plans.iter_mut().zip(best.1) {
        p.pick = i;
    }
}
