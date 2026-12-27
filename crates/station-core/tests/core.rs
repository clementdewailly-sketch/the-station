//! Tests du cœur avec le paquet de catalogue embarqué.

use station_core::catalogue::{Catalogue, Slot};
use station_core::db::{CharacterInput, Db, OwnedLightCone};
use station_core::enka;
use station_core::gacha::{self, Pool};

fn catalogue() -> Catalogue {
    let bytes = include_bytes!("../../../src-tauri/catalogue/fr.json");
    Catalogue::from_json(bytes).expect("paquet embarqué valide")
}

/// Réponse Enka minimale, au format de l'API (champs à 0 omis comme dans le jeu).
fn enka_sample(cat: &Catalogue) -> String {
    // Pièce de tête 5 étoiles quelconque du catalogue.
    let head = cat
        .pack
        .relics
        .iter()
        .find(|r| r.rarity == 5 && r.slot == Slot::Head)
        .unwrap();
    format!(
        r#"{{
        "detailInfo": {{
            "nickname": "Voyageur", "level": 70, "worldLevel": 6, "signature": "salut",
            "recordInfo": {{ "achievementCount": 812, "avatarCount": 64 }},
            "avatarDetailList": [
                {{ "avatarId": 1001, "level": 80, "promotion": 6, "rank": 6, "enhancedId": 1, "exRankList": [100101],
                   "skillTreeList": [{{ "pointId": 1001001, "level": 6 }}],
                   "equipment": {{ "tid": 20000, "level": 80, "promotion": 6, "rank": 5 }},
                   "relicList": [
                       {{ "tid": {head}, "type": 1, "level": 15, "mainAffixId": 1,
                          "subAffixList": [ {{ "affixId": 9, "cnt": 3, "step": 4 }}, {{ "affixId": 2 }} ] }}
                   ] }},
                {{ "avatarId": 999999, "level": 1 }}
            ]
        }},
        "ttl": 57
    }}"#,
        head = head.id
    )
}

#[test]
fn catalogue_indexes() {
    let cat = catalogue();
    assert_eq!(cat.character(1001).unwrap().rarity, 4);
    assert!(cat.light_cone(20000).is_some());
    assert!(cat.relic_set(101).is_some());
    assert!(cat.pack.relic_sets.iter().any(|s| s.planar));
    assert!(!cat.pack.achievement_series.is_empty());
    // Le même JSON redonne le même paquet.
    let again = serde_json::to_vec(&cat.pack).unwrap();
    assert!(Catalogue::from_json(&again).is_ok());
}

#[test]
fn incomplete_pack_is_refused() {
    let mut pack = catalogue().pack;
    pack.characters.truncate(3);
    assert!(station_core::catalogue::validate(&pack).is_err());
}

#[test]
fn uid_rules() {
    assert!(enka::validate_uid("700000001").is_ok());
    assert!(enka::validate_uid("1234").is_err());
    assert!(enka::validate_uid("70000000a").is_err());
    assert_eq!(enka::server_of("700000001"), "Europe");
}

#[test]
fn showcase_is_interpreted() {
    let cat = catalogue();
    let sc = enka::interpret(&cat, "700000001", enka_sample(&cat).as_bytes()).unwrap();
    assert_eq!(sc.nickname, "Voyageur");
    assert_eq!(sc.ttl, 57);
    assert_eq!(sc.achievement_count, 812);
    assert_eq!(sc.characters.len(), 1, "le personnage inconnu est ignoré");
    assert_eq!(sc.skipped, 1);
    let march = &sc.characters[0];
    assert_eq!(march.eidolon, 6);
    assert_eq!((march.upgrades.ex_eidolon, march.upgrades.novaflare), (Some(true), Some(true)));
    assert_eq!(march.light_cone.as_ref().unwrap().superimposition, 5);
    let relic = &march.relics[0];
    assert_eq!(relic.slot, Slot::Head);
    // Tête 5 étoiles +15 : 705,6 PV, valeur connue du jeu.
    assert_eq!(relic.main.property, "HPDelta");
    assert!((relic.main.value - 705.6).abs() < 0.1, "{}", relic.main.value);
    // Sous-stat absente de jets : comptée comme 1 jet.
    assert_eq!(relic.subs[1].rolls, 1);
    assert_eq!(relic.subs[0].rolls, 3);
}

