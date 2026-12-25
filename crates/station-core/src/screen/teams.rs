//! Pages qui mènent aux équipes : le téléphone du jeu et la composition
//! d'équipe, où le joueur garde ses équipes par emplacement numéroté.

use super::{text::normalize, zone, Anchor, Line, Lineup, Names, Who, Zone};

/// Icônes du téléphone, sans la barre latérale (réglages, quitter le jeu).
pub const MENU: Zone = zone(1270.0, 300.0, 525.0, 660.0, Anchor::Right);
/// Noms et voies des quatre places, sur la page de composition d'équipe.
pub const TEAM_MEMBERS: Zone = zone(110.0, 725.0, 1690.0, 160.0, Anchor::Center);

const MIN_CONFIDENCE: f32 = 0.7;

/// Icône du téléphone utile à l'import.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    Characters,
    Teams,
}

/// Icônes trouvées sur le téléphone, avec le centre de leur nom. Rien si l'écran
/// n'est pas le téléphone : un nom seul ne le prouve pas.
pub fn menu_tiles(lines: &[Line]) -> Vec<(Tile, f32, f32)> {
    const OTHERS: [&str; 16] = [
        "inventory", "missions", "warp", "navigation", "messages", "tutorials", "synthesize", "friends", "assignments",
        "inventaire", "tutoriels", "synthese", "synthetiser", "amis", "affectations", "outilsdejeu",
    ];
    let texts: Vec<(String, &Line)> =
        lines.iter().filter(|l| l.confidence >= MIN_CONFIDENCE).map(|l| (normalize(&l.text), l)).collect();
    if texts.iter().filter(|(t, _)| OTHERS.contains(&t.as_str())).count() < 3 {
        return Vec::new();
    }
    let tile = |t: &str| match t {
        "characters" | "personnages" | "persos" => Some(Tile::Characters),
        // « Composition d'équipe » peut tenir sur deux lignes.
        "teamlineup" | "equipe" | "composition" | "compositiondequipe" | "formationdequipe" | "formation" => Some(Tile::Teams),
        _ => None,
    };
    let mut out: Vec<(Tile, f32, f32)> = Vec::new();
    for (t, l) in texts {
        if let Some(tile) = tile(&t).filter(|t| out.iter().all(|(o, ..)| o != t)) {
            out.push((tile, l.x, l.y));
        }
    }
    out
}

/// L'en-tête est celui de la composition d'équipe.
pub fn is_team_page(header: &[Line]) -> bool {
    header.iter().any(|l| l.confidence >= 0.8 && matches!(normalize(&l.text).as_str(), "team" | "equipe"))
}

/// Nom donné à l'équipe, sous le titre de la page.
pub fn team_name(header: &[Line]) -> Option<String> {
    let title = header.iter().find(|l| matches!(normalize(&l.text).as_str(), "team" | "equipe"))?;
    let below = |l: &&Line| l.confidence >= MIN_CONFIDENCE && (15.0..50.0).contains(&(l.y - title.y));
    let text = header.iter().filter(below).min_by(|a, b| a.x.total_cmp(&b.x))?.text.trim();
    // Une barre verticale précède le nom ; elle se lit parfois comme une lettre.
    let name = ["| ", "I ", "l ", "|"].iter().find_map(|bar| text.strip_prefix(bar)).unwrap_or(text);
    let name = name.trim_matches(|c: char| c == '·' || c.is_whitespace()).replace(" ·", " ");
    (!name.is_empty()).then_some(name)
}

/// Équipe d'un emplacement, de gauche à droite. Vide si rien n'est écrit aux
/// quatre places ; `None` si quelque chose y est écrit sans être sûr.
pub fn parse_game_team(names: &Names, lines: &[Line], female: bool) -> Option<Lineup> {
    let mut paths: Vec<(&Line, &str)> = lines
        .iter()
        .filter(|l| l.confidence >= MIN_CONFIDENCE)
        .filter_map(|l| Some((l, names.path(&l.text)?)))
        .collect();
    paths.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
    // Chaque membre a son niveau devant son nom : autant de voies que de niveaux.
    let levels = lines.iter().filter(|l| l.text.trim().parse::<u32>().is_ok_and(|n| (1..=99).contains(&n))).count();
    let words = lines.iter().filter(|l| l.confidence >= MIN_CONFIDENCE && normalize(&l.text).len() > 3).count();
    if levels > paths.len() || paths.is_empty() && words > 0 || paths.len() > 4 {
        return None;
    }
    let member = |(line, path): &(&Line, &str)| {
        let above = |l: &&Line| (18.0..55.0).contains(&(line.y - l.y)) && (-15.0..50.0).contains(&(line.left() - l.left()));
        let name = lines.iter().filter(|l| l.confidence >= MIN_CONFIDENCE).find(above)?;
        Some(vec![match names.character(path, &name.text)? {
            Who::Character(id) => id,
            // Ici, seul le Pionnier porte un nom choisi par le joueur.
            Who::MaybeTrailblazer { path, .. } => names.trailblazer_id(&path, female)?,
        }])
    };
    let team: Lineup = paths.iter().map(member).collect::<Option<_>>()?;
    let distinct = (1..team.len()).all(|i| !team[..i].contains(&team[i]));
    distinct.then_some(team)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, left: f32, y: f32) -> Line {
        let w = text.len() as f32 * 12.0;
        Line { text: text.into(), x: left + w / 2.0, y, w, h: 30.0, confidence: 0.95 }
    }

    #[test]
    fn the_phone_is_recognized_by_several_names() {
        let mut lines = vec![line("Characters", 1674.0, 666.0), line("Team Lineup", 1285.0, 925.0), line("Warp", 1572.0, 666.0)];
        assert!(menu_tiles(&lines).is_empty());
        lines.extend([line("Inventory", 1424.0, 925.0), line("Missions", 1557.0, 925.0)]);
        let tiles: Vec<Tile> = menu_tiles(&lines).iter().map(|t| t.0).collect();
        assert_eq!(tiles, [Tile::Characters, Tile::Teams]);
    }

    #[test]
    fn the_team_name_loses_its_bar() {
        for text in ["I Team ·Evernight", "| Team Evernight", "Team Evernight"] {
            let header = [line("Team", 104.0, 51.0), line(text, 106.0, 80.0)];
            assert!(is_team_page(&header));
            assert_eq!(team_name(&header).as_deref(), Some("Team Evernight"));
        }
        assert_eq!(team_name(&[line("Team", 104.0, 51.0)]), None);
    }
}
