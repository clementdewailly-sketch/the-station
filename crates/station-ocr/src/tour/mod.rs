//! Import automatique : parcourt les fiches des personnages comme le ferait le
//! joueur, pendant que [`Watcher`](crate::Watcher) les lit.
//!
//! Il part de n'importe où : de la fiche, de la page des équipes, ou de
//! l'exploration en passant par le téléphone du jeu (voir [`pages`]).
//!
//! Ce module décide seulement du prochain geste ; il ne touche à rien. Les
//! gestes possibles sont limités à ceux ci-dessous : onglets, emplacements de
//! reliques, portraits du haut, « relique suivante » et « retour ». Les boutons
//! qui changent quelque chose (Améliorer, Retirer, Changer…) ne sont jamais
//! visés.

pub mod pages;

use std::collections::{BTreeMap, HashSet};

use station_core::screen::{Anchor, Tab, Tile};

use crate::portraits::Portrait;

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
    /// Icône du téléphone.
    Open(Point),
    /// Bouton de la page d'un Ex-eidolon, vers les six autres.
    Original(Point),
    /// Flèche « équipe suivante ».
    NextTeam,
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
    /// Ni la fiche, ni la page des équipes, ni le téléphone n'a pu être ouvert.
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
    /// Portraits visibles en haut de la fiche, de gauche à droite.
    pub portraits: Vec<Portrait>,
    /// Augmente à chaque changement du panneau.
    pub seq: u64,
    /// Hauteur des onglets, telle que lue à l'écran.
    pub tabs: Vec<(Tab, f32)>,
    /// Décalage vertical de l'en-tête quand l'écran n'est pas en 16:9.
    pub top: f32,
    /// Page d'un Ex-eidolon : le bouton vers les six autres, tel que lu.
    pub original: Option<(f32, f32)>,
    /// Page de composition d'équipe, si elle est ouverte.
    pub team: Option<TeamView>,
    /// Icônes du téléphone, s'il est ouvert.
    pub menu: Vec<(Tile, f32, f32)>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TeamView {
    /// Numéro de l'emplacement choisi, et sa place dans la barre du haut.
    pub slot: Option<u32>,
    pub x: f32,
    /// L'équipe de cet emplacement est lue avec certitude.
    pub read: bool,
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
/// Un portrait plus au bord peut être coupé : il sera choisi après défilement.
const AVATARS: (f32, f32) = (470.0, 1440.0);
/// Début et fin d'un glissement de sept portraits : les neuf visibles en gardent
/// deux, qui prouvent qu'aucun n'a été sauté.
const DRAG: (f32, f32) = (1360.0, 604.0);
/// Au plus, pour une très longue rangée.
const MAX_DRAGS: u32 = 60;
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
/// Un nom déjà affiché ne change pas : attente avant un second clic sur son
/// portrait, puis avant de passer au suivant.
const AVATAR_WAIT: f64 = 0.9;
/// Fiche au nom inconnu : le temps que l'en-tête finisse d'apparaître.
const UNKNOWN_WAIT: f64 = 0.8;
/// Avant de juger une rangée immobile après un glissement.
const DRAG_WAIT: f64 = 0.3;
const START_DELAY: f64 = 2.0;

const TABS: [(Tab, f32, &str); 4] = [
    (Tab::Details, 155.0, "summary"),
    (Tab::LightCone, 248.0, "light_cone"),
    (Tab::Traces, 342.0, "traces"),
    (Tab::Eidolons, 528.0, "eidolon"),
];

const EIDOLONS: usize = 3;

/// Zone où l'import a le droit de cliquer. Les boutons qui modifient quelque
/// chose (« Remove », « Reroll », « Smart Equip », « Switch », « Enhance ») sont
/// tous en dessous et à droite, vers (1470 à 1900, 950 à 1030). Sur un écran
/// plus haut que 16:9, le haut de l'interface passe sous zéro.
pub fn is_safe(p: Point) -> bool {
    (120.0..=1440.0).contains(&p.x) && (-200.0..=640.0).contains(&p.y)
}

/// Place du bouton de la page d'un Ex-eidolon. Elle est hors de la zone permise :
/// l'import n'y clique que si le texte entier du bouton vient d'y être lu.
pub fn is_original(p: Point) -> bool {
    p.anchor == Anchor::Right && (1500.0..=1900.0).contains(&p.x) && (940.0..=1030.0).contains(&p.y)
}

/// Même rangée, aux mêmes places.
fn still(before: &[Portrait], after: &[Portrait]) -> bool {
    before.len() == after.len() && before.iter().zip(after).all(|(a, b)| (a.x - b.x).abs() < 5.0 && a.same(b))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    Start,
    /// En route vers la page de cette icône.
    Reach(Tile),
    /// Retour au premier emplacement d'équipe.
    FirstTeam,
    /// Lecture de l'équipe affichée.
    Team,
    NextTeam,
    /// Onglet de `TABS`.
    Tab(usize),
    /// Page d'un Ex-eidolon quittée : on attend les six autres.
    Original,
    RelicsTab,
    OpenRelics,
    /// Page des reliques, après ce nombre d'appuis sur « suivante ».
    Relic(usize),
    LeaveRelics,
    /// Choix du prochain portrait.
    Pick,
    /// Portrait cliqué, à cette abscisse : on attend sa fiche.
    Avatar(f32),
    /// Rangée glissée : on attend qu'elle s'arrête.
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
    /// Portraits déjà ouverts.
    opened: Vec<Portrait>,
    /// Rangée vue à l'image précédente, puis avant le dernier glissement.
    row: Vec<Portrait>,
    dragged: Vec<Portrait>,
    drags: u32,
    /// Le bout droit a été atteint : on revient vers la gauche.
    leftward: bool,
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
    /// Ce qu'il reste à lire, dans l'ordre.
    goals: Vec<Tile>,
    /// Dernière fois que l'écran a montré une page connue ou reçu une touche.
    lost: f64,
    /// Un geste vient d'être fait : aucune image prise depuis n'a été vue.
    gestured: bool,
    /// Appuis sur « retour » depuis la dernière page connue.
    backs: u32,
    /// Emplacement d'équipe affiché avant le dernier geste.
    slot_before: Option<u32>,
    /// Emplacements d'équipe parcourus, et vrai pour ceux qui ont été lus.
    teams: BTreeMap<u32, bool>,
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
            opened: Vec::new(),
            row: Vec::new(),
            dragged: Vec::new(),
            drags: 0,
            leftward: false,
            failures: 0,
            skip: HashSet::new(),
            skipped: 0,
            visits: Vec::new(),
            current: None,
            slots: [SlotState::Missing; 6],
            slot: 0,
            blind: 0,
            goals: vec![Tile::Characters],
            lost: now,
            gestured: false,
            backs: 0,
            slot_before: None,
            teams: BTreeMap::new(),
        }
    }

    /// Personnages à passer : déjà lus en entier récemment.
    pub fn skip(&mut self, done: HashSet<u32>) {
        self.skip = done;
    }

    /// Ce que le joueur a choisi de lire.
    pub fn read_only(&mut self, characters: bool, teams: bool) {
        self.goals = [(Tile::Teams, teams), (Tile::Characters, characters)].iter().filter(|g| g.1).map(|g| g.0).collect();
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
            Step::Original => "eidolon",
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

    /// Prochain geste. Une étape finie enchaîne sur la suivante sans attendre
    /// l'image d'après.
    pub fn step(&mut self, view: &View, now: f64) -> Action {
        if std::mem::take(&mut self.gestured) {
            // Première image depuis le geste, prise avant que le jeu réponde. Sur
            // un PC lent, sa lecture dure plus que `RETRY` : l'attente part d'ici,
            // sinon le geste serait refait sur une page qui change déjà.
            self.acted = self.acted.map(|_| now);
            (self.since, self.lost) = (now, now);
        }
        for _ in 0..4 {
            let step = self.step;
            let action = self.advance(view, now);
            if action != Action::Wait || self.step == step {
                self.gestured = !matches!(action, Action::Wait | Action::Done(_));
                return action;
            }
        }
        Action::Wait
    }

    fn advance(&mut self, view: &View, now: f64) -> Action {
        // Onglets, emplacements et portraits n'existent que sur la fiche : aucun
        // clic tant qu'elle n'est pas visible.
        let on_sheet = matches!(self.step, Step::Tab(_) | Step::Original | Step::RelicsTab | Step::Pick | Step::Avatar(_) | Step::Dragged)
            || self.step == Step::OpenRelics && self.acted.is_none();
        if on_sheet && !view.sheet {
            let since = *self.hidden.get_or_insert(now);
            return if now - since > SHEET_WAIT { Action::Done(End::Lost) } else { Action::Wait };
        }
        self.hidden = None;
        let read = |part: &str| matches!(&view.shown, Shown::Read(p) if p == part);
        let waited = now - self.since;
        match self.step {
            Step::Start => self.start(view, now),
            Step::Reach(page) => self.reach(page, view, now),
            Step::FirstTeam => self.first_team(view, now),
            Step::Team => self.team(view, now),
            Step::NextTeam => self.next_team(view, now),

            Step::Tab(i) => {
                let (tab, y, part) = TABS[i];
                if view.tab == Some(tab) {
                    self.failures = 0;
                    if read(part) {
                        return self.after_tab(i, view, now);
                    }
                    if view.original.is_some() && (read("ex_eidolon") || waited > READ_TIME / 2.0) {
                        return self.go(Step::Original, view, now);
                    }
                    if waited > READ_TIME {
                        self.miss(part);
                        return self.after_tab(i, view, now);
                    }
                    return Action::Wait;
                }
                self.act(Action::Click(tab_point(view, tab, y)), now).unwrap_or_else(|| self.failed(view, now))
            }

            Step::Original => {
                if read("eidolon") {
                    return self.after_tab(EIDOLONS, view, now);
                }
                let action = match view.original {
                    Some((x, y)) => self.act(Action::Original(Point { x, y, anchor: Anchor::Right }), now),
                    None => (waited <= READ_TIME).then_some(Action::Wait),
                };
                action.unwrap_or_else(|| {
                    self.miss("eidolon");
                    self.after_tab(EIDOLONS, view, now)
                })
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

            Step::Pick => self.pick(view, now),

            Step::Avatar(x) => {
                let new = view.character.filter(|id| self.before != Some(*id));
                if let Some(id) = new {
                    if !self.visited.insert(id) {
                        return self.go(Step::Pick, view, now);
                    }
                    if self.skip.contains(&id) {
                        self.skipped += 1;
                        return self.go(Step::Pick, view, now);
                    }
                    self.begin(id);
                    return self.go(Step::Tab(0), view, now);
                }
                // Nom que l'app ne connaît pas : rien à y lire.
                if view.character.is_none() && self.before.is_some() && waited > UNKNOWN_WAIT {
                    return self.go(Step::Pick, view, now);
                }
                if waited < AVATAR_WAIT {
                    return Action::Wait;
                }
                if self.tries == 0 {
                    // Clic ignoré, ou portrait du personnage déjà affiché.
                    (self.tries, self.since) = (1, now);
                    return Action::Click(avatar(view, x));
                }
                self.go(Step::Pick, view, now)
            }

            Step::Dragged => {
                let row = std::mem::replace(&mut self.row, view.portraits.clone());
                if waited < DRAG_WAIT || !still(&row, &view.portraits) && waited < SHEET_WAIT {
                    return Action::Wait;
                }
                if still(&self.dragged, &view.portraits) {
                    // Bout de la rangée.
                    if self.leftward {
                        return self.next_goal(view, now);
                    }
                    self.leftward = true;
                } else if !view.portraits.iter().any(|p| self.opened.iter().any(|o| o.same(p))) {
                    // Allé trop loin : un portrait a pu passer sans être vu.
                    return self.drag(view, now, !self.leftward, 0.5);
                }
                self.go(Step::Pick, view, now)
            }
        }
    }

    /// Clique sur le premier portrait pas encore ouvert ; à défaut, fait
    /// défiler la rangée.
    fn pick(&mut self, view: &View, now: f64) -> Action {
        // Un portrait choisi peut faire bouger la rangée : on attend l'arrêt.
        let row = std::mem::replace(&mut self.row, view.portraits.clone());
        let waited = now - self.since;
        if view.portraits.is_empty() || !still(&row, &view.portraits) {
            return if waited > SHEET_WAIT { Action::Done(End::Lost) } else { Action::Wait };
        }
        let reachable = |p: &&Portrait| (AVATARS.0..=AVATARS.1).contains(&p.x);
        let next = view.portraits.iter().filter(reachable).find(|p| !self.opened.iter().any(|o| o.same(p)));
        if let Some(p) = next {
            self.opened.push(p.clone());
            self.go(Step::Avatar(p.x), view, now);
            return Action::Click(avatar(view, p.x));
        }
        if self.drags >= MAX_DRAGS {
            return self.next_goal(view, now);
        }
        self.drag(view, now, self.leftward, 1.0)
    }

    /// Fait défiler la rangée d'une part de [`DRAG`], vers son début ou sa fin.
    fn drag(&mut self, view: &View, now: f64, to_start: bool, part: f32) -> Action {
        self.drags += 1;
        self.dragged = view.portraits.clone();
        self.go(Step::Dragged, view, now);
        let (right, left) = (avatar(view, DRAG.0), avatar(view, DRAG.0 + (DRAG.1 - DRAG.0) * part));
        if to_start { Action::Drag(left, right) } else { Action::Drag(right, left) }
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
            EIDOLONS => self.next_character(),
            _ => Step::Tab(i + 1),
        };
        self.go(next, view, now)
    }

    fn next_character(&mut self) -> Step {
        self.visits.extend(self.current.take());
        Step::Pick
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
mod tests;
