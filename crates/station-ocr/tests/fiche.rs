//! Parcours complet : de l'image à la base. Les écrans sont des dessins
//! simulant l'interface du jeu en français, pas de vraies captures.

#[path = "../examples/png_util.rs"]
mod png_util;

use std::path::Path;
use std::sync::Arc;

use station_core::catalogue::Catalogue;
use station_core::db::Db;
use station_core::screen::{Anchor, EndgameMode, Reading, Recorder};
use station_ocr::tour::{is_original, Action, End, Point, Tour};
use station_ocr::{Event, Image, Ocr, Watcher};

#[test]
fn a_character_sheet_ends_up_in_the_database() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let data = root.join("../../src-tauri/catalogue");
    let cat = Arc::new(Catalogue::from_json(&std::fs::read(data.join("fr.json")).unwrap()).unwrap());
    let extra = serde_json::from_slice(&std::fs::read(data.join("noms-en.json")).unwrap()).unwrap();
    let mut watcher = Watcher::new(Ocr::load(&root.join("modeles"), 2).unwrap(), cat, &extra);

    let mut db = Db::open_in_memory().unwrap();
    let account = db.ensure_account("700123456").unwrap();
    let mut recorder = Recorder::default();
    let mut now = 0.0;
    // Cinq images de suite par écran, comme quand on le regarde deux secondes.
    for name in ["details", "cone", "relic", "traces", "equipe", "result"] {
        let img = png_util::load(&root.join(format!("tests/ecrans/{name}.png")));
        for _ in 0..5 {
            now += 0.9;
            for event in watcher.step(&img, now).unwrap() {
                match event {
                    Event::Reading { character_id, reading } => recorder.push(character_id, reading),
                    Event::Uid(uid) => recorder.set_uid(uid),
                    Event::Endgame { result, teams } => recorder.push_run(result, teams),
                    Event::Lineup(team) => recorder.push_lineup(team),
                    Event::GameTeam { slot, .. } => panic!("équipe du jeu inattendue : {slot}"),
                    Event::Achievements(ids) => panic!("succès inattendus : {ids:?}"),
                    Event::BagRelic(r) => panic!("relique du Sac inattendue : {r:?}"),
                    Event::UnknownName { name, .. } => panic!("nom non reconnu : {name}"),
                }
            }
            if watcher.uid_settled() {
                let target = recorder.target(&db.accounts().unwrap(), "");
                recorder.flush(&mut db, &target).unwrap();
            }
        }
    }

    let c = db.characters(&account.id).unwrap().pop().expect("personnage enregistré");
    assert_eq!((c.character_id, c.level, c.stamp.source.as_str()), (1310, 80, "ecran"));
    assert_eq!(c.stats.as_ref().unwrap()["Speed"], 134.0);
    assert_eq!(c.light_cone.as_ref().map(|l| (l.id, l.level, l.superimposition)), Some((23025, 80, 1)));
    assert_eq!((c.relics.len(), c.relics[0].piece_id, c.relics[0].level), (1, 61191, 15));
    assert_eq!(c.traces, [(1310001, 6), (1310002, 10), (1310003, 10), (1310004, 8)]);
    assert_eq!(db.lineups(&account.id).unwrap()[0].characters, [1310, 1225, 1303, 1301]);
    let runs = db.endgame_runs(&account.id).unwrap();
    assert_eq!((runs.len(), runs[0].result.mode, runs[0].result.score), (1, EndgameMode::PureFiction, Some(38452)));
}

/// Pose un portrait en haut de la fiche : ces captures n'en montrent plus.
fn with_portrait(root: &Path, mut img: Image) -> Image {
    let portraits = png_util::load(&root.join("tests/captures/portraits.png"));
    for y in 0..92 {
        let (from, to) = (y * portraits.width * 3, ((20 + y) * img.width + 460) * 3);
        img.rgb[to..to + 92 * 3].copy_from_slice(&portraits.rgb[from..from + 92 * 3]);
    }
    img
}

