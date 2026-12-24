//! Écran de résultat des modes de fin de jeu.

use serde::{Deserialize, Serialize};

use super::sheet::MIN_CONFIDENCE;
use super::text::{best, contains, integer, normalize, similarity, trailing_integer};
use super::Line;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndgameMode {
    MemoryOfChaos,
    PureFiction,
    ApocalypticShadow,
    AnomalyArbitration,
}

impl EndgameMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MemoryOfChaos => "memory_of_chaos",
            Self::PureFiction => "pure_fiction",
            Self::ApocalypticShadow => "apocalyptic_shadow",
            Self::AnomalyArbitration => "anomaly_arbitration",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        [Self::MemoryOfChaos, Self::PureFiction, Self::ApocalypticShadow, Self::AnomalyArbitration]
            .into_iter()
            .find(|m| m.as_str() == s)
    }
}

const MODE_WORDS: &[(&str, EndgameMode)] = &[
    ("memoire du chaos", EndgameMode::MemoryOfChaos),
    ("memory of chaos", EndgameMode::MemoryOfChaos),
    ("salle oubliee", EndgameMode::MemoryOfChaos),
    ("forgotten hall", EndgameMode::MemoryOfChaos),
    ("pure fiction", EndgameMode::PureFiction),
    ("fantomes de l'apocalypse", EndgameMode::ApocalypticShadow),
    ("apocalyptic shadow", EndgameMode::ApocalypticShadow),
    ("arbitre de l'instable", EndgameMode::AnomalyArbitration),
    ("anomaly arbitration", EndgameMode::AnomalyArbitration),
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EndgameResult {
    pub mode: EndgameMode,
    pub success: bool,
    /// Étage ou niveau, quand il est écrit.
    pub stage: Option<u32>,
    pub cycles: Option<u32>,
    pub score: Option<u32>,
    /// Scores ou cycles par nœud, dans l'ordre.
    pub nodes: Vec<u32>,
}

/// Meilleurs résultats passés, affichés à côté de celui du défi.
const RECORDS: &[&str] = &["meilleur", "record", "best", "highest"];

/// « Niveau 12 », « Stage 12 », « Difficulté IV » : le numéro seul après le mot.
fn level(text: &str) -> Option<u32> {
    let (word, n) = text.trim().trim_end_matches([')', ':']).rsplit_once(' ')?;
    let word = normalize(word);
    if !["niveau", "stage", "difficulte", "difficulty", "etage", "floor"].iter().any(|w| word.ends_with(w)) {
        return None;
    }
    const ROMAN: [&str; 5] = ["I", "II", "III", "IV", "V"];
    integer(n).or_else(|| ROMAN.iter().position(|r| *r == n).map(|i| i as u32 + 1))
}

/// Bandeau de fin de défi : réussi (`true`) ou non.
pub fn result_title(lines: &[Line]) -> Option<bool> {
    const TITLES: &[(&str, bool)] = &[
        ("defireussi", true),
        ("defitermine", true),
        // Titre neutre du jeu : un échec s'y dit « Challenge Failed ».
        ("challengeended", true),
        ("findudefi", true),
        ("combatgagne", true),
        ("challengecompleted", true),
        ("challengecomplete", true),
        ("battlewon", true),
        ("echecdudefi", false),
        ("defiperdu", false),
        ("challengefailed", false),
    ];
    lines
        .iter()
        .filter(|l| l.confidence >= 0.8)
        .find_map(|l| best(&l.text, TITLES.iter().copied(), 0.85))
}

/// Interprète l'écran complet. Les combats ordinaires sont ignorés : il faut
/// qu'un mode de fin de jeu soit nommé quelque part à l'écran, ou à défaut
/// `last_mode`, le dernier mode ouvert, avec un nombre de cycles ou un score.
pub fn parse_result(lines: &[Line], last_mode: Option<EndgameMode>) -> Option<EndgameResult> {
    let success = result_title(lines)?;
    let sure: Vec<&Line> = lines.iter().filter(|l| l.confidence >= MIN_CONFIDENCE).collect();
    let mode = mode_on_screen(lines);

    let after = |words: &[&str]| -> Option<u32> {
        let label = sure
            .iter()
            .find(|l| words.iter().any(|w| contains(&l.text, w)) && !RECORDS.iter().any(|r| contains(&l.text, r)))?;
        trailing_integer(&label.text).or_else(|| {
            // Valeur à droite du libellé, ou juste en dessous.
            sure.iter()
                .filter(|l| !std::ptr::eq(**l, *label))
                .filter_map(|l| {
                    let (dx, dy) = (l.x - label.x, l.y - label.y);
                    let right = dy.abs() < 25.0 && dx > 0.0 && dx < 700.0;
                    let below = dx.abs() < 120.0 && dy > 0.0 && dy < 90.0;
                    (right || below).then_some((dx.abs() + dy.abs(), integer(&l.text)?))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, n)| n)
        })
    };
    let cycles = after(&["cycles utilises", "cycles used"]).filter(|c| *c <= 60);
    let score = after(&["score total", "total score", "score final", "final score"])
        .or_else(|| after(&["score actuel", "current score"]));
    // « Nœud 1 », avec ou sans sa valeur sur la même ligne. Le numéro, petit,
    // n'est pas toujours lu : c'est l'ordre à l'écran qui compte.
    let mut labels: Vec<&Line> = sure
        .iter()
        .copied()
        .filter(|l| {
            let t = normalize(l.text.split(':').next().unwrap_or(""));
            let word = t.trim_end_matches(|c: char| c.is_ascii_digit());
            ["noeud", "node"].iter().any(|w| similarity(word, w) >= 0.75)
        })
        .collect();
    labels.sort_by(|a, b| if (a.y - b.y).abs() > 25.0 { a.y.total_cmp(&b.y) } else { a.x.total_cmp(&b.x) });
    let nodes: Vec<u32> = labels
        .iter()
        .take(3)
        .map_while(|label| {
            let own = label.text.split_once(':').and_then(|(_, v)| integer(v));
            own.or_else(|| {
                sure.iter()
                    .filter(|l| (l.y - label.y).abs() < 25.0 && l.x > label.x)
                    .filter_map(|l| Some((l.x, integer(&l.text)?)))
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .map(|(_, v)| v)
            })
        })
        .collect();
    if cycles.is_none() && score.is_none() && nodes.is_empty() {
        return None;
    }
    let mode = mode.or(last_mode)?;
    let stage = sure.iter().find_map(|l| {
        let t = &l.text;
        let named = MODE_WORDS.iter().any(|(w, _)| contains(t, w));
        named.then(|| trailing_integer(t)).flatten().or_else(|| level(t)).filter(|n| (1..=12).contains(n))
    });
    Some(EndgameResult { mode, success, stage, cycles, score, nodes })
}

/// Mode nommé à l'écran, s'il n'y en a qu'un.
pub fn mode_on_screen(lines: &[Line]) -> Option<EndgameMode> {
    let mut found = lines
        .iter()
        .filter(|l| l.confidence >= MIN_CONFIDENCE)
        .filter_map(|l| MODE_WORDS.iter().find(|(w, _)| contains(&l.text, w)).map(|(_, m)| *m));
    let first = found.next()?;
    found.all(|m| m == first).then_some(first)
}
