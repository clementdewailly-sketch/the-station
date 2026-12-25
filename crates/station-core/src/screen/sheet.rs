//! Fiche de personnage : en-tête, résumé, cône, traces, eidolons.

use super::names::{Names, Who};
use super::text::{best, contains, fraction, normalize};
use super::{Line, Stats, EIDOLON_NODES};
use crate::enka::LightConeState;

/// Confiance minimale d'une ligne ; en dessous, c'est une icône ou un décor.
pub(super) const MIN_CONFIDENCE: f32 = 0.5;

/// Onglet de la fiche, d'après le titre de la page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Details,
    LightCone,
    Traces,
    Relics,
    Eidolons,
    Info,
}

/// Mots des onglets, en français et en anglais.
const TAB_WORDS: &[(&str, Tab)] = &[
    ("details", Tab::Details),
    ("conedelumiere", Tab::LightCone),
    ("lightcone", Tab::LightCone),
    ("traces", Tab::Traces),
    ("reliques", Tab::Relics),
    ("relics", Tab::Relics),
    ("eidolons", Tab::Eidolons),
    ("informations", Tab::Info),
    ("information", Tab::Info),
    ("infospersonnage", Tab::Info),
    ("characterinfo", Tab::Info),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    pub who: Who,
    pub tab: Option<Tab>,
    /// Hauteur de la ligne « Voie / Nom ».
    pub y: f32,
}

/// Lit « Voie / Nom » et le titre de l'onglet, en haut à gauche.
pub fn parse_header(names: &Names, lines: &[Line]) -> Option<Header> {
    let lines: Vec<&Line> = lines.iter().filter(|l| l.confidence >= MIN_CONFIDENCE).collect();
    let (at, who) = lines.iter().enumerate().find_map(|(i, l)| Some((i, breadcrumb(names, &l.text)?)))?;
    let tab = lines
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != at)
        .find_map(|(_, l)| TAB_WORDS.iter().find(|(w, _)| contains(&l.text, w)).map(|(_, t)| *t));
    Some(Header { who, tab, y: lines[at].y })
}

fn breadcrumb(names: &Names, text: &str) -> Option<Who> {
    // La barre oblique est parfois lue comme une autre lettre fine.
    let mut cuts: Vec<usize> = text.match_indices(['/', '|', '\\']).map(|(i, _)| i).collect();
    if cuts.is_empty() {
        cuts = text.match_indices([' ', 'I', 'l']).map(|(i, _)| i).collect();
    }
    cuts.into_iter().find_map(|i| {
        let (path, name) = (names.path(&text[..i])?, &text[i + 1..]);
        names.character(path, name.trim_start_matches(['/', '|', '\\', ' ']))
    })
}

/// Vrai si les onglets de la fiche sont visibles : on est sur la page du
/// personnage et non dans une liste de cônes ou de reliques à choisir.
pub fn is_character_page(sidebar: &[Line]) -> bool {
    sidebar_tabs(sidebar).len() >= 3
}

/// Onglets lus à gauche de la fiche, avec leur hauteur.
pub fn sidebar_tabs(sidebar: &[Line]) -> Vec<(Tab, f32)> {
    let mut seen: Vec<(Tab, f32)> = Vec::new();
    for l in sidebar.iter().filter(|l| l.confidence >= MIN_CONFIDENCE) {
        if let Some(t) = best(&l.text, TAB_WORDS.iter().copied(), 0.75) {
            if seen.iter().all(|(s, _)| *s != t) {
                seen.push((t, l.y));
            }
        }
    }
    seen
}

/// Vrai si le bouton d'action propose de retirer l'objet affiché : c'est donc
/// celui que le personnage porte.
pub fn is_worn(action: &[Line]) -> bool {
    const WORDS: &[(&str, bool)] = &[
        ("retirer", true),
        ("desequiper", true),
        ("desinstaller", true),
        ("remove", true),
        ("unequip", true),
        ("equiper", false),
        ("equip", false),
        ("changer", false),
        ("remplacer", false),
        ("switch", false),
        ("replace", false),
        ("ameliorer", false),
        ("enhance", false),
    ];
    action
        .iter()
        .filter(|l| l.confidence >= MIN_CONFIDENCE)
        .any(|l| best(&l.text, WORDS.iter().copied(), 0.8) == Some(true))
}

/// Nombre affiché : valeur (fraction pour un pourcentage) et nature.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shown {
    pub value: f64,
    pub percent: bool,
    /// Chiffre collé après « % » : la pastille du nombre d'améliorations.
    pub badge: Option<u32>,
}

