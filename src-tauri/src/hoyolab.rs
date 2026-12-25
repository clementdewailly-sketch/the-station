//! Connexion au compte HoYoLAB : fenêtre où le joueur se connecte lui-même,
//! session gardée chiffrée sur ce PC, lectures peu fréquentes.
//!
//! Le mot de passe est tapé dans la page de HoYoLAB : l'app ne le voit pas. La
//! fenêtre est privée, rien n'y reste une fois fermée. Des cookies, seuls ceux
//! utiles à la lecture sont gardés, chiffrés par Windows pour ce compte
//! Windows, dans un fichier à part : la base du joueur part dans les
//! sauvegardes et la synchro, la session jamais. L'interface n'y a pas accès.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;
use station_core::catalogue::Catalogue;
use station_core::hoyolab::{self, secret, Client, Note, Pass, Problem, Session, ToolHarvest};
use station_core::now_secs;
use tauri::webview::{cookie, NewWindowResponse};
use tauri::{AppHandle, Emitter, Manager, State, Url, WebviewUrl, WebviewWindowBuilder};

use crate::screen::{Command, Screen};
use crate::{catalogue, lock_db, write_atomic, AppState, Res, UiError};

pub const WINDOW: &str = "hoyolab";
const SITE: &str = "https://www.hoyolab.com/";
/// Page où HoYoLAB montre ces données, et ses contrôles éventuels.
const CHRONICLE: &str = "https://act.hoyolab.com/app/community-game-records-sea/index.html#/hsr";
/// Attente minimale entre deux lectures, demandée ou automatique.
const MIN_WAIT: u64 = 10 * 60;
const AUTO_WAIT: u64 = 12 * 3600;

const READ_AT: &str = "hoyolab.read_at";
const AUTO: &str = "hoyolab.auto";
const PROBLEM: &str = "hoyolab.problem";
const HISTORY: &str = "hoyolab.history";

fn note_key(account_id: &str) -> String {
    format!("hoyolab.note.{account_id}")
}

pub struct Store {
    path: PathBuf,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    session: Option<Session>,
    reading: bool,
    /// Fenêtre de HoYoLAB ouverte.
    waiting: bool,
    report: Option<Report>,
    /// Dernières réponses, sans donnée personnelle (voir [`hoyolab::shape`]).
    shapes: Vec<(String, String)>,
}

/// Bilan de la dernière lecture.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Report {
    added: u32,
    updated: u32,
    runs: u32,
    skipped: u32,
    /// Succès nouvellement cochés, et bannières lues.
    achievements: u32,
    warps: u32,
    /// Pages refusées et raison.
    missing: Vec<(String, &'static str)>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Status {
    supported: bool,
    connected: bool,
    waiting: bool,
    reading: bool,
    auto: bool,
    /// Les succès et les vœux peuvent être relus sans se reconnecter.
    tools: bool,
    /// Le joueur a demandé qu'ils le soient toujours.
    renew: bool,
    read_at: u64,
    /// Pas de nouvelle lecture avant cette heure.
    next_at: u64,
    /// Ce qui a arrêté la dernière lecture.
    problem: Option<String>,
    report: Option<Report>,
}

