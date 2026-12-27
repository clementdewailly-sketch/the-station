//! Guerres des monnaies : ce que montre la phase de préparation (boutique, or,
//! niveau), à partir du texte lu. Les personnages posés n'ont pas de nom à
//! l'écran : leur portrait est reconnu ailleurs (station-ocr).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::text::{best, fraction, integer, normalize};
use super::{Anchor, ExtraNames, Line, Zone};
use crate::catalogue::Catalogue;

const fn zone(x: f32, y: f32, w: f32, h: f32, anchor: Anchor) -> Zone {
    Zone { x, y, w, h, anchor }
}

/// Bouton « Acheter de l'expérience », en bas à gauche : présent pendant toute
/// la préparation, il sert aussi à la reconnaître.
pub const LEVEL: Zone = zone(228.0, 824.0, 146.0, 140.0, Anchor::Center);
/// Bouton de la boutique : intérêts à venir et or.
pub const PURSE: Zone = zone(1564.0, 836.0, 124.0, 150.0, Anchor::Center);
/// Noms et prix des cinq cartes.
pub const SHOP: Zone = zone(362.0, 278.0, 1346.0, 58.0, Anchor::Center);
/// Bouton « Actualiser », visible seulement quand la boutique est ouverte.
pub const REFRESH: Zone = zone(1540.0, 456.0, 156.0, 96.0, Anchor::Center);
/// Chances de la boutique par prix.
pub const ODDS: Zone = zone(930.0, 368.0, 500.0, 38.0, Anchor::Center);
/// Plan et nœud (« 3-7 »), boutique ouverte ou fermée.
pub const PHASE: Zone = zone(212.0, 26.0, 344.0, 90.0, Anchor::Center);
/// Vie de l'équipe, cachée par la boutique.
pub const HEALTH: Zone = zone(1408.0, 40.0, 90.0, 54.0, Anchor::Center);

const CARD_LEFT: f32 = 366.0;
const CARD_STEP: f32 = 268.5;
/// Le prix est écrit à droite de la carte, le nom à gauche.
const PRICE_AT: f32 = 175.0;

/// Carte de la boutique.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Card {
    Unit { unit: u32, price: Option<u32> },
    /// Objet, ou personnage que la saison connue de l'app n'a pas.
    Other { name: String, price: Option<u32> },
    Empty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Row {
    Front,
    Back,
    Bench,
}

/// Personnage possédé, reconnu à son portrait.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Owned {
    /// `None` : portrait pas reconnu avec assez de certitude.
    pub unit: Option<u32>,
    pub cost: u32,
    pub stars: u32,
    pub row: Row,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Refresh {
    pub free: bool,
    /// Prix, ou nombre d'actualisations gratuites restantes.
    pub count: u32,
}

/// État d'une partie. Ce qui n'a pas pu être lu reste vide.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Board {
    /// Plan et nœud.
    pub phase: Option<(u32, u32)>,
    pub level: Option<u32>,
    /// Expérience acquise, et à atteindre.
    pub exp: Option<(u32, u32)>,
    pub gold: Option<u32>,
    pub interest: Option<u32>,
    pub health: Option<u32>,
    pub refresh: Option<Refresh>,
    pub odds: Option<[u32; 5]>,
    /// `None` : boutique fermée.
    pub shop: Option<Vec<Card>>,
    pub units: Vec<Owned>,
}

/// Personnage du mode, tel que le paquet de la saison le décrit.
#[derive(Debug, Clone, Deserialize)]
pub struct Fighter {
    pub id: u32,
    pub character: Option<u32>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub en: Option<String>,
    pub cost: u32,
}

/// Personnages de la saison et leurs noms à l'écran.
pub struct Roster {
    pub fighters: Vec<Fighter>,
    names: Vec<(String, u32)>,
}

impl Roster {
    /// À partir du paquet des modes (voir [`crate::modes`]).
    pub fn new(pack: &[u8], cat: &Catalogue, extra: &ExtraNames) -> crate::Result<Self> {
        #[derive(Deserialize)]
        struct Currency {
            units: Vec<Fighter>,
        }
        #[derive(Deserialize)]
        struct Pack {
            currency: Currency,
        }
        let fighters = serde_json::from_slice::<Pack>(pack)?.currency.units;
        let known: HashMap<u32, &str> = cat.pack.characters.iter().map(|c| (c.id, c.name.as_str())).collect();
        let mut names: Vec<(String, u32)> = Vec::new();
        for f in &fighters {
            let of = |id: u32| [known.get(&id).map(|n| n.to_string()), extra.character(id).map(String::from)];
            let own = [f.name.clone(), f.en.clone()];
            // Le Pionnier porte le pseudo du joueur (voir `player`), ou ce nom-ci.
            let hero = f.character.is_some_and(|c| c >= 8000).then(|| ["Trailblazer", "Pionnier", "Pionnière"].map(String::from));
            for name in own.into_iter().chain(f.character.map(of).into_iter().flatten()).flatten().chain(hero.into_iter().flatten()) {
                let key = normalize(&name);
                if !key.is_empty() && !name.contains('{') && !names.contains(&(key.clone(), f.id)) {
                    names.push((key, f.id));
                }
            }
        }
        Ok(Self { fighters, names })
    }

