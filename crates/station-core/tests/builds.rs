//! Enregistrement des lectures à l'écran, historique des builds, fin de jeu.

use station_core::catalogue::{Catalogue, Slot};
use station_core::db::{Account, CharacterInput, Db, EndgameRun, ReadingEffect, SCHEMA_VERSION};
use station_core::enka::{self, LightConeState, Relic, Stat, SubStat};
use station_core::screen::{EndgameMode, EndgameResult, Reading, Recorder, Stats, Target};

const FIREFLY: u32 = 1310;

fn setup() -> (Db, Account) {
    let mut db = Db::open_in_memory().unwrap();
    let account = db.ensure_account("700123456").unwrap();
    (db, account)
}

fn summary(level: u32, speed: f64) -> Reading {
    let stats: Stats =
        [("MaxHP", 3025.0), ("Attack", 2968.0), ("Defence", 1101.0), ("Speed", speed)].map(|(k, v)| (k.to_string(), v)).into();
    Reading::Summary { level, promotion: 6, stats }
}

fn relic(slot: Slot, piece_id: u32, crit: f64) -> Reading {
    Reading::Relic {
        relic: Relic {
            piece_id,
            set_id: 119,
            slot,
            rarity: 5,
            level: 15,
            main: Stat { property: "HPDelta".into(), value: 705.6 },
            subs: vec![SubStat { property: "CriticalDamageBase".into(), value: crit, rolls: 2, steps: 4 }],
        },
    }
}

#[test]
fn a_character_is_created_from_its_summary_only() {
    let (mut db, a) = setup();
    let lc = Reading::LightCone {
        light_cone: Some(LightConeState { id: 23025, level: 80, promotion: 6, superimposition: 1 }),
    };
    assert_eq!(db.apply_reading(&a.id, FIREFLY, &lc).unwrap(), ReadingEffect::NeedsSummary);
    assert!(db.characters(&a.id).unwrap().is_empty());
    assert_eq!(db.apply_reading(&a.id, FIREFLY, &summary(80, 134.0)).unwrap(), ReadingEffect::Added);
    assert_eq!(db.apply_reading(&a.id, FIREFLY, &summary(80, 134.0)).unwrap(), ReadingEffect::Unchanged);
    assert_eq!(db.apply_reading(&a.id, FIREFLY, &lc).unwrap(), ReadingEffect::Updated);
    db.apply_reading(&a.id, FIREFLY, &Reading::Eidolon { eidolon: 2 }).unwrap();
    db.apply_reading(&a.id, FIREFLY, &Reading::Traces { traces: vec![(1310001, 6), (1310002, 10)] }).unwrap();
    db.apply_reading(&a.id, FIREFLY, &relic(Slot::Head, 61191, 0.1296)).unwrap();

    let c = db.characters(&a.id).unwrap().pop().unwrap();
    assert_eq!((c.level, c.eidolon, c.source.as_str()), (80, 2, "ecran"));
    assert_eq!(c.light_cone.as_ref().unwrap().id, 23025);
    assert_eq!(c.traces, [(1310001, 6), (1310002, 10)]);
    assert_eq!(c.relics.len(), 1);
    // Découvrir l'équipement n'invalide pas les stats, et tient en une étape.
    assert_eq!(c.stats.as_ref().unwrap()["Speed"], 134.0);
    let history = db.builds(&a.id, FIREFLY).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].data.relics.len(), 1);
}

#[test]
fn a_change_opens_one_history_step_per_session() {
    let (mut db, a) = setup();
    db.apply_reading(&a.id, FIREFLY, &summary(80, 134.0)).unwrap();
    db.apply_reading(&a.id, FIREFLY, &relic(Slot::Head, 61191, 0.1296)).unwrap();
    db.apply_reading(&a.id, FIREFLY, &relic(Slot::Hands, 61192, 0.0583)).unwrap();
    // Deux reliques remplacées à la suite : une seule nouvelle étape.
    db.apply_reading(&a.id, FIREFLY, &relic(Slot::Head, 61191, 0.2203)).unwrap();
    assert_eq!(db.characters(&a.id).unwrap()[0].stats, None, "stats d'avant le changement");
    db.apply_reading(&a.id, FIREFLY, &relic(Slot::Hands, 61192, 0.1101)).unwrap();
    db.apply_reading(&a.id, FIREFLY, &summary(80, 140.0)).unwrap();
    let history = db.builds(&a.id, FIREFLY).unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].data.stats.as_ref().unwrap()["Speed"], 140.0);
    assert_eq!(history[1].data.relics[0].subs[0].value, 0.1296);
    db.delete_build(&a.id, &history[1].id).unwrap();
    assert_eq!(db.builds(&a.id, FIREFLY).unwrap().len(), 1);
}