/// Lit une valeur de stat. Refuse tout ce qui n'a pas exactement la forme
/// utilisée par le jeu (« 81.1% », « 3025 », « 104.2 »).
pub(crate) fn parse_value(text: &str) -> Option<Shown> {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let t = t.trim_start_matches(|c: char| !c.is_ascii_digit()).trim_end_matches(|c: char| !c.is_ascii_digit() && c != '%');
    if let Some((n, after)) = t.split_once('%') {
        let n = n.replace(',', ".");
        let (int, dec) = n.split_once('.')?;
        let ok = (1..=3).contains(&int.len()) && dec.len() == 1 && (int.to_owned() + dec).bytes().all(|b| b.is_ascii_digit());
        let badge = match after.len() {
            0 => None,
            1 => Some(after.parse().ok()?),
            _ => return None,
        };
        return ok.then_some(Shown { value: format!("{int}{dec}").parse::<f64>().ok()? / 1000.0, percent: true, badge });
    }
    let parts: Vec<&str> = t.split(['.', ',']).collect();
    if parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let value = match parts.as_slice() {
        [n] if n.len() <= 6 => n.parse().ok()?,
        [n, d] if d.len() == 1 && n.len() <= 3 => format!("{n}.{d}").parse().ok()?,
        [n, d] if d.len() == 3 && n.len() <= 3 => format!("{n}{d}").parse().ok()?,
        _ => return None,
    };
    Some(Shown { value, percent: false, badge: None })
}

/// Séparation entre libellés et valeurs dans le panneau de droite.
pub(super) const PANEL_SPLIT: f32 = 1700.0;

/// Rangées « libellé … valeur » : à gauche et à droite de `split`. Un libellé
/// peut tenir sur deux lignes.
pub(super) fn rows(lines: &[Line], split: f32) -> Vec<(String, Shown, f32)> {
    let mut out = Vec::new();
    // Colonne des pastilles d'amélioration, à droite des valeurs de relique.
    let badge_column = |l: &Line| split == PANEL_SPLIT && l.left() > 1846.0;
    for v in lines.iter().filter(|l| l.confidence >= 0.8 && !badge_column(l)) {
        if v.x < split {
            // Libellé long collé à sa valeur, lus comme une seule ligne.
            let end = v.x + v.w / 2.0;
            let glued = (end > split + 80.0).then(|| v.text.rsplit_once(' ')).flatten();
            if let Some((label, value)) = glued.filter(|(l, _)| normalize(l).len() >= 6) {
                if let Some(shown) = parse_value(value).filter(|_| value.starts_with(|c: char| c.is_ascii_digit())) {
                    out.push((label.to_string(), shown, v.y));
                }
            }
            continue;
        }
        let Some(mut shown) = parse_value(&v.text) else { continue };
        if shown.badge.is_none() {
            shown.badge = lines
                .iter()
                .filter(|l| badge_column(l) && (l.y - v.y).abs() <= 12.0 && l.confidence >= 0.95)
                .find_map(|l| l.text.trim().parse().ok());
        }
        let mut label: Vec<&Line> = lines
            .iter()
            .filter(|l| l.x < split && l.confidence >= MIN_CONFIDENCE && (l.y - v.y).abs() <= 17.0)
            .filter(|l| normalize(&l.text).chars().count() >= 2)
            .collect();
        label.sort_by(|a, b| if (a.y - b.y).abs() > 8.0 { a.y.total_cmp(&b.y) } else { a.x.total_cmp(&b.x) });
        if !label.is_empty() {
            let text = label.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join(" ");
            out.push((text, shown, v.y));
        }
    }
    out.sort_by(|a, b| a.2.total_cmp(&b.2));
    out
}

