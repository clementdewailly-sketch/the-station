//! Lecture de HoYoLAB, sur des réponses fabriquées : aucune donnée de compte.

use serde_json::{json, Value};
use station_core::catalogue::Catalogue;
use station_core::db::Db;
use station_core::enka::{main_value, sub_value};
use station_core::gacha::{self, Pool, PoolStats, Pull};
use station_core::hoyolab::chests::{self, Chests};
use station_core::hoyolab::{self, open, Pass, Problem, Session, Tool, WarpFive, WarpRead};
use station_core::screen::EndgameMode;

const UID: &str = "700000000";

fn catalogue() -> &'static Catalogue {
    static CAT: std::sync::OnceLock<Catalogue> = std::sync::OnceLock::new();
    CAT.get_or_init(|| Catalogue::from_json(include_bytes!("../../../src-tauri/catalogue/fr.json")).unwrap())
}

/// Valeur telle que le jeu l'affiche : tronquée.
fn show(value: f64, percent: bool) -> String {
    if percent {
        format!("{:.1}%", (value * 1000.0 + 1e-6).floor() / 10.0)
    } else {
        format!("{}", (value + 1e-6).floor())
    }
}

/// Relique +15 de l'ensemble 101, avec les jets demandés (propriété, jets, paliers).
fn relic(slot: u8, main: (u32, &str), subs: &[(u32, &str, u32, u32)]) -> Value {
    let cat = catalogue();
    let p = cat.pack.relics.iter().find(|r| {
        r.rarity == 5 && r.set_id == if slot > 4 { 301 } else { 101 } && r.slot as u8 == station_core::catalogue::Slot::from_index(slot).unwrap() as u8
    });
    let p = p.unwrap();
    let a = cat.pack.main_affixes.iter().find(|g| g.id == p.main_group).unwrap().affixes.iter().find(|a| a.property == main.1).unwrap();
    let group = cat.pack.sub_affixes.iter().find(|g| g.id == p.sub_group).unwrap();
    let mut properties: Vec<Value> = subs
        .iter()
        .map(|&(id, name, rolls, steps)| {
            let a = group.affixes.iter().find(|a| a.property == name).unwrap();
            json!({ "property_type": id, "value": show(sub_value(a.base, a.step, rolls, steps), !name.ends_with("Delta")), "times": rolls })
        })
        .collect();
    // Annoncée par le jeu, pas encore obtenue : à ignorer.
    properties.push(json!({ "property_type": 57, "value": "3.4%", "times": 1, "is_preview": true }));
    json!({
        "id": p.id, "level": 15, "pos": slot, "rarity": 5, "name": "x",
        "main_property": { "property_type": main.0, "value": show(main_value(a.base, a.step, 15), !main.1.ends_with("Delta")), "times": 0 },
        "properties": properties,
    })
}

fn head() -> Value {
    relic(1, (27, "HPDelta"), &[(52, "CriticalChanceBase", 3, 2), (53, "CriticalDamageBase", 4, 5), (51, "SpeedDelta", 1, 1), (29, "AttackDelta", 1, 0)])
}

fn avatars(head: Value, skill: u32) -> Value {
    json!({ "avatar_list": [
        {
            "id": 1005, "level": 80, "rank": 3, "name": "Kafka",
            "equip": { "id": 23006, "level": 80, "rank": 1 },
            "relics": [head], "ornaments": [relic(6, (54, "SPRatioBase"), &[(52, "CriticalChanceBase", 2, 1), (51, "SpeedDelta", 2, 1), (33, "AttackAddedRatio", 3, 3), (31, "DefenceDelta", 2, 2)])],
            "properties": [
                { "property_type": 1, "final": "3025" }, { "property_type": 4, "final": "160.4" },
                { "property_type": 5, "final": "45.3%" }, { "property_type": 18, "final": "0.0%" }, { "property_type": 999, "final": "1" },
            ],
            "skills": [
                { "point_id": "1005001", "level": 6, "is_activated": true, "is_rank_work": false },
                { "point_id": "11005002", "level": skill, "is_activated": true, "is_rank_work": true },
                { "point_id": "1005101", "level": 1, "is_activated": true, "is_rank_work": false },
                { "point_id": "1005102", "level": 0, "is_activated": false, "is_rank_work": false },
            ],
        },
        { "id": 999999, "level": 1, "name": "Inconnu" },
    ] })
}

