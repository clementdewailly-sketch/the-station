//! Import automatique : parcourt les fiches des personnages comme le ferait le
//! joueur, pendant que [`Watcher`](crate::Watcher) les lit.
//!
//! Ce module décide seulement du prochain geste ; il ne touche à rien. Les
//! gestes possibles sont limités à ceux ci-dessous : onglets, emplacements de
//! reliques, portraits du haut, « relique suivante » et « retour ». Les boutons
//! qui changent quelque chose (Améliorer, Retirer, Changer…) ne sont jamais
//! visés.

use std::collections::HashSet;

use station_core::screen::{Anchor, Tab};

/// Point de l'interface de référence (1920 × 1080).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
    pub anchor: Anchor,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Wait,
    Click(Point),
    /// Touche E : emplacement de relique suivant.
    NextRelic,
    /// Touche Échap : retour à la fiche.
    Back,
    /// Fait glisser la rangée de portraits.
    Drag(Point, Point),
    Done(End),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// Tous les personnages accessibles ont été vus.
    Finished,
    /// Aucune fiche de personnage à l'écran.
    NoSheet,
    /// Le jeu ne réagit pas aux clics.
    NoResponse,
    /// L'écran n'est plus celui attendu.
    Lost,
}

/// Ce que montre l'écran, vu par le lecteur.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct View {
    /// L'en-tête « Voie / Nom » est lisible.
    pub header: bool,
    pub tab: Option<Tab>,
    pub character: Option<u32>,
    /// Niveau du personnage, s'il a été lu.
    pub level: Option<u32>,
    pub shown: Shown,
    /// Augmente à chaque changement du panneau.
    pub seq: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Shown {
    #[default]
    Nothing,
    /// Objet que le personnage ne porte pas.
    NotWorn,
    /// Partie lue et confirmée (voir `Reading::part`).
    Read(String),
}

const TAB_X: f32 = 243.0;
const AVATAR_Y: f32 = 65.0;
const AVATARS: (f32, f32) = (480.0, 1430.0);
/// Moins qu'un portrait de large : aucun n'est sauté.
const AVATAR_STEP: f32 = 60.0;
/// Emplacement « Tête » de la page des reliques.
const HEAD: Point = Point { x: 740.0, y: 285.0, anchor: Anchor::Center };
const SLOTS: [&str; 6] = ["head", "hands", "body", "feet", "sphere", "rope"];

/// Attente avant de refaire un geste resté sans effet.
const RETRY: f64 = 1.8;
/// Temps laissé à la lecture d'un écran avant de passer au suivant.
const READ_TIME: f64 = 6.0;
/// Le bouton « Retirer » apparaît après le panneau.
const NOT_WORN_AFTER: f64 = 1.5;
const AVATAR_WAIT: f64 = 0.9;
const START_DELAY: f64 = 2.0;
const START_WAIT: f64 = 120.0;

const TABS: [(Tab, f32, &str); 4] = [
    (Tab::Details, 155.0, "summary"),
    (Tab::LightCone, 248.0, "light_cone"),
    (Tab::Traces, 342.0, "traces"),
    (Tab::Eidolons, 528.0, "eidolon"),
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Start,
    /// Onglet de `TABS`.
    Tab(usize),
    RelicsTab,
    OpenRelics,
    Relic(usize),
    LeaveRelics,
    /// Portrait à cette abscisse.
    Avatar(f32),
    Dragged,
}

pub struct Tour {
    step: Step,
    since: f64,
    acted: Option<f64>,
    tries: u32,
    seq: u64,
    before: Option<u32>,
    /// Niveau en dessous duquel seul l'onglet Détails est lu.
    min_level: u32,
    visited: HashSet<u32>,
    new_on_page: bool,
    /// Où reprendre la rangée de portraits après une fiche.
    resume: f32,
    failures: u32,
}

fn tab_point(y: f32) -> Point {
    Point { x: TAB_X, y, anchor: Anchor::Left }
}

fn avatar(x: f32) -> Point {
    Point { x, y: AVATAR_Y, anchor: Anchor::Center }
}

impl Tour {
    pub fn new(min_level: u32, now: f64) -> Self {
        Self {
            step: Step::Start,
            since: now,
            acted: None,
            tries: 0,
            seq: 0,
            before: None,
            min_level,
            visited: HashSet::new(),
            new_on_page: false,
            resume: AVATARS.0,
            failures: 0,
        }
    }

    /// Personnages déjà parcourus.
    pub fn visited(&self) -> usize {
        self.visited.len()
    }

    /// Le parcours a commencé : une fiche a été trouvée.
    pub fn started(&self) -> bool {
        self.step != Step::Start
    }

    fn go(&mut self, step: Step, view: &View, now: f64) -> Action {
        self.step = step;
        self.since = now;
        self.acted = None;
        self.tries = 0;
        self.seq = view.seq;
        self.before = view.character;
        Action::Wait
    }

