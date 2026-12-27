//! Lecture à l'écran : un fil discret regarde l'image de la fenêtre du jeu et
//! met à jour les builds. Les images restent en mémoire le temps d'être lues ;
//! rien n'est enregistré ni envoyé, sauf les captures de test demandées par
//! l'utilisateur (gardées sur son ordinateur).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use station_capture::{Capture, Key, Refused, Unavailable};
use station_core::catalogue::Catalogue;
use station_core::screen::{ExtraNames, Recorder, Target, Tile, Viewport, Zone};
use station_ocr::tour::pages::{is_tile, NEXT_TEAM};
use station_ocr::tour::{is_original, is_safe, Action, End, Point, Tour, Visit};
use station_ocr::{Event, Image, Ocr, Page, Rect, Watcher};
use tauri::{AppHandle, Emitter, Manager};

use crate::{catalogue, live, lock_db, AppState};

const EXTRA_NAMES: &[u8] = include_bytes!("../catalogue/noms-en.json");
/// Réglages dans la base.
pub const ENABLED: &str = "screen.enabled";
pub const NICKNAMES: &str = "screen.nicknames";

/// Personnages lus en entier par l'import : compte → personnage → date (s).
const DONE: &str = "screen.tour_done";
/// Un import relancé passe les personnages lus en entier depuis moins longtemps.
const RECENT: i64 = 24 * 3600;
/// Le jeu peut disparaître un instant (copie d'écran refusée une fois) sans que
/// l'import s'arrête.
const AWAY: Duration = Duration::from_millis(1500);

const TICK: Duration = Duration::from_millis(450);
/// Pendant un import automatique, l'écran change plus vite.
const TOUR_TICK: Duration = Duration::from_millis(150);
/// Attente quand le jeu n'est pas lancé ou pas visible.
const IDLE: Duration = Duration::from_millis(2500);
/// Écran noir plus long qu'un chargement : le mode d'affichage bloque la copie.
const BLACK_AFTER: Duration = Duration::from_secs(20);
const SAMPLES: u32 = 12;
/// Copies d'écran refusées de suite avant d'y voir une panne.
const MAX_REFUSALS: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Off,
    Loading,
    /// Le jeu n'est pas lancé.
    NoGame,
    /// Le jeu est réduit ou recouvert.
    Hidden,
    /// Image noire : plein écran exclusif, sans doute.
    Black,
    /// Fenêtre trop petite pour que le texte soit lisible.
    TooSmall,
    Watching,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UnknownName {
    name: String,
    path: String,
}