#[test]
fn manual_edits_keep_the_previous_state() {
    let (mut db, a) = setup();
    let input = |level| CharacterInput { character_id: FIREFLY, level, eidolon: 0, light_cone: None };
    db.save_character(&a.id, &input(70)).unwrap();
    db.save_character(&a.id, &input(80)).unwrap();
    let levels: Vec<u32> = db.builds(&a.id, FIREFLY).unwrap().iter().map(|b| b.data.level).collect();
    assert_eq!(levels, [80, 70]);
    db.delete_character(&a.id, FIREFLY).unwrap();
    assert!(db.builds(&a.id, FIREFLY).unwrap().is_empty());
}

#[test]
fn a_relic_moves_with_its_exact_values() {
    let (mut db, a) = setup();
    for id in [FIREFLY, 1306] {
        db.apply_reading(&a.id, id, &summary(80, 134.0)).unwrap();
    }
    db.apply_reading(&a.id, FIREFLY, &relic(Slot::Head, 61191, 0.12960)).unwrap();
    // Même relique, valeur tronquée à l'écran : c'est la même.
    let seen = relic(Slot::Head, 61191, 0.1292);
    assert_eq!(db.apply_reading(&a.id, FIREFLY, &seen).unwrap(), ReadingEffect::Unchanged);
    assert_eq!(db.apply_reading(&a.id, 1306, &seen).unwrap(), ReadingEffect::Updated);
    let list = db.characters(&a.id).unwrap();
    let of = |id| list.iter().find(|c| c.character_id == id).unwrap();
    assert!(of(FIREFLY).relics.is_empty());
    assert_eq!(of(1306).relics[0].subs[0].value, 0.1296);
}

#[test]
fn endgame_runs_are_not_doubled_and_can_be_corrected() {
    let (mut db, a) = setup();
    let r = EndgameResult {
        mode: EndgameMode::PureFiction,
        success: true,
        stage: Some(4),
        cycles: None,
        score: Some(38452),
        nodes: vec![20000, 18452],
    };
    let id = db.add_endgame_run(&a.id, &r, vec![vec![1310, 1006, 1303, 1225]]).unwrap().unwrap();
    assert_eq!(db.add_endgame_run(&a.id, &r, vec![]).unwrap(), None);
    let run = db.endgame_runs(&a.id).unwrap().pop().unwrap();
    assert!(!run.checked);
    assert_eq!(run.teams, [[1310, 1006, 1303, 1225]]);
    db.save_endgame_run(&a.id, &EndgameRun { stars: Some(3), ..run }).unwrap();
    let run = db.endgame_runs(&a.id).unwrap().pop().unwrap();
    assert_eq!((run.id.as_str(), run.stars, run.checked, run.source.as_str()), (id.as_str(), Some(3), true, "ecran"));
    db.delete_endgame_run(&a.id, &id).unwrap();
    assert!(db.endgame_runs(&a.id).unwrap().is_empty());
}

