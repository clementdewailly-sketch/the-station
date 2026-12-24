//! Page des succès : chaque rangée montre le titre, la description et, à droite,
//! l'avancement. Un succès n'est retenu que si sa rangée dit qu'il est accompli.
//!
//! La place exacte des éléments n'est pas supposée : seul compte le fait qu'un
//! titre connu et une marque d'accomplissement soient sur la même rangée.

use super::names::Names;
use super::text::normalize;
use super::Line;

/// Distance verticale entre un titre et la marque de sa rangée, au plus.
const ROW: f32 = 60.0;

/// L'en-tête est celui de la page des succès.
pub fn is_achievements(header: &[Line]) -> bool {
    header.iter().any(|l| l.confidence >= 0.8 && matches!(normalize(&l.text).as_str(), "succes" | "achievements" | "achievement"))
}

/// « 2026/04/12 », ou un mot qui dit que le succès est accompli.
fn is_done(text: &str) -> bool {
    const WORDS: [&str; 10] = [
        "completed", "claimed", "claim", "achieved", "obtained", "termine", "recupere", "recuperer", "obtenu", "accompli",
    ];
    let t = text.trim();
    let date = |t: &str| {
        let parts: Vec<&str> = t.split(['/', '-', '.']).collect();
        parts.len() == 3
            && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
            && parts.iter().map(|p| p.len()).max() == Some(4)
            && parts.iter().filter_map(|p| p.parse::<u32>().ok()).any(|y| (2023..2100).contains(&y))
    };
    // La date suit parfois le mot : « Terminé 2026/04/12 ».
    t.split_whitespace().any(date) || WORDS.contains(&normalize(t).as_str())
}

/// Succès accomplis visibles à l'écran.
pub fn parse_achievements(names: &Names, lines: &[Line]) -> Vec<u32> {
    let titles: Vec<(&Line, u32)> = lines
        .iter()
        .filter(|l| l.confidence >= 0.8)
        .filter_map(|l| Some((l, names.achievement(&l.text)?)))
        .collect();
    let mut out: Vec<u32> = lines
        .iter()
        .filter(|l| l.confidence >= 0.8 && is_done(&l.text))
        .filter_map(|mark| {
            let gap = |t: &Line| (t.y - mark.y).abs();
            let mut row: Vec<&(&Line, u32)> =
                titles.iter().filter(|(t, _)| gap(t) <= ROW && mark.left() > t.x + t.w / 2.0).collect();
            row.sort_by(|a, b| gap(a.0).total_cmp(&gap(b.0)));
            // À égale distance de deux titres, on ne tranche pas.
            match row.as_slice() {
                [only] => Some(only.1),
                [first, second, ..] if gap(second.0) - gap(first.0) > 20.0 => Some(first.1),
                _ => None,
            }
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}