/// Stats finales affichées sur la fiche : (libellé normalisé, propriété).
const TOTAL_LABELS: &[(&str, &str)] = &[
    ("pv", "MaxHP"),
    ("hp", "MaxHP"),
    ("atq", "Attack"),
    ("atk", "Attack"),
    ("def", "Defence"),
    ("vit", "Speed"),
    ("vitesse", "Speed"),
    ("spd", "Speed"),
    ("chancesdecoupcritique", "CriticalChance"),
    ("chancesdecritique", "CriticalChance"),
    ("tauxcrit", "CriticalChance"),
    ("critrate", "CriticalChance"),
    ("dgtcrit", "CriticalDamage"),
    ("critdmg", "CriticalDamage"),
    ("effetderupture", "BreakDamageAddedRatio"),
    ("breakeffect", "BreakDamageAddedRatio"),
    ("augmdessoinsprodigues", "HealRatio"),
    ("augmentationdessoinsprodigues", "HealRatio"),
    ("soinsprodigues", "HealRatio"),
    ("outgoinghealingboost", "HealRatio"),
    ("tauxderegenerationdenergie", "SPRatio"),
    ("energyregenerationrate", "SPRatio"),
    ("chancesdappliquerdeseffets", "StatusProbability"),
    ("chancesdappdeseffets", "StatusProbability"),
    ("effecthitrate", "StatusProbability"),
    ("resauxeffets", "StatusResistance"),
    ("effectres", "StatusResistance"),
    ("energiemax", "MaxSP"),
    ("maxenergy", "MaxSP"),
    ("allegresse", "ElationDamageAddedRatio"),
    ("lallegresse", "ElationDamageAddedRatio"),
    ("elation", "ElationDamageAddedRatio"),
    ("dgtphysiques", "PhysicalAddedRatio"),
    ("physicaldmgboost", "PhysicalAddedRatio"),
    ("dgtdefeu", "FireAddedRatio"),
    ("firedmgboost", "FireAddedRatio"),
    ("dgtdeglace", "IceAddedRatio"),
    ("icedmgboost", "IceAddedRatio"),
    ("dgtdefoudre", "ThunderAddedRatio"),
    ("lightningdmgboost", "ThunderAddedRatio"),
    ("dgtdevent", "WindAddedRatio"),
    ("winddmgboost", "WindAddedRatio"),
    ("dgtquantiques", "QuantumAddedRatio"),
    ("quantumdmgboost", "QuantumAddedRatio"),
    ("dgtimaginaires", "ImaginaryAddedRatio"),
    ("imaginarydmgboost", "ImaginaryAddedRatio"),
];

fn total_property(label: &str) -> Option<&'static str> {
    // Les libellés courts (PV, ATQ, DÉF, VIT) doivent être exacts.
    let label = normalize(label);
    let label = label.strip_prefix("augmdes").filter(|l| l.starts_with("dgt")).unwrap_or(&label);
    let p = TOTAL_LABELS.iter().find(|(l, _)| *l == label).map(|(_, p)| *p);
    p.or_else(|| {
        let long = TOTAL_LABELS.iter().copied().filter(|(l, _)| l.len() >= 6);
        (label.len() >= 6).then(|| best(label, long, 0.82)).flatten()
    })
}

fn is_flat(property: &str) -> bool {
    matches!(property, "MaxHP" | "Attack" | "Defence" | "Speed" | "MaxSP")
}

