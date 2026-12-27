//! Guerres des monnaies : suit la phase de préparation d'une partie.
//!
//! Rien n'est cherché tant que l'aide n'est pas demandée. Une fois la phase
//! reconnue, chaque zone n'est relue que si son image a changé.

use station_core::screen::currency::*;
use station_core::screen::{Line, Viewport, Zone};

use super::{Signature, Watcher, CHANGED};
use crate::faces::{tiles, Faces, Tile};
use crate::{Image, OcrError};

/// Recherche de la phase de préparation, et des personnages posés.
const LOOK_EVERY: f64 = 0.8;
/// Lectures manquées de suite avant de conclure que la phase est finie.
const GONE: u32 = 2;
/// Une zone est relue de temps en temps, au cas où un changement aurait échappé.
const RECHECK: f64 = 9.0;
/// Une valeur illisible est retentée plus vite.
const RETRY: f64 = 1.0;
/// Écart moyen en dessous duquel deux portraits sont le même.
const SAME_FACE: u32 = 7;
const REMEMBERED: usize = 80;

/// Une zone de texte, et l'image où elle a été lue.
struct Slot {
    zone: Zone,
    sig: Signature,
    again: f64,
}

impl Slot {
    fn new(zone: Zone) -> Self {
        Self { zone, sig: Signature::default(), again: 0.0 }
    }

    /// L'image de la zone a changé, ou il est temps de la relire.
    fn due(&mut self, img: &Image, view: &Viewport, now: f64) -> bool {
        let sig = Signature::of(img, Watcher::rect(view, self.zone));
        let due = now >= self.again || sig.difference(&self.sig) > CHANGED;
        if due {
            (self.sig, self.again) = (sig, now + RECHECK);
        }
        due
    }

    /// Lecture ratée : réessayer même si l'image ne bouge pas.
    fn retry(&mut self, now: f64) {
        self.again = now + RETRY;
    }
}

pub(super) struct Live {
    roster: Roster,
    faces: Faces,
    board: Option<Board>,
    missed: u32,
    next_look: f64,
    level: Slot,
    phase: Slot,
    purse: Slot,
    health: Slot,
    refresh: Slot,
    shop: Slot,
    odds: Slot,
    /// Portraits de l'image précédente : un personnage déplacé à la souris ne
    /// compte qu'une fois posé.
    layout: Vec<(u32, u32, i32, i32)>,
    /// Portraits déjà comparés aux icônes.
    known: Vec<(Tile, Option<u32>)>,
}

impl Live {
    fn new(roster: Roster, faces: Faces) -> Self {
        Self {
            roster,
            faces,
            board: None,
            missed: 0,
            next_look: 0.0,
            level: Slot::new(LEVEL),
            phase: Slot::new(PHASE),
            purse: Slot::new(PURSE),
            health: Slot::new(HEALTH),
            refresh: Slot::new(REFRESH),
            shop: Slot::new(SHOP),
            odds: Slot::new(ODDS),
            layout: Vec::new(),
            known: Vec::new(),
        }
    }

    pub(super) fn player(&mut self, nicknames: &[String]) {
        self.roster.player(nicknames);
    }

    /// La phase est finie : à son retour, tout sera relu.
    fn over(&mut self) {
        (self.board, self.missed) = (None, 0);
        self.layout.clear();
        for slot in [&mut self.level, &mut self.phase, &mut self.purse, &mut self.health, &mut self.refresh, &mut self.shop, &mut self.odds] {
            *slot = Slot::new(slot.zone);
        }
    }

    fn who(&mut self, tile: &Tile) -> Option<u32> {
        if let Some((_, unit)) = self.known.iter().find(|(t, _)| t.looks_like(tile, SAME_FACE)) {
            return *unit;
        }
        let unit = self.faces.who(tile);
        if self.known.len() == REMEMBERED {
            self.known.remove(0);
        }
        self.known.push((tile.clone(), unit));
        unit
    }

    /// Personnages posés et en réserve, une fois immobiles.
    fn units(&mut self, img: &Image, view: &Viewport) -> Option<Vec<Owned>> {
        let found = tiles(img, view);
        let layout: Vec<_> = found.iter().map(|t| (t.cost, t.stars, (t.x / 8.0) as i32, (t.y / 8.0) as i32)).collect();
        let still = layout == self.layout;
        self.layout = layout;
        still.then(|| found.iter().map(|t| Owned { unit: self.who(t), cost: t.cost, stars: t.stars, row: t.row }).collect())
    }
}