    /// Pseudos du joueur : son Pionnier les porte dans la boutique.
    pub fn player(&mut self, nicknames: &[String]) {
        let Some(hero) = self.fighters.iter().find(|f| f.character.is_some_and(|c| c >= 8000)) else { return };
        for key in nicknames.iter().map(|n| normalize(n)) {
            if key.chars().count() >= 2 && !self.names.iter().any(|(n, _)| *n == key) {
                self.names.push((key, hero.id));
            }
        }
    }

    pub fn find(&self, text: &str) -> Option<u32> {
        let key = normalize(text);
        if let Some(id) = best(text, self.names.iter().map(|(n, id)| (n.as_str(), *id)), 0.76) {
            return Some(id);
        }
        // Un nom long peut être coupé en fin de carte.
        let mut cut = self.names.iter().filter(|(n, _)| key.len() >= 8 && n.starts_with(&key));
        let first = cut.next()?.1;
        cut.all(|(_, id)| *id == first).then_some(first)
    }
}

/// Niveau, et expérience acquise sur celle à atteindre. `None` : ce n'est pas la
/// phase de préparation.
pub fn parse_level(lines: &[Line]) -> Option<(u32, Option<(u32, u32)>)> {
    // Le même mot en anglais et en français.
    if !lines.iter().any(|l| super::text::contains(&l.text, "experience")) {
        return None;
    }
    let exp = lines.iter().find_map(|l| fraction(&l.text));
    // « Lv.7 », parfois lu en deux morceaux ; le chiffre est de loin le plus grand.
    let level = lines
        .iter()
        .filter(|l| !l.text.contains('/') && l.y < 924.0)
        .filter_map(|l| {
            let digits: String = l.text.chars().filter(char::is_ascii_digit).collect();
            digits.parse().ok().filter(|n| (1..=11).contains(n))
        })
        .next()?;
    Some((level, exp))
}

const GOLD_X: f32 = 1650.0;

/// Intérêts à venir et or.
pub fn parse_purse(lines: &[Line]) -> (Option<u32>, Option<u32>) {
    let digits = |l: &Line| {
        let t: String = l.text.chars().filter(char::is_ascii_digit).collect();
        integer(&t)
    };
    let top = lines.iter().filter(|l| l.y < 880.0).find_map(digits);
    // L'or est centré sur sa pièce. Une bulle d'aide qui passe devant (« +4 ») est décalée.
    let gold = lines
        .iter()
        .filter(|l| (890.0..940.0).contains(&l.y) && (l.x - GOLD_X).abs() < 9.0 && l.confidence > 0.7 && !l.text.contains(['+', '-']))
        .find_map(digits);
    (top.filter(|n| *n <= 20), gold.filter(|n| *n < 1000))
}

pub fn parse_phase(lines: &[Line]) -> Option<(u32, u32)> {
    lines.iter().find_map(|l| {
        let (a, b) = l.text.trim().split_once(['-', '–', '—'])?;
        let (a, b) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
        ((1..=3).contains(&a) && (1..=12).contains(&b)).then_some((a, b))
    })
}

/// Vie de l'équipe, sur cent au départ.
pub fn parse_health(lines: &[Line]) -> Option<u32> {
    lines.iter().find_map(|l| integer(l.text.trim())).filter(|n| *n <= 300)
}

pub fn parse_refresh(lines: &[Line]) -> Option<Refresh> {
    let label = lines.iter().map(|l| normalize(&l.text)).collect::<String>();
    if !["refresh", "actualis", "rafraich", "renouvel"].iter().any(|w| label.contains(w)) {
        return None;
    }
    let count = lines.iter().find_map(|l| integer(l.text.trim())).filter(|n| *n < 100)?;
    Some(Refresh { free: label.contains("free") || label.contains("gratuit"), count })
}

/// Les cinq pourcentages, s'ils sont tous lus et font bien 100.
pub fn parse_odds(lines: &[Line]) -> Option<[u32; 5]> {
    let mut found: Vec<(f32, u32)> = lines
        .iter()
        .filter_map(|l| {
            let digits: String = l.text.split('%').next()?.chars().filter(char::is_ascii_digit).collect();
            l.text.contains('%').then(|| digits.parse().ok()).flatten().map(|n| (l.x, n))
        })
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let odds: [u32; 5] = found.iter().map(|f| f.1).collect::<Vec<_>>().try_into().ok()?;
    (odds.iter().sum::<u32>() == 100).then_some(odds)
}

