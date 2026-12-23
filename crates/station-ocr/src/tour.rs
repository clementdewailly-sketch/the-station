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
    /// La fiche est ouverte : en-tête « Voie / Nom » et onglets visibles.
    /// L'en-tête seul ne suffit pas : il reste affiché au-dessus de la liste
    /// des reliques, où un clic sur un onglet choisirait une relique.
    pub sheet: bool,
    pub tab: Option<Tab>,
    pub character: Option<u32>,
    /// Niveau du personnage, s'il a été lu.
    pub level: Option<u32>,
    pub shown: Shown,
    /// Miniature de la rangée de portraits, pour savoir si elle a défilé.
    pub bar: Vec<u8>,
    /// Augmente à chaque changement du panneau.
    pub seq: u64,
    /// Hauteur des onglets, telle que lue à l'écran.
    pub tabs: Vec<(Tab, f32)>,
    /// Décalage vertical de l'en-tête quand l'écran n'est pas en 16:9.
    pub top: f32,
}

/// Ce que l'import a obtenu d'un personnage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visit {
    pub character: u32,
    /// Parties ouvertes sans être lues (voir `Reading::part`).
    pub missed: Vec<String>,
    /// Niveau trop bas : seul l'onglet Détails a été ouvert.
    pub summary_only: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Shown {
    #[default]
    Nothing,
    /// Objet que le personnage ne porte pas.
    NotWorn,
    /// Objet visible, mais pas lu avec certitude.
    Unsure,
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
/// Une touche restée sans effet est refaite après ce délai.
const KEY_WAIT: f64 = 2.0;
/// Au plus, sur la page des reliques : un tour, puis un second pour celles qui
/// n'ont pas pu être lues.
const MAX_NEXT: usize = 11;
/// Attente du retour de la fiche avant de conclure qu'on est perdu.
const SHEET_WAIT: f64 = 5.0;
const AVATAR_WAIT: f64 = 0.9;
/// Le temps d'un glissement et de l'arrêt de la rangée.
const DRAG_WAIT: f64 = 1.5;
const START_DELAY: f64 = 2.0;
const START_WAIT: f64 = 120.0;

const TABS: [(Tab, f32, &str); 4] = [
    (Tab::Details, 155.0, "summary"),
    (Tab::LightCone, 248.0, "light_cone"),
    (Tab::Traces, 342.0, "traces"),
    (Tab::Eidolons, 528.0, "eidolon"),
];

/// Zone où l'import a le droit de cliquer. Les boutons qui modifient quelque
/// chose (« Remove », « Reroll », « Smart Equip », « Switch », « Enhance ») sont
/// tous en dessous et à droite, vers (1470 à 1900, 950 à 1030). Sur un écran
/// plus haut que 16:9, le haut de l'interface passe sous zéro.
pub fn is_safe(p: Point) -> bool {
    (120.0..=1440.0).contains(&p.x) && (-200.0..=640.0).contains(&p.y)
}

/// La rangée de portraits a-t-elle défilé entre deux miniatures ? Un simple
/// changement de portrait choisi ou une lueur n'en modifie qu'une petite part.
fn scrolled(before: &[u8], after: &[u8]) -> bool {
    let n = before.iter().zip(after).filter(|(a, b)| a.abs_diff(**b) > 14).count();
    before.len() != after.len() || n * 5 > before.len()
}

/// Au plus, pour revenir au début d'une très longue rangée.
const MAX_REWINDS: u32 = 15;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Start,
    /// Onglet de `TABS`.
    Tab(usize),
    RelicsTab,
    OpenRelics,
    /// Page des reliques, après ce nombre d'appuis sur « suivante ».
    Relic(usize),
    LeaveRelics,
    /// Retour au début de la rangée de portraits.
    Rewind(u32),
    /// Portrait à cette abscisse.
    Avatar(f32),
    Dragged,
}

/// Emplacement de relique sur la page des reliques.
#[derive(Debug, Clone, Copy, PartialEq)]
enum SlotState {
    /// Pas encore vu, ou vu sans être lu.
    Missing,
    Read,
    /// Rien d'équipé à cet emplacement.
    Empty,
}