/// Niveau d'ascension d'après le niveau maximal affiché (« 80/80 »).
fn ascension(lines: &[Line]) -> Option<(u32, u32, f32)> {
    lines.iter().filter(|l| l.confidence >= MIN_CONFIDENCE).find_map(|l| {
        let (level, max) = fraction(&l.text)?;
        let promotion = match max {
            20 => 0,
            30..=80 if max % 10 == 0 => max / 10 - 2,
            _ => return None,
        };
        // Un palier n'est débloqué qu'une fois le précédent atteint.
        let min = if promotion == 0 { 1 } else { max - 10 };
        (min..=max).contains(&level).then_some((level, promotion, l.y))
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub level: u32,
    pub promotion: u32,
    pub stats: Stats,
}

/// Panneau de l'onglet Détails : niveau et stats finales.
pub fn parse_summary(lines: &[Line]) -> Option<Summary> {
    let (level, promotion, y) = ascension(lines)?;
    let mut stats = Stats::new();
    for (label, shown, row) in rows(lines, PANEL_SPLIT) {
        let Some(p) = total_property(&label) else { continue };
        if row > y && shown.percent != is_flat(p) {
            stats.insert(p.to_string(), shown.value);
        }
    }
    // Les quatre stats de base sont toujours là : sinon, ce n'est pas la fiche.
    let complete = ["MaxHP", "Attack", "Defence", "Speed"].iter().all(|p| stats.contains_key(*p));
    complete.then_some(Summary { level, promotion, stats })
}

/// Fenêtre « Détails des stats ». Seules les lignes visibles sont renvoyées :
/// l'ensemble se complète quand le joueur fait défiler la liste.
pub fn parse_popup(lines: &[Line]) -> Option<Stats> {
    let title = lines.iter().any(|l| contains(&l.text, "details des stats") || contains(&l.text, "stats details"));
    if !title {
        return None;
    }
    let mut stats = Stats::new();
    for (label, shown, _) in rows(lines, 1000.0) {
        let Some(p) = total_property(&label) else { continue };
        if shown.percent == is_flat(p) {
            continue;
        }
        if matches!(p, "MaxHP" | "Attack" | "Defence" | "Speed") {
            // Valeur de base, puis bonus signé dans la colonne suivante : le
            // total exact est déjà lu sur la fiche, on ne le recalcule pas.
            continue;
        }
        stats.insert(p.to_string(), shown.value);
    }
    (!stats.is_empty()).then_some(stats)
}

/// Panneau du cône de lumière. `Some(None)` : aucun cône équipé.
pub fn parse_light_cone(names: &Names, lines: &[Line]) -> Option<Option<LightConeState>> {
    let empty = ["pas de cone de lumiere equipe", "unequipped light cone"];
    if lines.iter().any(|l| l.confidence >= 0.8 && empty.iter().any(|e| contains(&l.text, e))) {
        return Some(None);
    }
    let superimposition = lines.iter().filter(|l| l.confidence >= 0.8).find_map(|l| {
        let word = contains(&l.text, "superposition") || contains(&l.text, "superimposition");
        let digit = l.text.trim_end().chars().last()?.to_digit(10)?;
        (word && (1..=5).contains(&digit)).then_some(digit)
    })?;
    let (level, promotion, y) = ascension(lines)?;
    let id = title(lines, y, |t| names.light_cone(t))?;
    Some(Some(LightConeState { id, level, promotion, superimposition }))
}

/// Cherche un nom, sur une ou plusieurs lignes, au-dessus de `y`.
pub(super) fn title<T>(lines: &[Line], y: f32, find: impl Fn(&str) -> Option<T>) -> Option<T> {
    let mut above: Vec<&Line> =
        lines.iter().filter(|l| l.y < y - 10.0 && l.confidence >= MIN_CONFIDENCE).collect();
    above.sort_by(|a, b| a.y.total_cmp(&b.y));
    // Du plus long au plus court : un nom coupé en deux doit l'emporter.
    for len in (1..=above.len().min(4)).rev() {
        for part in above.windows(len) {
            let text = part.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join(" ");
            if let Some(v) = find(&text) {
                return Some(v);
            }
        }
    }
    None
}

/// Place des niveaux dans l'arbre de chaque voie : (suffixe du point, x, y).
/// Suffixes : 1 attaque normale, 2 compétence, 3 ultime, 4 talent, 301 et 302
/// compétence et talent du mnémesprit, 420 comicompétence.
pub fn trace_points(path: &str) -> &'static [(u32, f32, f32)] {
    match path {
        "Warrior" => &[(1, 985.0, 629.0), (2, 1316.0, 629.0), (3, 1150.0, 650.0), (4, 1150.0, 514.0)],
        "Rogue" => &[(1, 1003.0, 591.0), (2, 1298.0, 591.0), (3, 1150.0, 662.0), (4, 1150.0, 514.0)],
        "Mage" => &[(1, 1012.0, 650.0), (2, 1290.0, 650.0), (3, 1150.0, 650.0), (4, 1151.0, 488.0)],
        "Shaman" => &[(1, 1012.0, 608.0), (2, 1290.0, 607.0), (3, 1151.0, 712.0), (4, 1149.0, 581.0)],
        "Warlock" => &[(1, 996.0, 574.0), (2, 1308.0, 574.0), (3, 1151.0, 560.0), (4, 1151.0, 434.0)],
        "Knight" => &[(1, 1008.0, 670.0), (2, 1296.0, 670.0), (3, 1152.0, 650.0), (4, 1152.0, 514.0)],
        "Priest" => &[(1, 1012.0, 628.0), (2, 1291.0, 628.0), (3, 1151.0, 656.0), (4, 1150.0, 514.0)],
        "Memory" => &[
            (1, 1028.0, 770.0),
            (2, 1308.0, 770.0),
            (3, 1168.0, 809.0),
            (4, 1384.0, 631.0),
            (301, 1168.0, 606.0),
            (302, 1168.0, 433.0),
        ],
        "Elation" => &[
            (1, 1008.0, 392.0),
            (2, 1296.0, 392.0),
            (3, 1150.0, 508.0),
            (4, 1150.0, 656.0),
            (420, 1150.0, 338.0),
        ],
        _ => &[],
    }
}

/// « 10/10 » sous un nœud. En petit, la barre est parfois lue comme un 1 :
/// « 717 » pour « 7/7 ».
fn trace_level(text: &str) -> Option<(u32, u32)> {
    fraction(text).or_else(|| {
        let t = text.trim();
        let cut = t.len().checked_sub(if t.ends_with(['6', '7']) { 2 } else { 3 })?;
        let digits = t.bytes().all(|b| b.is_ascii_digit()) && (1..=2).contains(&cut);
        (digits && t.as_bytes()[cut] == b'1').then(|| Some((t[..cut].parse().ok()?, t[cut + 1..].parse().ok()?)))?
    })
}

/// Niveaux des traces, sans les bonus d'eidolon (comme les donne Enka).
pub fn parse_traces(character_id: u32, path: &str, lines: &[Line]) -> Option<Vec<(u32, u32)>> {
    let points = trace_points(path);
    if points.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(points.len());
    for &(suffix, x, y) in points {
        let (level, max) = lines
            .iter()
            .filter(|l| l.confidence >= 0.8 && (l.x - x).abs() <= 40.0 && (l.y - y).abs() <= 28.0)
            .find_map(|l| trace_level(&l.text))?;
        // Limite sans bonus : 6 pour l'attaque normale et le mnémesprit, 10
        // ailleurs. Ce qui dépasse vient des eidolons.
        let base = if matches!(suffix, 1 | 301 | 302) { 6 } else { 10 };
        if level == 0 || max < base || max > base + 5 || level > max {
            return None;
        }
        out.push((character_id * 1000 + suffix, level.saturating_sub(max - base).max(1)));
    }
    Some(out)
}

/// Compte les eidolons débloqués. `luma` donne la luminosité (0 à 255) d'un
/// point de l'interface de référence. Un nœud débloqué a un anneau blanc, un
/// nœud verrouillé un anneau gris ; tout le reste (animation, autre page) est
/// refusé.
pub fn eidolons(luma: impl Fn(f32, f32) -> f32) -> Option<u32> {
    let mut unlocked = [false; 6];
    for (state, (bright, gap)) in unlocked.iter_mut().zip(eidolon_rings(luma)) {
        if bright < 100.0 || gap > bright * 0.4 || (165.0..190.0).contains(&bright) {
            return None;
        }
        *state = bright >= 190.0;
    }
    let count = unlocked.iter().filter(|u| **u).count();
    // Les eidolons se débloquent dans l'ordre.
    unlocked[..count].iter().all(|u| *u).then_some(count as u32)
}

/// Luminosité de l'anneau de chaque nœud, et du vide juste à l'intérieur.
pub fn eidolon_rings(luma: impl Fn(f32, f32) -> f32) -> [(f32, f32); 6] {
    let ring = |x: f32, y: f32, r: f32| {
        let mut v: Vec<f32> = (0..48)
            .map(|i| {
                let a = i as f32 * std::f32::consts::TAU / 48.0;
                luma(x + r * a.cos(), y + r * a.sin())
            })
            .collect();
        v.sort_by(f32::total_cmp);
        v[9]
    };
    EIDOLON_NODES.map(|(x, y)| {
        let bright = [38.0, 39.0, 40.0].map(|r| ring(x, y, r)).into_iter().fold(0.0, f32::max);
        let gap = [35.0, 36.0, 37.0].map(|r| ring(x, y, r)).into_iter().fold(255.0, f32::min);
        (bright, gap)
    })
}

/// Bouton « Switch to Original Eidolon Screen » : son centre. Il n'existe que sur
/// la page de l'Ex-eidolon, qui remplace les six nœuds. Tout le texte est exigé :
/// à cet endroit, d'autres pages ont des boutons qui modifient quelque chose.
pub fn original_eidolons(button: &[Line]) -> Option<(f32, f32)> {
    let mut lines: Vec<&Line> = button.iter().filter(|l| l.confidence >= MIN_CONFIDENCE && normalize(&l.text).len() > 2).collect();
    lines.sort_by(|a, b| a.y.total_cmp(&b.y));
    let text: String = lines.iter().map(|l| normalize(&l.text)).collect();
    let known = ["Switch to Original Eidolon Screen", "Passer à l'interface d'Eidolon originale"].map(normalize);
    // Ni plus ni moins que ces mots, à une lettre mal lue près.
    if !known.iter().any(|k| contains(&text, k) && text.len() <= k.len() + 1) {
        return None;
    }
    let n = lines.len() as f32;
    Some((lines.iter().map(|l| l.x).sum::<f32>() / n, lines.iter().map(|l| l.y).sum::<f32>() / n))
}

/// L'Ex-eidolon est-il débloqué, d'après l'étiquette sous son icône ?
pub fn ex_eidolon(status: &[Line]) -> Option<bool> {
    status.iter().filter(|l| l.confidence >= MIN_CONFIDENCE).find_map(|l| match normalize(&l.text).as_str() {
        "activated" | "active" => Some(true),
        "notactivated" | "nonactive" => Some(false),
        _ => None,
    })
}