#[test]
fn personnages() {
    let cat = catalogue();
    let out = hoyolab::characters(cat, &avatars(head(), 12));
    assert_eq!((out.list.len(), out.skipped), (1, 1));
    let c = &out.list[0];
    assert_eq!((c.state.id, c.state.level, c.state.eidolon), (1005, 80, 3));
    assert_eq!(c.state.light_cone.as_ref().unwrap().id, 23006);
    // Bonus d'eidolon retiré, trace fermée absente.
    assert_eq!(c.state.traces, vec![(1005001, 6), (1005002, 10), (1005101, 1)]);
    assert_eq!(c.stats.get("CriticalChance"), Some(&0.453));
    assert_eq!(c.stats.get("Speed"), Some(&160.4));
    assert_eq!(c.stats.len(), 3);
    // Les jets donnés par HoYoLAB sont retrouvés, et l'annonce ignorée.
    let r = &c.state.relics[0];
    assert_eq!(r.subs.iter().map(|s| s.rolls).collect::<Vec<_>>(), [3, 4, 1, 1]);
    assert!((r.main.value - 705.6).abs() < 0.1);
    assert_eq!(c.state.relics.len(), 2);
    // Rien ne prouve que le niveau compte un bonus : il est gardé tel quel.
    assert_eq!(hoyolab::characters(cat, &avatars(head(), 10)).list[0].state.traces[1], (1005002, 10));
}

/// Noms des champs relevés sur de vraies réponses (Achéron, `ex_ranks` et `cur_enhanced_id`).
#[test]
fn ex_eidolon_et_novaflare() {
    let cat = catalogue();
    let mut data = avatars(head(), 12);
    let read = |data: &Value| hoyolab::characters(cat, data).list[0].state.upgrades;
    // Un champ absent n'est pas un « non ».
    assert_eq!(read(&data), Default::default());
    data["avatar_list"][0]["cur_enhanced_id"] = json!(1);
    data["avatar_list"][0]["ex_ranks"] = json!([{ "id": 100501, "pos": 0, "is_unlocked": true }]);
    let on = read(&data);
    assert_eq!((on.ex_eidolon, on.novaflare), (Some(true), Some(true)));
    data["avatar_list"][0]["cur_enhanced_id"] = json!(0);
    data["avatar_list"][0]["ex_ranks"][0]["is_unlocked"] = json!(false);
    let off = read(&data);
    assert_eq!((off.ex_eidolon, off.novaflare), (Some(false), Some(false)));

    // Enregistrés, gardés quand une autre source se tait, sans étape de plus dans l'historique.
    let mut db = Db::open_in_memory().unwrap();
    let acc = db.ensure_account("700123456").unwrap();
    let silent = hoyolab::characters(cat, &avatars(head(), 12));
    db.apply_hoyolab(&acc.id, &silent).unwrap();
    let mut known = silent.clone();
    known.list[0].state.upgrades = on;
    db.apply_hoyolab(&acc.id, &known).unwrap();
    assert_eq!(db.characters(&acc.id).unwrap()[0].upgrades, on);
    let builds = db.builds(&acc.id, 1005).unwrap();
    assert_eq!((builds.len(), builds[0].data.upgrades), (1, on));
    db.apply_hoyolab(&acc.id, &silent).unwrap();
    assert_eq!(db.characters(&acc.id).unwrap()[0].upgrades, on);
    // Désactiver le Novaflare, en revanche, est un vrai changement.
    known.list[0].state.upgrades.novaflare = Some(false);
    db.apply_hoyolab(&acc.id, &known).unwrap();
    assert_eq!(db.characters(&acc.id).unwrap()[0].upgrades.novaflare, Some(false));
    assert_eq!(db.builds(&acc.id, 1005).unwrap()[0].data.upgrades.novaflare, Some(false));
}