/// Import automatique : en cours, ou comment il s'est terminé.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TourStatus {
    running: bool,
    /// Faux tant que le joueur n'est pas revenu dans le jeu.
    started: bool,
    characters: usize,
    /// Parmi eux, passés parce que déjà lus en entier récemment.
    skipped: usize,
    /// Lus en entier pendant cet import.
    complete: usize,
    /// Personnages dont une partie n'a pas pu être lue.
    missed: Vec<Missed>,
    /// Équipes lues, et emplacements qui n'ont pas pu l'être.
    teams: usize,
    teams_missed: Vec<u32>,
    /// Page en cours, ou au moment de l'arrêt : « characters » ou « teams ».
    page: Option<&'static str>,
    /// Personnage et partie en cours, ou au moment de l'arrêt.
    at: Option<(u32, &'static str)>,
    /// « finished », « no_sheet », « no_response », « lost », « user »,
    /// « not_in_front », « denied », « failed ».
    end: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Missed {
    character_id: u32,
    parts: Vec<String>,
}

impl TourStatus {
    fn new(tour: &Tour, end: Option<&'static str>) -> Self {
        let visits = tour.visits();
        let (teams, teams_missed) = tour.teams();
        Self {
            running: end.is_none(),
            started: tour.started(),
            characters: tour.visited(),
            skipped: tour.skipped(),
            complete: visits.iter().filter(|v| v.missed.is_empty()).count(),
            missed: visits
                .iter()
                .filter(|v| !v.missed.is_empty())
                .map(|v| Missed { character_id: v.character, parts: v.missed.clone() })
                .collect(),
            teams,
            teams_missed,
            page: tour.goal().map(|g| match g {
                Tile::Characters => "characters",
                Tile::Teams => "teams",
            }),
            at: tour.place(),
            end,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Status {
    supported: bool,
    /// L'app a été lancée en administrateur.
    elevated: bool,
    phase: Phase,
    message: Option<String>,
    /// Personnage affiché en ce moment.
    character_id: Option<u32>,
    /// Dernier personnage lu, et ce qui a été lu de lui depuis l'ouverture du jeu.
    last_character: Option<u32>,
    parts: BTreeSet<String>,
    /// En attente de l'onglet Détails (personnage encore inconnu de l'app).
    needs_summary: bool,
    account_id: Option<String>,
    /// UID affiché par le jeu mais absent de l'app.
    unknown_uid: Option<String>,
    unknown_name: Option<UnknownName>,
    /// Captures de test encore à prendre.
    samples_left: u32,
    /// Succès lus dans la liste du jeu depuis son ouverture.
    achievements: usize,
    /// Reliques libres lues dans le Sac depuis l'ouverture du jeu.
    bag: usize,
    /// Largeur et hauteur de l'image du jeu.
    image: Option<(usize, usize)>,
    tour: Option<TourStatus>,
}

impl Status {
    fn new(phase: Phase) -> Self {
        Self {
            supported: station_capture::SUPPORTED,
            elevated: station_capture::is_elevated(),
            phase,
            message: None,
            character_id: None,
            last_character: None,
            parts: BTreeSet::new(),
            needs_summary: false,
            account_id: None,
            unknown_uid: None,
            unknown_name: None,
            samples_left: 0,
            achievements: 0,
            bag: 0,
            image: None,
            tour: None,
        }
    }
}

pub enum Command {
    /// Un réglage ou des données ont changé : tout relire.
    Refresh,
    Samples,
    /// Lance l'import automatique ; niveau minimal pour lire tout l'équipement,
    /// et faut-il passer les personnages lus en entier récemment.
    StartTour { min_level: u32, resume: bool, characters: bool, teams: bool },
    StopTour,
    /// De nouveaux noms anglais sont arrivés.
    Names,
    /// L'aide en direct vient d'être ouverte ou fermée.
    Live,
}

pub struct Screen {
    status: Arc<Mutex<Status>>,
    /// Texte lu sur les dernières pages (voir `Watcher::diagnostic`).
    diagnostic: Arc<Mutex<String>>,
    commands: Sender<Command>,
}

impl Screen {
    pub fn start(app: AppHandle) -> Self {
        let status = Arc::new(Mutex::new(Status::new(Phase::Off)));
        let diagnostic = Arc::new(Mutex::new(String::new()));
        let (commands, rx) = mpsc::channel();
        if station_capture::SUPPORTED {
            let shared = status.clone();
            let names = app.clone();
            // Un échec attendra le prochain lancement.
            let _ = std::thread::Builder::new().name("noms".into()).spawn(move || refresh_names(&names));
            let notes = diagnostic.clone();
            let spawned = std::thread::Builder::new().name("lecture-ecran".into()).spawn(move || {
                station_capture::lower_thread_priority();
                Worker { app, shared, notes, rx, samples: 0 }.run();
            });
            if let Err(e) = spawned {
                let mut s = Status::new(Phase::Error);
                s.message = Some(format!("lecture à l'écran impossible à démarrer : {e}"));
                *status.lock().unwrap_or_else(|p| p.into_inner()) = s;
            }
        }
        Self { status, diagnostic, commands }
    }

    pub fn diagnostic(&self) -> String {
        self.diagnostic.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    pub fn status(&self) -> Status {
        self.status.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    pub fn send(&self, c: Command) {
        // Sans fil de lecture (système non pris en charge), rien à prévenir.
        let _ = self.commands.send(c);
    }
}

/// Derniers noms anglais téléchargés.
fn names_path(state: &AppState) -> PathBuf {
    state.data_dir.join("catalogue").join("noms-en.json")
}

/// Prend les noms publiés, une fois par lancement. Sans réseau, ceux d'avant
/// restent en service.
fn refresh_names(app: &AppHandle) {
    let Ok(bytes) = station_core::net::download_names() else { return };
    if serde_json::from_slice::<ExtraNames>(&bytes).is_err() {
        return;
    }
    let state = app.state::<AppState>();
    let path = names_path(&state);
    if std::fs::read(&path).is_ok_and(|old| old == bytes) || crate::write_atomic(&path, &bytes).is_err() {
        return;
    }
    if let Some(reader) = app.try_state::<Screen>() {
        reader.send(Command::Names);
    }
}

pub fn samples_dir(state: &AppState) -> PathBuf {
    state.data_dir.join("captures-de-test")
}

/// Réglages lus dans la base.
struct Settings {
    enabled: bool,
    active: String,
    female: bool,
    nicknames: Vec<String>,
}

struct Worker {
    app: AppHandle,
    shared: Arc<Mutex<Status>>,
    notes: Arc<Mutex<String>>,
    rx: Receiver<Command>,
    samples: u32,
}

/// Raison de quitter la boucle de lecture.
enum Stop {
    Disabled,
    /// Nouveau catalogue ou moteur à relancer.
    Reload,
    AppClosed,
}

impl Worker {
    fn run(mut self) {
        let mut failures = 0;
        loop {
            match self.settings() {
                Ok(s) if s.enabled => {}
                _ => {
                    self.publish(Status::new(Phase::Off));
                    match self.rx.recv() {
                        Ok(_) => continue,
                        Err(_) => return,
                    }
                }
            }
            match catch_unwind(AssertUnwindSafe(|| self.watch())) {
                Ok(Ok(Stop::AppClosed)) => return,
                Ok(Ok(Stop::Disabled | Stop::Reload)) => failures = 0,
                Ok(Err(message)) => {
                    self.fail(message);
                    failures += 1;
                }
                Err(_) => {
                    self.fail("la lecture s'est interrompue".into());
                    failures += 1;
                }
            }
            if failures > 0 {
                // Nouvel essai de plus en plus tard, ou dès qu'un réglage change.
                let wait = Duration::from_secs(30 * (1 << failures.min(5)));
                match self.rx.recv_timeout(wait) {
                    Err(RecvTimeoutError::Disconnected) => return,
                    _ => continue,
                }
            }
        }
    }

    fn fail(&self, message: String) {
        let mut s = Status::new(Phase::Error);
        s.message = Some(message);
        self.publish(s);
    }

    fn publish(&self, s: Status) {
        if matches!(s.phase, Phase::Off | Phase::Error) {
            live::publish(&self.app, None);
        }
        let mut shared = self.shared.lock().unwrap_or_else(|p| p.into_inner());
        if *shared != s {
            *shared = s.clone();
            drop(shared);
            let _ = self.app.emit("screen", s);
        }
    }

    fn settings(&self) -> Result<Settings, String> {
        let state = self.app.state::<AppState>();
        let db = lock_db(&state).map_err(|e| e.0)?;
        let get = |key: &str| db.setting(key).map_err(|e| e.to_string());
        let prefs: serde_json::Value =
            get("prefs")?.and_then(|p| serde_json::from_str(&p).ok()).unwrap_or_default();
        let mut nicknames: Vec<String> =
            get(NICKNAMES)?.and_then(|n| serde_json::from_str(&n).ok()).unwrap_or_default();
        let accounts = db.accounts().map_err(|e| e.to_string())?;
        nicknames.extend(accounts.into_iter().map(|a| a.nickname));
        Ok(Settings {
            enabled: get(ENABLED)?.as_deref() == Some("1"),
            active: prefs["activeAccount"].as_str().unwrap_or_default().to_string(),
            female: prefs["trailblazer"] == "F",
            nicknames,
        })
    }

    fn watcher(&self, cat: &Arc<Catalogue>) -> Result<Watcher, String> {
        let dir = self.app.path().resource_dir().map_err(|e| e.to_string())?.join("modeles");
        let ocr = Ocr::load(&dir, 2).map_err(|e| format!("modèles de lecture introuvables ou abîmés : {e}"))?;
        Ok(Watcher::new(ocr, cat.clone(), &self.names()?))
    }

    /// Noms anglais connus.
    fn names(&self) -> Result<ExtraNames, String> {
        let mut extra: ExtraNames = serde_json::from_slice(EXTRA_NAMES).map_err(|e| e.to_string())?;
        let state = self.app.state::<AppState>();
        // Les noms des nouveautés arrivent sans attendre une version de l'app.
        let newer = std::fs::read(names_path(&state)).ok();
        if let Some(newer) = newer.and_then(|b| serde_json::from_slice::<ExtraNames>(&b).ok()) {
            extra.extend(&newer);
        }
        extra.extend(&crate::complement(&state).names_en);
        Ok(extra)
    }

    fn watch(&mut self) -> Result<Stop, String> {
        let app = self.app.clone();
        let state = app.state::<AppState>();
        let state = state.inner();
        let mut settings = self.settings()?;
        let cat = catalogue(state);
        let mut status = Status { samples_left: self.samples, ..Status::new(Phase::Loading) };
        self.publish(status.clone());

        // Les modèles ne sont chargés qu'une fois le jeu trouvé.
        let mut watcher: Option<Watcher> = None;
        let mut recorder = Recorder::default();
        let mut capture = Capture::new();
        let mut sampler = Sampler::default();
        let mut game_running = false;
        let mut black_since: Option<Instant> = None;
        let mut tour: Option<Tour> = None;
        let mut progress = Progress::default();
        let mut away: Option<Instant> = None;
        let start = Instant::now();
        let mut refusals = 0;

        loop {
            let began = Instant::now();
            let grabbed = capture.grab();
            if matches!(grabbed, Err(Unavailable::Failed)) {
                // Écran verrouillé, demande d'autorisation de Windows… : passager.
                refusals += 1;
            } else {
                refusals = 0;
            }
            let image = grabbed.map(|f| Image::from_bgra(f.width, f.height, f.bgra));
            match image {
                Ok(img) => {
                    if !game_running {
                        game_running = true;
                        // Jeu relancé : peut-être sur un autre compte.
                        recorder = Recorder::default();
                        if let Some(w) = &mut watcher {
                            w.restart();
                        }
                        status = Status { samples_left: self.samples, ..Status::new(Phase::Loading) };
                    }
                    if watcher.is_none() {
                        self.publish(status.clone());
                        let mut w = self.watcher(&cat)?;
                        w.set_player(&settings.nicknames, settings.female);
                        watcher = Some(w);
                    }
                    if is_black(&img) {
                        let since = *black_since.get_or_insert(began);
                        status.phase = if since.elapsed() > BLACK_AFTER { Phase::Black } else { Phase::Watching };
                    } else {
                        black_since = None;
                        let view = Viewport::new(img.width, img.height);
                        status.image = Some((img.width, img.height));
                        status.phase = if view.too_small() { Phase::TooSmall } else { Phase::Watching };
                        if self.samples > 0 && sampler.wants(&img) {
                            save_png(&samples_dir(state), &img)?;
                            self.samples -= 1;
                            status.samples_left = self.samples;
                        }
                        if let Some(w) = &mut watcher {
                            w.hurry(tour.is_some());
                            live::prepare(&app, w, &cat, || self.names())?;
                            w.seek_menu(tour.as_ref().is_some_and(Tour::seeks_menu));
                            let events = w.step(&img, start.elapsed().as_secs_f64()).map_err(|e| e.to_string())?;
                            self.handle(state, w, &mut recorder, &settings, events, &mut status)?;
                            *self.notes.lock().unwrap_or_else(|p| p.into_inner()) = w.diagnostic();
                            if let Some(t) = &mut tour {
                                progress.follow(state, t, status.account_id.as_deref())?;
                                let view = w.viewport(img.width, img.height);
                                let end = play(t, w, &mut capture, &view, start.elapsed().as_secs_f64());
                                progress.save(state, t.visits())?;
                                status.tour = Some(TourStatus::new(t, end));
                                if end.is_some() {
                                    tour = None;
                                }
                            }
                        }
                    }
                }
                Err(Unavailable::NotRunning) => {
                    game_running = false;
                    black_since = None;
                    status.phase = Phase::NoGame;
                    status.character_id = None;
                }
                Err(Unavailable::Hidden) => {
                    game_running = true;
                    status.phase = Phase::Hidden;
                    // Un compte ajouté entre-temps débloque les lectures en attente.
                    if let Some(w) = &mut watcher {
                        self.handle(state, w, &mut recorder, &settings, Vec::new(), &mut status)?;
                    }
                }
                Err(Unavailable::Failed) if refusals < MAX_REFUSALS => status.phase = Phase::Hidden,
                Err(Unavailable::Failed) => return Err("Windows a refusé la capture de l'écran".into()),
            }
            // Le jeu n'est plus visible : on ne clique pas à l'aveugle.
            if status.phase == Phase::Watching {
                away = None;
            } else if tour.as_ref().is_some_and(Tour::started) && away.get_or_insert(began).elapsed() > AWAY {
                tour = None;
                if let Some(t) = &mut status.tour {
                    (t.running, t.end) = (false, Some("not_in_front"));
                }
            }
            live::publish(&app, watcher.as_ref().filter(|_| matches!(status.phase, Phase::Watching | Phase::Hidden)));
            self.publish(status.clone());

            let wait = match status.phase {
                Phase::Watching if tour.is_some() => TOUR_TICK.saturating_sub(began.elapsed()),
                Phase::Watching => TICK.saturating_sub(began.elapsed()).max(Duration::from_millis(80)),
                _ if tour.as_ref().is_some_and(Tour::started) => TICK,
                _ => IDLE,
            };
            match self.rx.recv_timeout(wait) {
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ok(Stop::AppClosed),
                Ok(Command::Samples) => {
                    self.samples = SAMPLES;
                    status.samples_left = SAMPLES;
                    sampler = Sampler::default();
                }
                Ok(Command::StartTour { min_level, resume, characters, teams }) => {
                    capture.release_pointer();
                    let mut t = Tour::new(min_level, start.elapsed().as_secs_f64());
                    t.read_only(characters, teams);
                    progress = Progress { resume, ..Progress::default() };
                    status.tour = Some(TourStatus::new(&t, None));
                    tour = Some(t);
                }
                // Un import en cours garde les noms qu'il a : ils serviront ensuite.
                Ok(Command::Names) if tour.is_none() => return Ok(Stop::Reload),
                Ok(Command::Names | Command::Live) => {}
                Ok(Command::StopTour) => {
                    if tour.take().is_some() {
                        if let Some(t) = &mut status.tour {
                            (t.running, t.end) = (false, Some("user"));
                        }
                    }
                }
                Ok(Command::Refresh) => {
                    settings = self.settings()?;
                    if !settings.enabled {
                        self.samples = 0;
                        return Ok(Stop::Disabled);
                    }
                    if let Some(w) = &mut watcher {
                        w.set_player(&settings.nicknames, settings.female);
                        w.reset();
                    }
                    status.unknown_name = None;
                }
            }
            if !Arc::ptr_eq(&cat, &catalogue(state)) {
                return Ok(Stop::Reload);
            }
        }
    }

    fn handle(
        &self,
        state: &AppState,
        watcher: &mut Watcher,
        recorder: &mut Recorder,
        settings: &Settings,
        events: Vec<Event>,
        status: &mut Status,
    ) -> Result<(), String> {
        for event in events {
            match event {
                Event::Reading { character_id, reading } => {
                    if status.last_character != Some(character_id) {
                        status.last_character = Some(character_id);
                        status.parts.clear();
                    }
                    status.parts.insert(reading.part());
                    recorder.push(character_id, reading);
                }
                Event::UnknownName { name, path } => status.unknown_name = Some(UnknownName { name, path }),
                Event::BagRelic(relic) => {
                    status.bag += 1;
                    recorder.push_bag(relic);
                }
                Event::Achievements(ids) => {
                    status.achievements += ids.len();
                    recorder.push_achievements(ids);
                }
                Event::Uid(uid) => recorder.set_uid(uid),
                Event::Endgame { result, teams } => recorder.push_run(result, teams),
                Event::GameTeam { slot, name, team } => recorder.push_game_team(slot, name, team),
                Event::Lineup(team) => recorder.push_lineup(team),
            }
        }
        status.character_id = match watcher.page() {
            Page::Character(id) => Some(id),
            Page::Other => None,
        };
        // Pendant un import, la question reste posée : l'app passe d'elle-même au
        // personnage suivant avant que le joueur ait pu répondre.
        if status.character_id.is_some() && status.tour.is_none() {
            status.unknown_name = None;
        }
        if !watcher.uid_settled() {
            return Ok(());
        }

        let mut db = lock_db(state).map_err(|e| e.0)?;
        let accounts = db.accounts().map_err(|e| e.to_string())?;
        let target = recorder.target(&accounts, &settings.active);
        let changed = recorder.flush(&mut db, &target).map_err(|e| e.to_string())?;
        drop(db);
        (status.account_id, status.unknown_uid) = match target {
            Target::Account(id) => (Some(id), None),
            Target::UnknownUid(uid) => (None, Some(uid)),
            Target::NoAccount => (None, None),
        };
        status.needs_summary =
            status.account_id.is_some() && status.last_character.is_some_and(|id| recorder.waits_for_summary(id));
        if changed {
            let _ = self.app.emit("data-changed", ());
        }
        Ok(())
    }
}

/// Mémoire de l'import entre deux lancements : quels personnages du compte sont
/// déjà lus en entier.
#[derive(Default)]
struct Progress {
    resume: bool,
    account: Option<String>,
    saved: usize,
}

type Done = BTreeMap<String, BTreeMap<u32, i64>>;

impl Progress {
    fn load(state: &AppState) -> Result<Done, String> {
        let db = lock_db(state).map_err(|e| e.0)?;
        let json = db.setting(DONE).map_err(|e| e.to_string())?;
        Ok(json.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default())
    }

    /// Le compte n'est connu qu'une fois son UID lu : la liste des personnages à
    /// passer arrive à ce moment.
    fn follow(&mut self, state: &AppState, tour: &mut Tour, account: Option<&str>) -> Result<(), String> {
        if account.is_none() || account == self.account.as_deref() {
            return Ok(());
        }
        self.account = account.map(String::from);
        if self.resume {
            let done = Self::load(state)?.remove(account.unwrap_or_default()).unwrap_or_default();
            let since = unix_now() - RECENT;
            tour.skip(done.into_iter().filter(|(_, at)| *at >= since).map(|(id, _)| id).collect::<HashSet<_>>());
        }
        Ok(())
    }

    /// Note les personnages terminés. Ceux dont il manque une partie, ou dont
    /// seul le niveau a été lu, seront rouverts au prochain import.
    fn save(&mut self, state: &AppState, visits: &[Visit]) -> Result<(), String> {
        let Some(account) = &self.account else { return Ok(()) };
        if visits.len() <= self.saved {
            return Ok(());
        }
        let new = &visits[self.saved..];
        let mut all = Self::load(state)?;
        let done = all.entry(account.clone()).or_default();
        for v in new {
            if v.missed.is_empty() && !v.summary_only {
                done.insert(v.character, unix_now());
            } else {
                done.remove(&v.character);
            }
        }
        self.saved = visits.len();
        let json = serde_json::to_string(&all).map_err(|e| e.to_string())?;
        lock_db(state).map_err(|e| e.0)?.set_setting(DONE, &json).map_err(|e| e.to_string())
    }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Fait avancer l'import d'un geste. Renvoie la raison de l'arrêt, s'il s'arrête.
fn play(tour: &mut Tour, watcher: &Watcher, capture: &mut Capture, view: &Viewport, now: f64) -> Option<&'static str> {
    let refused = |r: Refused| match r {
        Refused::NotInFront => "not_in_front",
        Refused::UserMoved => "user",
        Refused::Denied => "denied",
        Refused::Failed => "failed",
    };
    if tour.moves_pointer(now) {
        // Le jeu replace lui-même le curseur quand un menu s'ouvre ou se ferme.
        capture.follow_pointer();
    }
    if tour.started() {
        if let Err(r) = capture.check_user() {
            return Some(refused(r));
        }
    } else if capture.check_user().is_err() {
        // L'utilisateur n'est pas encore passé dans le jeu.
        tour.hold();
        return None;
    }
    let pixels = |p: Point| {
        let (x, y, _, _) = view.to_pixels(Zone { x: p.x, y: p.y, w: 0.0, h: 0.0, anchor: p.anchor });
        (x, y)
    };
    let done = match tour.step(&watcher.view(), now) {
        Action::Wait => Ok(()),
        // Dernier garde-fou : jamais un clic près des boutons qui modifient.
        Action::Click(p) | Action::Drag(p, _) | Action::Drag(_, p) if !is_safe(p) => Err(Refused::Failed),
        Action::Click(p) => {
            let (x, y) = pixels(p);
            capture.click(x, y)
        }
        Action::Open(p) if !is_tile(p) => Err(Refused::Failed),
        Action::Open(p) => {
            let (x, y) = pixels(p);
            capture.click(x, y)
        }
        Action::Original(p) if !is_original(p) => Err(Refused::Failed),
        Action::Original(p) => {
            let (x, y) = pixels(p);
            capture.click(x, y)
        }
        Action::NextTeam => {
            let (x, y) = pixels(NEXT_TEAM);
            capture.click(x, y)
        }
        Action::NextRelic => capture.press(Key::Next),
        Action::Back => capture.press(Key::Back),
        Action::Drag(a, b) => capture.drag(pixels(a), pixels(b)),
        Action::Done(end) => {
            return Some(match end {
                End::Finished => "finished",
                End::NoSheet => "no_sheet",
                End::NoResponse => "no_response",
                End::Lost => "lost",
            })
        }
    };
    done.err().map(refused)
}

/// Miniature servant à repérer les écrans noirs et les changements d'écran.
fn thumbnail(img: &Image) -> Vec<u8> {
    let full = Rect::new(0.0, 0.0, img.width as f32, img.height as f32);
    img.crop_resized(full, 48, 27).rgb
}

fn is_black(img: &Image) -> bool {
    thumbnail(img).iter().all(|v| *v < 6)
}

/// Choisit les captures de test : une par écran différent, une fois immobile.
#[derive(Default)]
struct Sampler {
    previous: Vec<u8>,
    saved: Vec<Vec<u8>>,
}

impl Sampler {
    fn wants(&mut self, img: &Image) -> bool {
        let now = thumbnail(img);
        let still = distance(&now, &self.previous) < 2.0;
        let new = self.saved.iter().all(|s| distance(&now, s) > 5.0);
        self.previous = now.clone();
        if still && new {
            self.saved.push(now);
            return true;
        }
        false
    }
}

/// Écart moyen par composante, de 0 (identique) à 255.
fn distance(a: &[u8], b: &[u8]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 255.0;
    }
    a.iter().zip(b).map(|(x, y)| x.abs_diff(*y) as f32).sum::<f32>() / a.len() as f32
}

fn save_png(dir: &Path, img: &Image) -> Result<(), String> {
    let write = || -> Result<(), Box<dyn std::error::Error>> {
        std::fs::create_dir_all(dir)?;
        let millis = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis();
        let file = std::fs::File::create(dir.join(format!("capture-{millis}.png")))?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), img.width as u32, img.height as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut writer = enc.write_header()?;
        writer.write_image_data(&img.rgb)?;
        writer.finish()?;
        Ok(())
    };
    write().map_err(|e| format!("enregistrement de la capture impossible : {e}"))
}