/// Onglet touché par un clic à cette hauteur, comme dans le jeu.
fn tab_at(y: f32) -> usize {
    [155.0f32, 248.0, 342.0, 434.0, 528.0].iter().position(|t| (t - y).abs() < 30.0).expect("clic entre deux onglets")
}

/// L'import automatique et la lecture ensemble, sur un faux jeu qui affiche
/// l'écran correspondant à chaque geste.
#[test]
fn the_automatic_tour_follows_what_is_read() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let data = root.join("../../src-tauri/catalogue");
    let cat = Arc::new(Catalogue::from_json(&std::fs::read(data.join("fr.json")).unwrap()).unwrap());
    let extra = serde_json::from_slice(&std::fs::read(data.join("noms-en.json")).unwrap()).unwrap();
    let mut watcher = Watcher::new(Ocr::load(&root.join("modeles"), 2).unwrap(), cat, &extra);
    let screen = |name: &str| png_util::load(&root.join(format!("tests/ecrans/{name}.png")));
    let sheet = |name: &str| with_portrait(root, screen(name));
    let (details, cone, relics, relic, traces) =
        (sheet("details"), sheet("cone"), sheet("reliques"), screen("relic"), sheet("traces"));

    // Dans le jeu, le titre de la fiche reste affiché au-dessus de la liste des
    // reliques, sans les onglets.
    let mut relic = relic;
    for y in 28..106 {
        let row = (y * relic.width + 96) * 3..(y * relic.width + 446) * 3;
        relic.rgb[row.clone()].copy_from_slice(&relics.rgb[row]);
    }

    let mut tour = Tour::new(60, 0.0);
    let mut shown = &details;
    let mut parts = Vec::new();
    let mut nexts = 0;
    for i in 0..1000 {
        let now = i as f64 * 0.5;
        for event in watcher.step(shown, now).unwrap() {
            if let Event::Reading { reading, .. } = event {
                parts.push(reading.part());
            }
        }
        match tour.step(&watcher.view(), now) {
            Action::Click(p) if p.x == 243.0 => {
                assert!(!std::ptr::eq(shown, &relic), "onglet cliqué au milieu de la liste des reliques");
                shown = match tab_at(p.y) {
                    0 => &details,
                    1 => &cone,
                    3 => &relics,
                    2 => &traces,
                    // Pas d'écran d'eidolons ici : l'onglet ne répond pas.
                    _ => shown,
                }
            }
            Action::Click(p) if p.y == 285.0 => shown = &relic,
            Action::NextRelic => nexts += 1,
            Action::Back => shown = &relics,
            Action::Done(end) => {
                assert_eq!(end, End::Finished);
                assert_eq!(parts, ["summary", "light_cone", "relic:head", "traces"]);
                // La relique affichée ne change jamais : un appui, un second essai, et
                // l'import passe à la suite en disant ce qui manque.
                assert_eq!((nexts, tour.visited()), (2, 1));
                assert_eq!(tour.visits()[0].missed.len(), 6, "cinq reliques et les eidolons");
                return;
            }
            _ => {}
        }
    }
    panic!("le parcours ne se termine pas");
}

/// Le décor du jeu bouge sans cesse derrière les textes : des lueurs et des
/// étoiles qui dérivent, ajoutées ici par-dessus l'écran dessiné.
fn animated(img: &Image, t: f64) -> Image {
    let mut out = img.clone();
    let wave = |v: f64| (v.sin() + 1.0) / 2.0;
    for (i, px) in out.rgb.chunks_exact_mut(3).enumerate() {
        let (x, y) = ((i % img.width) as f64, (i / img.width) as f64);
        let glow = 70.0 * wave((x + 0.6 * y) / 90.0 + t * 1.7) * wave((x - y) / 140.0 - t * 1.1);
        let star = if (x as i64 + (t * 40.0) as i64) % 97 < 3 && (y as i64) % 61 < 3 { 130.0 } else { 0.0 };
        for v in px {
            let light = (glow + star) * (1.0 - *v as f64 / 255.0);
            *v = (*v as f64 + light).min(255.0) as u8;
        }
    }
    out
}

