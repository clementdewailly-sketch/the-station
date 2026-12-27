//! L'import automatique sur plusieurs personnages, avec l'horloge : un faux jeu
//! réunit de vraies captures (fiche, reliques, portraits) et répond aux clics
//! avec un petit retard et un fondu, comme le vrai. L'exploration, le téléphone
//! et les équipes viennent du jeu ; l'UID et le pseudo y sont remplacés.

#[path = "../examples/png_util.rs"]
mod png_util;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use station_core::catalogue::Catalogue;
use station_core::screen::Viewport;
use station_ocr::portraits::portraits;
use station_ocr::tour::{pages::is_tile, Action, End, Shown, Tour};
use station_ocr::{Event, Image, Ocr, Rect, Watcher};

/// Retard du jeu avant qu'un geste se voie, puis durée du fondu (secondes).
const LATENCY: f64 = 0.2;
const FADE: f64 = 0.25;
/// Louve d'argent, puis les personnages dont l'en-tête est remplacé.
const ROSTER: [u32; 3] = [1506, 1501, 1502];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    World,
    Phone,
    /// Emplacement d'équipe, à partir de 0 ; le dernier est vide.
    Team(usize),
    Sheet,
}

#[derive(Clone, Copy, PartialEq)]
struct Screen {
    place: Place,
    character: usize,
    tab: usize,
    relic: Option<usize>,
}

struct Game {
    sheet: Vec<Image>,
    relics: Vec<Image>,
    portraits: Image,
    names: Vec<Image>,
    world: Image,
    phone: Image,
    teams: Vec<Image>,
    big: usize,
    cache: BTreeMap<(Place, usize, usize, usize), Image>,
}

fn paste(img: &mut Image, from: &Image, x0: usize, w: usize, at: (usize, usize)) {
    for y in 0..from.height {
        let (a, b) = ((y * from.width + x0) * 3, ((at.1 + y) * img.width + at.0) * 3);
        img.rgb[b..b + w * 3].copy_from_slice(&from.rgb[a..a + w * 3]);
    }
}

impl Game {
    fn image(&mut self, s: Screen) -> Image {
        let key = (s.place, s.character, s.tab, s.relic.map_or(0, |r| r + 1));
        if !self.cache.contains_key(&key) {
            let mut img = match s.place {
                Place::World => &self.world,
                Place::Phone => &self.phone,
                Place::Team(slot) => &self.teams[slot],
                Place::Sheet => s.relic.map_or(&self.sheet[s.tab], |r| &self.relics[r]),
            }
            .clone();
            if s.place == Place::Sheet && s.character > 0 {
                let n = &self.names[s.character - 1];
                paste(&mut img, n, 0, n.width, (96, 60));
            }
            if s.place == Place::Sheet && s.relic.is_none() {
                for y in 14..112 {
                    for x in 440..1500 {
                        let i = (y * img.width + x) * 3;
                        img.rgb[i..i + 3].copy_from_slice(&[22, 20, 48]);
                    }
                }
                for c in 0..ROSTER.len() {
                    paste(&mut img, &self.portraits, c * 92, 92, (centre(c, s.character) as usize - 46, 20));
                }
            }
            if self.big > 1 {
                let full = Rect::new(0.0, 0.0, img.width as f32, img.height as f32);
                img = img.crop_resized(full, img.width * self.big, img.height * self.big);
            }
            self.cache.insert(key, img);
        }
        self.cache[&key].clone()
    }
}

/// Le portrait choisi est décalé de quelques points.
fn centre(c: usize, chosen: usize) -> f32 {
    500.0 + 108.0 * c as f32 + if c == chosen { 6.0 } else { 0.0 }
}

/// Fondu d'une image à l'autre ; `t` va de 0 à 1.
fn blend(a: &Image, b: &Image, t: f64) -> Image {
    let t = (t * 256.0) as i32;
    let mix = |(a, b): (&u8, &u8)| (*a as i32 + (*b as i32 - *a as i32) * t / 256) as u8;
    Image { rgb: a.rgb.iter().zip(&b.rgb).map(mix).collect(), ..*a }
}

#[derive(Default)]
struct Played {
    time: f64,
    /// Parties lues par personnage.
    read: BTreeMap<u32, BTreeSet<String>>,
    /// Équipes lues par emplacement.
    teams: BTreeMap<u32, (Option<String>, Vec<Vec<u32>>)>,
}