    /// Refait un geste s'il est resté sans effet, trois fois au plus.
    fn act(&mut self, action: Action, now: f64) -> Option<Action> {
        if self.acted.is_some_and(|t| now - t < RETRY) {
            return Some(Action::Wait);
        }
        if self.tries >= 3 {
            return None;
        }
        self.tries += 1;
        self.acted = Some(now);
        Some(action)
    }

    pub fn step(&mut self, view: &View, now: f64) -> Action {
        let read = |part: &str| matches!(&view.shown, Shown::Read(p) if p == part);
        let waited = now - self.since;
        match self.step {
            Step::Start => {
                if let Some(id) = view.character.filter(|_| view.header) {
                    // Le temps de lâcher la souris.
                    if now - *self.acted.get_or_insert(now) < START_DELAY {
                        return Action::Wait;
                    }
                    self.visited.insert(id);
                    self.new_on_page = true;
                    return self.go(Step::Tab(0), view, now);
                }
                if waited > START_WAIT { Action::Done(End::NoSheet) } else { Action::Wait }
            }

            Step::Tab(i) => {
                let (tab, y, part) = TABS[i];
                if view.header && view.tab == Some(tab) {
                    self.failures = 0;
                    if read(part) || waited > READ_TIME {
                        return self.after_tab(i, view, now);
                    }
                    return Action::Wait;
                }
                self.act(Action::Click(tab_point(y)), now).unwrap_or_else(|| self.failed(view, now))
            }

            Step::RelicsTab => {
                if view.header && view.tab == Some(Tab::Relics) {
                    return self.go(Step::OpenRelics, view, now);
                }
                self.act(Action::Click(tab_point(434.0)), now).unwrap_or_else(|| self.failed(view, now))
            }

            Step::OpenRelics => {
                // La page de choix n'a plus l'en-tête « Voie / Nom ».
                if self.acted.is_some() && !view.header {
                    return self.go(Step::Relic(0), view, now);
                }
                match self.act(Action::Click(HEAD), now) {
                    Some(a) => a,
                    None => self.go(Step::Tab(2), view, now),
                }
            }

            Step::Relic(i) => {
                if view.header {
                    // Revenu à la fiche sans l'avoir demandé.
                    return self.go(Step::Tab(2), view, now);
                }
                let empty = view.shown == Shown::NotWorn && (i == 0 || view.seq != self.seq) && waited > NOT_WORN_AFTER;
                if !(read(&format!("relic:{}", SLOTS[i])) || empty || waited > READ_TIME) {
                    return Action::Wait;
                }
                if i + 1 == SLOTS.len() {
                    return self.go(Step::LeaveRelics, view, now);
                }
                self.go(Step::Relic(i + 1), view, now);
                Action::NextRelic
            }

            Step::LeaveRelics => {
                if view.header {
                    return self.go(Step::Tab(2), view, now);
                }
                // Une seule fois : un second « retour » quitterait la fiche.
                if self.tries == 0 {
                    self.tries = 1;
                    return Action::Back;
                }
                if waited > 5.0 { Action::Done(End::Lost) } else { Action::Wait }
            }

            Step::Avatar(x) => {
                if x > AVATARS.1 {
                    if !self.new_on_page {
                        return Action::Done(End::Finished);
                    }
                    self.new_on_page = false;
                    self.resume = AVATARS.0;
                    self.go(Step::Dragged, view, now);
                    return Action::Drag(avatar(1360.0), avatar(520.0));
                }
                if !view.header {
                    return if waited > 5.0 { Action::Done(End::Lost) } else { Action::Wait };
                }
                let Some(at) = self.acted else {
                    self.acted = Some(now);
                    return Action::Click(avatar(x));
                };
                if let Some(id) = view.character.filter(|id| self.before != Some(*id)) {
                    if self.visited.insert(id) {
                        self.new_on_page = true;
                        self.resume = x + AVATAR_STEP;
                        return self.go(Step::Tab(0), view, now);
                    }
                    return self.go(Step::Avatar(x + AVATAR_STEP), view, now);
                }
                if now - at > AVATAR_WAIT {
                    return self.go(Step::Avatar(x + AVATAR_STEP), view, now);
                }
                Action::Wait
            }

            Step::Dragged => {
                if waited > 1.5 {
                    return self.go(Step::Avatar(AVATARS.0), view, now);
                }
                Action::Wait
            }
        }
    }

    fn after_tab(&mut self, i: usize, view: &View, now: f64) -> Action {
        let low = view.level.is_some_and(|l| l < self.min_level);
        let next = match i {
            0 if low => Step::Avatar(self.resume),
            1 => Step::RelicsTab,
            3 => Step::Avatar(self.resume),
            _ => Step::Tab(i + 1),
        };
        self.go(next, view, now)
    }

