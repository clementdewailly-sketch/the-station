//! Suit les images de la fenêtre du jeu et en tire les lectures utiles.
//!
//! Objectif : ne presque rien coûter quand il n'y a rien à lire. L'en-tête
//! (une petite zone) sert de porte d'entrée ; le reste n'est lu que sur la
//! fiche d'un personnage, et seulement quand l'image a changé.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use station_core::catalogue::Catalogue;
use station_core::enka::Relic;
use station_core::screen::{self, *};

use crate::tour::{Shown, View};
use crate::{Image, Ocr, OcrError, Rect};

/// Ce que le jeu affiche, pour l'interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// Rien qui se lise (exploration, combat, autre menu).
    Other,
    Character(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Lecture confirmée sur un personnage.
    Reading { character_id: u32, reading: Reading },
    /// Fiche au nom inconnu : probablement le Pionnier et son pseudo.
    UnknownName { name: String, path: String },
    /// UID affiché en bas de l'écran.
    Uid(String),
    /// Résultat d'un défi de fin de jeu.
    Endgame { result: EndgameResult, teams: Vec<Lineup> },
    /// Équipe affichée pendant l'exploration.
    Lineup(Lineup),
    /// Relique du Sac que personne ne porte.
    BagRelic(Relic),
    /// Succès accomplis, vus dans la liste du jeu.
    Achievements(Vec<u32>),
}

/// Image réduite en niveaux de gris, pour savoir si une zone a changé.
#[derive(Default, Clone, PartialEq)]
struct Signature(Vec<u8>);

impl Signature {
    fn of(img: &Image, r: Rect) -> Self {
        let (w, h) = ((r.w / 10.0).ceil().max(1.0) as usize, (r.h / 10.0).ceil().max(1.0) as usize);
        let small = img.crop_resized(r, w, h);
        Self(small.rgb.chunks_exact(3).map(|p| ((p[0] as u16 + 2 * p[1] as u16 + p[2] as u16) / 4) as u8).collect())
    }

    /// Part des cases qui ont nettement changé.
    fn difference(&self, other: &Self) -> f32 {
        if self.0.len() != other.0.len() || self.0.is_empty() {
            return 1.0;
        }
        let n = self.0.iter().zip(&other.0).filter(|(a, b)| a.abs_diff(**b) > 14).count();
        n as f32 / self.0.len() as f32
    }
}

/// Agitation habituelle d'une zone : le décor du jeu bouge derrière les textes,
/// et ce mouvement continu ne doit pas passer pour un nouvel écran.
#[derive(Default)]
struct Motion {
    recent: Vec<f32>,
}

impl Motion {
    const WINDOW: usize = 5;

    /// Ajoute un écart entre deux images ; renvoie l'agitation de fond, c'est-à-dire
    /// le plus faible des derniers écarts (0 tant qu'il y en a trop peu).
    fn floor(&mut self, change: f32) -> f32 {
        let full = self.recent.len() == Self::WINDOW;
        let floor = if full { self.recent.iter().copied().fold(1.0, f32::min) } else { 0.0 };
        if full {
            self.recent.remove(0);
        }
        self.recent.push(change);
        floor
    }
}

const CHANGED: f32 = 0.003;
/// Au-delà, le panneau est en pleine transition : on attend.
const MOVING: f32 = 0.04;
/// Une transition ne dure pas : au bout d'autant d'images, on lit quand même.
/// Deux lectures égales restent exigées, une image de passage ne compte donc pas.
const MAX_MOVING: u32 = 2;
/// Lectures infructueuses d'une même image avant de passer à autre chose.
const MAX_TRIES: u32 = 4;
/// Essais de lecture de l'UID à chaque arrivée sur les fiches.
const UID_TRIES: u32 = 6;
/// Relecture de contrôle, au cas où un petit changement serait passé inaperçu.
const RECHECK: f64 = 8.0;
/// Même contrôle sur un décor animé, où un changement se remarque moins bien.
const RECHECK_ANIMATED: f64 = 2.5;
/// Intervalle de recherche d'un écran de résultat.
const RESULT_EVERY: f64 = 2.0;
/// Recherche de l'équipe : souvent tant qu'elle n'est pas confirmée, puis moins.
const TEAM_EVERY: f64 = 3.0;
const TEAM_KNOWN: f64 = 12.0;
/// Durée pendant laquelle le dernier mode de fin de jeu ouvert reste valable.
const MODE_MEMORY: f64 = 40.0 * 60.0;

/// Sans en-tête, la liste des reliques ou des cônes est peut-être ouverte : on
/// attend tout ce temps avant de conclure que la fiche a été quittée.
const LEAVE_AFTER: f64 = 12.0;

/// Après un changement de personnage, le panneau peut encore montrer le
/// précédent un court instant : rien n'est lu pendant ce temps.
const NEW_CHARACTER: f64 = 0.5;
/// Hauteur de la ligne « Voie / Nom » en 16:9.
const HEADER_Y: f32 = 80.0;

