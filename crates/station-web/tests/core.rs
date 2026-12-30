//! Le cœur de la page web répond comme celui de l'app de bureau.

use serde_json::{json, Value};
use station_core::db::Db;
use station_web::{Core, Packs};

fn core(base: &[u8]) -> Result<Core, String> {
    Core::new(
        base,
        Packs {
            catalogue: include_bytes!("../../../src-tauri/catalogue/fr.json"),
            kits: include_bytes!("../../../src-tauri/catalogue/kits.json"),
            sheets: include_bytes!("../../../src-tauri/catalogue/fiches.json"),
            rotations: include_bytes!("../../../src-tauri/catalogue/rotations.json"),
            scripts: include_bytes!("../../../src-tauri/catalogue/comportements.json"),
            library: include_str!("../../../src-tauri/catalogue/combat.txt"),
            complement: include_bytes!("../../../src-tauri/catalogue/complement.json"),
            suivi: include_bytes!("../../../src-tauri/catalogue/suivi.json"),
        },
    )
}

fn ask(c: &mut Core, command: &str, args: Value) -> Value {
    serde_json::from_str(&c.call(command, &args.to_string()).unwrap_or_else(|e| panic!("{command} : {e}"))).unwrap()
}

/// Actions propres au PC que la page web traite elle-même ou n'offre pas.
const ELSEWHERE: &[&str] = &[
    "kits_pack", "actus_pack", "kits_update", "suivi_pack", "suivi_update", "modes_pack", "modes_update", "carte_pack", "carte_update", "reference_pack", "reference_update", "ennemis_pack", "ennemis_update", "catalogue_update", "combat_update",
    "core_call", "core_work", "account_import_showcase", "warps_import", "restart_as_admin", "backup_save", "backup_restore", "text_file_write", "text_file_read",
];

/// Noms passés à une fonction de api.ts : `call<T>("nom"`.
fn asked(function: &str) -> Vec<&'static str> {
    let api = include_str!("../../../ui/src/lib/api.ts");
    let calls = api.match_indices(function).filter_map(|(i, _)| {
        let rest = &api[i + function.len()..];
        let open = rest.find("(\"")?;
        let joined = rest.starts_with(['<', '(']) && !rest[..open].contains(['\n', ';']);
        joined.then(|| rest[open + 2..].split('"').next().unwrap())
    });
    calls.collect()
}

/// Chaque action demandée par l'interface existe : dans le cœur commun, ou dans
/// l'app de bureau et ici (sauf celles listées au-dessus).
#[test]
fn every_command_of_the_interface_is_known() {
    let mut c = core(&[]).unwrap();
    let mut unknown = |name: &str| c.call(name, "{}").is_err_and(|e| e.contains("que dans l'app pour Windows"));
    let shared: Vec<_> = asked("core").into_iter().chain(asked("work")).collect();
    assert!(shared.len() > 30, "api.ts mal lu : {shared:?}");
    let missing: Vec<_> = shared.into_iter().filter(|n| unknown(n)).collect();
    assert!(missing.is_empty(), "actions absentes de station-core : {missing:?}");

    let desktop = include_str!("../../../src-tauri/src/lib.rs");
    let device: Vec<_> = asked("call").into_iter().chain(asked("callPack")).collect();
    assert!(device.len() > 25, "api.ts mal lu : {device:?}");
    for name in device {
        let registered = desktop.contains(&format!(" {name},")) || desktop.contains(&format!("::{name},"));
        assert!(registered, "{name} absente de src-tauri");
        let here = ELSEWHERE.contains(&name) || ["screen_", "live_", "hoyolab_"].iter().any(|p| name.starts_with(p));
        assert!(here || !unknown(name), "{name} absente de station-web");
    }
}