pub struct Tour {
    step: Step,
    since: f64,
    acted: Option<f64>,
    /// Depuis quand la fiche attendue n'est plus visible.
    hidden: Option<f64>,
    tries: u32,
    seq: u64,
    before: Option<u32>,
    /// Niveau en dessous duquel seul l'onglet Détails est lu.
    min_level: u32,
    visited: HashSet<u32>,
    new_on_page: bool,
    /// La rangée a été ramenée à son début.
    rewound: bool,
    /// Rangée de portraits avant de la faire glisser.
    bar: Vec<u8>,
    /// Où reprendre la rangée de portraits après une fiche.
    resume: f32,
    failures: u32,
    /// Personnages déjà lus en entier lors d'un import précédent.
    skip: HashSet<u32>,
    skipped: usize,
    visits: Vec<Visit>,
    current: Option<Visit>,
    slots: [SlotState; 6],
    /// Dernier emplacement reconnu.
    slot: usize,
    /// Pages de suite où rien n'a été reconnu.
    blind: u32,
}

/// Onglet à cliquer : là où son nom a été lu, à défaut à sa place habituelle.
fn tab_point(view: &View, tab: Tab, y: f32) -> Point {
    let seen = view.tabs.iter().find(|(t, _)| *t == tab).map(|(_, y)| *y);
    Point { x: TAB_X, y: seen.unwrap_or(y), anchor: Anchor::Left }
}

fn avatar(view: &View, x: f32) -> Point {
    Point { x, y: AVATAR_Y + view.top, anchor: Anchor::Center }
}

impl Tour {
    pub fn new(min_level: u32, now: f64) -> Self {
        Self {
            step: Step::Start,
            since: now,
            acted: None,
            hidden: None,
            tries: 0,
            seq: 0,
            before: None,
            min_level,
            visited: HashSet::new(),
            new_on_page: false,
            rewound: false,
            bar: Vec::new(),
            resume: AVATARS.0,
            failures: 0,
            skip: HashSet::new(),
            skipped: 0,
            visits: Vec::new(),
            current: None,
            slots: [SlotState::Missing; 6],
            slot: 0,
            blind: 0,
        }
    }

    /// Personnages à passer : déjà lus en entier récemment.
    pub fn skip(&mut self, done: HashSet<u32>) {
        self.skip = done;
    }

    /// Personnages déjà parcourus.
    pub fn visited(&self) -> usize {
        self.visited.len()
    }

    /// Parmi eux, ceux qui ont été passés.
    pub fn skipped(&self) -> usize {
        self.skipped
    }

    /// Personnages terminés, dans l'ordre.
    pub fn visits(&self) -> &[Visit] {
        &self.visits
    }

    /// Personnage en cours et partie en train d'être ouverte ou lue.
    pub fn place(&self) -> Option<(u32, &'static str)> {
        let part = match self.step {
            Step::Tab(i) => TABS[i].2,
            Step::RelicsTab | Step::OpenRelics | Step::Relic(_) | Step::LeaveRelics => "relics",
            _ => return None,
        };
        self.current.as_ref().map(|c| (c.character, part))
    }

    /// Commence un personnage.
    fn begin(&mut self, character: u32) {
        self.current = Some(Visit { character, missed: Vec::new(), summary_only: false });
    }

    fn miss(&mut self, part: &str) {
        if let Some(c) = &mut self.current {
            c.missed.push(part.to_string());
        }
    }