/// Titre de la fenêtre « Détails des stats ».
const POPUP_TITLE: Zone = Zone { x: 430.0, y: 270.0, w: 420.0, h: 76.0, anchor: Anchor::Center };

/// Ce que donne la lecture d'une page.
enum Seen {
    Reading(Reading),
    /// Objet reconnu, mais que le personnage ne porte pas.
    NotWorn,
    /// Objet visible, mais lecture incomplète.
    Unsure,
    Nothing,
}

#[derive(Default)]
struct AchievementPage {
    open: bool,
    sig: Signature,
    moving: u32,
    /// Lectures de l'image affichée.
    reads: u32,
    /// Nombre de fois où chaque succès a été lu comme accompli.
    seen: BTreeMap<u32, u32>,
}

struct Context {
    id: u32,
    path: String,
}

pub struct Watcher {
    ocr: Ocr,
    catalogue: Arc<Catalogue>,
    names: Names,
    female: bool,
    session: Session,

    header_sig: Signature,
    /// Onglets de la fiche visibles à gauche.
    tabs: bool,
    tabs_missed: bool,
    tabs_sig: Signature,
    header: Option<Header>,
    /// En-tête illisible sur la dernière image : à confirmer.
    header_missed: bool,
    panel_sig: Signature,
    motion: Motion,
    moving: u32,
    recheck: f64,
    context: Option<Context>,
    /// Quand le personnage affiché a changé.
    changed_at: f64,
    /// Disposition de l'interface sur un écran large, une fois connue.
    centered: Option<bool>,
    trial: bool,
    /// Le Sac est ouvert sur ses reliques.
    bag: bool,
    bag_sig: Signature,
    bag_seen: Option<Relic>,
    bag_sent: Vec<Relic>,
    bag_tries: u32,
    achievements: AchievementPage,
    tries: u32,
    settled_at: Option<f64>,
    /// Lectures vides de suite sans en-tête : la fiche a été quittée.
    blanks: u32,
    blank_since: f64,
    uid: Option<String>,
    /// UID lu une fois, à confirmer.
    uid_seen: Option<String>,
    uid_tries: u32,

    next_result: f64,
    result: Option<(EndgameResult, u32)>,
    result_sent: bool,
    last_mode: Option<(EndgameMode, f64)>,
    unknown_sent: Option<String>,

    next_team: f64,
    team: Option<(Lineup, u32)>,
    view: View,
    /// Texte lu sur la page en cours, puis sur chaque page : pour comprendre ce
    /// qui n'a pas été reconnu, sans image.
    zones: RefCell<Vec<String>>,
    pages: BTreeMap<String, String>,
    /// Équipes vues depuis l'ouverture du mode de fin de jeu en cours.
    run_teams: Vec<Lineup>,
}

impl Watcher {
    pub fn new(ocr: Ocr, catalogue: Arc<Catalogue>, extra: &ExtraNames) -> Self {
        let names = Names::new(&catalogue, extra);
        Self {
            ocr,
            catalogue,
            names,
            female: false,
            session: Session::default(),
            header_sig: Signature::default(),
            tabs: false,
            tabs_missed: false,
            tabs_sig: Signature::default(),
            header: None,
            header_missed: false,
            panel_sig: Signature::default(),
            motion: Motion::default(),
            moving: 0,
            recheck: RECHECK,
            context: None,
            changed_at: f64::NEG_INFINITY,
            centered: None,
            trial: false,
            bag: false,
            bag_sig: Signature::default(),
            bag_seen: None,
            bag_sent: Vec::new(),
            bag_tries: 0,
            achievements: AchievementPage::default(),
            tries: 0,
            settled_at: None,
            blanks: 0,
            blank_since: 0.0,
            uid: None,
            uid_seen: None,
            uid_tries: 0,
            next_result: 0.0,
            result: None,
            result_sent: false,
            last_mode: None,
            unknown_sent: None,
            next_team: 0.0,
            team: None,
            view: View::default(),
            zones: RefCell::default(),
            pages: BTreeMap::new(),
            run_teams: Vec::new(),
        }
    }

    /// Pseudos connus et genre du Pionnier.
    pub fn set_player(&mut self, nicknames: &[String], female: bool) {
        self.names.nicknames = nicknames.iter().map(|n| screen::normalize(n)).filter(|n| !n.is_empty()).collect();
        self.female = female;
        self.unknown_sent = None;
        self.header_sig = Signature::default();
    }

    /// À appeler quand le compte change ou qu'un enregistrement a échoué.
    pub fn reset(&mut self) {
        self.session.clear();
        self.bag_sent.clear();
        self.achievements = AchievementPage { open: self.achievements.open, ..AchievementPage::default() };
        self.bag_sig = Signature::default();
        self.panel_sig = Signature::default();
        self.settled_at = None;
        self.tries = 0;
    }

