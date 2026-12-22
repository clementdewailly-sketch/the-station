//! Suit les images de la fenêtre du jeu et en tire les lectures utiles.
//!
//! Objectif : ne presque rien coûter quand il n'y a rien à lire. L'en-tête
//! (une petite zone) sert de porte d'entrée ; le reste n'est lu que sur la
//! fiche d'un personnage, et seulement quand l'image a changé.

use std::sync::Arc;

use station_core::catalogue::Catalogue;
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

const CHANGED: f32 = 0.003;
/// Au-delà, le panneau est en pleine transition : on attend.
const MOVING: f32 = 0.04;
/// Lectures infructueuses d'une même image avant de passer à autre chose.
const MAX_TRIES: u32 = 4;
/// Essais de lecture de l'UID à chaque arrivée sur les fiches.
const UID_TRIES: u32 = 6;
/// Relecture de contrôle, au cas où un petit changement serait passé inaperçu.
const RECHECK: f64 = 8.0;
/// Intervalle de recherche d'un écran de résultat.
const RESULT_EVERY: f64 = 2.0;
/// Recherche de l'équipe : souvent tant qu'elle n'est pas confirmée, puis moins.
const TEAM_EVERY: f64 = 3.0;
const TEAM_KNOWN: f64 = 12.0;
/// Durée pendant laquelle le dernier mode de fin de jeu ouvert reste valable.
const MODE_MEMORY: f64 = 40.0 * 60.0;

/// Titre de la fenêtre « Détails des stats ».
const POPUP_TITLE: Zone = Zone { x: 430.0, y: 270.0, w: 420.0, h: 76.0, anchor: Anchor::Center };

/// Ce que donne la lecture d'une page.
enum Seen {
    Reading(Reading),
    /// Objet reconnu, mais que le personnage ne porte pas.
    NotWorn,
    Nothing,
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
    header: Option<Header>,
    panel_sig: Signature,
    context: Option<Context>,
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
            header: None,
            panel_sig: Signature::default(),
            context: None,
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
            header: self.header.is_some(),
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

    fn rect(view: &Viewport, z: Zone) -> Rect {
        let (x, y, w, h) = view.to_pixels(z);
        Rect::new(x, y, w, h)
    }

    /// Lit une zone. `zoom` s'applique à l'interface de référence, pour un
    /// coût identique quelle que soit la définition de l'écran.
    fn read(&self, img: &Image, view: &Viewport, z: Zone, zoom: f32) -> Result<Vec<Line>, OcrError> {
        let lines = self.ocr.read(img, Self::rect(view, z), zoom / view.scale)?;
        Ok(lines
            .into_iter()
            .map(|l| view.line(z.anchor, l.text, (l.rect.x, l.rect.y, l.rect.w, l.rect.h), l.confidence))
            .collect())
    }

    /// Analyse une image. `now` est une horloge en secondes.
    pub fn step(&mut self, img: &Image, now: f64) -> Result<Vec<Event>, OcrError> {
        let view = Viewport::new(img.width, img.height);
        let mut events = Vec::new();
        if view.too_small() {
            return Ok(events);
        }

        let header_sig = Signature::of(img, Self::rect(&view, HEADER));
        if header_sig.difference(&self.header_sig) > CHANGED {
            self.header_sig = header_sig;
            self.read_header(img, &view, now, &mut events)?;
        }

        if self.context.is_some() {
            self.read_sheet(img, &view, now, &mut events)?;
        }
        if self.header.is_none() && now >= self.next_result {
            self.next_result = now + RESULT_EVERY;
            self.read_result(img, &view, now, &mut events)?;
        }
        if self.header.is_none() && self.context.is_none() && self.result.is_none() && now >= self.next_team {
            self.read_team(img, &view, now, &mut events)?;
        }
        Ok(events)
    }