/// L'app prête à lire, et le faux jeu.
fn open(big: usize) -> (Watcher, Game) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data = root.join("../../src-tauri/catalogue");
    let cat = Arc::new(Catalogue::from_json(&std::fs::read(data.join("fr.json")).unwrap()).unwrap());
    let extra = serde_json::from_slice(&std::fs::read(data.join("noms-en.json")).unwrap()).unwrap();
    let mut watcher = Watcher::new(Ocr::load(&root.join("modeles"), 2).unwrap(), cat, &extra);
    let load = |n: &str| png_util::load(&root.join(format!("tests/captures/{n}.png")));
    let game = Game {
        sheet: ["details", "cone", "traces", "reliques", "eidolons"].map(load).into(),
        relics: ["tete", "mains", "torse", "pieds", "sphere", "corde"].map(load).into(),
        portraits: load("portraits"),
        names: ["nom1", "nom2"].map(load).into(),
        world: load("exploration"),
        phone: load("telephone"),
        teams: ["equipe1", "equipe2", "equipe3"].map(load).into(),
        big,
        cache: BTreeMap::new(),
    };
    watcher.hurry(true);
    watcher.set_player(&["Nova".into()], true);
    (watcher, game)
}

/// Joue l'import depuis un écran du jeu.
fn play(big: usize, from: Place, mut tour: Tour) -> (Played, Tour) {
    let (mut watcher, mut game) = open(big);
    let mut before = Screen { place: from, character: 0, tab: 0, relic: None };
    let (mut screen, mut changed) = (before, -9.0);
    let mut played = Played::default();
    let mut now = 0.0;
    loop {
        assert!(now < 900.0, "le parcours ne se termine pas : {:?}", tour.place());
        let img = match now - changed {
            t if t < LATENCY => game.image(before),
            t if t < LATENCY + FADE => blend(&game.image(before), &game.image(screen), (t - LATENCY) / FADE),
            _ => game.image(screen),
        };
        let clock = Instant::now();
        for event in watcher.step(&img, now).unwrap() {
            match event {
                Event::Reading { character_id, reading } => {
                    played.read.entry(character_id).or_default().insert(reading.part());
                }
                Event::GameTeam { slot, name, team } => {
                    assert_eq!(played.teams.insert(slot, (name, team)), None, "équipe {slot} envoyée deux fois");
                }
                _ => {}
            }
        }
        watcher.seek_menu(tour.seeks_menu());
        let action = tour.step(&watcher.view(), now);
        if std::env::var("DETAIL").is_ok() {
            println!("{now:6.2} {:4} ms {:?} {:?} {:?} {action:?} écran {:?} depuis {:.2}", clock.elapsed().as_millis(), tour.place(), watcher.view().tab, watcher.view().shown, screen.place, now - changed);
        }
        // LENT=4 : comme sur un ordinateur quatre fois moins rapide.
        let slow: f64 = std::env::var("LENT").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0);
        now += (clock.elapsed().as_secs_f64() * slow).max(0.15);
        let mut next = screen;
        match action {
            Action::Done(end) => {
                assert_eq!(end, End::Finished);
                played.time = now;
                return (played, tour);
            }
            Action::Wait => continue,
            Action::Open(p) => {
                assert!(is_tile(p) && screen.place == Place::Phone, "icône cliquée hors du téléphone : {p:?}");
                next.place = match (p.x as u32, p.y as u32) {
                    (1674..=1786, 576..=686) => Place::Sheet,
                    (1286..=1397, 706..=945) => Place::Team(1),
                    at => panic!("mauvaise icône : {at:?}"),
                };
                now += 0.12;
            }
            Action::Original(p) => panic!("aucun Ex-eidolon ici : {p:?}"),
            Action::NextTeam => {
                let Place::Team(slot) = screen.place else { panic!("équipe suivante hors de la page") };
                next.place = Place::Team((slot + 1).min(2));
                now += 0.12;
            }
            Action::Click(p) if matches!(screen.place, Place::Team(_)) => {
                assert_eq!(p.y, 68.0, "clic imprévu sur la page des équipes");
                let slot = ((p.x - 570.0) / 120.0).round() as usize;
                next.place = if slot < 3 { Place::Team(slot) } else { screen.place };
                now += 0.12;
            }
            Action::Click(p) | Action::Drag(p, _) if screen.place != Place::Sheet => panic!("clic imprévu : {p:?}"),
            Action::Back if screen.relic.is_none() => {
                next.place = match screen.place {
                    Place::World => Place::Phone,
                    Place::Phone => Place::World,
                    // Selon la façon dont la page a été ouverte.
                    Place::Team(_) | Place::Sheet => if from == Place::World { Place::Phone } else { Place::World },
                };
                now += 0.06;
            }
            Action::Click(p) if p.x == 243.0 => {
                assert_eq!(screen.relic, None, "onglet cliqué au milieu de la liste des reliques");
                next.tab = [155.0f32, 248.0, 342.0, 434.0, 528.0].iter().position(|y| (y - p.y).abs() < 30.0).unwrap();
                now += 0.12;
            }
            Action::Click(p) if p.y == 285.0 => (next.relic, now) = (Some(0), now + 0.12),
            Action::Click(p) => {
                assert_eq!(screen.relic, None, "portrait cliqué au milieu de la liste des reliques");
                if let Some(c) = (0..ROSTER.len()).find(|c| (centre(*c, screen.character) - p.x).abs() < 40.0) {
                    next.character = c;
                }
                now += 0.12;
            }
            Action::NextRelic => (next.relic, now) = (Some((screen.relic.unwrap() + 1) % 6), now + 0.06),
            Action::Back => (next.relic, now) = (None, now + 0.06),
            Action::Drag(..) => now += 0.96,
        }
        if next != screen {
            (before, screen, changed) = (screen, next, now);
        }
    }
}