    /// Oublie aussi l'UID : le jeu a été relancé, peut-être sur un autre compte.
    pub fn restart(&mut self) {
        self.reset();
        self.header_sig = Signature::default();
        (self.header, self.context, self.uid, self.last_mode) = (None, None, None, None);
        (self.result, self.result_sent, self.unknown_sent) = (None, false, None);
        self.team = None;
        self.run_teams.clear();
    }

    /// Ce que montre l'écran, pour l'import automatique.
    pub fn view(&self) -> View {
        View {
            sheet: self.tabs,
            tab: self.header.as_ref().and_then(|h| h.tab),
            character: self.context.as_ref().map(|c| c.id),
            ..self.view.clone()
        }
    }

    /// Le panneau a changé : ce qui y avait été lu ne vaut plus.
    fn renew(&mut self) {
        self.view.shown = Shown::Nothing;
        self.view.seq += 1;
    }

    /// Faux tant que l'UID de l'écran est en cours de lecture : on ne sait pas
    /// encore à quel compte appartiennent les lectures.
    pub fn uid_settled(&self) -> bool {
        self.context.is_none() || self.uid_tries >= UID_TRIES
    }

    pub fn page(&self) -> Page {
        self.context.as_ref().map_or(Page::Other, |c| Page::Character(c.id))
    }

    /// Correspondance entre l'image et l'interface du jeu.
    pub fn viewport(&self, width: usize, height: usize) -> Viewport {
        Viewport { centered: self.centered.unwrap_or(false), ..Viewport::new(width, height) }
    }

    fn rect(view: &Viewport, z: Zone) -> Rect {
        let z = if z.anchor == Anchor::Center { z } else { view.grown(z) };
        let (x, y, w, h) = view.to_pixels(z);
        Rect::new(x, y, w, h)
    }

    /// Lit une zone. `zoom` s'applique à l'interface de référence, pour un
    /// coût identique quelle que soit la définition de l'écran.
    fn read(&self, img: &Image, view: &Viewport, z: Zone, zoom: f32) -> Result<Vec<Line>, OcrError> {
        let lines: Vec<Line> = self
            .ocr
            .read(img, Self::rect(view, z), zoom / view.scale)?
            .into_iter()
            .map(|l| view.line(z.anchor, l.text, (l.rect.x, l.rect.y, l.rect.w, l.rect.h), l.confidence))
            .collect();
        let name = match z {
            z if z.x == TRACE_TREE.x => "traces",
            PANEL => "panneau",
            ACTION => "bouton",
            BAG_PANEL => "sac",
            BAG_OWNER => "porteur",
            _ => return Ok(lines),
        };
        let texts: Vec<String> =
            lines.iter().map(|l| format!("{} [{:.0},{:.0} {:.0} %]", l.text, l.x, l.y, l.confidence * 100.0)).collect();
        self.zones.borrow_mut().push(format!("  {name} : {}", texts.join(" | ")));
        Ok(lines)
    }

    /// Ce qui a été lu sur les dernières pages, en texte. Ne contient ni image
    /// ni UID.
    pub fn diagnostic(&self) -> String {
        self.pages.iter().map(|(page, text)| format!("{page}\n{text}\n")).collect()
    }

    /// Garde le texte de la page qui vient d'être lue.
    fn note(&mut self, img: &Image, view: &Viewport, outcome: &Seen) {
        let zones = self.zones.take();
        // La liste des reliques garde parfois l'en-tête de la fiche.
        let tab = self.header.as_ref().filter(|_| self.tabs).map(|h| h.tab);
        let page = match tab {
            Some(Some(t)) => format!("Onglet {t:?}"),
            Some(None) => "Onglet inconnu".into(),
            // Liste d'objets, ou fiche quittée : ne garder que ce qui ressemble
            // à un panneau d'objet.
            None if zones.iter().any(|z| z.contains("bouton") || z.contains(" +")) => "Liste".into(),
            None => return,
        };
        let mut text = format!("  image : {} × {}\n{}", img.width, img.height, zones.join("\n"));
        if tab == Some(Some(Tab::Eidolons)) {
            let rings = eidolon_rings(|x, y| luma(img, view, x, y));
            let rings: Vec<String> = rings.iter().map(|(b, g)| format!("{b:.0}/{g:.0}")).collect();
            text += &format!("\n  anneaux : {}", rings.join(" "));
        }
        let result = match outcome {
            Seen::Reading(r) => r.part(),
            Seen::NotWorn => "objet non porté".into(),
            Seen::Unsure => "relique vue, lecture incomplète".into(),
            Seen::Nothing => "rien de reconnu".into(),
        };
        self.pages.insert(page, format!("{text}\n  résultat : {result}"));
    }