#[test]
fn a_backup_from_the_computer_opens_in_the_page() {
    let dir = std::env::temp_dir().join(format!("station-web-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut desk = Db::open(&dir.join("joueur.sqlite")).unwrap();
    let acc = desk.ensure_account("700000001").unwrap();
    desk.set_setting("theme", "{}").unwrap();
    desk.set_achievements(&acc.id, &[4010101], true).unwrap();
    desk.backup_to(&dir.join("copie.sqlite")).unwrap();

    let mut page = core(&[]).unwrap();
    // La copie proposée par l'app, puis le fichier de l'app lui-même (mode WAL).
    page.restore(&std::fs::read(dir.join("copie.sqlite")).unwrap()).unwrap();
    assert_eq!(ask(&mut page, "accounts_list", json!({}))[0]["uid"], "700000001");
    assert_eq!(ask(&mut page, "achievements_get", json!({ "accountId": acc.id }))[0][0], 4010101);
    drop(desk);
    page.restore(&std::fs::read(dir.join("joueur.sqlite")).unwrap()).unwrap();

    // Aller-retour : ce que la page enregistre se rouvre, et s'écrit encore.
    ask(&mut page, "setting_set", json!({ "key": "theme", "value": "nuit" }));
    let mut again = core(&page.export().unwrap()).unwrap();
    assert_eq!(ask(&mut again, "setting_get", json!({ "key": "theme" })), "nuit");
    ask(&mut again, "account_add", json!({ "uid": "700000002" }));
    assert_eq!(ask(&mut again, "accounts_list", json!({})).as_array().unwrap().len(), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_old_backup_is_upgraded_and_other_files_are_refused() {
    let old = include_bytes!("../../station-core/tests/donnees/joueur-v1.sqlite");
    let mut page = core(old).unwrap();
    assert!(!ask(&mut page, "accounts_list", json!({})).as_array().unwrap().is_empty());

    let before = ask(&mut page, "accounts_list", json!({}));
    let mut cut = old.to_vec();
    cut.truncate(old.len() / 2);
    for wrong in [&b""[..], b"bonjour", &[0; 4096], &cut] {
        let e = page.restore(wrong).unwrap_err();
        assert!(e.contains("sauvegarde"), "{e}");
    }
    assert_eq!(ask(&mut page, "accounts_list", json!({})), before, "un refus ne change rien");
}

#[test]
fn a_simulation_runs() {
    let mut c = core(&[]).unwrap();
    let id = ask(&mut c, "account_add", json!({ "uid": "700000003" }))["id"].clone();
    for character_id in [1308, 1208, 1106, 1218, 1303, 1005, 1307, 1217, 1309, 1220, 1304, 1112] {
        ask(&mut c, "character_save", json!({ "accountId": id, "input": { "character_id": character_id, "level": 80, "eidolon": 0, "light_cone": null } }));
    }
    let now = ask(&mut c, "combat_now", json!({ "accountId": id }));
    let mode = now["modes"][0]["mode"].clone();
    let plans = ask(&mut c, "combat_assign", json!({ "accountId": id, "mode": mode }));
    assert!(plans[0]["ranked"][0]["clear"].as_f64().unwrap() > 0.0);
    let team = plans[0]["ranked"][0]["team"].clone();
    let r = ask(&mut c, "combat_analyse", json!({ "accountId": id, "mode": mode, "index": 0, "members": team }));
    let live = ask(&mut c, "combat_live", json!({ "accountId": id, "mode": mode, "index": 0, "members": team }));
    assert!(live["fights"].as_u64().unwrap() > 0 && !live["film"].as_array().unwrap().is_empty());
    assert!(r["tests"].as_u64().unwrap() > 0);

    // Partagés entre plusieurs moteurs, les calculs donnent la même chose.
    let close = |a: &Value, b: &Value| {
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(1.0);
        fn same(a: &Value, b: &Value, near: &dyn Fn(f64, f64) -> bool) -> bool {
            match (a, b) {
                (Value::Number(a), Value::Number(b)) => near(a.as_f64().unwrap(), b.as_f64().unwrap()),
                (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b, near)),
                (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w, near))),
                _ => a == b,
            }
        }
        same(a, b, &near)
    };
    let nodes = plans.as_array().unwrap().len();
    let ranked: Vec<Value> = (0..nodes)
        .map(|index| ask(&mut c, "combat_rank", json!({ "accountId": id, "mode": mode, "index": index }))[0].clone())
        .collect();
    let shared = ask(&mut c, "combat_assign", json!({ "accountId": id, "mode": mode, "ranked": ranked }));
    assert!(close(&plans, &shared));
    let shares: Vec<Value> = (0..3)
        .map(|part| ask(&mut c, "combat_share", json!({ "accountId": id, "mode": mode, "index": 0, "members": team, "part": part, "of": 3 })))
        .collect();
    let again = ask(&mut c, "combat_analyse", json!({ "accountId": id, "mode": mode, "index": 0, "members": team, "shares": shares }));
    assert!(close(&r, &again));
}

/// Un compte bien rempli : 60 personnages équipés, 1 200 reliques, 2 000 vœux, 1 000 succès.
fn full_account(c: &mut Core) -> Value {
    let pack: Value = serde_json::from_str(&c.call("catalogue_pack", "{}").unwrap()).unwrap();
    let id = ask(c, "account_add", json!({ "uid": "700000004" }))["id"].clone();
    let list = |key: &str| pack[key].as_array().unwrap().clone();
    let subs = ["CriticalChanceBase", "CriticalDamageBase", "SpeedDelta", "AttackAddedRatio", "HPAddedRatio", "StatusProbabilityBase"];
    // Deux jets par ligne, aux valeurs affichées par le jeu.
    let two = |sub: &str| match sub {
        "CriticalChanceBase" => [0.051, 0.055, 0.058, 0.061, 0.064],
        "CriticalDamageBase" => [0.103, 0.11, 0.116, 0.123, 0.129],
        "SpeedDelta" => [4.0, 4.0, 4.0, 5.0, 5.0],
        _ => [0.069, 0.073, 0.077, 0.082, 0.086],
    };
    let sets: Vec<Value> = list("relic_sets").into_iter().filter(|s| s["planar"] == false).map(|s| s["id"].clone()).collect();
    let mut seed = 7u32;
    let mut roll = |n: usize| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        (seed >> 16) as usize % n
    };
    for i in 0..1200 {
        let (slot, main) = [("head", "HPDelta"), ("hands", "AttackDelta"), ("body", "DefenceAddedRatio"), ("feet", "DefenceAddedRatio")][i % 4];
        let from = roll(subs.len());
        let lines: Vec<Value> = (0..4).map(|k| subs[(from + k) % subs.len()]).map(|s| json!([s, two(s)[roll(5)]])).collect();
        let input = json!({ "set_id": sets[roll(sets.len())], "slot": slot, "rarity": 5, "level": 15, "main": main, "subs": lines });
        ask(c, "relics_add", json!({ "accountId": id, "input": input }));
    }
    let bag = ask(c, "relics_report", json!({ "accountId": id }))["relics"].as_array().unwrap().clone();
    for (n, who) in list("characters").iter().filter(|x| x["id"].as_u64().unwrap() < 8000).take(60).enumerate() {
        ask(c, "character_save", json!({ "accountId": id, "input": { "character_id": who["id"], "level": 80, "eidolon": n % 7, "light_cone": null } }));
        let worn: Vec<Value> = (0..4).filter_map(|s| bag.get(n * 4 + s)).map(|r| r["id"].clone()).collect();
        ask(c, "relics_wear", json!({ "accountId": id, "characterId": who["id"], "ids": worn }));
    }
    let ids: Vec<Value> = list("achievements").iter().take(1000).map(|a| a["id"].clone()).collect();
    ask(c, "achievements_set", json!({ "accountId": id, "ids": ids, "done": true }));
    let pulls: Vec<Value> = (0..2000u64)
        .map(|i| json!({ "uid": "700000004", "id": (1_700_000_000_000_000_000 + i * 7_919).to_string(), "gacha_id": "2003", "gacha_type": "11", "item_id": (20000 + i % 23).to_string(), "name": format!("Cône {}", i % 23), "item_type": "Cône de lumière", "rank_type": "3", "count": "1", "time": format!("2025-{:02}-{:02} {:02}:{:02}:07", 1 + i / 170, 1 + i / 7 % 28, i % 24, i * 7 % 60) }))
        .collect();
    c.import_warps(json!({ "info": { "uid": "700000004", "lang": "fr-fr", "srgf_version": "v1.0", "region_time_zone": 1 }, "list": pulls }).to_string().as_bytes()).unwrap();
    id
}