    fn read_header(&mut self, img: &Image, view: &Viewport, now: f64, events: &mut Vec<Event>) -> Result<(), OcrError> {
        let lines = self.read(img, view, HEADER, 1.0)?;
        self.header = parse_header(&self.names, &lines);
        if let Some(mode) = mode_on_screen(&lines) {
            // Nouveau défi : les équipes vues avant n'en font pas partie.
            if self.last_mode.is_none_or(|(m, t)| m != mode || now - t >= MODE_MEMORY) {
                self.run_teams.clear();
            }
            self.last_mode = Some((mode, now));
        }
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
        if self.context.as_ref().map(|c| c.id) != known {
            self.view.level = None;
        }
        self.context = known.and_then(|id| {
            let path = self.catalogue.character(id)?.path.clone();
            Some(Context { id, path })
        });
        // Nouvel onglet ou nouveau personnage : tout est à relire.
        self.panel_sig = Signature::default();
        self.settled_at = None;
        self.tries = 0;
        self.blanks = 0;
        Ok(())
    }

    fn read_sheet(&mut self, img: &Image, view: &Viewport, now: f64, events: &mut Vec<Event>) -> Result<(), OcrError> {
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
        if change > CHANGED {
            let moving = change > MOVING;
            self.panel_sig = sig;
            self.renew();
            self.settled_at = None;
            self.tries = 0;
            if moving {
                return Ok(());
            }
        }
        if self.tries >= MAX_TRIES || self.settled_at.is_some_and(|t| now - t < RECHECK) {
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

        let outcome = self.read_page(img, view)?;
        match outcome {
            Seen::NotWorn => {
                self.blanks = 0;
                self.view.shown = Shown::NotWorn;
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
                if self.blanks >= 3 && now - self.blank_since >= 1.5 {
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
        let on_page = self.header.is_some() && is_character_page(&self.read(img, view, SIDEBAR, 0.7)?);

        if on_page && tab != Some(Tab::Details) {
            if tab.is_none() || tab == Some(Tab::Eidolons) {
                if let Some(eidolon) = eidolons(|x, y| luma(img, view, x, y)) {
                    return Ok(Seen::Reading(Reading::Eidolon { eidolon }));
                }
            }
            if tab.is_none() || tab == Some(Tab::Traces) {
                let lines = self.read(img, view, TRACE_TREE, 1.0)?;
                if let Some(traces) = parse_traces(ctx.id, &ctx.path, &lines) {
                    return Ok(Seen::Reading(Reading::Traces { traces }));
                }
            }
            if matches!(tab, Some(Tab::Eidolons | Tab::Traces | Tab::Info)) {
                return Ok(Seen::Nothing);
            }
        }

        let panel = self.read(img, view, PANEL, 1.0)?;
        if let Some(light_cone) = parse_light_cone(&self.names, &panel) {
            // Dans la liste des cônes, seul celui qui est porté compte.
            let worn = on_page || is_worn(&self.read(img, view, ACTION, 1.0)?);
            return Ok(if worn { Seen::Reading(Reading::LightCone { light_cone }) } else { Seen::NotWorn });
        }
        if let Ok(relic) = parse_relic(&self.catalogue, &self.names, &panel) {
            let worn = is_worn(&self.read(img, view, ACTION, 1.0)?);
            return Ok(if worn { Seen::Reading(Reading::Relic { relic }) } else { Seen::NotWorn });
        }
        if on_page {
            if let Some(s) = parse_summary(&panel) {
                return Ok(Seen::Reading(Reading::Summary { level: s.level, promotion: s.promotion, stats: s.stats }));
            }
        }
        Ok(Seen::Nothing)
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

    fn read_team(&mut self, img: &Image, view: &Viewport, now: f64, events: &mut Vec<Event>) -> Result<(), OcrError> {
        self.next_team = now + TEAM_EVERY;
        let lines = self.read(img, view, TEAM, 0.9)?;
        let Some(team) = parse_lineup(&self.names, &lines, self.female) else { return Ok(()) };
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
        let nodes = if result.nodes.is_empty() { 2 } else { result.nodes.len() };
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