    /// Analyse une image. `now` est une horloge en secondes.
    pub fn step(&mut self, img: &Image, now: f64) -> Result<Vec<Event>, OcrError> {
        let mut view = self.viewport(img.width, img.height);
        let mut events = Vec::new();
        if view.too_small() {
            return Ok(events);
        }

        // Écran large : les deux dispositions sont essayées tour à tour jusqu'à
        // la première fiche reconnue.
        let unknown_layout = view.is_wide() && self.centered.is_none();
        view.centered |= unknown_layout && self.trial;
        let header_sig = Signature::of(img, Self::rect(&view, HEADER));
        if header_sig.difference(&self.header_sig) > CHANGED {
            self.header_sig = header_sig;
            self.read_header(img, &view, now, &mut events)?;
            if unknown_layout {
                if self.header.is_some() {
                    self.centered = Some(view.centered);
                } else {
                    self.trial = !self.trial;
                }
            }
        }
        if self.bag {
            self.read_bag(img, &view, &mut events)?;
        }
        if self.achievements.open {
            self.read_achievements(img, &view, &mut events)?;
        }

        if self.tabs {
            let bar = Zone { y: AVATAR_BAR.y + self.view.top, ..AVATAR_BAR };
            self.view.bar = Signature::of(img, Self::rect(&view, bar)).0;
        }
        if self.context.is_some() || self.header.is_some() || self.tabs {
            let sig = Signature::of(img, Self::rect(&view, SIDEBAR));
            if sig.difference(&self.tabs_sig) > CHANGED {
                self.tabs_sig = sig;
                let found = sidebar_tabs(&self.read(img, &view, SIDEBAR, 0.7)?);
                let tabs = found.len() >= 3;
                if tabs {
                    self.view.tabs = found;
                }
                if self.tabs && !tabs && !self.tabs_missed {
                    // À confirmer : une lueur du décor peut gêner une lecture.
                    self.tabs_missed = true;
                    self.tabs_sig = Signature::default();
                } else if tabs != self.tabs {
                    self.tabs_missed = false;
                    // Entre la fiche et une liste d'objets : tout est à relire.
                    self.tabs = tabs;
                    self.renew();
                    self.settled_at = None;
                    self.tries = 0;
                } else {
                    self.tabs_missed = false;
                }
            }
        }
        if self.tabs && self.header.is_none() {
            // Fiche d'un personnage que l'on n'a pas su nommer : surtout ne pas
            // attribuer ses lectures au précédent.
            self.context = None;
        }
        if self.context.is_some() {
            self.read_sheet(img, &view, now, &mut events)?;
        }
        if self.header.is_none() && now >= self.next_result {
            self.next_result = now + RESULT_EVERY;
            self.read_result(img, &view, now, &mut events)?;
        }
        // Une équipe affichée prouve que la fiche a été quittée.
        let away = self.context.is_none() || self.blanks >= 3;
        if self.header.is_none() && away && self.result.is_none() && now >= self.next_team {
            self.read_team(img, &view, now, &mut events)?;
        }
        Ok(events)
    }

    fn read_header(&mut self, img: &Image, view: &Viewport, now: f64, events: &mut Vec<Event>) -> Result<(), OcrError> {
        let lines = self.read(img, view, HEADER, 1.0)?;
        let header = parse_header(&self.names, &lines);
        let bag = header.is_none() && is_bag(&lines);
        if bag != self.bag {
            (self.bag, self.bag_sig, self.bag_seen) = (bag, Signature::default(), None);
        }
        let open = header.is_none() && is_achievements(&lines);
        if open != self.achievements.open {
            self.achievements.open = open;
            self.achievements.sig = Signature::default();
        }
        if let Some(mode) = mode_on_screen(&lines) {
            // Nouveau défi : les équipes vues avant n'en font pas partie.
            if self.last_mode.is_none_or(|(m, t)| m != mode || now - t >= MODE_MEMORY) {
                self.run_teams.clear();
            }
            self.last_mode = Some((mode, now));
        }
        if header.is_none() && self.header.is_some() && !self.header_missed {
            // Une lueur du décor peut gêner une lecture : on regarde encore.
            self.header_missed = true;
            self.header_sig = Signature::default();
            return Ok(());
        }
        self.header_missed = false;
        if let Some(h) = &header {
            self.view.top = if view.margin() > 0.0 { h.y - HEADER_Y } else { 0.0 };
        }
        let same = matches!((&header, &self.header), (Some(a), Some(b)) if (&a.who, a.tab) == (&b.who, b.tab));
        if same && self.context.is_some() {
            // Seul le décor a bougé derrière le même titre.
            return Ok(());
        }
        self.header = header;
        let Some(header) = &self.header else { return Ok(()) };
        let known = match &header.who {
            Who::Character(id) => Some(*id),
            Who::MaybeTrailblazer { name, path } => {
                let known = self.names.nicknames.contains(&screen::normalize(name));
                if !known && self.unknown_sent.as_deref() != Some(name) {
                    self.unknown_sent = Some(name.clone());
                    events.push(Event::UnknownName { name: name.clone(), path: path.clone() });
                }
                known.then(|| self.names.trailblazer_id(path, self.female)).flatten()
            }
        };
        if self.context.is_none() {
            (self.uid_seen, self.uid_tries) = (None, 0);
        }
        self.renew();
        let before = self.context.as_ref().map(|c| c.id);
        if before != known {
            self.view.level = None;
            if before.is_some() {
                self.changed_at = now;
            }
        }
        self.context = known.and_then(|id| {
            let path = self.catalogue.character(id)?.path.clone();
            Some(Context { id, path })
        });
        // Nouvel onglet ou nouveau personnage : tout est à relire.
        self.panel_sig = Signature::default();
        self.motion = Motion::default();
        self.moving = 0;
        self.settled_at = None;
        self.tries = 0;
        self.blanks = 0;
        Ok(())
    }