    /// Quitte la page des reliques, ou renonce à l'ouvrir.
    fn close_relics(&mut self) {
        for i in 0..SLOTS.len() {
            if self.slots[i] == SlotState::Missing {
                self.miss(&format!("relic:{}", SLOTS[i]));
            }
        }
        self.slots = [SlotState::Read; 6];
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
        // Onglets, emplacements et portraits n'existent que sur la fiche : aucun
        // clic tant qu'elle n'est pas visible.
        let on_sheet = matches!(self.step, Step::Tab(_) | Step::RelicsTab | Step::Rewind(_) | Step::Avatar(_))
            || self.step == Step::OpenRelics && self.acted.is_none();
        if on_sheet && !view.sheet {
            let since = *self.hidden.get_or_insert(now);
            return if now - since > SHEET_WAIT { Action::Done(End::Lost) } else { Action::Wait };
        }
        self.hidden = None;
        let read = |part: &str| matches!(&view.shown, Shown::Read(p) if p == part);
        let waited = now - self.since;
        match self.step {
            Step::Start => {
                if let Some(id) = view.character.filter(|_| view.sheet) {
                    // Le temps de lâcher la souris.
                    if now - *self.acted.get_or_insert(now) < START_DELAY {
                        return Action::Wait;
                    }
                    self.visited.insert(id);
                    self.new_on_page = true;
                    if self.skip.contains(&id) {
                        self.skipped += 1;
                        return self.go(Step::Rewind(0), view, now);
                    }
                    self.begin(id);
                    return self.go(Step::Tab(0), view, now);
                }
                if waited > START_WAIT { Action::Done(End::NoSheet) } else { Action::Wait }
            }

            Step::Tab(i) => {
                let (tab, y, part) = TABS[i];
                if view.tab == Some(tab) {
                    self.failures = 0;
                    if read(part) {
                        return self.after_tab(i, view, now);
                    }
                    if waited > READ_TIME {
                        self.miss(part);
                        return self.after_tab(i, view, now);
                    }
                    return Action::Wait;
                }
                self.act(Action::Click(tab_point(view, tab, y)), now).unwrap_or_else(|| self.failed(view, now))
            }

            Step::RelicsTab => {
                if view.tab == Some(Tab::Relics) {
                    return self.go(Step::OpenRelics, view, now);
                }
                self.act(Action::Click(tab_point(view, Tab::Relics, 434.0)), now).unwrap_or_else(|| self.failed(view, now))
            }

            Step::OpenRelics => {
                // La liste des reliques n'a plus les onglets de la fiche.
                if self.acted.is_some() && !view.sheet {
                    // Le premier emplacement attendu est la tête.
                    (self.slot, self.blind) = (SLOTS.len() - 1, 0);
                    return self.go(Step::Relic(0), view, now);
                }
                match self.act(Action::Click(HEAD), now) {
                    Some(a) => a,
                    None => {
                        self.close_relics();
                        self.go(Step::Tab(2), view, now)
                    }
                }
            }

            Step::Relic(n) => {
                if view.sheet {
                    // Revenu à la fiche sans l'avoir demandé.
                    self.close_relics();
                    return self.go(Step::Tab(2), view, now);
                }
                let shown = SLOTS.iter().position(|s| read(&format!("relic:{s}")));
                if n > 0 && shown == Some(self.slot) {
                    // Toujours la même relique : la touche n'a rien fait.
                    if waited < KEY_WAIT {
                        return Action::Wait;
                    }
                    if self.tries == 0 {
                        self.tries = 1;
                        self.since = now;
                        return Action::NextRelic;
                    }
                    return self.go(Step::LeaveRelics, view, now);
                }
                let expected = (self.slot + 1) % SLOTS.len();
                let empty = view.shown == Shown::NotWorn && (n == 0 || view.seq != self.seq) && waited > NOT_WORN_AFTER;
                if shown.is_none() && !empty && waited <= READ_TIME {
                    return Action::Wait;
                }
                // Une relique lue dit d'elle-même où l'on est.
                self.slot = shown.unwrap_or(expected);
                if shown.is_some() {
                    self.slots[self.slot] = SlotState::Read;
                } else if empty && self.slots[self.slot] == SlotState::Missing {
                    self.slots[self.slot] = SlotState::Empty;
                }
                self.blind = if view.shown == Shown::Nothing { self.blind + 1 } else { 0 };
                // Rien qui ressemble à une relique, dès l'arrivée ou deux fois de
                // suite : page inattendue, on en sort.
                let lost = self.blind >= 2 || self.blind == 1 && n == 0;
                if lost || n >= MAX_NEXT || !self.slots.contains(&SlotState::Missing) {
                    return self.go(Step::LeaveRelics, view, now);
                }
                self.go(Step::Relic(n + 1), view, now);
                Action::NextRelic
            }

            Step::LeaveRelics => {
                if view.sheet {
                    self.close_relics();
                    return self.go(Step::Tab(2), view, now);
                }
                // Un second « retour » quitterait la fiche : il n'est refait que si
                // une relique est encore affichée.
                let still = self.tries == 1 && waited > KEY_WAIT && view.shown != Shown::Nothing;
                if self.tries == 0 || still {
                    self.tries += 1;
                    return Action::Back;
                }
                if waited > SHEET_WAIT + KEY_WAIT { Action::Done(End::Lost) } else { Action::Wait }
            }

            Step::Rewind(n) => {
                if self.acted.is_none() {
                    self.acted = Some(now);
                    self.bar = view.bar.clone();
                    return Action::Drag(avatar(view, 520.0), avatar(view, 1360.0));
                }
                if waited < DRAG_WAIT {
                    return Action::Wait;
                }
                if n + 1 < MAX_REWINDS && scrolled(&self.bar, &view.bar) {
                    return self.go(Step::Rewind(n + 1), view, now);
                }
                self.rewound = true;
                self.resume = AVATARS.0;
                self.go(Step::Avatar(AVATARS.0), view, now)
            }

            Step::Avatar(x) => {
                if x > AVATARS.1 {
                    if !self.new_on_page {
                        return Action::Done(End::Finished);
                    }
                    self.new_on_page = false;
                    self.resume = AVATARS.0;
                    self.bar = view.bar.clone();
                    self.go(Step::Dragged, view, now);
                    return Action::Drag(avatar(view, 1360.0), avatar(view, 520.0));
                }
                let Some(at) = self.acted else {
                    self.acted = Some(now);
                    return Action::Click(avatar(view, x));
                };
                if let Some(id) = view.character.filter(|id| self.before != Some(*id)) {
                    if self.visited.insert(id) {
                        self.new_on_page = true;
                        if self.skip.contains(&id) {
                            self.skipped += 1;
                            return self.go(Step::Avatar(x + AVATAR_STEP), view, now);
                        }
                        self.resume = x + AVATAR_STEP;
                        self.begin(id);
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
                if waited > DRAG_WAIT {
                    if !scrolled(&self.bar, &view.bar) {
                        // Bout de la rangée : tout a été vu.
                        return Action::Done(End::Finished);
                    }
                    return self.go(Step::Avatar(AVATARS.0), view, now);
                }
                Action::Wait
            }
        }
    }

    fn after_tab(&mut self, i: usize, view: &View, now: f64) -> Action {
        let low = view.level.is_some_and(|l| l < self.min_level);
        let next = match i {
            0 if low => {
                if let Some(c) = &mut self.current {
                    c.summary_only = true;
                }
                self.next_character()
            }
            1 => {
                self.slots = [SlotState::Missing; 6];
                Step::RelicsTab
            }
            3 => self.next_character(),
            _ => Step::Tab(i + 1),
        };
        self.go(next, view, now)
    }

    fn next_character(&mut self) -> Step {
        self.visits.extend(self.current.take());
        if self.rewound { Step::Avatar(self.resume) } else { Step::Rewind(0) }
    }

    /// Un onglet n'a pas répondu : au deuxième d'affilée, on s'arrête.
    fn failed(&mut self, view: &View, now: f64) -> Action {
        self.failures += 1;
        if self.failures >= 2 {
            return Action::Done(End::NoResponse);
        }
        match self.step {
            Step::Tab(i) => {
                self.miss(TABS[i].2);
                self.after_tab(i, view, now)
            }
            _ => {
                self.close_relics();
                self.go(Step::Tab(2), view, now)
            }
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
        roster: usize,
        /// Premier portrait visible ; neuf tiennent à l'écran.
        scroll: usize,
        tab: Tab,
        relic: Option<usize>,
        seq: u64,
        frozen: bool,
        log: Vec<String>,
        /// Appuis sur « suivante » que le jeu ignore.
        deaf: usize,
        /// Emplacement illisible au premier passage.
        blurred: Option<usize>,
    }

    impl Game {
        fn view(&self) -> View {
            if self.relic.is_some() && self.relic == self.blurred {
                return View { shown: Shown::Unsure, ..self.base() };
            }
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
                sheet: self.relic.is_none(),
                // Le titre reste affiché au-dessus de la liste des reliques.
                tab: Some(self.tab),
                character: Some(1000 + self.character as u32),
                level: Some(level),
                shown: Shown::Nothing,
                bar: vec![(self.scroll * 20) as u8; 50],
                seq: self.seq,
                ..View::default()
            }
        }

        fn act(&mut self, a: Action) {
            if self.frozen {
                return;
            }
            self.seq += 1;
            if let Action::Click(p) | Action::Drag(p, _) = a {
                assert!(is_safe(p), "clic hors de la zone permise : {p:?}");
            }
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
                    let i = self.scroll + ((p.x - 455.0) / 99.0) as usize;
                    if i < self.roster {
                        self.character = i;
                    }
                }
                Action::NextRelic if self.deaf > 0 => self.deaf -= 1,
                Action::NextRelic => {
                    let i = self.relic.expect("page des reliques");
                    if self.blurred == Some(i) {
                        self.blurred = None;
                    }
                    self.relic = Some((i + 1) % 6);
                }
                Action::Back => {
                    assert!(self.relic.take().is_some(), "retour demandé hors de la page des reliques");
                }
                Action::Drag(a, b) => {
                    assert_eq!(self.relic, None, "portraits glissés hors de la fiche");
                    let last = self.roster.saturating_sub(9);
                    self.scroll = if a.x < b.x { self.scroll.saturating_sub(8) } else { (self.scroll + 8).min(last) };
                }
                Action::Wait | Action::Done(_) => {}
            }
        }
    }

