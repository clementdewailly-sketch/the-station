//! Parcours complet : de l'image à la base. Les écrans sont des dessins
//! simulant l'interface du jeu en français, pas de vraies captures.

#[path = "../examples/png_util.rs"]
mod png_util;

use std::path::Path;
use std::sync::Arc;

use station_core::catalogue::Catalogue;
use station_core::db::Db;
use station_core::screen::{EndgameMode, Recorder};
use station_ocr::{Event, Ocr, Watcher};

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
    assert_eq!((c.character_id, c.level, c.source.as_str()), (1310, 80, "ecran"));
    assert_eq!(c.stats.as_ref().unwrap()["Speed"], 134.0);
    assert_eq!(c.light_cone.as_ref().map(|l| (l.id, l.level, l.superimposition)), Some((23025, 80, 1)));
    assert_eq!((c.relics.len(), c.relics[0].piece_id, c.relics[0].level), (1, 61191, 15));
    assert_eq!(c.traces, [(1310001, 6), (1310002, 10), (1310003, 10), (1310004, 8)]);
    assert_eq!(db.lineups(&account.id).unwrap()[0].characters, [1310, 1225, 1303, 1301]);
    let runs = db.endgame_runs(&account.id).unwrap();
    assert_eq!((runs.len(), runs[0].result.mode, runs[0].result.score), (1, EndgameMode::PureFiction, Some(38452)));
}