    fn read_sheet(&mut self, img: &Image, view: &Viewport, now: f64, events: &mut Vec<Event>) -> Result<(), OcrError> {
        if now - self.changed_at < NEW_CHARACTER {
            return Ok(());
        }
        let popup_title = self.read(img, view, POPUP_TITLE, 0.7)?;
        if popup_title.iter().any(|l| is_popup_title(&l.text)) {
            let lines = self.read(img, view, POPUP, 0.8)?;
            if let Some(stats) = parse_popup(&lines) {
                self.push(Reading::Stats { stats }, events);
            }
            return Ok(());
        }

        let sig = Signature::of(img, Self::rect(view, PANEL));
        let change = sig.difference(&self.panel_sig);
        // La première image d'un écran n'a pas de précédente : écart sans valeur.
        let floor = if change < 1.0 { self.motion.floor(change) } else { 0.0 };
        self.recheck = if floor > CHANGED { RECHECK_ANIMATED } else { RECHECK };
        if change > CHANGED {
            self.panel_sig = sig;
        }
        if change > CHANGED + 2.0 * floor {
            self.renew();
            self.settled_at = None;
            self.tries = 0;
        }
        if change > MOVING + 2.0 * floor && self.moving < MAX_MOVING {
            self.moving += 1;
            return Ok(());
        }
        if change <= MOVING + 2.0 * floor {
            self.moving = 0;
        }
        if self.tries >= MAX_TRIES || self.settled_at.is_some_and(|t| now - t < self.recheck) {
            // Image déjà lue ; une vérification de temps en temps suffit.
            if self.tries >= MAX_TRIES && self.settled_at.is_none() {
                self.settled_at = Some(now);
                self.tries = 0;
            }
            return Ok(());
        }
        self.tries += 1;

        // L'UID désigne le compte : relu à chaque arrivée sur les fiches, et
        // confirmé par une seconde lecture.
        if self.uid_tries < UID_TRIES {
            self.uid_tries += 1;
            let seen = self.read(img, view, UID, 1.0)?.iter().find_map(|l| find_uid(&l.text));
            if seen.is_some() && seen == self.uid_seen {
                self.uid_tries = u32::MAX;
                if seen != self.uid {
                    self.uid = seen.clone();
                    events.extend(seen.map(Event::Uid));
                }
            } else if seen.is_some() {
                self.uid_seen = seen;
            }
        }

        self.zones.borrow_mut().clear();
        let outcome = self.read_page(img, view)?;
        self.note(img, view, &outcome);
        match outcome {
            Seen::NotWorn => {
                self.blanks = 0;
                self.view.shown = Shown::NotWorn;
            }
            Seen::Unsure => {
                self.blanks = 0;
                self.view.shown = Shown::Unsure;
            }
            Seen::Reading(reading) => {
                self.blanks = 0;
                let part = reading.part();
                if let Reading::Summary { level, .. } = &reading {
                    self.view.level = Some(*level);
                }
                if self.push(reading, events) {
                    self.view.shown = Shown::Read(part);
                    self.settled_at = Some(now);
                    self.tries = 0;
                }
            }
            Seen::Nothing if self.header.is_none() => {
                if self.blanks == 0 {
                    self.blank_since = now;
                }
                self.blanks += 1;
                if self.blanks >= 3 && now - self.blank_since >= LEAVE_AFTER {
                    self.context = None;
                }
            }
            Seen::Nothing => {}
        }
        Ok(())
    }