    fn play(frozen: bool) -> (End, Vec<String>, usize) {
        play_from(Game { frozen, ..game(3) })
    }

    fn game(roster: usize) -> Game {
        Game { character: 0, roster, scroll: 0, tab: Tab::Details, relic: None, seq: 0, frozen: false, log: Vec::new(), deaf: 0, blurred: None }
    }

    fn play_from(game: Game) -> (End, Vec<String>, usize) {
        let (end, log, tour) = play_tour(game, Tour::new(60, 0.0));
        (end, log, tour.visited())
    }

    fn play_tour(mut game: Game, mut tour: Tour) -> (End, Vec<String>, Tour) {
        for i in 0..20_000 {
            let view = game.view();
            if let Shown::Read(p) = &view.shown {
                let entry = format!("{}:{p}", game.character);
                if game.log.last() != Some(&entry) {
                    game.log.push(entry);
                }
            }
            match tour.step(&view, i as f64 * 0.2) {
                Action::Done(end) => return (end, game.log, tour),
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

    /// Parti du milieu d'une longue liste, l'import revient au début et va
    /// jusqu'au dernier.
    #[test]
    fn a_long_roster_is_read_from_end_to_end() {
        let game = Game { character: 14, scroll: 10, tab: Tab::Traces, ..game(31) };
        let (end, log, visited) = play_from(game);
        assert_eq!((end, visited), (End::Finished, 31));
        for c in (0..31).filter(|c| *c > 2) {
            assert_eq!(log.iter().filter(|l| l.starts_with(&format!("{c}:"))).collect::<HashSet<_>>().len(), 10, "personnage {c}");
        }
    }

    /// Une touche ignorée ou une relique floue ne décale pas la suite.
    #[test]
    fn a_missed_key_or_a_blurred_relic_is_tried_again() {
        for g in [Game { deaf: 1, ..game(1) }, Game { blurred: Some(3), ..game(1) }] {
            let (end, log, tour) = play_tour(g, Tour::new(60, 0.0));
            assert_eq!(end, End::Finished);
            assert_eq!(log.iter().collect::<HashSet<_>>().len(), 10, "{log:?}");
            assert_eq!(tour.visits(), [Visit { character: 1000, missed: vec![], summary_only: false }]);
        }
    }

    /// Une touche qui ne répond jamais : le reste est lu, et ce qui manque est dit.
    #[test]
    fn what_was_not_read_is_reported() {
        let (end, _, tour) = play_tour(Game { deaf: 99, ..game(1) }, Tour::new(60, 0.0));
        assert_eq!(end, End::Finished);
        assert_eq!(tour.visits()[0].missed, ["relic:hands", "relic:body", "relic:feet", "relic:sphere", "relic:rope"]);
    }

    /// Reprise : les personnages déjà lus en entier ne sont pas rouverts.
    #[test]
    fn a_second_import_skips_what_is_done() {
        let mut tour = Tour::new(60, 0.0);
        tour.skip((1000..1025).collect());
        let (end, log, tour) = play_tour(Game { character: 14, scroll: 10, ..game(31) }, tour);
        assert_eq!((end, tour.visited(), tour.skipped()), (End::Finished, 31, 25));
        assert_eq!(tour.visits().iter().map(|v| v.character).collect::<Vec<_>>(), (1025..1031).collect::<Vec<_>>());
        assert!(!log.iter().any(|l| l.contains("relic") && l[..2].parse::<u32>().is_ok_and(|c| c < 25)));
    }

    /// Les onglets sont cliqués là où ils ont été lus.
    #[test]
    fn tabs_are_clicked_where_they_were_read() {
        let mut tour = Tour::new(0, 0.0);
        let view = View {
            sheet: true,
            tab: Some(Tab::Traces),
            character: Some(1001),
            tabs: vec![(Tab::Details, 131.0)],
            ..View::default()
        };
        let clicked = (0..30).find_map(|i| match tour.step(&view, i as f64 * 0.3) {
            Action::Click(p) => Some(p.y),
            _ => None,
        });
        assert_eq!(clicked, Some(131.0));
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