    /// Un onglet n'a pas répondu : au deuxième d'affilée, on s'arrête.
    fn failed(&mut self, view: &View, now: f64) -> Action {
        self.failures += 1;
        if !view.header {
            return Action::Done(End::Lost);
        }
        if self.failures >= 2 {
            return Action::Done(End::NoResponse);
        }
        match self.step {
            Step::Tab(i) => self.after_tab(i, view, now),
            _ => self.go(Step::Tab(2), view, now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Faux jeu : trois portraits de 100 points, le deuxième personnage n'a
    /// pas de relique aux mains, le troisième est de bas niveau.
    struct Game {
        character: usize,
        tab: Tab,
        relic: Option<usize>,
        seq: u64,
        frozen: bool,
        log: Vec<String>,
    }

    impl Game {
        fn view(&self) -> View {
            let part = match (self.relic, self.tab) {
                (Some(i), _) if self.character == 1 && i == 1 => None,
                (Some(i), _) => Some(format!("relic:{}", SLOTS[i])),
                (None, Tab::Relics) => return View { shown: Shown::Nothing, ..self.base() },
                (None, tab) => TABS.iter().find(|t| t.0 == tab).map(|t| t.2.to_string()),
            };
            View { shown: part.map_or(Shown::NotWorn, Shown::Read), ..self.base() }
        }

        fn base(&self) -> View {
            let level = if self.character == 2 { 20 } else { 80 };
            View {
                header: self.relic.is_none(),
                tab: self.relic.is_none().then_some(self.tab),
                character: Some(1000 + self.character as u32),
                level: Some(level),
                shown: Shown::Nothing,
                seq: self.seq,
            }
        }

        fn act(&mut self, a: Action) {
            if self.frozen {
                return;
            }
            self.seq += 1;
            match a {
                Action::Click(p) if p == HEAD => {
                    assert_eq!((self.tab, self.relic), (Tab::Relics, None));
                    self.relic = Some(0);
                }
                Action::Click(p) if p.x == TAB_X => {
                    assert_eq!(self.relic, None, "onglet cliqué hors de la fiche");
                    self.tab = match p.y as u32 {
                        155 => Tab::Details,
                        248 => Tab::LightCone,
                        342 => Tab::Traces,
                        434 => Tab::Relics,
                        528 => Tab::Eidolons,
                        y => panic!("clic imprévu à {y}"),
                    };
                }
                Action::Click(p) => {
                    assert_eq!((p.y, self.relic), (AVATAR_Y, None), "clic imprévu");
                    let i = ((p.x - 470.0) / 100.0) as usize;
                    if i < 3 {
                        self.character = i;
                    }
                }
                Action::NextRelic => self.relic = Some((self.relic.expect("page des reliques") + 1) % 6),
                Action::Back => {
                    assert!(self.relic.take().is_some(), "retour demandé hors de la page des reliques");
                }
                Action::Drag(..) | Action::Wait | Action::Done(_) => {}
            }
        }
    }

    fn play(frozen: bool) -> (End, Vec<String>, usize) {
        let mut game = Game { character: 0, tab: Tab::Details, relic: None, seq: 0, frozen, log: Vec::new() };
        let mut tour = Tour::new(60, 0.0);
        for i in 0..20_000 {
            let view = game.view();
            if let Shown::Read(p) = &view.shown {
                let entry = format!("{}:{p}", game.character);
                if game.log.last() != Some(&entry) {
                    game.log.push(entry);
                }
            }
            match tour.step(&view, i as f64 * 0.2) {
                Action::Done(end) => return (end, game.log, tour.visited()),
                a if a != Action::Wait => game.act(a),
                _ => {}
            }
        }
        panic!("le parcours ne se termine pas");
    }

    #[test]
    fn every_character_is_read_once() {
        let (end, log, visited) = play(false);
        assert_eq!((end, visited), (End::Finished, 3));
        let of = |c: &str| log.iter().filter(|l| l.starts_with(c)).cloned().collect::<HashSet<_>>();
        assert_eq!(of("0:").len(), 10);
        // Emplacement vide : passé sans bloquer la suite.
        assert_eq!(of("1:").len(), 9);
        assert!(of("1:").contains("1:relic:rope"));
        // Bas niveau : seul l'onglet Détails est ouvert pour lui.
        assert!(!of("2:").iter().any(|l| l.contains("relic") || l.contains("traces")));
    }

    #[test]
    fn stops_when_the_game_ignores_clicks() {
        assert_eq!(play(true).0, End::NoResponse);
    }

    #[test]
    fn gives_up_without_a_character_sheet() {
        let mut tour = Tour::new(0, 0.0);
        assert_eq!(tour.step(&View::default(), 1.0), Action::Wait);
        assert_eq!(tour.step(&View::default(), START_WAIT + 1.0), Action::Done(End::NoSheet));
    }
}