    /// Une lecture de la page affichée, quelle qu'elle soit.
    fn read_page(&self, img: &Image, view: &Viewport) -> Result<Seen, OcrError> {
        let Some(ctx) = &self.context else { return Ok(Seen::Nothing) };
        let tab = self.header.as_ref().and_then(|h| h.tab);
        let on_page = self.header.is_some() && self.tabs;

        if on_page && tab != Some(Tab::Details) {
            if tab.is_none() || tab == Some(Tab::Eidolons) {
                // Sur un écran plus haut, on ne sait pas d'avance où est accroché
                // le dessin.
                let found = shifts(view).find_map(|dy| eidolons(|x, y| luma(img, view, x, y + dy)));
                if let Some(eidolon) = found {
                    return Ok(Seen::Reading(Reading::Eidolon { eidolon }));
                }
            }
            if tab.is_none() || tab == Some(Tab::Traces) {
                let lines = self.read(img, view, view.grown(TRACE_TREE), 1.0)?;
                let found = shifts(view).find_map(|dy| {
                    let moved: Vec<Line> = lines.iter().map(|l| Line { y: l.y - dy, ..l.clone() }).collect();
                    parse_traces(ctx.id, &ctx.path, &moved)
                });
                if let Some(traces) = found {
                    return Ok(Seen::Reading(Reading::Traces { traces }));
                }
            }
            if matches!(tab, Some(Tab::Eidolons | Tab::Traces | Tab::Info)) {
                return Ok(Seen::Nothing);
            }
        }

        let panel = if on_page { self.read(img, view, PANEL, 1.0)? } else { self.read_item(img, view)? };
        if let Some(light_cone) = parse_light_cone(&self.names, &panel) {
            // Dans la liste des cônes, seul celui qui est porté compte.
            let worn = on_page || is_worn(&self.read(img, view, ACTION, 1.0)?);
            return Ok(if worn { Seen::Reading(Reading::LightCone { light_cone }) } else { Seen::NotWorn });
        }
        match parse_relic(&self.catalogue, &self.names, &panel) {
            Ok(relic) => {
                let worn = is_worn(&self.read(img, view, ACTION, 1.0)?);
                return Ok(if worn { Seen::Reading(Reading::Relic { relic }) } else { Seen::NotWorn });
            }
            Err(RelicError::Unsure) => {
                // Lu seulement pour le diagnostic.
                self.read(img, view, ACTION, 1.0)?;
                return Ok(Seen::Unsure);
            }
            Err(RelicError::NotARelic) => {}
        }
        if on_page {
            if let Some(s) = parse_summary(&panel) {
                return Ok(Seen::Reading(Reading::Summary { level: s.level, promotion: s.promotion, stats: s.stats }));
            }
        }
        Ok(Seen::Nothing)
    }

    /// Panneau d'un objet. Les pastilles vertes (nombre d'améliorations) touchent
    /// les valeurs, qui se liraient « 7 2 » ou « 7.3%0 » : elles sont effacées
    /// avant la lecture, puis lues à part.
    fn read_item(&self, img: &Image, view: &Viewport) -> Result<Vec<Line>, OcrError> {
        let badges = badges(img, Self::rect(view, BADGES));
        if badges.is_empty() {
            return self.read(img, view, PANEL, 1.0);
        }
        let mut clean = img.clone();
        for b in &badges {
            erase(&mut clean, *b);
        }
        let mut lines = self.read(&clean, view, PANEL, 1.0)?;
        for b in badges {
            // Le chiffre seul, sans le bord du disque.
            let inner = Rect::new(b.x + b.w * 0.15, b.y + b.h * 0.1, b.w * 0.7, b.h * 0.8);
            let l = self.ocr.read_line(img, inner, crate::Charset::Digits)?;
            lines.push(view.line(Anchor::Right, l.text, (b.x, b.y, b.w, b.h), l.confidence));
        }
        Ok(lines)
    }

    /// Transmet une lecture à la mémoire ; vrai si elle est désormais sûre.
    fn push(&mut self, reading: Reading, events: &mut Vec<Event>) -> bool {
        let Some(ctx) = &self.context else { return false };
        match self.session.push(ctx.id, reading) {
            Pending::Wait => false,
            Pending::Known => true,
            Pending::Confirmed(reading) => {
                events.push(Event::Reading { character_id: ctx.id, reading });
                true
            }
        }
    }