#[test]
fn valeur_introuvable_gardee_telle_quelle() {
    let mut h = head();
    h["properties"][0]["value"] = json!("1.1%");
    let out = hoyolab::characters(catalogue(), &avatars(h, 10));
    let s = &out.list[0].state.relics[0].subs[0];
    assert_eq!((s.property.as_str(), s.value), ("CriticalChanceBase", 0.011));
}

fn chaos(cycles: u32) -> Value {
    let time = json!({ "year": 2026, "month": 12, "day": 20, "hour": 21, "minute": 5 });
    let node = |ids: [u32; 4]| json!({ "challenge_time": time, "avatars": ids.map(|id| json!({ "id": id, "level": 80, "rank": 1 })) });
    json!({
        "schedule_id": 1037, "has_data": true, "groups": [{ "schedule_id": 1037 }],
        "all_floor_detail": [
            { "maze_id": 5612, "name": "Écho des ténèbres (XII)", "round_num": cycles, "star_num": 3, "is_fast": false,
              "node_1": node([1005, 1006, 1303, 1301]), "node_2": node([1310, 1225, 1303, 1301]) },
            { "maze_id": 5601, "name": "Écho des ténèbres (I)", "round_num": 0, "star_num": 3, "is_fast": true,
              "node_1": { "challenge_time": null, "avatars": [] }, "node_2": { "challenge_time": null, "avatars": [] } },
        ],
    })
}

#[test]
fn fin_de_jeu() {
    let runs = hoyolab::runs(EndgameMode::MemoryOfChaos, UID, &chaos(4));
    assert_eq!(runs.len(), 1, "victoire rapide ignorée");
    let r = &runs[0];
    assert_eq!((r.result.stage, r.result.cycles, r.stars), (Some(12), Some(4), 3));
    assert_eq!((r.detail.season, r.detail.nodes[1].team[0].id), (1037, 1310));
    // 20 déc. 2026, 21 h 05 en Europe (UTC+1).
    assert_eq!(r.at, 1_797_797_100);

    let story = json!({ "groups": [{ "schedule_id": 2028 }], "all_floor_detail": [
        { "maze_id": 20284, "name": "", "star_num": 3, "round_num": 1,
          "node_1": { "score": "31000", "buff": { "id": 77 }, "challenge_time": { "year": 2026, "month": 12, "day": 1, "hour": 0, "minute": 0 }, "avatars": [{ "id": 1005, "level": 80, "rank": 0 }] },
          "node_2": { "score": "29000", "buff": null, "challenge_time": { "year": 2026, "month": 12, "day": 1, "hour": 1, "minute": 0 }, "avatars": [{ "id": 1006, "level": 80, "rank": 0 }] } },
    ] });
    let r = &hoyolab::runs(EndgameMode::PureFiction, UID, &story)[0];
    assert_eq!((r.result.stage, r.result.score, r.result.cycles), (Some(4), Some(60000), None));
    assert_eq!((r.detail.season, r.detail.nodes[0].buff, r.detail.nodes[1].buff), (2028, Some(77), None));

    let fight = |maze: u32, hard: bool| json!({
        "maze_id": maze, "has_challenge_record": true, "round_num": 2, "star_num": 3, "hard_mode": hard,
        "challenge_time": { "year": 2026, "month": 12, "day": 2, "hour": 0, "minute": 0 }, "avatars": [{ "id": 1005, "level": 80, "rank": 0 }],
    });
    let peak = json!({ "challenge_peak_records": [
        { "group": { "group_id": 12 }, "mob_records": [fight(1201, false), { "maze_id": 1202, "avatars": [], "challenge_time": null }], "boss_record": fight(1204, true) },
        { "group": { "group_id": 11 }, "mob_records": [], "boss_record": null },
    ] });
    let runs = hoyolab::runs(EndgameMode::AnomalyArbitration, UID, &peak);
    assert_eq!(runs.iter().map(|r| r.result.stage).collect::<Vec<_>>(), [Some(1), Some(5)]);
}