#[test]
fn a_moving_background_does_not_prevent_reading() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let data = root.join("../../src-tauri/catalogue");
    let cat = Arc::new(Catalogue::from_json(&std::fs::read(data.join("fr.json")).unwrap()).unwrap());
    let extra = serde_json::from_slice(&std::fs::read(data.join("noms-en.json")).unwrap()).unwrap();
    let mut watcher = Watcher::new(Ocr::load(&root.join("modeles"), 2).unwrap(), cat, &extra);

    let mut now = 0.0;
    for (name, part) in
        [("details", "summary"), ("cone", "light_cone"), ("relic", "relic:head"), ("traces", "traces")]
    {
        let img = png_util::load(&root.join(format!("tests/ecrans/{name}.png")));
        let start = now;
        let mut read = Vec::new();
        while !read.iter().any(|p| p == part) {
            assert!(now - start < 5.0, "{name} : rien de lu en 5 s, seulement {read:?}");
            now += 0.5;
            for event in watcher.step(&animated(&img, now), now).unwrap() {
                if let Event::Reading { reading, .. } = event {
                    read.push(reading.part());
                }
            }
        }
        println!("{name} : lu en {:.1} s", now - start);
    }
}

/// De vraies captures du jeu (en anglais, réduites aux zones lues, sans UID) :
/// l'import automatique les parcourt et tout l'équipement est lu.
#[test]
fn real_screens_are_read_by_the_automatic_tour() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let data = root.join("../../src-tauri/catalogue");
    let cat = Arc::new(Catalogue::from_json(&std::fs::read(data.join("fr.json")).unwrap()).unwrap());
    let extra = serde_json::from_slice(&std::fs::read(data.join("noms-en.json")).unwrap()).unwrap();
    let mut watcher = Watcher::new(Ocr::load(&root.join("modeles"), 2).unwrap(), cat, &extra);
    let screen = |name: &str| png_util::load(&root.join(format!("tests/captures/{name}.png")));
    let sheet = ["details", "cone", "traces", "reliques", "eidolons"].map(|n| with_portrait(root, screen(n)));
    let relics = ["tete", "mains", "torse", "pieds", "sphere", "corde"].map(screen);

    let (mut tab, mut relic) = (0, None);
    let mut read = std::collections::BTreeMap::new();
    let mut tour = Tour::new(60, 0.0);
    for i in 0..2000 {
        let now = i as f64 * 0.4;
        let shown = relic.map_or(&sheet[tab], |r: usize| &relics[r]);
        for event in watcher.step(shown, now).unwrap() {
            if let Event::Reading { character_id, reading } = event {
                assert_eq!(character_id, 1506);
                read.insert(reading.part(), reading);
            }
        }
        match tour.step(&watcher.view(), now) {
            Action::Click(p) if p.x == 243.0 => {
                assert_eq!(relic, None, "onglet cliqué au milieu de la liste des reliques");
                tab = tab_at(p.y);
            }
            Action::Click(p) if p.y == 285.0 => relic = Some(0),
            Action::NextRelic => relic = Some((relic.unwrap() + 1) % 6),
            Action::Back => relic = None,
            Action::Done(end) => {
                assert_eq!((end, tour.visited()), (End::Finished, 1));
                assert!(tour.visits()[0].missed.is_empty(), "{:?}", tour.visits());
                break;
            }
            _ => {}
        }
    }

    let relic = |slot: &str| match &read[&format!("relic:{slot}")] {
        Reading::Relic { relic } => {
            (relic.piece_id, relic.level, relic.main.property.clone(), relic.subs.iter().map(|s| s.rolls).collect::<Vec<_>>())
        }
        other => panic!("{other:?}"),
    };
    let expect = |id, main: &str, rolls: [u32; 4]| (id, 15, main.to_string(), rolls.to_vec());
    // Le nombre de jets suit les pastilles vertes de l'écran.
    assert_eq!(relic("head"), expect(61291, "HPDelta", [2, 4, 1, 1]));
    assert_eq!(relic("hands"), expect(61292, "AttackDelta", [2, 2, 3, 2]));
    assert_eq!(relic("body"), expect(61293, "CriticalChanceBase", [1, 2, 2, 3]));
    assert_eq!(relic("feet"), expect(61294, "SpeedDelta", [1, 1, 4, 2]));
    assert_eq!(relic("sphere"), expect(63255, "AttackAddedRatio", [1, 3, 2, 2]));
    assert_eq!(relic("rope"), expect(63256, "DefenceAddedRatio", [3, 1, 2, 2]));
    let Reading::Summary { level: 80, stats, .. } = &read["summary"] else { panic!("{:?}", read["summary"]) };
    assert_eq!((stats["MaxHP"], stats["Speed"], stats["CriticalDamage"]), (3589.0, 200.0, 0.912));
    assert!(matches!(&read["light_cone"], Reading::LightCone { light_cone: Some(l) } if (l.id, l.superimposition) == (23057, 1)));
    assert_eq!(read["eidolon"], Reading::Eidolon { eidolon: 2 });
    assert!(read.contains_key("traces"));
}