    /// Relique choisie dans le Sac. Seules celles que personne ne porte sont
    /// transmises, après deux lectures égales.
    fn read_bag(&mut self, img: &Image, view: &Viewport, events: &mut Vec<Event>) -> Result<(), OcrError> {
        let mut sig = Signature::of(img, Self::rect(view, BAG_PANEL));
        sig.0.extend(Signature::of(img, Self::rect(view, BAG_OWNER)).0);
        if sig.difference(&self.bag_sig) > CHANGED {
            self.bag_sig = sig;
            self.bag_tries = 0;
        }
        if self.bag_tries >= MAX_TRIES {
            return Ok(());
        }
        self.bag_tries += 1;
        self.zones.borrow_mut().clear();
        let panel = self.read(img, view, BAG_PANEL, 1.0)?;
        let owner = self.read(img, view, BAG_OWNER, 1.0)?;
        let read = parse_relic(&self.catalogue, &self.names, &panel);
        let equipped = is_equipped(&owner);
        let result = match &read {
            Ok(_) if equipped => "relique portée",
            Ok(_) => "relique libre",
            Err(RelicError::Unsure) => "relique vue, lecture incomplète",
            Err(RelicError::NotARelic) => "rien de reconnu",
        };
        let text = self.zones.take().join("\n");
        self.pages.insert("Sac".into(), format!("  image : {} × {}\n{text}\n  résultat : {result}", img.width, img.height));
        let relic = read.ok().filter(|_| !equipped);
        if relic.is_some() && relic == self.bag_seen {
            self.bag_tries = MAX_TRIES;
            events.extend(relic.filter(|r| !self.bag_sent.contains(r)).map(|r| {
                self.bag_sent.push(r.clone());
                Event::BagRelic(r)
            }));
        } else {
            self.bag_seen = relic;
        }
        Ok(())
    }

    /// Liste des succès, que le joueur fait défiler. Un succès compte après
    /// avoir été lu deux fois, sur deux images différentes ou non.
    fn read_achievements(&mut self, img: &Image, view: &Viewport, events: &mut Vec<Event>) -> Result<(), OcrError> {
        let sig = Signature::of(img, Self::rect(view, FULL));
        let change = sig.difference(&self.achievements.sig);
        if change > CHANGED {
            self.achievements.sig = sig;
            self.achievements.reads = 0;
        }
        // La liste défile : le texte serait flou, et la lecture inutile.
        if change > MOVING && self.achievements.moving < MAX_MOVING {
            self.achievements.moving += 1;
            return Ok(());
        }
        self.achievements.moving = 0;
        if self.achievements.reads >= 2 {
            return Ok(());
        }
        self.achievements.reads += 1;
        self.zones.borrow_mut().clear();
        let lines = self.read(img, view, FULL, 0.9)?;
        let done = parse_achievements(&self.names, &lines);
        let text: Vec<String> = lines.iter().map(|l| format!("{} [{:.0},{:.0}]", l.text, l.x, l.y)).collect();
        // L'UID est écrit en bas de l'écran.
        let text = text.into_iter().filter(|t| find_uid(t).is_none()).collect::<Vec<_>>().join(" | ");
        self.pages.insert("Succès".into(), format!("  image : {} × {}\n  {text}\n  résultat : {} accomplis", img.width, img.height, done.len()));
        let mut sure = Vec::new();
        for id in done {
            let seen = self.achievements.seen.entry(id).or_insert(0u32);
            *seen += 1;
            if *seen == 2 {
                sure.push(id);
            }
        }
        if !sure.is_empty() {
            events.push(Event::Achievements(sure));
        }
        Ok(())
    }

    fn read_team(&mut self, img: &Image, view: &Viewport, now: f64, events: &mut Vec<Event>) -> Result<(), OcrError> {
        self.next_team = now + TEAM_EVERY;
        let lines = self.read(img, view, TEAM, 0.9)?;
        let Some(team) = parse_lineup(&self.names, &lines, self.female) else { return Ok(()) };
        self.context = None;
        let same = match &self.team {
            Some((prev, n)) if *prev == team => n + 1,
            _ => 1,
        };
        if same == 1 {
            // À confirmer sans attendre.
            self.next_team = now + 0.4;
        } else {
            self.next_team = now + TEAM_KNOWN;
        }
        if same == 2 {
            events.push(Event::Lineup(team.clone()));
        }
        if same >= 2 && self.run_teams.last() != Some(&team) {
            self.run_teams.push(team.clone());
        }
        self.team = Some((team, same));
        Ok(())
    }

    /// Résultat accompagné des équipes vues pendant le défi.
    fn endgame(&mut self, result: EndgameResult) -> Event {
        // Deux nœuds, sauf si l'écran en montre un autre nombre.
        // L'Arbitre de l'instable se joue un adversaire à la fois.
        let nodes = match result.nodes.len() {
            0 if result.mode == EndgameMode::AnomalyArbitration => 1,
            0 => 2,
            n => n,
        };
        let teams = if self.last_mode.is_some() { teams_of_run(&self.run_teams, nodes) } else { Vec::new() };
        self.run_teams.clear();
        Event::Endgame { result, teams }
    }

