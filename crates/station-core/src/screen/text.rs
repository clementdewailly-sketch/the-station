//! Comparaison tolérante de textes lus à l'écran.

/// Forme comparable : minuscules sans accents, lettres et chiffres seulement.
pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' | 'ā' | 'ă' => out.push('a'),
            'ç' | 'ć' | 'č' => out.push('c'),
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ě' | 'ė' | 'ę' => out.push('e'),
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'ı' => out.push('i'),
            'ñ' | 'ń' => out.push('n'),
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'ō' => out.push('o'),
            'ř' => out.push('r'),
            'š' | 'ś' => out.push('s'),
            'ù' | 'ú' | 'û' | 'ü' | 'ū' => out.push('u'),
            'ý' | 'ÿ' => out.push('y'),
            'œ' => out.push_str("oe"),
            'æ' => out.push_str("ae"),
            c if c.is_alphanumeric() => out.push(c),
            _ => {}
        }
    }
    out
}

/// Distance d'édition (Levenshtein).
fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let next = (diagonal + usize::from(ca != cb)).min(row[j] + 1).min(row[j + 1] + 1);
            diagonal = std::mem::replace(&mut row[j + 1], next);
        }
    }
    row[b.len()]
}

/// Ressemblance de deux textes déjà normalisés, de 0 à 1.
pub fn similarity(a: &str, b: &str) -> f32 {
    if a == b {
        return 1.0;
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let longest = a.len().max(b.len());
    // Des longueurs trop différentes ne peuvent pas se ressembler assez.
    if longest == 0 || a.len().abs_diff(b.len()) * 3 > longest {
        return 0.0;
    }
    1.0 - distance(&a, &b) as f32 / longest as f32
}

/// Meilleur candidat, à condition qu'il soit assez ressemblant et nettement
/// devant le suivant. Les candidats de même valeur ne se font pas concurrence.
pub fn best<'a, T: PartialEq + Copy>(
    text: &str,
    candidates: impl Iterator<Item = (&'a str, T)>,
    min: f32,
) -> Option<T> {
    let text = normalize(text);
    if text.is_empty() {
        return None;
    }
    let mut top: Option<(f32, T)> = None;
    let mut second = 0f32;
    for (name, value) in candidates {
        let s = similarity(&text, name);
        match top {
            Some((t, v)) if v == value => top = Some((t.max(s), v)),
            Some((t, _)) if s > t => {
                second = t;
                top = Some((s, value));
            }
            Some(_) => second = second.max(s),
            None => top = Some((s, value)),
        }
    }
    let (s, value) = top?;
    (s >= min && (s == 1.0 && second < 1.0 || s - second >= 0.06)).then_some(value)
}

/// Le texte contient-il ce mot (à une faute près pour les mots assez longs) ?
pub fn contains(text: &str, word: &str) -> bool {
    let (t, w) = (normalize(text), normalize(word));
    if t.contains(&w) {
        return true;
    }
    let (t, w): (Vec<char>, Vec<char>) = (t.chars().collect(), w.chars().collect());
    w.len() >= 6 && t.windows(w.len()).any(|part| distance(part, &w) <= 1)
}

/// Extrait « n/m », en ignorant ce qui précède ou suit (« Niv. 80/80 »).
pub fn fraction(text: &str) -> Option<(u32, u32)> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let (before, after) = compact.split_once('/')?;
    let digits = |it: &mut dyn Iterator<Item = char>| -> String { it.take_while(char::is_ascii_digit).collect() };
    let n: String = digits(&mut before.chars().rev()).chars().rev().collect();
    let m = digits(&mut after.chars());
    if n.is_empty() || n.len() > 5 || m.is_empty() || m.len() > 5 {
        return None;
    }
    Some((n.parse().ok()?, m.parse().ok()?))
}

/// Entier affiché par le jeu, séparateurs de milliers éventuels compris.
pub fn integer(text: &str) -> Option<u32> {
    let t: String = text.chars().filter(|c| !matches!(c, ' ' | '\u{a0}' | '\u{202f}' | ',' | '.')).collect();
    (!t.is_empty() && t.len() <= 9 && t.bytes().all(|b| b.is_ascii_digit())).then(|| t.parse().ok())?
}

/// Dernier nombre d'une ligne (« Cycles utilisés : 5 »).
pub fn trailing_integer(text: &str) -> Option<u32> {
    let t = text.trim_end();
    let start = t
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_digit() || matches!(c, ' ' | ',' | '.' | '\u{a0}' | '\u{202f}'))
        .last()?
        .0;
    integer(&t[start..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalization_and_similarity() {
        assert_eq!(normalize("Chances d'app. des EFFETS ↑"), "chancesdappdeseffets");
        assert_eq!(normalize("Cœur Éthéré"), "coeurethere");
        assert!(similarity("pjoneersapron", "pioneersapron") > 0.9);
        assert_eq!(similarity("jade", "luciole"), 0.0);
    }

    #[test]
    fn best_refuses_ambiguous_matches() {
        let labels = [("dgtdefeu", 1), ("dgtdevent", 2), ("dgtdeglace", 3)];
        assert_eq!(best("DGT de feu ↑", labels.into_iter(), 0.75), Some(1));
        assert_eq!(best("DGT de", labels.into_iter(), 0.75), None);
        assert_eq!(best("Bouclier", labels.into_iter(), 0.75), None);
    }

    #[test]
    fn numbers() {
        assert_eq!(fraction("Niv. 80/80"), Some((80, 80)));
        assert_eq!(fraction("10 / 12"), Some((10, 12)));
        assert_eq!(fraction("10"), None);
        assert_eq!(trailing_integer("Score total : 38 452"), Some(38452));
        assert_eq!(trailing_integer("Nœud"), None);
        assert_eq!(integer("3,025"), Some(3025));
    }
}