#[test]
fn a_transfer_brings_everything_and_keeps_the_choices_of_the_phone() {
    let mut desk = core(&[]).unwrap();
    let id = full_account(&mut desk);
    for (key, value) in [("theme", "pc"), ("farm.x", "plan"), ("hoyolab.note.x", "privé"), ("screen.nicknames", "privé"), ("kits.checked_at", "1")] {
        ask(&mut desk, "setting_set", json!({ "key": key, "value": value }));
    }
    let sent: String = serde_json::from_value(ask(&mut desk, "transfer_pack", json!({}))).unwrap();
    assert!(!sent.contains("privé") && !sent.contains("checked_at"), "réglages propres au PC envoyés");
    if let Ok(path) = std::env::var("ENVOI") {
        std::fs::write(path, &sent).unwrap();
    }
    let all = |c: &mut Core| {
        ["characters_list", "relics_report", "achievements_get", "warps_get", "lineups_list"].map(|q| ask(c, q, json!({ "accountId": id })))
    };
    let get = |c: &mut Core, key: &str| ask(c, "setting_get", json!({ "key": key }));

    // Téléphone neuf : il prend aussi l'apparence du PC.
    let mut phone = core(&[]).unwrap();
    phone.receive(&sent).unwrap();
    assert_eq!(all(&mut phone), all(&mut desk));
    assert_eq!((get(&mut phone, "theme"), get(&mut phone, "farm.x")), (json!("pc"), json!("plan")));
    assert_eq!(ask(&mut phone, "transfer_touched", json!({})), false);

    // Déjà utilisé : ses choix d'affichage restent, et ses ajouts sont signalés.
    ask(&mut phone, "setting_set", json!({ "key": "theme", "value": "téléphone" }));
    ask(&mut phone, "account_add", json!({ "uid": "700000005" }));
    assert_eq!(ask(&mut phone, "transfer_touched", json!({})), true);
    phone.receive(&sent).unwrap();
    assert_eq!(ask(&mut phone, "accounts_list", json!({})).as_array().unwrap().len(), 1);
    assert_eq!(get(&mut phone, "theme"), "téléphone");
    let mut again = core(&phone.export().unwrap()).unwrap();
    assert_eq!(all(&mut again), all(&mut desk));

    // Refusé : rien ne change.
    let newer = sent.replacen("\"schema\":", "\"schema\":9", 1);
    let foreign = sent.replacen("\"achievements\"", "\"sqlite_master\"", 1);
    for (wrong, why) in [("", "abîmées"), ("{}", "abîmées"), (&newer, "plus récente"), (&foreign, "abîmées")] {
        let e = phone.receive(wrong).unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    assert_eq!(all(&mut phone), all(&mut desk));
}