    fn read_result(&mut self, img: &Image, view: &Viewport, now: f64, events: &mut Vec<Event>) -> Result<(), OcrError> {
        let zone = Self::rect(view, RESULT_TITLE);
        let mut boxes = self.ocr.detect(img, zone, 0.4 / view.scale)?;
        // Le titre est l'un des textes les plus grands de la zone.
        boxes.retain(|b| b.h / view.scale >= 34.0);
        boxes.sort_by(|a, b| b.h.total_cmp(&a.h));
        let mut lines = Vec::new();
        for b in boxes.into_iter().take(4) {
            let l = self.ocr.read_line(img, b, crate::Charset::Latin)?;
            lines.push(view.line(Anchor::Center, l.text, (b.x, b.y, b.w, b.h), l.confidence));
        }
        if result_title(&lines).is_none() {
            // Écran quitté : le dernier résultat lu est le bon.
            if let (Some((r, _)), false) = (self.result.take(), self.result_sent) {
                events.push(self.endgame(r));
            }
            self.result_sent = false;
            return Ok(());
        }
        if self.result_sent {
            return Ok(());
        }
        let lines = self.read(img, view, FULL, 0.8)?;
        let mode = self.last_mode.filter(|(_, t)| now - t < MODE_MEMORY).map(|(m, _)| m);
        if let Some(r) = parse_result(&lines, mode) {
            // Les scores défilent avant de se figer : trois lectures égales.
            let same = match &self.result {
                Some((prev, n)) if *prev == r => n + 1,
                _ => 1,
            };
            if same >= 3 {
                events.push(self.endgame(r.clone()));
                self.result_sent = true;
            }
            self.result = Some((r, same));
        }
        // Tant que l'écran de résultat est là, on regarde plus souvent.
        self.next_result = now + 0.8;
        Ok(())
    }
}

/// Rangée de portraits, en haut de la fiche.
const AVATAR_BAR: Zone = Zone { x: 470.0, y: 30.0, w: 980.0, h: 70.0, anchor: Anchor::Center };

/// Colonne des pastilles, à droite des sous-stats d'une relique.
const BADGES: Zone = Zone { x: 1846.0, y: 325.0, w: 44.0, h: 180.0, anchor: Anchor::Right };

/// Disques verts d'une zone, de haut en bas.
fn badges(img: &Image, zone: Rect) -> Vec<Rect> {
    let (x0, y0) = (zone.x.max(0.0) as usize, zone.y.max(0.0) as usize);
    let (x1, y1) = (((zone.x + zone.w) as usize).min(img.width), ((zone.y + zone.h) as usize).min(img.height));
    let green = |[r, g, b]: [u8; 3]| g > 170 && g > b && g as i32 - r as i32 > 60 && b > r;
    let smallest = zone.w * 0.35;
    let mut out = Vec::new();
    let mut current: Option<(usize, usize, usize, usize)> = None;
    for y in y0..=y1 {
        let mut row = (x0..x1).filter(|_| y < y1).filter(|&x| green(img.pixel(x, y)));
        if let Some(first) = row.next() {
            let last = row.next_back().unwrap_or(first);
            let (l, r, t, _) = current.unwrap_or((first, last, y, y));
            current = Some((l.min(first), r.max(last), t, y));
        } else if let Some((l, r, t, b)) = current.take() {
            let rect = Rect::new(l as f32, t as f32, (r - l + 1) as f32, (b - t + 1) as f32);
            // Un disque, pas un éclat du décor.
            if rect.w >= smallest && rect.h >= smallest && (rect.w / rect.h - 1.0).abs() < 0.35 {
                out.push(rect);
            }
        }
    }
    out
}

/// Recouvre un rectangle par ce qui le borde à gauche.
fn erase(img: &mut Image, r: Rect) {
    let (x0, x1) = ((r.x as usize).saturating_sub(1), ((r.x + r.w) as usize + 2).min(img.width));
    let from = x0.saturating_sub(1);
    for y in (r.y as usize).saturating_sub(1)..((r.y + r.h) as usize + 2).min(img.height) {
        let color = img.pixel(from, y);
        for x in x0..x1 {
            let i = (y * img.width + x) * 3;
            img.rgb[i..i + 3].copy_from_slice(&color);
        }
    }
}

/// Décalages verticaux possibles d'un dessin sur un écran plus haut que 16:9.
fn shifts(view: &Viewport) -> impl Iterator<Item = f32> {
    let m = view.margin();
    [0.0, -m, m].into_iter().take(if m > 0.0 { 3 } else { 1 })
}

fn is_popup_title(text: &str) -> bool {
    let t = screen::normalize(text);
    t.contains("detailsdesstats") || t.contains("statsdetails")
}

fn find_uid(text: &str) -> Option<String> {
    let t = screen::normalize(text);
    let digits: String = t.strip_prefix("uid")?.chars().take_while(char::is_ascii_digit).collect();
    (9..=10).contains(&digits.len()).then_some(digits)
}

fn luma(img: &Image, view: &Viewport, x: f32, y: f32) -> f32 {
    let zone = Zone { x, y, w: 0.0, h: 0.0, anchor: Anchor::Center };
    let (px, py, _, _) = view.to_pixels(zone);
    let at = |v: f32, max: usize| (v.round().max(0.0) as usize).min(max - 1);
    let [r, g, b] = img.pixel(at(px, img.width), at(py, img.height));
    0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32
}
