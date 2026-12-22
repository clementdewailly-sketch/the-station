//! Équipe affichée en jeu : les quatre noms à droite de l'écran, pendant
//! l'exploration (y compris dans les étages des modes de fin de jeu, avant
//! d'engager le combat).

use super::{Line, Names};

/// Personnages possibles pour chaque place, dans l'ordre de l'écran. Il y en a
/// plusieurs quand le nom seul ne suffit pas (voies du Pionnier et de March 7th).
pub type Lineup = Vec<Vec<u32>>;

const TEAM_SIZE: usize = 4;
/// Écart vertical entre deux lignes d'un même nom, au plus.
const SAME_NAME: f32 = 45.0;

/// Reconnaît l'équipe, seulement si les quatre noms sont sûrs.
pub fn parse_lineup(names: &Names, lines: &[Line], female: bool) -> Option<Lineup> {
    let mut lines: Vec<&Line> =
        lines.iter().filter(|l| l.confidence >= 0.7 && l.text.chars().filter(|c| c.is_alphabetic()).count() >= 2).collect();
    lines.sort_by(|a, b| a.y.total_cmp(&b.y));

    // Les noms longs tiennent sur plusieurs lignes, alignées à droite.
    let right = |l: &Line| l.x + l.w / 2.0;
    let mut groups: Vec<Vec<&Line>> = Vec::new();
    for l in lines {
        match groups.last_mut() {
            Some(g) if l.y - g[g.len() - 1].y < SAME_NAME => g.push(l),
            _ => groups.push(vec![l]),
        }
    }
    if groups.len() != TEAM_SIZE || groups.iter().flatten().any(|l| (right(l) - right(groups[0][0])).abs() > 40.0) {
        return None;
    }
    // Les places sont régulièrement espacées.
    let bottoms: Vec<f32> = groups.iter().map(|g| g[g.len() - 1].y).collect();
    let step = (bottoms[TEAM_SIZE - 1] - bottoms[0]) / (TEAM_SIZE - 1) as f32;
    if bottoms.windows(2).any(|p| ((p[1] - p[0]) / step - 1.0).abs() > 0.25) {
        return None;
    }

    let team: Lineup = groups
        .iter()
        .map(|g| names.on_team(&g.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join(" "), female))
        .collect::<Option<_>>()?;
    let distinct = (1..team.len()).all(|i| !team[..i].contains(&team[i]));
    distinct.then_some(team)
}

/// Équipes du dernier défi : les plus récentes, sans personnage en commun
/// (un personnage ne joue que dans une équipe), remises dans l'ordre de jeu.
pub fn teams_of_run(seen: &[Lineup], count: usize) -> Vec<Lineup> {
    let mut out: Vec<Lineup> = Vec::new();
    for team in seen.iter().rev() {
        if out.len() == count || team.iter().any(|c| out.iter().any(|t| t.contains(c))) {
            break;
        }
        out.push(team.clone());
    }
    out.reverse();
    out
}