#[test]
fn enregistrement() {
    let cat = catalogue();
    let mut db = Db::open_in_memory().unwrap();
    let a = db.ensure_account(UID).unwrap();
    let read = hoyolab::characters(cat, &avatars(head(), 12));
    let r = db.apply_hoyolab(&a.id, &read).unwrap();
    assert_eq!((r.added, r.updated, r.relics), (1, 0, 2));
    let first = db.characters(&a.id).unwrap();
    assert_eq!((first[0].stamp.source.as_str(), first[0].promotion, first[0].relics.len()), ("hoyolab", 6, 2));

    // Relire la même chose ne change rien, reliques comprises.
    let r = db.apply_hoyolab(&a.id, &read).unwrap();
    assert_eq!((r.added, r.updated), (0, 0));
    assert_eq!(db.characters(&a.id).unwrap(), first);
    assert_eq!(db.builds(&a.id, 1005).unwrap().len(), 1);

    // Une autre tête : l'ancienne va dans le sac, l'historique avance.
    let other = relic(1, (27, "HPDelta"), &[(52, "CriticalChanceBase", 1, 0), (53, "CriticalDamageBase", 1, 0), (51, "SpeedDelta", 5, 4), (29, "AttackDelta", 2, 0)]);
    let r = db.apply_hoyolab(&a.id, &hoyolab::characters(cat, &avatars(other, 12))).unwrap();
    assert_eq!((r.added, r.updated), (0, 1));
    assert_eq!(db.characters(&a.id).unwrap()[0].relics.len(), 2);
    assert_eq!(db.bag(&a.id).unwrap().len(), 1);

    // Et retour : elle ressort du sac, avec le même identifiant.
    db.apply_hoyolab(&a.id, &read).unwrap();
    assert_eq!(db.characters(&a.id).unwrap()[0].relics[0].id, first[0].relics[0].id);
    assert_eq!(db.bag(&a.id).unwrap().len(), 1);

    let runs = |c| hoyolab::runs(EndgameMode::MemoryOfChaos, UID, &chaos(c));
    assert_eq!(db.apply_hoyolab_runs(&a.id, &runs(4)).unwrap(), 1);
    assert_eq!(db.apply_hoyolab_runs(&a.id, &runs(4)).unwrap(), 0);
    let saved = db.endgame_runs(&a.id).unwrap();
    assert_eq!((saved.len(), saved[0].stars, saved[0].teams.len()), (1, Some(3), 2));
    assert_eq!(saved[0].detail.as_ref().unwrap().maze, 5612);
}