/// Les cinq cartes. Une place sans texte a déjà été achetée.
pub fn parse_shop(roster: &Roster, lines: &[Line]) -> Vec<Card> {
    (0..5)
        .map(|i| {
            let left = CARD_LEFT + CARD_STEP * i as f32;
            let here = || lines.iter().filter(move |l| (left..left + CARD_STEP - 6.0).contains(&l.x) && l.confidence > 0.5);
            let price = here().filter(|l| l.x > left + PRICE_AT).find_map(|l| integer(l.text.trim())).filter(|n| (1..=99).contains(n));
            // Un nom long tient sur deux lignes, lues de haut en bas.
            let name = here()
                .filter(|l| l.left() < left + PRICE_AT && l.text.chars().any(char::is_alphabetic))
                .map(|l| l.text.trim())
                .collect::<Vec<_>>()
                .join(" ");
            if name.is_empty() {
                Card::Empty
            } else if let Some(unit) = roster.find(&name) {
                Card::Unit { unit, price }
            } else {
                Card::Other { name, price }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, x: f32, y: f32, w: f32) -> Line {
        Line { text: text.into(), x: x + w / 2.0, y, w, h: 30.0, confidence: 1.0 }
    }

    fn roster() -> Roster {
        let f = |id, character, name: &str, cost| Fighter { id, character, name: None, en: Some(name.into()), cost };
        let fighters = vec![f(1, Some(1407), "Castorice", 3), f(2, Some(8009), "", 3), f(3, Some(1414), "Dan Heng • Permansor Terrae", 5)];
        let names = fighters.iter().filter_map(|f| f.en.as_ref().map(|n| (normalize(n), f.id))).filter(|(n, _)| !n.is_empty()).collect();
        Roster { fighters, names }
    }

    #[test]
    fn the_shop_is_read_card_by_card() {
        let mut r = roster();
        r.player(&["Vagabond".into()]);
        let lines = [
            line("Castorice", 376.0, 307.0, 123.0),
            line("3", 608.0, 307.0, 15.0),
            line("vagabond", 643.0, 307.0, 90.0),
            line("Dan Heng • Permansor T", 912.0, 307.0, 160.0),
            line("5", 1145.0, 307.0, 15.0),
            line("Surprise Midnight", 1448.0, 295.0, 145.0),
            line("3", 1663.0, 305.0, 15.0),
            line("Magic", 1447.0, 320.0, 55.0),
        ];
        assert_eq!(
            parse_shop(&r, &lines),
            [
                Card::Unit { unit: 1, price: Some(3) },
                Card::Unit { unit: 2, price: None },
                Card::Unit { unit: 3, price: Some(5) },
                Card::Empty,
                Card::Other { name: "Surprise Midnight Magic".into(), price: Some(3) },
            ]
        );
    }

    #[test]
    fn numbers_around_the_shop() {
        let level = [line("Purchase", 247.0, 850.0, 100.0), line("Experience", 239.0, 875.0, 116.0), line("Lv.7", 250.0, 909.0, 89.0), line("42/52", 262.0, 949.0, 72.0)];
        assert_eq!(parse_level(&level), Some((7, Some((42, 52)))));
        assert_eq!(parse_level(&level[2..]), None);
        let split = [line("Expérience", 239.0, 875.0, 116.0), line(".8", 292.0, 908.0, 42.0), line("Lv.", 257.0, 915.0, 53.0), line("0/72", 268.0, 949.0, 59.0)];
        assert_eq!(parse_level(&split), Some((8, Some((0, 72)))));
        assert_eq!(parse_purse(&[line("G5", 1600.0, 864.0, 50.0), line("102", 1616.0, 919.0, 69.0), line("Hide", 1593.0, 980.0, 59.0)]), (Some(5), Some(102)));
        assert_eq!(parse_purse(&[line("+4", 1655.0, 915.0, 26.0)]), (None, None));
        assert_eq!(parse_purse(&[line("4", 1662.0, 915.0, 14.0)]), (None, None));
        assert_eq!(parse_phase(&[line("Preparation", 219.0, 56.0, 136.0), line("3-7", 256.0, 108.0, 59.0)]), Some((3, 7)));
        assert_eq!(parse_refresh(&[line("Free Refresh", 1556.0, 486.0, 125.0), line("2", 1605.0, 534.0, 24.0)]), Some(Refresh { free: true, count: 2 }));
        assert_eq!(parse_refresh(&[line("2", 1605.0, 534.0, 24.0)]), None);
        let odds: Vec<Line> = ["19%", "30%", "40%", "10%", "1%"].iter().enumerate().map(|(i, t)| line(t, 958.0 + 97.0 * i as f32, 388.0, 60.0)).collect();
        assert_eq!(parse_odds(&odds), Some([19, 30, 40, 10, 1]));
        assert_eq!(parse_odds(&odds[1..]), None);
    }
}