/// Vraies captures d'Achéron, E1 avec son Ex-eidolon : la page qui s'ouvre
/// d'abord, puis celle des six eidolons.
#[test]
fn an_ex_eidolon_and_the_original_page_are_read() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let data = root.join("../../src-tauri/catalogue");
    let cat = Arc::new(Catalogue::from_json(&std::fs::read(data.join("fr.json")).unwrap()).unwrap());
    let extra = serde_json::from_slice(&std::fs::read(data.join("noms-en.json")).unwrap()).unwrap();
    let mut watcher = Watcher::new(Ocr::load(&root.join("modeles"), 2).unwrap(), cat, &extra);
    let mut db = Db::open_in_memory().unwrap();
    let account = db.ensure_account("700123456").unwrap();
    db.apply_reading(&account.id, 1308, &Reading::Summary { level: 80, promotion: 6, stats: Default::default() }).unwrap();
    let mut now = 0.0;
    for (name, expected, button) in [
        ("eidolon-ex", Reading::ExEidolon { unlocked: true }, true),
        ("eidolon-origine", Reading::Eidolon { eidolon: 1 }, false),
    ] {
        let img = png_util::load(&root.join(format!("tests/captures/{name}.png")));
        let mut events = Vec::new();
        for _ in 0..8 {
            now += 0.5;
            events.extend(watcher.step(&img, now).unwrap());
        }
        assert_eq!(events, [Event::Reading { character_id: 1308, reading: expected }], "{name}\n{}", watcher.diagnostic());
        for e in &events {
            let Event::Reading { reading, .. } = e else { continue };
            db.apply_reading(&account.id, 1308, reading).unwrap();
        }
        let seen = watcher.view().original;
        assert_eq!(seen.is_some(), button, "{name}");
        if let Some((x, y)) = seen {
            assert!(is_original(Point { x, y, anchor: Anchor::Right }), "{x}, {y}");
        }
    }
    let acheron = &db.characters(&account.id).unwrap()[0];
    assert_eq!((acheron.eidolon, acheron.upgrades.ex_eidolon), (1, Some(true)));
}

/// Autres formats d'écran, simulés à partir des vraies captures en 16:9 : on ne
/// sait pas encore comment le jeu y range ses éléments, d'où plusieurs cas.
/// `place` donne le décalage d'un point de l'image d'origine.
fn recomposed(img: &Image, width: usize, height: usize, place: impl Fn(usize, usize) -> (usize, usize)) -> Image {
    let mut out = Image { width, height, rgb: [12u8, 14, 26].repeat(width * height) };
    for y in 0..img.height {
        for x in 0..img.width {
            let (dx, dy) = place(x, y);
            let (from, to) = ((y * img.width + x) * 3, ((y + dy) * width + x + dx) * 3);
            out.rgb[to..to + 3].copy_from_slice(&img.rgb[from..from + 3]);
        }
    }
    out
}

