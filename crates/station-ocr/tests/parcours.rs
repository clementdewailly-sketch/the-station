//! L'import automatique sur plusieurs personnages, avec l'horloge : un faux jeu
//! réunit de vraies captures (fiche, reliques, portraits) et répond aux clics
//! avec un petit retard et un fondu, comme le vrai.

#[path = "../examples/png_util.rs"]
mod png_util;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use station_core::catalogue::Catalogue;
use station_ocr::tour::{Action, End, Tour};
use station_ocr::{Event, Image, Ocr, Rect, Watcher};

/// Retard du jeu avant qu'un geste se voie, puis durée du fondu (secondes).
const LATENCY: f64 = 0.2;
const FADE: f64 = 0.25;
/// Louve d'argent, puis les personnages dont l'en-tête est remplacé.
const ROSTER: [u32; 5] = [1506, 1501, 1502, 1505, 1503];

#[derive(Clone, Copy, PartialEq)]
struct Screen {
    character: usize,
    tab: usize,
    relic: Option<usize>,
}

struct Game {
    sheet: Vec<Image>,
    relics: Vec<Image>,
    portraits: Image,
    names: Vec<Image>,
    big: usize,
    cache: BTreeMap<(usize, usize, usize), Image>,
}

fn paste(img: &mut Image, from: &Image, x0: usize, w: usize, at: (usize, usize)) {
    for y in 0..from.height {
        let (a, b) = ((y * from.width + x0) * 3, ((at.1 + y) * img.width + at.0) * 3);
        img.rgb[b..b + w * 3].copy_from_slice(&from.rgb[a..a + w * 3]);
    }
}

impl Game {
    fn image(&mut self, s: Screen) -> Image {
        let key = (s.character, s.tab, s.relic.map_or(0, |r| r + 1));
        if !self.cache.contains_key(&key) {
            let mut img = s.relic.map_or(&self.sheet[s.tab], |r| &self.relics[r]).clone();
            if s.character > 0 {
                let n = &self.names[s.character - 1];
                paste(&mut img, n, 0, n.width, (96, 60));
            }
            if s.relic.is_none() {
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

fn blend(a: &Image, b: &Image) -> Image {
    Image { rgb: a.rgb.iter().zip(&b.rgb).map(|(a, b)| ((*a as u16 + *b as u16) / 2) as u8).collect(), ..*a }
}

/// Joue l'import ; renvoie sa durée et ce qui a été lu par personnage.
fn play(big: usize) -> (f64, BTreeMap<u32, BTreeSet<String>>, Tour) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let data = root.join("../../src-tauri/catalogue");
    let cat = Arc::new(Catalogue::from_json(&std::fs::read(data.join("fr.json")).unwrap()).unwrap());
    let extra = serde_json::from_slice(&std::fs::read(data.join("noms-en.json")).unwrap()).unwrap();
    let mut watcher = Watcher::new(Ocr::load(&root.join("modeles"), 2).unwrap(), cat, &extra);
    let load = |n: &str| png_util::load(&root.join(format!("tests/captures/{n}.png")));
    let mut game = Game {
        sheet: ["details", "cone", "traces", "reliques", "eidolons"].map(load).into(),
        relics: ["tete", "mains", "torse", "pieds", "sphere", "corde"].map(load).into(),
        portraits: load("portraits"),
        names: ["nom1", "nom2", "nom3", "nom4"].map(load).into(),
        big,
        cache: BTreeMap::new(),
    };
    let mut before = Screen { character: 0, tab: 0, relic: None };
    let (mut screen, mut changed) = (before, -9.0);
    let mut tour = Tour::new(60, 0.0);
    let mut now = 0.0;
    let mut read: BTreeMap<u32, BTreeSet<String>> = BTreeMap::new();
    loop {
        assert!(now < 900.0, "le parcours ne se termine pas : {:?}", tour.place());
        let img = match now - changed {
            t if t < LATENCY => game.image(before),
            t if t < LATENCY + FADE => blend(&game.image(before), &game.image(screen)),
            _ => game.image(screen),
        };
        let clock = Instant::now();
        for event in watcher.step(&img, now).unwrap() {
            if let Event::Reading { character_id, reading } = event {
                read.entry(character_id).or_default().insert(reading.part());
            }
        }
        let action = tour.step(&watcher.view(), now);
        now += clock.elapsed().as_secs_f64().max(0.15);
        let mut next = screen;
        match action {
            Action::Done(end) => {
                assert_eq!(end, End::Finished);
                return (now, read, tour);
            }
            Action::Wait => continue,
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

#[test]
fn several_characters_are_read_without_groping() {
    let big = if std::env::var("GRAND").is_ok() { 2 } else { 1 };
    let (time, read, tour) = play(big);
    println!("{} personnages en {time:.0} s, soit {:.1} s chacun", tour.visited(), time / tour.visited() as f64);
    assert_eq!(tour.visited(), ROSTER.len());
    for id in ROSTER {
        assert_eq!(read[&id].len(), 10, "{id} : {:?}", read[&id]);
    }
    assert!(tour.visits().iter().all(|v| v.missed.is_empty()), "{:?}", tour.visits());
}
