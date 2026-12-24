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
    "kits_pack", "actus_pack", "kits_update", "suivi_pack", "suivi_update", "modes_pack", "modes_update", "catalogue_update", "combat_update",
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
        let here = ELSEWHERE.contains(&name) || name.starts_with("screen_") || name.starts_with("hoyolab_");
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
