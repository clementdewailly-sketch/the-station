//! Le parcours, face à un faux jeu sans images.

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
    portrait_clicks: usize,
    /// Portraits que la rangée parcourt en trop, sur sa lancée.
    slide: usize,
    /// Emplacement illisible au premier passage.
    blurred: Option<usize>,
    /// L'onglet Eidolons s'ouvre sur la page de l'Ex-eidolon.
    ex: bool,
}

impl Game {
    fn view(&self) -> View {
        if self.relic.is_some() && self.relic == self.blurred {
            return View { shown: Shown::Unsure, ..self.base() };
        }
        if self.ex && self.tab == Tab::Eidolons {
            return View { shown: Shown::Read("ex_eidolon".into()), original: Some((1725.0, 988.0)), ..self.base() };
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
            portraits: self.portraits(),
            seq: self.seq,
            ..View::default()
        }
    }

    fn portraits(&self) -> Vec<Portrait> {
        let last = self.roster.min(self.scroll + 9);
        (self.scroll..last).map(|c| Portrait::drawn(500.0 + 108.0 * (c - self.scroll) as f32, c as u8)).collect()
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
                let at = (p.x - 500.0) / 108.0;
                assert!((at - at.round()).abs() < 0.1, "clic à côté d'un portrait : {p:?}");
                self.character = self.scroll + at.round() as usize;
                self.portrait_clicks += 1;
            }
            Action::Original(p) => {
                assert!(is_original(p) && self.ex && self.tab == Tab::Eidolons, "bouton cliqué hors de sa page");
                self.ex = false;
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
                let n = ((a.x - b.x).abs() / 108.0).round() as usize + self.slide;
                self.scroll = if a.x < b.x { self.scroll.saturating_sub(n) } else { (self.scroll + n).min(last) };
            }
            Action::Open(_) | Action::NextTeam => panic!("page imprévue"),
            Action::Wait | Action::Done(_) => {}
        }
    }
}

fn play(frozen: bool) -> (End, Vec<String>, usize) {
    play_from(Game { frozen, ..game(3) })
}

fn game(roster: usize) -> Game {
    Game { character: 0, roster, scroll: 0, tab: Tab::Details, relic: None, seq: 0, frozen: false, log: Vec::new(), deaf: 0, portrait_clicks: 0, slide: 0, blurred: None, ex: false }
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

/// La page d'un Ex-eidolon est lue, puis quittée pour les six autres.
#[test]
fn an_ex_eidolon_page_leads_to_the_original_one() {
    let (end, log, tour) = play_tour(Game { ex: true, ..game(1) }, Tour::new(60, 0.0));
    assert_eq!(end, End::Finished);
    assert!(log.ends_with(&["0:ex_eidolon".into(), "0:eidolon".into()]), "{log:?}");
    assert!(tour.visits()[0].missed.is_empty());
    assert!(!is_safe(Point { x: 1725.0, y: 988.0, anchor: Anchor::Right }));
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

/// Rien de connu à l'écran : « retour » quelques fois, puis l'import renonce.
#[test]
fn gives_up_without_a_known_page() {
    let mut tour = Tour::new(0, 0.0);
    let mut backs = 0;
    for i in 0..1000 {
        match tour.step(&View::default(), i as f64 * 0.2) {
            Action::Wait => {}
            Action::Back => backs += 1,
            a => {
                assert_eq!((a, backs), (Action::Done(End::NoSheet), 6));
                return;
            }
        }
    }
    panic!("l'import ne renonce pas");
}

/// Seules les icônes du téléphone sont ouvertes, jamais ce qui l'entoure.
#[test]
fn phone_tiles_are_the_only_things_opened() {
    let at = |x, y| Point { x, y, anchor: Anchor::Right };
    assert!(pages::is_tile(at(1730.0, 627.0)) && pages::is_tile(at(1341.0, 885.0)));
    for (x, y) in [(1868.0, 978.0), (1868.0, 475.0), (1674.0, 984.0), (1314.0, 984.0)] {
        assert!(!pages::is_tile(at(x, y)));
    }
}

/// Lecture plus longue que l'attente entre deux clics : l'image qui suit le
/// geste date d'avant la réponse du jeu et ne le fait pas refaire.
#[test]
fn a_slow_reading_does_not_click_twice() {
    let phone = View { menu: vec![(Tile::Teams, 1341.0, 926.0)], ..View::default() };
    let mut tour = Tour::new(60, 0.0);
    tour.read_only(false, true);
    let mut now = 0.0;
    while tour.step(&phone, now) == Action::Wait {
        now += 0.5;
        assert!(now < 10.0, "l'icône n'est jamais cliquée");
    }
    assert_eq!(tour.step(&phone, now + 3.0), Action::Wait);
    assert!(matches!(tour.step(&phone, now + 6.0), Action::Open(_)), "sans réponse, le clic est refait");
}