#[test]
fn database_roundtrip() {
    let cat = catalogue();
    let mut db = Db::open_in_memory().unwrap();
    assert_eq!(db.schema_version().unwrap(), station_core::db::SCHEMA_VERSION);

    let acc = db.ensure_account("700000001").unwrap();
    assert_eq!(acc.server, "Europe");
    assert_eq!(db.ensure_account("700000001").unwrap().id, acc.id, "pas de doublon");

    let sc = enka::interpret(&cat, "700000001", enka_sample(&cat).as_bytes()).unwrap();
    let r = db.apply_showcase(&acc.id, &sc).unwrap();
    assert_eq!((r.added, r.updated, r.relics), (1, 0, 1));
    let r = db.apply_showcase(&acc.id, &sc).unwrap();
    assert_eq!((r.added, r.updated, r.relics), (0, 1, 1), "réimport sans doublon");

    let acc = db.account(&acc.id).unwrap();
    assert_eq!(acc.nickname, "Voyageur");
    assert!(acc.showcase_next_at.unwrap() >= acc.showcase_at.unwrap() + 57);

    db.save_character(
        &acc.id,
        &CharacterInput {
            character_id: 1002,
            level: 65,
            eidolon: 2,
            upgrades: Default::default(),
            light_cone: Some(OwnedLightCone { id: 20000, level: 50, promotion: 0, superimposition: 3 }),
        },
    )
    .unwrap();
    let chars = db.characters(&acc.id).unwrap();
    assert_eq!(chars.len(), 2);
    let dan = chars.iter().find(|c| c.character_id == 1002).unwrap();
    assert_eq!(dan.promotion, 5);
    assert_eq!(dan.light_cone.as_ref().unwrap().promotion, 3);
    let march = chars.iter().find(|c| c.character_id == 1001).unwrap();
    assert_eq!(march.relics.len(), 1);

    assert!(db
        .save_character(&acc.id, &CharacterInput { character_id: 1002, level: 81, eidolon: 0, upgrades: Default::default(), light_cone: None })
        .is_err());

    db.set_achievements(&acc.id, &[4010101, 4010102], true).unwrap();
    db.set_achievements(&acc.id, &[4010102], false).unwrap();
    let done = db.achievements(&acc.id).unwrap();
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].0, 4010101);

    db.set_setting("theme", "{\"base\":\"nuit\"}").unwrap();
    assert_eq!(db.setting("theme").unwrap().as_deref(), Some("{\"base\":\"nuit\"}"));

    db.delete_character(&acc.id, 1002).unwrap();
    assert_eq!(db.characters(&acc.id).unwrap().len(), 1);
    db.delete_account(&acc.id).unwrap();
    assert!(db.accounts().unwrap().is_empty());
}

#[test]
fn database_file_backup_and_reopen() {
    let dir = std::env::temp_dir().join(format!("station-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("joueur.sqlite");
    {
        let mut db = Db::open(&path).unwrap();
        db.ensure_account("800000001").unwrap();
        db.backup_to(&dir.join("copie.sqlite")).unwrap();
    }
    let db = Db::open(&path).unwrap();
    assert_eq!(db.accounts().unwrap().len(), 1);
    let copy = Db::open(&dir.join("copie.sqlite")).unwrap();
    assert_eq!(copy.accounts().unwrap()[0].uid, "800000001");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_backup_replaces_the_present_account_and_keeps_a_copy() {
    let dir = std::env::temp_dir().join(format!("station-recharge-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("joueur.sqlite");
    let uids = |db: &Db| db.accounts().unwrap().into_iter().map(|a| a.uid).collect::<Vec<_>>();
    let mut db = Db::open(&path).unwrap();
    db.ensure_account("800000001").unwrap();
    db.backup_to(&dir.join("copie.sqlite")).unwrap();
    db.ensure_account("800000002").unwrap();

    // Un mauvais fichier, ou la base elle-même, ne change rien.
    std::fs::write(dir.join("faux.sqlite"), b"bonjour").unwrap();
    for wrong in ["faux.sqlite", "absent.sqlite", "joueur.sqlite"] {
        assert!(db.restore_from(&dir.join(wrong)).is_err(), "{wrong}");
    }
    assert_eq!(uids(&db).len(), 2);

    let kept = db.restore_from(&dir.join("copie.sqlite")).unwrap();
    assert_eq!(uids(&db), ["800000001"]);
    // Toujours utilisable, et gardée après une relance.
    db.ensure_account("800000003").unwrap();
    drop(db);
    let mut db = Db::open(&path).unwrap();
    assert_eq!(uids(&db), ["800000001", "800000003"]);
    // Retour en arrière avec la copie.
    db.restore_from(&kept).unwrap();
    assert_eq!(uids(&db), ["800000001", "800000002"]);
    // Une sauvegarde d'une ancienne version est mise à niveau.
    std::fs::write(dir.join("v1.sqlite"), include_bytes!("donnees/joueur-v1.sqlite")).unwrap();
    db.restore_from(&dir.join("v1.sqlite")).unwrap();
    assert_eq!(db.schema_version().unwrap(), station_core::db::SCHEMA_VERSION);
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

fn pull(id: u64, gacha_type: u32, item_id: u32, rank: u8) -> String {
    format!(
        r#"{{"id":"{id}","gacha_type":"{gacha_type}","gacha_id":"2001","item_id":"{item_id}","count":"1",
            "name":"x","item_type":"Personnage","rank_type":"{rank}","time":"2026-01-01 10:00:{:02}"}}"#,
        id % 60
    )
}

#[test]
fn warp_files_and_pity() {
    // 10 sauts : un 4★ au 3e, Clara (permanente : 50/50 perdu) au 7e, puis 3 sauts.
    let mut items = Vec::new();
    for i in 1..=10u64 {
        let (item, rank) = match i {
            3 => (1002, 4),
            7 => (1107, 5),
            _ => (20000, 3),
        };
        // Identifiants volontairement donnés dans le désordre.
        items.push(pull(1_700_000_000_000_000_000 + i, 11, item, rank));
    }
    items.reverse();
    let srgf = format!(
        r#"{{"info":{{"uid":"700000001","lang":"fr-fr","srgf_version":"v1.0"}},"list":[{}]}}"#,
        items.join(",")
    );
    let files = gacha::parse_file(srgf.as_bytes()).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].format, "SRGF");
    let pulls = &files[0].pulls;
    // Ordre chronologique rétabli.
    assert!(pulls.windows(2).all(|w| w[0].id < w[1].id));

    let stats = gacha::stats(pulls, &Default::default());
    let ch = stats.iter().find(|s| s.pool == Pool::Character).unwrap();
    assert_eq!(ch.total, 10);
    assert_eq!(ch.five_stars.len(), 1);
    assert!(ch.five_stars[0].lost_fifty_fifty);
    assert!(ch.guaranteed);
    assert_eq!(ch.five_stars[0].pity, 7);
    assert_eq!(ch.pity5, 3);

    // UIGF v4 avec deux comptes.
    let uigf = format!(
        r#"{{"info":{{"version":"v4.0"}},"hkrpg":[
            {{"uid":700000001,"lang":"fr-fr","list":[{}]}},
            {{"uid":"800000002","lang":"fr-fr","list":[]}}]}}"#,
        pull(1, 1, 1003, 5)
    );
    let files = gacha::parse_file(uigf.as_bytes()).unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0].uid, "700000001");
    assert_eq!(files[0].pulls[0].gacha_type, 1);

    assert!(gacha::parse_file(b"{\"autre\":1}").is_err());
    assert!(gacha::parse_file(b"pas du json").is_err());

    // Import en base : le second import ne crée aucun doublon.
    let mut db = Db::open_in_memory().unwrap();
    let acc = db.ensure_account("700000001").unwrap();
    let all = gacha::parse_file(srgf.as_bytes()).unwrap().remove(0).pulls;
    assert_eq!(db.import_pulls(&acc.id, &all).unwrap().added, 10);
    let again = db.import_pulls(&acc.id, &all).unwrap();
    assert_eq!((again.added, again.already_known), (0, 10));
    assert_eq!(db.pulls(&acc.id).unwrap(), all);
}