impl Watcher {
    /// Suit les parties de Guerres des monnaies, ou arrête de les suivre.
    pub fn follow_currency(&mut self, with: Option<(Roster, Faces)>) {
        self.currency = with.map(|(mut roster, faces)| {
            roster.player(&self.names.nicknames);
            Live::new(roster, faces)
        });
    }

    pub fn follows_currency(&self) -> bool {
        self.currency.is_some()
    }

    /// Partie en cours, pendant la phase de préparation seulement.
    pub fn currency(&self) -> Option<&Board> {
        self.currency.as_ref()?.board.as_ref()
    }

    /// Vrai si l'écran montre la phase de préparation.
    pub(super) fn read_currency(&mut self, img: &Image, view: &Viewport, now: f64) -> Result<bool, OcrError> {
        // Sorti de `self` le temps de la lecture, qui se sert du reste.
        let Some(mut live) = self.currency.take() else { return Ok(false) };
        let seen = self.follow_board(&mut live, img, view, now);
        self.currency = Some(live);
        seen
    }

    fn follow_board(&self, live: &mut Live, img: &Image, view: &Viewport, now: f64) -> Result<bool, OcrError> {
        let look = now >= live.next_look;
        if live.board.is_none() && !look {
            return Ok(false);
        }
        if look {
            live.next_look = now + LOOK_EVERY;
        }
        let read = |zone: Zone, zoom: f32| -> Result<Vec<Line>, OcrError> { self.read(img, view, zone, zoom) };

        if live.level.due(img, view, now) {
            match (parse_level(&read(LEVEL, 1.0)?), &mut live.board) {
                (Some((level, exp)), board) => {
                    let board = board.get_or_insert_default();
                    board.level = Some(level);
                    board.exp = exp;
                    live.missed = 0;
                    if exp.is_none() {
                        live.level.retry(now);
                    }
                }
                (None, None) => return Ok(false),
                (None, Some(_)) => {
                    live.missed += 1;
                    live.level.retry(now);
                    if live.missed >= GONE {
                        live.over();
                        return Ok(false);
                    }
                }
            }
        }
        let Some(mut board) = live.board.take() else { return Ok(false) };
        let done = self.read_board(live, &mut board, img, view, now, look);
        live.board = Some(board);
        done.map(|()| true)
    }

    fn read_board(&self, live: &mut Live, board: &mut Board, img: &Image, view: &Viewport, now: f64, look: bool) -> Result<(), OcrError> {
        let read = |zone: Zone, zoom: f32| -> Result<Vec<Line>, OcrError> { self.read(img, view, zone, zoom) };
        if live.phase.due(img, view, now) {
            match parse_phase(&read(PHASE, 1.0)?) {
                Some(p) => board.phase = Some(p),
                None => live.phase.retry(now),
            }
        }
        if live.purse.due(img, view, now) {
            let (interest, gold) = parse_purse(&read(PURSE, 1.0)?);
            // Une bulle d'aide peut cacher la bourse un moment.
            if gold.is_some() {
                (board.gold, board.interest) = (gold, interest);
            }
            if gold.is_none() || interest.is_none() {
                live.purse.retry(now);
            }
        }
        if live.refresh.due(img, view, now) {
            let refresh = parse_refresh(&read(REFRESH, 1.0)?);
            if refresh.is_some() != board.refresh.is_some() {
                live.shop.again = now;
                live.odds.again = now;
            }
            board.refresh = refresh;
        }
        if board.refresh.is_none() {
            (board.shop, board.odds) = (None, None);
            if live.health.due(img, view, now) {
                let health = parse_health(&read(HEALTH, 1.0)?);
                board.health = health.or(board.health);
            }
        } else {
            if live.shop.due(img, view, now) {
                board.shop = Some(parse_shop(&live.roster, &read(SHOP, 1.0)?));
            }
            if live.odds.due(img, view, now) {
                board.odds = parse_odds(&read(ODDS, 1.0)?).or(board.odds);
                if board.odds.is_none() {
                    live.odds.retry(now);
                }
            }
        }
        if look {
            if let Some(units) = live.units(img, view) {
                board.units = units;
            }
        }
        Ok(())
    }
}
