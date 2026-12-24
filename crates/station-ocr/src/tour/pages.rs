//! Pages hors des fiches : départ, téléphone du jeu, équipes enregistrées.

use super::*;

/// Sans page connue pendant ce temps, « retour » est demandé : il ferme un menu,
/// puis ouvre le téléphone depuis l'exploration.
const BACK_AFTER: f64 = 1.8;
const MAX_BACKS: u32 = 6;
/// Une page demandée peut mettre ce temps à se charger.
const PAGE_WAIT: f64 = 6.0;
/// Après une touche, le curseur est à sa nouvelle place au bout de ce temps.
const POINTER_WAIT: f64 = 1.0;
/// Fiche ouverte sur un personnage au nom inconnu : on passe au suivant.
const NAME_WAIT: f64 = 2.5;
/// Flèche de droite de la page des équipes.
pub const NEXT_TEAM: Point = Point { x: 1840.0, y: 520.0, anchor: Anchor::Right };
const SLOT_Y: f32 = 68.0;
const SLOT_STEP: f32 = 120.0;
/// Numéros visibles en entier dans la barre du haut.
const SLOTS: std::ops::RangeInclusive<f32> = 560.0..=1330.0;

/// Le téléphone n'a pas de bouton qui modifie quelque chose ; la barre à sa
/// droite (réglages, quitter le jeu) et le bas de l'écran, où d'autres pages ont
/// les leurs, restent interdits.
pub fn is_tile(p: Point) -> bool {
    (1285.0..=1790.0).contains(&p.x) && (300.0..=935.0).contains(&p.y)
}

impl Tour {
    /// L'import cherche-t-il le téléphone du jeu ?
    pub fn seeks_menu(&self) -> bool {
        matches!(self.step, Step::Start | Step::Reach(_))
    }

    /// « Retour » vient d'être demandé : le jeu peut replacer le curseur lui-même.
    pub fn moves_pointer(&self, now: f64) -> bool {
        matches!(self.step, Step::Reach(_)) && self.backs > 0 && now - self.lost < POINTER_WAIT
    }

    /// Le joueur n'est pas encore dans le jeu, ou tient encore la souris.
    pub fn hold(&mut self) {
        self.acted = None;
    }

    /// Emplacements d'équipe lus, puis ceux qui n'ont pas pu l'être.
    pub fn teams(&self) -> (usize, Vec<u32>) {
        let missed: Vec<u32> = self.teams.iter().filter(|(_, read)| !**read).map(|(slot, _)| *slot).collect();
        (self.teams.len() - missed.len(), missed)
    }

    /// Ce que l'import est en train de lire ou d'ouvrir.
    pub fn goal(&self) -> Option<Tile> {
        self.goals.first().copied()
    }

    pub(super) fn start(&mut self, view: &View, now: f64) -> Action {
        // Le temps de lâcher la souris.
        if now - *self.acted.get_or_insert(now) < START_DELAY {
            return Action::Wait;
        }
        // La page déjà ouverte d'abord.
        let open = if view.sheet { Tile::Characters } else { Tile::Teams };
        self.goals.sort_by_key(|g| *g != open);
        self.next_page(view, now)
    }

    fn next_page(&mut self, view: &View, now: f64) -> Action {
        (self.lost, self.backs) = (now, 0);
        match self.goal() {
            Some(page) => self.go(Step::Reach(page), view, now),
            None => Action::Done(End::Finished),
        }
    }

    /// Une page est finie : la suivante, ou la fin.
    pub(super) fn next_goal(&mut self, view: &View, now: f64) -> Action {
        self.goals.remove(0);
        self.next_page(view, now)
    }