#[test]
fn mode_entries_roundtrip() {
    use serde_json::json;
    use station_core::db::ModeEntry;

    let mut db = Db::open_in_memory().unwrap();
    let a = db.ensure_account("700000001").unwrap().id;
    let b = db.ensure_account("700000002").unwrap().id;
    let entry = |id: &str, mode: &str, kind: &str, at: u64, data| ModeEntry { id: id.into(), mode: mode.into(), kind: kind.into(), at, data };

    let old = db.save_mode_entry(&a, &entry("", "currency", "run", 10, json!({ "won": true }))).unwrap();
    let new = db.save_mode_entry(&a, &entry("", "currency", "plan", 20, json!({ "units": [1, 2] }))).unwrap();
    db.save_mode_entry(&a, &entry("", "universe", "run", 0, json!({}))).unwrap();
    let list = db.mode_entries(&a, "currency").unwrap();
    assert_eq!(list.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), [&new, &old], "du plus récent au plus ancien");
    assert_eq!(list[1].data["won"], true);
    assert!(db.mode_entries(&a, "universe").unwrap()[0].at > 0, "date remplie");

    // Modifier garde la même ligne ; un autre compte ne peut ni la voir ni la changer.
    db.save_mode_entry(&a, &entry(&old, "currency", "run", 10, json!({ "won": false }))).unwrap();
    db.save_mode_entry(&b, &entry(&old, "currency", "run", 10, json!({ "won": 1 }))).ok();
    db.delete_mode_entry(&b, &new).unwrap();
    let list = db.mode_entries(&a, "currency").unwrap();
    assert_eq!((list.len(), &list[1].data["won"]), (2, &json!(false)));
    assert!(db.mode_entries(&b, "currency").unwrap().is_empty());

    // Carte : les points trouvés, une entrée par zone.
    db.save_mode_entry(&a, &entry("", "map", "found", 0, json!({ "zone": 73, "points": [2889] }))).unwrap();
    assert_eq!(db.mode_entries(&a, "map").unwrap()[0].data["points"], json!([2889]));
    assert!(db.save_mode_entry(&a, &entry("", "map", "run", 0, json!({}))).is_err());
    assert!(db.save_mode_entry(&a, &entry("", "universe", "found", 0, json!({}))).is_err());

    assert!(db.save_mode_entry(&a, &entry("", "autre", "run", 0, json!({}))).is_err());
    assert!(db.save_mode_entry(&a, &entry("", "universe", "run", 0, json!([1]))).is_err());
    assert!(db.save_mode_entry(&a, &entry("", "universe", "run", 0, json!({ "note": "x".repeat(30_000) }))).is_err());

    db.delete_mode_entry(&a, &old).unwrap();
    assert_eq!(db.mode_entries(&a, "currency").unwrap().len(), 1);
}
