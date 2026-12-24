//! Équipes enregistrées : composées dans l'app et relevées dans le jeu.

use station_core::db::{Db, Team, SCHEMA_VERSION};
use station_core::provenance::{Source, Stamp};
use station_core::screen::{Recorder, Target};

fn team(name: &str, characters: &[u32]) -> Team {
    Team {
        id: String::new(),
        name: name.into(),
        game_slot: None,
        game_name: String::new(),
        characters: characters.to_vec(),
        note: String::new(),
        favorite: false,
        created_at: 0,
        stamp: Stamp::new(Source::Manuel, 0),
    }
}

#[test]
fn a_team_is_saved_changed_and_deleted() {
    let mut db = Db::open_in_memory().unwrap();
    let a = db.ensure_account("700000001").unwrap().id;
    let id = db.save_team(&a, &team("  Rupture ", &[1310, 1225])).unwrap();
    let saved = db.teams(&a).unwrap().remove(0);
    assert_eq!((saved.name.as_str(), saved.characters.as_slice()), ("Rupture", [1310, 1225].as_slice()));
    db.save_team(&a, &Team { characters: vec![1310, 1225, 1303, 1301], favorite: true, ..saved }).unwrap();
    let all = db.teams(&a).unwrap();
    assert_eq!((all.len(), all[0].id == id, all[0].characters.len(), all[0].favorite), (1, true, 4, true));

    for bad in [vec![], vec![1, 2, 3, 4, 5], vec![1310, 1310], vec![1001, 1224], vec![8001, 8006]] {
        assert!(db.save_team(&a, &team("", &bad)).is_err(), "{bad:?}");
    }
    // L'équipe d'un compte ne se modifie pas depuis un autre.
    let b = db.ensure_account("700000002").unwrap().id;
    assert!(db.save_team(&b, &all[0]).is_err());
    db.delete_team(&b, &id).unwrap();
    assert_eq!(db.teams(&a).unwrap().len(), 1);
    db.delete_team(&a, &id).unwrap();
    assert!(db.teams(&a).unwrap().is_empty());
}

#[test]
fn a_game_slot_follows_the_game_and_keeps_what_the_player_wrote() {
    let mut db = Db::open_in_memory().unwrap();
    let a = db.ensure_account("700000001").unwrap().id;
    let target = Target::Account(a.clone());
    let mut rec = Recorder::default();
    rec.push_game_team(2, Some("Team 2".into()), vec![vec![1310], vec![1001, 1224], vec![1303]]);
    assert!(rec.flush(&mut db, &target).unwrap());
    let t = db.teams(&a).unwrap().remove(0);
    assert_eq!((t.game_slot, t.game_name.as_str(), t.characters.as_slice()), (Some(2), "Team 2", [1310, 1001, 1303].as_slice()));
    assert_eq!(t.stamp.source, Source::Ecran);

    // Nom et favori se changent dans l'app, pas les membres.
    db.save_team(&a, &Team { name: "Luciole".into(), favorite: true, characters: vec![1005], ..t }).unwrap();
    assert_eq!(db.teams(&a).unwrap()[0].characters, [1310, 1001, 1303]);

    rec.push_game_team(2, None, vec![vec![1310], vec![1225], vec![1303], vec![1301]]);
    assert!(rec.flush(&mut db, &target).unwrap());
    let all = db.teams(&a).unwrap();
    assert_eq!((all.len(), all[0].name.as_str(), all[0].game_name.as_str(), all[0].favorite), (1, "Luciole", "Team 2", true));
    assert_eq!(all[0].characters, [1310, 1225, 1303, 1301]);

    // Une lecture impossible est oubliée, sans bloquer les autres.
    rec.push_game_team(2, None, vec![vec![1310], vec![1310]]);
    assert!(!rec.flush(&mut db, &target).unwrap());

    // Même lecture : rien de nouveau. Emplacement vide : l'équipe s'en va.
    rec.push_game_team(2, None, vec![vec![1310], vec![1225], vec![1303], vec![1301]]);
    assert!(!rec.flush(&mut db, &target).unwrap());
    rec.push_game_team(2, None, vec![]);
    assert!(rec.flush(&mut db, &target).unwrap());
    assert!(db.teams(&a).unwrap().is_empty());
}

/// Sauvegarde faite avec la 0.7.2, avant les équipes : elle se recharge sans perte.
#[test]
fn a_version_3_backup_is_restored() {
    let dir = std::env::temp_dir().join(format!("station-v3-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let backup = dir.join("sauvegarde.sqlite");
    std::fs::write(&backup, include_bytes!("donnees/joueur-v3.sqlite")).unwrap();
    let mut db = Db::open(&dir.join("joueur.sqlite")).unwrap();
    db.restore_from(&backup).unwrap();
    assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
    let a = db.account_by_uid("700123456").unwrap().unwrap().id;
    assert_eq!(db.characters(&a).unwrap()[0].level, 70);
    assert_eq!(db.lineups(&a).unwrap()[0].characters, [1310, 1225, 1303, 1301]);
    assert!(db.teams(&a).unwrap().is_empty());
    db.save_team(&a, &team("Rupture", &[1310, 1225])).unwrap();
    assert_eq!(db.teams(&a).unwrap().len(), 1);
    drop(db);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn teams_travel_to_the_phone() {
    let mut pc = Db::open_in_memory().unwrap();
    let a = pc.ensure_account("700000001").unwrap().id;
    pc.save_team(&a, &team("Rupture", &[1310, 1225])).unwrap();
    pc.save_game_team(&a, 3, Some("Team 3"), &[1303]).unwrap();
    let phone = Db::open_in_memory().unwrap().from_transfer(&pc.to_transfer().unwrap()).unwrap();
    assert_eq!(phone.teams(&a).unwrap(), pc.teams(&a).unwrap());
}