    /// Ouvre une page en passant par le téléphone.
    pub(super) fn reach(&mut self, page: Tile, view: &View, now: f64) -> Action {
        let waited = now - self.since;
        match page {
            Tile::Characters if view.sheet => {
                if let Some(id) = view.character {
                    self.visited.insert(id);
                    if self.skip.contains(&id) {
                        self.skipped += 1;
                        return self.go(Step::Pick, view, now);
                    }
                    self.begin(id);
                    return self.go(Step::Tab(0), view, now);
                }
                return if now - self.lost > NAME_WAIT { self.go(Step::Pick, view, now) } else { Action::Wait };
            }
            Tile::Teams if view.team.is_some() => return self.go(Step::FirstTeam, view, now),
            _ => {}
        }
        if !view.menu.is_empty() {
            self.lost = now;
            let Some(&(_, x, y)) = view.menu.iter().find(|(tile, ..)| *tile == page) else {
                return if waited > PAGE_WAIT { Action::Done(End::NoSheet) } else { Action::Wait };
            };
            // L'icône est au-dessus de son nom.
            let icon = Point { x, y: y - 40.0, anchor: Anchor::Right };
            return self.act(Action::Open(icon), now).unwrap_or(Action::Done(End::NoResponse));
        }
        // Une icône vient d'être cliquée : sa page se charge.
        let wait = if self.acted.is_some_and(|t| now - t < PAGE_WAIT) { PAGE_WAIT } else { BACK_AFTER };
        // Sur l'autre page, il n'y a rien à attendre pour en sortir.
        let elsewhere = self.backs == 0 && (view.sheet || view.team.is_some());
        if now - self.lost < wait && !elsewhere {
            return Action::Wait;
        }
        if self.backs >= MAX_BACKS {
            return Action::Done(End::NoSheet);
        }
        self.backs += 1;
        self.lost = now;
        Action::Back
    }

    /// Revient au premier emplacement, pour les parcourir tous dans l'ordre.
    pub(super) fn first_team(&mut self, view: &View, now: f64) -> Action {
        let Some(TeamView { slot: Some(slot), x, .. }) = view.team else {
            // Page fermée, ou barre des numéros illisible.
            return if now - self.since > PAGE_WAIT { Action::Done(End::Lost) } else { Action::Wait };
        };
        if slot == 1 {
            return self.go(Step::Team, view, now);
        }
        // Le premier numéro visible, si le 1 ne l'est pas.
        let left = ((x - SLOTS.start()) / SLOT_STEP).floor().min(slot as f32 - 1.0);
        let p = Point { x: x - left * SLOT_STEP, y: SLOT_Y, anchor: Anchor::Center };
        if left < 1.0 {
            return self.go(Step::Team, view, now);
        }
        if self.slot_before.replace(slot) != Some(slot) {
            // La barre a avancé : ce clic-ci est un nouveau geste.
            (self.tries, self.acted) = (0, None);
        }
        self.act(Action::Click(p), now).unwrap_or_else(|| self.go(Step::Team, view, now))
    }

    pub(super) fn team(&mut self, view: &View, now: f64) -> Action {
        let waited = now - self.since;
        let Some(team) = view.team else {
            return if waited > PAGE_WAIT { Action::Done(End::Lost) } else { Action::Wait };
        };
        if !team.read && waited < READ_TIME {
            return Action::Wait;
        }
        if let Some(slot) = team.slot {
            self.teams.insert(slot, team.read);
        }
        self.slot_before = team.slot;
        self.go(Step::NextTeam, view, now)
    }

    pub(super) fn next_team(&mut self, view: &View, now: f64) -> Action {
        let Some(team) = view.team else {
            return if now - self.since > PAGE_WAIT { Action::Done(End::Lost) } else { Action::Wait };
        };
        if let Some(slot) = team.slot.filter(|_| team.slot != self.slot_before) {
            // Après le dernier emplacement, le jeu peut revenir au premier.
            return if self.teams.contains_key(&slot) { self.next_goal(view, now) } else { self.go(Step::Team, view, now) };
        }
        // La flèche d'abord ; sans effet, le numéro suivant de la barre.
        let next = Point { x: team.x + SLOT_STEP, y: SLOT_Y, anchor: Anchor::Center };
        let action = match self.tries {
            1 if SLOTS.contains(&next.x) => Action::Click(next),
            _ => Action::NextTeam,
        };
        if self.tries >= 2 && self.acted.is_some_and(|t| now - t >= RETRY) {
            return self.next_goal(view, now);
        }
        self.act(action, now).unwrap_or(Action::Wait)
    }
}
