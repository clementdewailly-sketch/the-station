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

/// Commandes de l'interface que la page web traite elle-même ou n'offre pas.
const ELSEWHERE: &[&str] = &[
    "kits_pack", "actus_pack", "suivi_pack", "suivi_update", "modes_pack", "modes_update", "catalogue_update", "kits_update", "combat_update", "account_import_showcase",
    "screen_status", "screen_samples", "screen_tour_start", "screen_tour_stop", "screen_samples_dir", "screen_diagnostic",
    "hoyolab_status", "hoyolab_note", "hoyolab_open", "hoyolab_read", "hoyolab_auto", "hoyolab_disconnect", "hoyolab_diagnostic",
    "restart_as_admin", "warps_import", "backup_save", "text_file_write", "text_file_read", "image_write",
];

/// Une commande ajoutée à l'app de bureau doit exister ici, ou être listée au-dessus.
#[test]
fn every_command_of_the_interface_is_known() {
    let api = include_str!("../../../ui/src/lib/api.ts");
    let mut c = core(&[]).unwrap();
    let mut missing = Vec::new();
    for part in api.split("call").skip(1) {
        // call<T>("nom" ou callPack<T>("nom"
        let Some(open) = part.find("(\"") else { continue };
        if !part.starts_with(['<', 'P', '(']) || part[..open].contains(['\n', ';']) {
            continue;
        }
        let name = part[open + 2..].split('"').next().unwrap();
        if !ELSEWHERE.contains(&name) && c.call(name, "{}").is_err_and(|e| e.contains("que dans l'app pour Windows")) {
            missing.push(name.to_string());
        }
    }
    assert!(missing.is_empty(), "commandes absentes de station-web : {missing:?}");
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
}