fn whole(played: &Played, tour: &Tour) {
    assert_eq!(tour.visited(), ROSTER.len());
    for id in ROSTER {
        assert_eq!(played.read[&id].len(), 10, "{id} : {:?}", played.read[&id]);
    }
    assert!(tour.visits().iter().all(|v| v.missed.is_empty()), "{:?}", tour.visits());
}

#[test]
fn several_characters_are_read_without_groping() {
    let big = if std::env::var("GRAND").is_ok() { 2 } else { 1 };
    let (played, tour) = play(big, Place::Sheet, Tour::new(60, 0.0));
    println!("{} personnages en {:.0} s, soit {:.1} s chacun", tour.visited(), played.time, played.time / tour.visited() as f64);
    whole(&played, &tour);
}

/// Depuis l'exploration : le téléphone, les équipes, puis les personnages.
#[test]
fn teams_then_characters_are_read_from_the_world() {
    let mut tour = Tour::new(60, 0.0);
    tour.read_only(true, true);
    let (played, tour) = play(1, Place::World, tour);
    whole(&played, &tour);
    assert_eq!(tour.teams(), (3, vec![]));
    let evernight = vec![vec![1415], vec![1413], vec![1409], vec![8008]];
    let firefly = vec![vec![1225], vec![1310], vec![1303], vec![1321]];
    assert_eq!(played.teams[&1], (Some("Team Evernight".into()), evernight));
    assert_eq!(played.teams[&2], (Some("Team Firefly".into()), firefly));
    assert!(played.teams[&3].1.is_empty());
}

/// Les équipes seules, en partant d'une fiche puis du téléphone.
#[test]
fn only_the_teams_are_read() {
    for from in [Place::Sheet, Place::Phone, Place::Team(2)] {
        let mut tour = Tour::new(60, 0.0);
        tour.read_only(false, true);
        let (played, tour) = play(1, from, tour);
        println!("équipes depuis {from:?} : {:.0} s", played.time);
        assert_eq!((tour.teams(), played.teams.len(), tour.visited()), ((3, vec![]), 3, 0));
    }
}

/// Les huit portraits sont trouvés à leur place, puis reconnus après un
/// défilement qui ne tombe pas juste.
#[test]
fn portraits_are_recognized_after_a_scroll() {
    let faces = png_util::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/captures/portraits.png"));
    let row = |first: usize, x0: usize| {
        let mut img = Image { width: 1920, height: 1080, rgb: [22, 20, 48].repeat(1920 * 1080) };
        for c in first..8 {
            paste(&mut img, &faces, c * 92, 92, (x0 + 108 * (c - first) - 46, 20));
        }
        portraits(&img, &Viewport::new(1920, 1080), 0.0)
    };
    let (all, scrolled) = (row(0, 500), row(5, 517));
    assert_eq!((all.len(), scrolled.len()), (8, 3));
    for (i, p) in all.iter().enumerate() {
        assert!((p.x - (500 + 108 * i) as f32).abs() < 6.0, "portrait {i} en {}", p.x);
        let found: Vec<usize> = (0..scrolled.len()).filter(|j| scrolled[*j].same(p)).collect();
        assert_eq!(found, if i < 5 { vec![] } else { vec![i - 5] });
    }
}

/// Un titre lu avant la fin d'un fondu mêle les deux onglets, et l'image finale
/// en est si proche qu'elle ne semblait pas valoir une relecture.
#[test]
fn a_tab_read_during_a_fade_is_read_again() {
    let (mut watcher, mut game) = open(1);
    let sheet = |character, tab| Screen { place: Place::Sheet, character, tab, relic: None };
    let mut now = 0.0;
    let mut late = Vec::new();
    for t in [0.81, 0.82, 0.83, 0.84, 0.85, 0.86, 0.87] {
        let (relics, traces) = (game.image(sheet(1, 3)), game.image(sheet(1, 2)));
        let mut show = |img: &Image, times: usize| {
            (0..times).any(|_| {
                now += 0.15;
                watcher.step(img, now).unwrap();
                matches!(watcher.view().shown, Shown::Read(part) if part == "traces")
            })
        };
        show(&relics, 6);
        show(&blend(&relics, &traces, t), 1);
        if !show(&traces, 14) {
            late.push(t);
        }
    }
    assert!(late.is_empty(), "traces pas lues après un fondu surpris à {late:?}");
}