#[test]
fn other_screen_shapes_are_read() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let data = root.join("../../src-tauri/catalogue");
    let cat = Arc::new(Catalogue::from_json(&std::fs::read(data.join("fr.json")).unwrap()).unwrap());
    let extra = serde_json::from_slice(&std::fs::read(data.join("noms-en.json")).unwrap()).unwrap();
    type Place = fn(usize, usize) -> (usize, usize);
    let shapes: [(&str, usize, usize, Place); 4] = [
        // 16:10 : bandes en haut et en bas, ou éléments accrochés aux bords.
        ("16:10, bandes", 1920, 1200, |_, _| (0, 60)),
        ("16:10, bords", 1920, 1200, |x, y| (0, if y < 108 && x < 1440 { 0 } else if y > 900 { 120 } else { 60 })),
        // 21:9 : bandes sur les côtés, ou éléments accrochés aux bords.
        ("21:9, bandes", 2560, 1080, |_, _| (320, 0)),
        ("21:9, bords", 2560, 1080, |x, _| (if x < 450 { 0 } else if x < 1460 { 320 } else { 640 }, 0)),
    ];
    for (name, width, height, place) in shapes {
        let mut watcher = Watcher::new(Ocr::load(&root.join("modeles"), 2).unwrap(), cat.clone(), &extra);
        let mut read = Vec::new();
        let mut now = 0.0;
        for screen in ["details", "cone", "traces", "reliques", "tete"] {
            let img = png_util::load(&root.join(format!("tests/captures/{screen}.png")));
            let img = recomposed(&img, width, height, place);
            for _ in 0..8 {
                now += 0.7;
                for event in watcher.step(&img, now).unwrap() {
                    if let Event::Reading { reading, .. } = event {
                        read.push(reading.part());
                    }
                }
            }
        }
        assert_eq!(read, ["summary", "light_cone", "traces", "relic:head"], "{name}");
    }
}

/// Le Sac et la liste des succès, dessinés d'après l'interface anglaise.
#[test]
fn the_bag_and_the_achievements_are_read() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let data = root.join("../../src-tauri/catalogue");
    let cat = Arc::new(Catalogue::from_json(&std::fs::read(data.join("fr.json")).unwrap()).unwrap());
    let extra = serde_json::from_slice(&std::fs::read(data.join("noms-en.json")).unwrap()).unwrap();
    let mut watcher = Watcher::new(Ocr::load(&root.join("modeles"), 2).unwrap(), cat, &extra);
    let mut now = 0.0;
    let mut seen = |name: &str| {
        let img = png_util::load(&root.join(format!("tests/ecrans/{name}.png")));
        let mut events = Vec::new();
        for _ in 0..6 {
            now += 0.5;
            events.extend(watcher.step(&img, now).unwrap());
        }
        events
    };
    // Portée par quelqu'un : la fiche de ce personnage dira qui.
    assert_eq!(seen("sac-porte"), []);
    let events = seen("sac");
    let [Event::BagRelic(r)] = events.as_slice() else { panic!("{events:?}") };
    assert_eq!((r.piece_id, r.level, r.subs.len()), (61292, 15, 4));
    let mut recorder = Recorder::default();
    recorder.push_bag(r.clone());
    recorder.push_bag(r.clone());
    // « 3/4 » n'est pas accompli ; « Claim » l'est, sa récompense attend.
    assert_eq!(seen("succes"), [Event::Achievements(vec![4010101, 4010103])]);

    recorder.push_achievements(vec![4010101, 4010103]);
    let mut db = Db::open_in_memory().unwrap();
    let account = db.ensure_account("700123456").unwrap();
    let target = recorder.target(&db.accounts().unwrap(), "");
    assert!(recorder.flush(&mut db, &target).unwrap());
    assert_eq!((db.bag(&account.id).unwrap().len(), db.achievements(&account.id).unwrap().len()), (1, 2));
}