impl Store {
    pub fn new(data_dir: &Path) -> Self {
        let path = data_dir.join("hoyolab.session");
        let session = std::fs::read(&path).ok().and_then(|b| secret::open(&b)).and_then(|b| serde_json::from_slice(&b).ok());
        Self { path, inner: Mutex::new(Inner { session, ..Default::default() }) }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn keep(&self, session: Session) -> Res<()> {
        self.save(&mut self.lock(), session)
    }

    /// Range les jetons renouvelés, sauf si le joueur s'est déconnecté entre-temps.
    fn renew(&self, session: &Session) -> Res<()> {
        let mut i = self.lock();
        match &i.session {
            Some(now) if now.same(session) && now != session => self.save(&mut i, session.clone()),
            _ => Ok(()),
        }
    }

    fn save(&self, inner: &mut Inner, session: Session) -> Res<()> {
        let sealed = secret::seal(&serde_json::to_vec(&session)?)
            .ok_or_else(|| UiError("Windows n'a pas pu chiffrer la session : rien n'a été gardé.".into()))?;
        write_atomic(&self.path, &sealed)?;
        inner.session = Some(session);
        Ok(())
    }

    fn forget(&self) -> std::io::Result<()> {
        let mut i = self.lock();
        i.session = None;
        match std::fs::remove_file(&self.path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

fn status(state: &AppState) -> Res<Status> {
    let db = lock_db(state)?;
    let read_at: u64 = db.setting(READ_AT)?.and_then(|v| v.parse().ok()).unwrap_or(0);
    let i = state.hoyolab.lock();
    Ok(Status {
        supported: cfg!(windows),
        connected: i.session.is_some(),
        waiting: i.waiting,
        reading: i.reading,
        auto: db.setting(AUTO)?.as_deref() != Some("0"),
        tools: i.session.as_ref().is_some_and(|s| s.opens_tools(now_secs())),
        renew: i.session.as_ref().is_some_and(|s| s.pass.is_some()),
        read_at,
        next_at: if read_at > 0 { read_at + MIN_WAIT } else { 0 },
        problem: db.setting(PROBLEM)?.filter(|p| !p.is_empty()),
        report: i.report.clone(),
    })
}

/// Prévient l'interface que l'état a changé.
fn tell(app: &AppHandle) {
    if let Ok(s) = status(&app.state::<AppState>()) {
        let _ = app.emit_to("main", "hoyolab", s);
    }
}

#[tauri::command]
pub fn hoyolab_status(state: State<AppState>) -> Res<Status> {
    status(&state)
}

#[tauri::command]
pub fn hoyolab_note(state: State<AppState>, account_id: String) -> Res<Option<Note>> {
    let saved = lock_db(&state)?.setting(&note_key(&account_id))?;
    Ok(saved.and_then(|s| serde_json::from_str(&s).ok()))
}

/// Connexion présente dans la fenêtre, si elle est encore ouverte.
fn session_in(window: &tauri::WebviewWindow) -> Option<(Session, Option<Pass>)> {
    let cookies = window.cookies_for_url(Url::parse(SITE).ok()?).ok()?;
    let pairs = || cookies.iter().map(|c| (c.name(), c.value()));
    Some((Session::from_cookies(pairs())?, Pass::from_cookies(pairs())))
}

/// Remet la session dans la fenêtre, pour passer un contrôle sans se
/// reconnecter.
fn put_session(window: &tauri::WebviewWindow, s: &Session) {
    for (name, value) in [("ltuid_v2", &s.ltuid), ("ltoken_v2", &s.ltoken), ("ltmid_v2", &s.ltmid)] {
        if !value.is_empty() {
            let c = cookie::Cookie::build((name, value.as_str())).domain(".hoyolab.com").path("/").secure(true).http_only(name != "ltuid_v2");
            let _ = window.set_cookie(c.build());
        }
    }
}

/// Ouvre la vraie page de HoYoLAB. Pas encore connecté : l'app attend que le
/// joueur le soit, puis ferme la fenêtre et lit. Déjà connecté (`check`) :
/// le joueur passe le contrôle demandé et ferme la fenêtre lui-même.
/// `renew` : garder de quoi relire les succès et les vœux après deux jours.
#[tauri::command]
pub async fn hoyolab_open(app: AppHandle, state: State<'_, AppState>, check: bool, renew: bool) -> Res<()> {
    if !cfg!(windows) {
        return Err(UiError("La connexion à HoYoLAB n'existe que dans l'app Windows.".into()));
    }
    if let Some(w) = app.get_webview_window(WINDOW) {
        w.set_focus()?;
        return Ok(());
    }
    let known = state.hoyolab.lock().session.clone().filter(|_| check);
    let url = Url::parse(if known.is_some() { CHRONICLE } else { SITE })?;
    // Cette fenêtre n'a aucun droit dans l'app : aucune permission ne la cite,
    // et Tauri refuse toute commande venant d'une page extérieure.
    let mut builder = WebviewWindowBuilder::new(&app, WINDOW, WebviewUrl::External(url.clone()))
        .title("HoYoLAB (page officielle)")
        .inner_size(1180.0, 820.0)
        .center()
        .incognito(true)
        .on_navigation(|u| u.scheme() == "https" || u.as_str() == "about:blank")
        // Connexion par Google, Apple… : HoYoLAB l'ouvre dans une autre fenêtre.
        .on_new_window(|u, _| {
            if u.scheme() == "https" || u.as_str() == "about:blank" { NewWindowResponse::Allow } else { NewWindowResponse::Deny }
        });
    if let Some(main) = app.get_webview_window("main") {
        builder = builder.parent(&main)?;
    }
    let window = builder.build()?;
    if let Some(s) = &known {
        put_session(&window, s);
        window.navigate(url)?;
        window.eval("location.reload()")?;
    }
    state.hoyolab.lock().waiting = true;
    tell(&app);

    std::thread::spawn(move || {
        let checking = known.is_some();
        let mut last: Option<(Session, Option<Pass>)> = None;
        let mut calm = 0;
        while let Some(w) = app.get_webview_window(WINDOW) {
            std::thread::sleep(Duration::from_millis(1500));
            let seen = session_in(&w);
            // Vue deux fois de suite : la page a fini de la mettre en place.
            let steady = seen.is_some() && seen == last;
            last = seen.or(last);
            calm = if steady { calm + 1 } else { 0 };
            // Le témoin des succès et des vœux peut arriver un peu après.
            let whole = last.as_ref().is_some_and(|l| l.1.is_some()) || calm > 3;
            if steady && whole && !checking {
                let _ = w.close();
                break;
            }
        }
        let state = app.state::<AppState>();
        // Déconnecté pendant que la fenêtre était ouverte : rien n'est gardé.
        if !std::mem::take(&mut state.hoyolab.lock().waiting) {
            return tell(&app);
        }
        let mut pass = None;
        let connected = match last {
            Some((mut s, seen)) => {
                if checking {
                    // Même connexion : ce qui était gardé le reste.
                    if let Some(k) = &known {
                        (s.tools, s.pass) = (k.tools.clone(), k.pass.clone());
                    }
                } else {
                    s.pass = seen.clone().filter(|_| renew);
                }
                pass = seen;
                state.hoyolab.keep(s).is_ok()
            }
            None => checking,
        };
        if connected {
            if let Ok(db) = lock_db(&state) {
                let _ = db.set_setting(PROBLEM, "");
            }
            start(&app, pass);
        }
        tell(&app);
    });
    Ok(())
}

/// Lit le compte. `auto` : au lancement de l'app, seulement si la dernière
/// lecture est ancienne et que rien ne l'a bloquée.
#[tauri::command]
pub fn hoyolab_read(app: AppHandle, state: State<AppState>, auto: bool) -> Res<()> {
    let s = status(&state)?;
    if !s.connected || s.reading || s.waiting {
        return Ok(());
    }
    let now = now_secs();
    if auto {
        if s.auto && s.problem.is_none() && now >= s.read_at + AUTO_WAIT {
            start(&app, None);
        }
        return Ok(());
    }
    if s.problem.as_deref() == Some("check") {
        return Err(UiError("HoYoLAB attend que tu passes son contrôle.".into()));
    }
    if now < s.next_at {
        return Err(UiError(format!("Prochaine lecture possible dans {} min.", (s.next_at - now).div_ceil(60))));
    }
    start(&app, None);
    Ok(())
}

#[tauri::command]
pub fn hoyolab_auto(app: AppHandle, state: State<AppState>, on: bool) -> Res<()> {
    lock_db(&state)?.set_setting(AUTO, if on { "1" } else { "0" })?;
    tell(&app);
    Ok(())
}

/// Oublie la session et l'énergie lue. Les personnages et les résultats déjà
/// rangés dans le compte restent.
#[tauri::command]
pub fn hoyolab_disconnect(app: AppHandle, state: State<AppState>) -> Res<()> {
    state.hoyolab.lock().waiting = false;
    if let Some(w) = app.get_webview_window(WINDOW) {
        let _ = w.destroy();
    }
    state.hoyolab.forget()?;
    {
        let mut i = state.hoyolab.lock();
        i.report = None;
        i.shapes.clear();
    }
    let db = lock_db(&state)?;
    for a in db.accounts()? {
        db.set_setting(&note_key(&a.id), "")?;
        db.set_setting(&format!("{HISTORY}.{}", a.id), "")?;
    }
    for key in [READ_AT, PROBLEM] {
        db.set_setting(key, "")?;
    }
    drop(db);
    let _ = app.emit("data-changed", ());
    tell(&app);
    Ok(())
}

/// Forme des dernières réponses, pour comprendre une page qui a changé. Ni
/// session, ni UID, ni pseudo.
#[tauri::command]
pub fn hoyolab_diagnostic(app: AppHandle, state: State<AppState>) -> String {
    let i = state.hoyolab.lock();
    let mut out = format!("The Station {}, HoYoLAB\n", app.package_info().version);
    if let Some(r) = &i.report {
        out += &format!("{r:?}\n");
    }
    for (page, shape) in &i.shapes {
        out += &format!("\n{page}\n{shape}\n");
    }
    out
}

/// `pass` : témoin de la connexion qui vient d'avoir lieu. Il sert à cette
/// lecture puis disparaît, sauf si le joueur a demandé à le garder.
fn start(app: &AppHandle, pass: Option<Pass>) {
    let state = app.state::<AppState>();
    {
        let mut i = state.hoyolab.lock();
        if i.reading || i.session.is_none() {
            return;
        }
        i.reading = true;
    }
    tell(app);
    let app = app.clone();
    std::thread::spawn(move || {
        // Une panique ne doit pas laisser l'app croire qu'elle lit toujours.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| read(&app, pass.as_ref())));
        let state = app.state::<AppState>();
        let problem = match result {
            Ok(Ok(problem)) => problem,
            _ => Some("failed"),
        };
        if problem == Some("expired") {
            let _ = state.hoyolab.forget();
        }
        if let Ok(db) = lock_db(&state) {
            let _ = db.set_setting(READ_AT, &now_secs().to_string());
            let _ = db.set_setting(PROBLEM, problem.unwrap_or(""));
        }
        state.hoyolab.lock().reading = false;
        app.state::<Screen>().send(Command::Refresh);
        let _ = app.emit("data-changed", ());
        tell(&app);
    });
}

/// Lit chaque compte de jeu lié. Renvoie ce qui a arrêté la lecture.
fn read(app: &AppHandle, pass: Option<&Pass>) -> Res<Option<&'static str>> {
    let state = app.state::<AppState>();
    let Some(mut session) = state.hoyolab.lock().session.clone() else { return Ok(None) };
    let mut client = Client::new(session.clone());
    let connected = |s: &Session| state.hoyolab.lock().session.as_ref().is_some_and(|now| now.same(s));
    let mut roles = match client.roles() {
        Ok(r) => r,
        Err(p) => return Ok(Some(p.code())),
    };
    if roles.is_empty() {
        return Ok(Some("no_role"));
    }
    // Les comptes déjà suivis dans l'app ; à défaut, tous ceux de HoYoLAB.
    let followed = lock_db(&state)?.accounts()?;
    if roles.iter().any(|r| followed.iter().any(|a| a.uid == r.uid)) {
        roles.retain(|r| followed.iter().any(|a| a.uid == r.uid));
    }
    let mut report = Report::default();
    let mut shapes = Vec::new();
    let mut stopped = None;
    for role in roles {
        let (account, history) = {
            let mut db = lock_db(&state)?;
            let account = db.ensure_account(&role.uid)?;
            if account.nickname.is_empty() && !role.nickname.is_empty() {
                db.rename_account(&account.id, &role.nickname)?;
            }
            let history = format!("{HISTORY}.{}", account.id);
            let known = db.setting(&history)?.is_some_and(|v| v == "1");
            (account, (history, known))
        };
        let cat = catalogue(&state);
        let got = hoyolab::collect(&cat, &role.uid, !history.1, now_secs(), |page, params| client.page(&role.uid, page, params));
        // Déconnecté pendant la lecture : ce qui arrive ensuite est jeté.
        if !connected(&session) {
            return Ok(None);
        }
        let mut db = lock_db(&state)?;
        if let Some(n) = &got.note {
            db.set_setting(&note_key(&account.id), &serde_json::to_string(n)?)?;
        }
        if let Some(n) = got.achievements {
            db.set_achievement_count(&account.id, n)?;
        }
        let kept = db.apply_hoyolab(&account.id, &got.characters)?;
        report.added += kept.added;
        report.updated += kept.updated;
        report.skipped += kept.skipped;
        report.runs += db.apply_hoyolab_runs(&account.id, &got.runs)?;
        stopped = got.problems.iter().find(|(_, p)| p.stops()).map(|(_, p): &(String, Problem)| p.code());
        if stopped.is_none() {
            db.set_setting(&history.0, "1")?;
        }
        report.missing.extend(got.problems.iter().map(|(page, p)| (page.clone(), p.code())));
        shapes.extend(got.shapes);
        drop(db);
        if stopped.is_some() {
            break;
        }

        // Succès et vœux, avec leur propre jeton. Sans lui, le reste est déjà lu.
        let extra = read_tools(&mut client, &mut session, pass, &cat, &role.uid);
        if !connected(&session) {
            return Ok(None);
        }
        state.hoyolab.renew(&session)?;
        let mut db = lock_db(&state)?;
        if let Some(done) = &extra.achievements {
            report.achievements += db.apply_hoyolab_achievements(&account.id, done)?;
            if got.achievements.is_none() {
                db.set_achievement_count(&account.id, done.len() as u32)?;
            }
        }
        db.apply_hoyolab_warps(&account.id, &extra.warps)?;
        report.warps += extra.warps.len() as u32;
        // Une panne de ces outils ne met pas fin à la connexion, qui vient de
        // servir ; un contrôle ou un excès de demandes vaut pour tout HoYoLAB.
        stopped = extra.problems.iter().map(|(_, p)| p).find(|p| matches!(p, Problem::Check | Problem::TooMany)).map(Problem::code);
        report.missing.extend(extra.problems.iter().map(|(page, p)| (page.clone(), p.code())));
        shapes.extend(extra.shapes);
        if stopped.is_some() {
            break;
        }
    }
    let mut i = state.hoyolab.lock();
    i.report = Some(report);
    i.shapes = shapes;
    Ok(stopped)
}

/// Lit les succès et les vœux d'un compte de jeu. Le jeton gardé sert tant qu'il
/// est accepté ; un nouveau n'est demandé qu'une fois par lecture.
fn read_tools(client: &mut Client, session: &mut Session, pass: Option<&Pass>, cat: &Catalogue, uid: &str) -> ToolHarvest {
    // Une connexion toute fraîche remplace le jeton d'avant.
    let at = session.tools.iter().position(|t| t.uid == uid);
    let mut tool = at.map(|i| session.tools.swap_remove(i)).filter(|t| pass.is_none() && t.alive(now_secs()));
    let pass = pass.cloned().or_else(|| session.pass.clone());
    let failed = |p| ToolHarvest { problems: vec![(hoyolab::tools::ACCESS.into(), p)], ..Default::default() };
    loop {
        let kept = tool.is_some();
        let mut t = match (tool.take(), &pass) {
            (Some(t), _) => t,
            (None, None) => return failed(Problem::Expired),
            (None, Some(pass)) => match client.open_tools(uid, pass) {
                Ok(t) => t,
                Err(p) => {
                    if p == Problem::Expired {
                        session.pass = None;
                    }
                    return failed(p);
                }
            },
        };
        let got = hoyolab::collect_tools(cat, |page, params| client.tool_page(&mut t, page, params));
        if !got.refused() {
            session.tools.push(t);
            return got;
        }
        // Jeton gardé et refusé : un nouveau, si c'est possible.
        if !kept || pass.is_none() {
            return got;
        }
    }
}