/// Une base de la version 1 est mise à niveau sans perte, après sauvegarde.
#[test]
fn version_1_database_is_upgraded() {
    let dir = std::env::temp_dir().join(format!("station-v1-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("joueur.sqlite");
    std::fs::write(&path, include_bytes!("donnees/joueur-v1.sqlite")).unwrap();
    let mut db = Db::open(&path).unwrap();
    assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
    let a = db.account_by_uid("700123456").unwrap().unwrap();
    let c = db.characters(&a.id).unwrap().pop().unwrap();
    assert_eq!((c.character_id, c.level, c.stats), (FIREFLY, 70, None));
    // Le premier changement garde l'état d'avant dans l'historique.
    db.apply_reading(&a.id, FIREFLY, &summary(80, 134.0)).unwrap();
    let levels: Vec<u32> = db.builds(&a.id, FIREFLY).unwrap().iter().map(|b| b.data.level).collect();
    assert_eq!(levels, [80, 70]);
    drop(db);
    let backups = std::fs::read_dir(&dir).unwrap().filter(|f| {
        f.as_ref().unwrap().file_name().to_string_lossy().contains("avant-v")
    });
    assert_eq!(backups.count(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Une relique lue à l'écran a la même forme que celle de la vitrine.
#[test]
fn screen_values_match_showcase_rules() {
    let cat = Catalogue::from_json(include_bytes!("../../../src-tauri/catalogue/fr.json")).unwrap();
    let a = cat.pack.sub_affixes.iter().find(|g| g.id == 5).unwrap();
    let crit = a.affixes.iter().find(|a| a.property == "CriticalDamageBase").unwrap();
    assert!((enka::sub_value(crit.base, crit.step, 2, 4) - 0.1296).abs() < 1e-9);
}

#[test]
fn readings_go_to_the_account_shown_on_screen() {
    let (mut db, a) = setup();
    let b = db.ensure_account("700999999").unwrap();
    let mut rec = Recorder::default();

    // Relique vue avant le niveau : gardée en attente, puis écrite avec lui.
    rec.push(FIREFLY, relic(Slot::Head, 61191, 0.1296));
    let target = rec.target(&db.accounts().unwrap(), &a.id);
    assert_eq!(target, Target::Account(a.id.clone()));
    assert!(!rec.flush(&mut db, &target).unwrap());
    assert!(rec.waits_for_summary(FIREFLY));

    rec.set_uid("700999999".into());
    rec.push(FIREFLY, summary(80, 134.0));
    let target = rec.target(&db.accounts().unwrap(), &a.id);
    assert!(rec.flush(&mut db, &target).unwrap());
    assert!(!rec.waits_for_summary(FIREFLY));
    assert!(db.characters(&a.id).unwrap().is_empty());
    assert_eq!(db.characters(&b.id).unwrap()[0].relics.len(), 1);

    // UID absent de l'app : rien n'est écrit tant que le compte n'est pas ajouté.
    rec.set_uid("800000000".into());
    rec.push(FIREFLY, summary(70, 120.0));
    let target = rec.target(&db.accounts().unwrap(), &a.id);
    assert_eq!(target, Target::UnknownUid("800000000".into()));
    assert!(!rec.flush(&mut db, &target).unwrap());
    let c = db.ensure_account("800000000").unwrap();
    let target = rec.target(&db.accounts().unwrap(), &a.id);
    assert!(rec.flush(&mut db, &target).unwrap());
    assert_eq!(db.characters(&c.id).unwrap()[0].level, 70);
    assert_eq!(db.characters(&b.id).unwrap()[0].level, 80);
}

#[test]
fn lineups_are_kept_once_and_shared_names_follow_the_account() {
    let (mut db, a) = setup();
    let seen = vec![vec![FIREFLY], vec![1001, 1224], vec![1006], vec![1303]];
    assert_eq!(db.resolve_lineup(&a.id, &seen).unwrap(), [FIREFLY, 1001, 1006, 1303]);
    db.apply_reading(&a.id, 1224, &summary(80, 120.0)).unwrap();
    let team = db.resolve_lineup(&a.id, &seen).unwrap();
    assert_eq!(team, [FIREFLY, 1224, 1006, 1303]);

    assert!(db.record_lineup(&a.id, &team).unwrap());
    // Même équipe dans un autre ordre : pas de doublon.
    assert!(!db.record_lineup(&a.id, &[1303, 1224, 1006, FIREFLY]).unwrap());
    let all = db.lineups(&a.id).unwrap();
    assert_eq!((all.len(), all[0].characters.as_slice()), (1, [1303, 1224, 1006, FIREFLY].as_slice()));
    db.delete_lineup(&a.id, &all[0].id).unwrap();
    assert!(db.lineups(&a.id).unwrap().is_empty());
}