#[test]
fn arret_au_premier_controle() {
    let mut asked = Vec::new();
    let out = hoyolab::collect(catalogue(), UID, true, 1000, |page, _| {
        asked.push(page.to_string());
        match page {
            "note" => open(br#"{"retcode":10102,"message":"","data":null}"#),
            "index" => Ok(json!({ "stats": { "achievement_num": 812 } })),
            "avatar/info" => Ok(avatars(head(), 10)),
            _ => open(br#"{"retcode":1034,"message":"","data":null}"#),
        }
    });
    // Énergie masquée : on continue. Captcha : plus aucune demande.
    assert_eq!(asked, ["note", "index", "avatar/info", "challenge"]);
    assert_eq!(out.problems, [("note".into(), Problem::Hidden), ("challenge".into(), Problem::Check)]);
    assert_eq!((out.characters.list.len(), out.achievements), (1, Some(812)));
    let mut db = Db::open_in_memory().unwrap();
    let id = db.ensure_account(UID).unwrap().id;
    db.set_achievement_count(&id, 812).unwrap();
    assert_eq!(db.accounts().unwrap()[0].achievement_count, 812);
}

#[test]
fn session_et_diagnostic_sans_secret() {
    let cookies = [("ltuid_v2", "123"), ("ltoken_v2", "v2_secret"), ("cookie_token_v2", "autre"), ("ltmid_v2", "m")];
    let s = Session::from_cookies(cookies.into_iter()).unwrap();
    assert_eq!((s.ltuid.as_str(), s.ltmid.as_str()), ("123", "m"));
    assert!(!format!("{s:?}").contains("secret"));
    assert!(!serde_json::to_string(&s).unwrap().contains("autre"));
    assert!(Session::from_cookies([("ltuid_v2", "123")].into_iter()).is_none());
    assert!(Session::from_cookies([("ltuid_v2", "123"), ("ltoken_v2", "a; b=c")].into_iter()).is_none());

    let shape = hoyolab::shape(&json!({ "role": { "role_id": UID, "nickname": "Pseudo", "level": 70 }, "list": [{ "maze_id": 5612 }] }));
    assert!(!shape.contains(UID) && !shape.contains("Pseudo") && shape.contains("maze_id: 5612"));
}

#[test]
fn comptes_et_energie() {
    let data = json!({ "list": [
        { "game_id": 2, "game_role_id": "700000001", "nickname": "Autre jeu" },
        { "game_id": 6, "game_role_id": UID, "nickname": "Voyageur", "level": 70 },
        { "game_id": 6, "game_role_id": "100000000", "nickname": "Chine" },
    ] });
    let roles = hoyolab::roles(&data);
    assert_eq!((roles.len(), roles[0].uid.as_str(), roles[0].level), (1, UID, 70));
    let n = hoyolab::note(&json!({ "current_stamina": 100, "max_stamina": 300, "stamina_recover_time": 72000, "expeditions": [{ "remaining_time": 60 }] }), 1000);
    assert_eq!((n.energy, n.full_at, n.expeditions[0]), (100, 73_000, 1060));
}

#[test]
fn jeton_des_outils() {
    let cookies = [("ltuid_v2", "123"), ("ltoken_v2", "v2_a"), ("cookie_token_v2", "v2_b"), ("account_id_v2", "123"), ("account_mid_v2", "m")];
    let pass = Pass::from_cookies(cookies.into_iter()).unwrap();
    let mut s = Session::from_cookies(cookies.into_iter()).unwrap();
    assert!(s.pass.is_none() && !s.opens_tools(0), "rien de plus n'est gardé sans accord");
    assert!(!format!("{pass:?} {s:?}").contains("v2_"));
    assert!(Pass::from_cookies([("cookie_token_v2", "a;b"), ("account_id_v2", "1")].into_iter()).is_none());

    let given = ["e_lrsag=r; Path=/", "autre=x", "e_hkrpg_token=t1; Domain=.hoyolab.com; HttpOnly"];
    let mut t = Tool::from_headers(UID, 1000, given.into_iter()).unwrap();
    assert!(Tool::from_headers(UID, 1000, ["SERVERID=x"].into_iter()).is_none());
    assert!(t.alive(1000 + 47 * 3600) && !t.alive(1000 + 49 * 3600));
    t.absorb(1000 + 40 * 3600, true, ["e_hkrpg_token=t2"].into_iter());
    assert!(t.alive(1000 + 49 * 3600));
    assert!(!format!("{t:?}").contains("t2"));
    s.tools.push(t);
    assert!(s.opens_tools(1000 + 49 * 3600));
    // Les sessions gardées par les versions d'avant s'ouvrent toujours.
    let old: Session = serde_json::from_str(r#"{"ltuid":"123","ltoken":"v2_a"}"#).unwrap();
    assert!(old.same(&s));
}

fn five(id: u64, item: u32, up: bool, count: u32) -> Value {
    json!({ "id": id.to_string(), "uuid": "x", "item": { "item_id": item, "name": "x" }, "is_up": up, "gacha_count": count, "got_item": true })
}

#[test]
fn succes_et_voeux() {
    let cat = catalogue();
    let mut asked = Vec::new();
    let got = hoyolab::collect_tools(cat, |page, params| {
        asked.push(page.to_string());
        let get = |k: &str| params.iter().find(|p| p.0 == k).map(|p| p.1);
        Ok(match (page, get("gacha_type"), get("max_id")) {
            ("achievements", ..) => json!({ "achievement_list": [{ "id": 4010101, "finished": true }, { "id": "4010102", "finished": false }, { "id": 4010103, "finished": true }] }),
            (_, Some("GachaType_AvatarUp"), None) => json!({ "version_id": 7, "has_more": true, "next_max_id": 30, "list": [
                { "id": "0", "item": null, "gacha_count": 12, "got_item": false }, five(30, 1310, true, 70)] }),
            (_, Some("GachaType_AvatarUp"), Some("30")) => json!({ "version_id": 7, "has_more": false, "next_max_id": 0, "list": [five(20, 1003, false, 80)] }),
            _ => json!({ "version_id": 7, "has_more": false, "list": [] }),
        })
    });
    assert_eq!(got.achievements.as_deref(), Some(&[4010101, 4010103][..]));
    assert_eq!((got.warps.len(), asked.len()), (1, 8));
    let w = &got.warps[0];
    assert_eq!((w.pity, w.fives.iter().map(|f| (f.item, f.up, f.count)).collect::<Vec<_>>()), (12, vec![(1003, false, 80), (1310, true, 70)]));
    assert!(got.problems.is_empty() && !got.refused());

    let s = &gacha::with_hoyolab(Vec::new(), &got.warps)[0];
    assert_eq!((s.total, s.pity5, s.guaranteed, s.four_stars_known), (162, 12, false, false));
    assert_eq!((s.fifty_played, s.fifty_won, s.five_stars[1].was_guaranteed), (1, 0, true));

    // Aucune bannière : page pas encore prête, à redemander.
    let got = hoyolab::collect_tools(cat, |page, _| {
        Ok(if page == "achievements" { json!({ "achievement_list": [{ "id": 1, "finished": true }] }) } else { json!({ "has_more": false, "list": [] }) })
    });
    assert!(got.problems.len() == 1 && !got.refused() && got.achievements.is_some());

    // Jeton refusé : tout s'arrête, rien n'est à moitié lu.
    let got = hoyolab::collect_tools(cat, |_, _| Err(Problem::Expired));
    assert!(got.refused() && got.achievements.is_none() && got.problems.len() == 1);

    let mut db = Db::open_in_memory().unwrap();
    let id = db.ensure_account(UID).unwrap().id;
    db.set_achievements(&id, &[4010101, 4010199], true).unwrap();
    assert_eq!(db.apply_hoyolab_achievements(&id, &[4010101, 4010103]).unwrap(), 1);
    assert_eq!(db.apply_hoyolab_achievements(&id, &[4010101, 4010103]).unwrap(), 0);
    assert_eq!(db.achievements(&id).unwrap().len(), 3, "rien n'est décoché");
    db.apply_hoyolab_warps(&id, std::slice::from_ref(w)).unwrap();
    db.apply_hoyolab_warps(&id, &[]).unwrap();
    assert_eq!(db.hoyolab_warps(&id).unwrap(), std::slice::from_ref(w));
}

/// Sauts d'une bannière : 5★ demandés, puis `after` sauts à 3★.
fn pulls(fives: &[(u32, u32)], after: u32) -> Vec<Pull> {
    let kinds = fives.iter().flat_map(|&(item, n)| (1..=n).map(move |i| if i == n { (item, 5) } else { (20000, 3) }));
    kinds
        .chain((0..after).map(|_| (20000, 3)))
        .enumerate()
        .map(|(i, (item_id, rank))| Pull {
            id: format!("{:010}", i + 1), gacha_type: 11, gacha_id: String::new(), item_id, name: String::new(),
            item_type: String::new(), rank, time: format!("j{i}"),
        })
        .collect()
}

#[test]
fn historique_et_hoyolab() {
    let read = |fives: &[(u32, u32)], pity| {
        let fives = fives.iter().map(|&(item, count)| WarpFive { item, name: String::new(), up: item != 1003, count }).collect();
        [WarpRead { pool: Pool::Character, pity, fives }]
    };
    let file = |fives: &[(u32, u32)], after| gacha::stats(&pulls(fives, after), &Default::default());
    let mix = |f: Vec<PoolStats>, r: &[WarpRead]| gacha::with_hoyolab(f, r).remove(0);
    let items = |s: &PoolStats| s.five_stars.iter().map(|f| (f.item_id, f.pity)).collect::<Vec<_>>();

    // HoYoLAB en avance d'un 5★ : ses compteurs, les dates du fichier.
    let s = mix(file(&[(1005, 5), (1003, 10)], 3), &read(&[(1005, 60), (1003, 10), (1310, 40)], 2));
    assert_eq!((items(&s), s.pity5, s.total), (vec![(1005, 60), (1003, 10), (1310, 40)], 2, 112));
    assert_eq!(s.five_stars.iter().map(|f| f.time.as_str()).collect::<Vec<_>>(), ["j4", "j14", ""]);
    assert!(s.five_stars[2].was_guaranteed && !s.four_stars_known);

    // Même état : les 4★ du fichier restent justes.
    let s = mix(file(&[(1005, 5)], 3), &read(&[(1005, 5)], 3));
    assert!(s.four_stars_known && s.pity4 == 3);

    // Fichier plus récent, d'un saut ou d'un 5★ : gardé tel quel.
    for (f, r) in [(file(&[(1005, 5)], 9), read(&[(1005, 5)], 3)), (file(&[(1005, 5), (1310, 8)], 0), read(&[(1005, 5)], 7))] {
        assert_eq!(gacha::with_hoyolab(f.clone(), &r), f);
    }

    // Aucun 5★ dans le fichier.
    assert_eq!(items(&mix(file(&[], 30), &read(&[(1310, 31)], 0))), [(1310, 31)]);
    assert_eq!(mix(file(&[], 30), &read(&[], 20)).pity5, 30);
    // Un début que HoYoLAB n'a plus est gardé.
    let s = mix(file(&[(1005, 5), (1003, 10)], 3), &read(&[(1003, 10)], 4));
    assert_eq!((items(&s), s.pity5), (vec![(1005, 5), (1003, 10)], 4));
}

#[test]
fn coffres_par_zone() {
    let map = [(1, 9), (2, 5), (3, 7), (4, 4)];
    let known = Chests { at: 10, zones: [(1, (9, 9)), (2, (3, 5))].into() };
    let mut asked = Vec::new();
    let (got, problem) = chests::collect(&map, &known, 50, |zone| {
        asked.push(zone);
        Ok(json!({ "user_obtained_count": zone, "map_all_treasure_count": "7" }))
    });
    assert_eq!(asked, [3, 4, 2], "jamais lues d'abord, zone finie laissée tranquille");
    assert_eq!((got.at, got.zones[&1], got.zones[&3], problem), (50, (9, 9), (3, 7), None));

    // Un contrôle demandé : tout s'arrête, ce qui est lu reste.
    let mut asked = 0;
    let (got, problem) = chests::collect(&map, &Chests::default(), 50, |_| {
        asked += 1;
        if asked == 1 { Ok(json!({ "user_obtained_count": 4 })) } else { Err(Problem::Check) }
    });
    assert_eq!((asked, got.zones.len(), got.zones[&1], problem), (2, 1, (4, 9), Some(Problem::Check)));

    // Deux refus de suite suffisent, et ce qui était connu ne bouge pas.
    let mut asked = 0;
    let (got, problem) = chests::collect(&map, &known, 50, |_| {
        asked += 1;
        Err(Problem::Refused(-1))
    });
    assert_eq!((asked, got, problem), (2, known, Some(Problem::Refused(-1))));

    // Zéro partout : compte non reconnu, rien n'est affirmé.
    let (got, problem) = chests::collect(&map, &Chests::default(), 50, |_| Ok(json!({ "user_obtained_count": 0 })));
    assert_eq!((got, problem), (Chests::default(), Some(Problem::Hidden)));

    // Gardé pour l'interface et l'iPhone, sous la forme que lit carte.ts.
    let mut db = Db::open_in_memory().unwrap();
    let id = db.ensure_account(UID).unwrap().id;
    db.set_chests(&id, &Chests { at: 5, zones: [(38, (2, 3))].into() }).unwrap();
    assert_eq!(db.setting(&format!("map.chests.{id}")).unwrap().unwrap(), r#"{"at":5,"zones":{"38":[2,3]}}"#);
}
