//! Interprétation des écrans : positions de l'interface réelle (1920 × 1080),
//! textes exacts du jeu en français et en anglais.

use std::sync::OnceLock;

use station_core::catalogue::{Catalogue, Slot};
use station_core::screen::*;

fn catalogue() -> &'static Catalogue {
    static CAT: OnceLock<Catalogue> = OnceLock::new();
    CAT.get_or_init(|| Catalogue::from_json(include_bytes!("../../../src-tauri/catalogue/fr.json")).unwrap())
}

fn names() -> Names {
    let extra = serde_json::from_slice(include_bytes!("../../../src-tauri/catalogue/noms-en.json")).unwrap();
    Names::new(catalogue(), &extra)
}

/// Ligne à partir de son bord gauche.
fn l(text: &str, left: f32, y: f32) -> Line {
    let w = text.chars().count() as f32 * 11.0;
    Line { text: text.into(), x: left + w / 2.0, y, w, h: 30.0, confidence: 1.0 }
}

/// Valeur alignée à droite dans le panneau.
fn v(text: &str, y: f32) -> Line {
    let w = text.chars().count() as f32 * 11.0;
    Line { text: text.into(), x: 1852.0 - w / 2.0, y, w, h: 30.0, confidence: 1.0 }
}

fn relic_lines(name: &[&str], slot: &str, level: &str, stats: &[(&str, &str)]) -> Vec<Line> {
    let mut out: Vec<Line> =
        name.iter().enumerate().map(|(i, n)| l(n, 1484.0, 192.0 - 36.0 * (name.len() - 1 - i) as f32)).collect();
    out.push(l(slot, 1484.0, 230.0));
    out.push(l(level, 1484.0, 262.0));
    for (i, (label, value)) in stats.iter().enumerate() {
        let y = if i == 0 { 310.0 } else { 317.0 + 38.0 * i as f32 };
        out.push(l(label, 1530.0, y));
        out.push(v(value, y));
    }
    out.push(l("Effets d'ensembles", 1484.0, 531.0));
    out
}

#[test]
fn header_uses_the_path_to_tell_characters_apart() {
    let n = names();
    let who = |t: &str| parse_header(&n, &[l("Détails du personnage", 104.0, 47.0), l(t, 104.0, 79.0)]).map(|h| h.who);
    assert_eq!(who("La Préservation / March 7th"), Some(Who::Character(1001)));
    assert_eq!(who("La Chasse / March 7th"), Some(Who::Character(1224)));
    assert_eq!(who("The Hunt / March 7th"), Some(Who::Character(1224)));
    assert_eq!(who("La Destruction/Lucio1e"), Some(Who::Character(1310)));
    assert_eq!(who("Destruction / Firefly"), Some(Who::Character(1310)));
    // Le pseudo du joueur désigne le Pionnier ; un nom à moitié lu, personne.
    assert_eq!(
        who("L'Harmonie / Bébou"),
        Some(Who::MaybeTrailblazer { name: "Bébou".into(), path: "Shaman".into() })
    );
    assert_eq!(who("Inventaire"), None);
    assert_eq!(n.trailblazer_id("Shaman", false), Some(8005));
    assert_eq!(n.trailblazer_id("Shaman", true), Some(8006));
}

#[test]
fn every_character_and_light_cone_is_found_by_its_own_name() {
    let (n, cat) = (names(), catalogue());
    for c in cat.pack.characters.iter().filter(|c| c.id < 8000) {
        assert_eq!(n.character(&c.path, &c.name), Some(Who::Character(c.id)), "{}", c.name);
    }
    for c in &cat.pack.light_cones {
        let found = n.light_cone(&c.name).and_then(|id| cat.light_cone(id)).map(|x| x.name.clone());
        assert_eq!(found.as_deref(), Some(c.name.as_str()));
    }
    for r in &cat.pack.relics {
        assert_eq!(n.relic(&r.name), Some((r.set_id, r.slot)), "{}", r.name);
    }
}

fn summary_lines() -> Vec<Line> {
    vec![
        l("Luciole", 1484.0, 142.0),
        l("La Destruction", 1516.0, 184.0),
        l("Niv. 80/80", 1484.0, 256.0),
        l("PV", 1530.0, 370.0),
        v("3025", 370.0),
        l("ATQ", 1530.0, 406.0),
        v("2968", 406.0),
        l("DÉF", 1530.0, 443.0),
        v("1101", 443.0),
        l("VIT", 1530.0, 478.0),
        v("134", 478.0),
        l("Chances de coup critique", 1530.0, 514.0),
        v("81.1%", 514.0),
        l("DGT CRIT", 1530.0, 551.0),
        v("180.2%", 551.0),
    ]
}

#[test]
fn summary_needs_every_base_stat() {
    let s = parse_summary(&summary_lines()).unwrap();
    assert_eq!((s.level, s.promotion), (80, 6));
    assert_eq!(s.stats["MaxHP"], 3025.0);
    assert_eq!(s.stats["CriticalChance"], 0.811);
    assert_eq!(s.stats["CriticalDamage"], 1.802);
    let missing: Vec<Line> = summary_lines().into_iter().filter(|x| x.text != "134").collect();
    assert_eq!(parse_summary(&missing), None);
    // Niveau impossible pour ce palier : mal lu.
    let mut wrong = summary_lines();
    wrong[2].text = "Niv. 30/80".into();
    assert_eq!(parse_summary(&wrong), None);
}

#[test]
fn light_cone_name_can_span_two_lines() {
    let n = names();
    let mut lines = vec![
        l("Là où les rêves se", 1484.0, 142.0),
        l("reposent", 1484.0, 180.0),
        l("La Destruction", 1516.0, 222.0),
        l("Niv. 80/80", 1484.0, 292.0),
        l("Superposition 1", 1484.0, 607.0),
    ];
    let lc = parse_light_cone(&n, &lines).unwrap().unwrap();
    assert_eq!((lc.id, lc.level, lc.promotion, lc.superimposition), (23025, 80, 6, 1));
    lines[0].text = "Un cône tout nouveau".into();
    lines[1].text = "encore inconnu".into();
    assert_eq!(parse_light_cone(&n, &lines), None);
    let none = [l("Pas de cône de lumière équipé", 1484.0, 741.0)];
    assert_eq!(parse_light_cone(&n, &none), Some(None));
}

#[test]
fn relic_is_checked_by_calculation() {
    let (n, cat) = (names(), catalogue());
    let good = [
        ("PV", "705"),
        ("ATQ", "19"),
        ("VIT", "4"),
        ("DGT CRIT", "12.9%"),
        ("Effet de Rupture", "22.6%"),
    ];
    let name = ["Casque de combat de la", "Brigade de fer"];
    let r = parse_relic(cat, &n, &relic_lines(&name, "Tête", "+15", &good)).unwrap();
    assert_eq!((r.piece_id, r.set_id, r.slot, r.rarity, r.level), (61191, 119, Slot::Head, 5, 15));
    assert_eq!(r.main.property, "HPDelta");
    let rolls: Vec<u32> = r.subs.iter().map(|s| s.rolls).collect();
    assert_eq!(rolls, [1, 2, 2, 4]);
    // Mêmes règles que la vitrine : valeur exacte, pas la valeur tronquée.
    assert!((r.subs[2].value - 0.1296).abs() < 1e-9);

    let with = |i: usize, label: &'static str, value: &'static str| {
        let mut s = good;
        s[i] = (label, value);
        parse_relic(cat, &n, &relic_lines(&name, "Tête", "+15", &s))
    };
    // Valeurs que le jeu ne peut pas produire.
    assert_eq!(with(3, "DGT CRIT", "12.7%"), Err(RelicError::Unsure));
    assert_eq!(with(0, "PV", "706"), Err(RelicError::Unsure));
    assert_eq!(with(0, "ATQ", "352"), Err(RelicError::Unsure));
    // Trop de jets pour une relique +15 ; ligne manquante ; stat en double.
    assert_eq!(with(3, "DGT CRIT", "38.8%"), Err(RelicError::Unsure));
    assert_eq!(parse_relic(cat, &n, &relic_lines(&name, "Tête", "+15", &good[..4])), Err(RelicError::Unsure));
    assert_eq!(with(4, "DGT CRIT", "22.6%"), Err(RelicError::Unsure));
    // Pastille collée à la valeur, comme sur les captures réelles.
    assert_eq!(with(4, "Effet de Rupture", "22.6%3").unwrap().subs[3].rolls, 4);
}

#[test]
fn lower_rarity_comes_from_the_main_stat() {
    let (n, cat) = (names(), catalogue());
    let piece = cat.pack.relics.iter().find(|r| r.rarity == 4 && r.slot == Slot::Hands).unwrap();
    let group = cat.pack.main_affixes.iter().find(|g| g.id == piece.main_group).unwrap();
    let value = (group.affixes[0].base + group.affixes[0].step * 12.0).floor().to_string();
    let subs = cat.pack.sub_affixes.iter().find(|g| g.id == piece.sub_group).unwrap();
    let of = |p: &str| subs.affixes.iter().find(|a| a.property == p).unwrap();
    let pct = |x: f64| format!("{:.1}%", ((x * 1000.0) + 1e-6).floor() / 10.0);
    let (cr, cd, hp, br) = (
        pct(of("CriticalChanceBase").base * 2.0),
        pct(of("CriticalDamageBase").base * 2.0),
        pct(of("HPAddedRatio").base * 2.0),
        pct(of("BreakDamageAddedRatioBase").base),
    );
    let stats =
        [("ATK", value.as_str()), ("CRIT Rate", &cr), ("CRIT DMG", &cd), ("HP", &hp), ("Break Effect", &br)];
    let r = parse_relic(cat, &n, &relic_lines(&[&piece.name], "Hands", "+12", &stats)).unwrap();
    assert_eq!((r.piece_id, r.rarity), (piece.id, 4));
}

#[test]
fn only_worn_items_count() {
    assert!(is_worn(&[l("Retirer", 1600.0, 985.0), l("Améliorer", 1760.0, 985.0)]));
    assert!(is_worn(&[l("Remove", 1600.0, 985.0)]));
    assert!(!is_worn(&[l("Équiper", 1600.0, 985.0)]));
    assert!(!is_worn(&[l("Changer", 1600.0, 985.0)]));
    assert!(!is_worn(&[]));
}

#[test]
fn traces_drop_eidolon_bonuses() {
    let t = |a: &str, b: &str, c: &str, d: &str| {
        let p = trace_points("Warrior");
        let lines: Vec<Line> = [a, b, c, d]
            .iter()
            .zip(p)
            .map(|(t, (_, x, y))| Line { text: t.to_string(), x: *x, y: *y, w: 50.0, h: 28.0, confidence: 1.0 })
            .collect();
        parse_traces(1310, "Warrior", &lines)
    };
    let expected = Some(vec![(1310001, 6), (1310002, 10), (1310003, 10), (1310004, 8)]);
    assert_eq!(t("7/7", "12/12", "10/10", "8/10"), expected);
    assert_eq!(t("717", "12112", "10110", "8110"), expected);
    assert_eq!(t("7/7", "", "10/10", "8/10"), None);
    assert_eq!(t("1/6", "3/12", "1/10", "1/10"), Some(vec![(1310001, 1), (1310002, 1), (1310003, 1), (1310004, 1)]));
    // Chaque voie du catalogue a sa disposition.
    for p in &catalogue().pack.paths {
        assert!(!trace_points(&p.id).is_empty(), "{}", p.id);
    }
}

#[test]
fn eidolons_need_six_readable_rings() {
    // Anneau à 39 points du centre : blanc si débloqué, gris sinon.
    let screen = |unlocked: [Option<bool>; 6]| {
        eidolons(move |x, y| {
            for (state, (cx, cy)) in unlocked.iter().zip(EIDOLON_NODES) {
                let r = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt();
                if r < 60.0 {
                    return match state {
                        Some(on) if (37.5..41.0).contains(&r) => if *on { 250.0 } else { 140.0 },
                        _ => 20.0,
                    };
                }
            }
            20.0
        })
    };
    let (y, n) = (Some(true), Some(false));
    assert_eq!(screen([n; 6]), Some(0));
    assert_eq!(screen([y, y, n, n, n, n]), Some(2));
    assert_eq!(screen([y; 6]), Some(6));
    assert_eq!(screen([y, n, y, n, n, n]), None);
    assert_eq!(screen([y, y, None, n, n, n]), None);
}

#[test]
fn ex_eidolon_page_needs_the_whole_button() {
    let two = [l("Switch to Original Eidolon", 1725.0, 977.0), l("Screen", 1725.0, 1000.0)];
    assert_eq!(original_eidolons(&two).unwrap().1, 988.5);
    assert!(original_eidolons(&[l("Passer à l'interface d'Eidolon originale", 1725.0, 988.0)]).is_some());
    for other in ["Activate", "Switch", "Original Eidolon Screen", "Enhance"] {
        assert_eq!(original_eidolons(&[l(other, 1725.0, 988.0)]), None, "{other}");
    }
    assert_eq!(original_eidolons(&[two[0].clone(), two[1].clone(), l("Activate", 1725.0, 1020.0)]), None);
    assert_eq!(ex_eidolon(&[l("Activated", 1665.0, 347.0)]), Some(true));
    assert_eq!(ex_eidolon(&[l("Non activé", 1665.0, 347.0)]), Some(false));
    assert_eq!(ex_eidolon(&[l("Activate", 1665.0, 347.0)]), None);
}

#[test]
fn endgame_result() {
    let lines = vec![
        l("Défi réussi", 850.0, 250.0),
        l("Pure fiction : 4", 860.0, 320.0),
        l("Nœud 1", 700.0, 430.0),
        l("20 000", 1140.0, 431.0),
        l("Nœud 2", 700.0, 480.0),
        l("18 452", 1140.0, 481.0),
        l("Score total", 700.0, 560.0),
        l("38 452", 1120.0, 558.0),
    ];
    let r = parse_result(&lines, None).unwrap();
    assert_eq!((r.mode, r.success, r.stage), (EndgameMode::PureFiction, true, Some(4)));
    assert_eq!((r.score, r.nodes), (Some(38452), vec![20000, 18452]));

    // Combat ordinaire : rien à retenir, même juste après un défi.
    let plain = [l("Combat gagné", 850.0, 250.0), l("Niv. 80", 860.0, 320.0)];
    assert_eq!(parse_result(&plain, Some(EndgameMode::PureFiction)), None);

    let moc = [
        l("Défi réussi", 850.0, 250.0),
        l("Cycles utilisés : 3", 860.0, 400.0),
        l("Retourner dans la Salle oubliée", 860.0, 980.0),
    ];
    let r = parse_result(&moc, None).unwrap();
    assert_eq!((r.mode, r.cycles), (EndgameMode::MemoryOfChaos, Some(3)));
}

/// En anglais ; le record affiché à côté n'est pas le résultat du jour.
#[test]
fn english_endgame_result_ignores_the_record() {
    let lines = [
        l("Challenge Ended", 850.0, 250.0),
        l("Apocalyptic Shadow", 860.0, 320.0),
        l("Difficulty IV", 860.0, 350.0),
        l("Highest Total Score", 700.0, 400.0),
        l("7,120", 1140.0, 401.0),
        l("Node 1", 700.0, 450.0),
        l("3,310", 1140.0, 451.0),
        l("Node 2", 700.0, 500.0),
        l("3,402", 1140.0, 501.0),
        l("Total Score", 700.0, 560.0),
        l("6,712", 1140.0, 561.0),
    ];
    let r = parse_result(&lines, None).unwrap();
    assert_eq!((r.mode, r.success, r.stage), (EndgameMode::ApocalypticShadow, true, Some(4)));
    assert_eq!((r.score, r.nodes), (Some(6712), vec![3310, 3402]));

    let moc = [
        l("Challenge Completed", 850.0, 250.0),
        l("Memory of Chaos", 860.0, 320.0),
        l("Stage 12", 860.0, 350.0),
        l("Best Cycles Used: 2", 860.0, 400.0),
        l("Cycles Used: 5", 860.0, 440.0),
    ];
    let r = parse_result(&moc, None).unwrap();
    assert_eq!((r.stage, r.cycles), (Some(12), Some(5)));
}

#[test]
fn achievements_are_kept_only_when_their_row_says_so() {
    let n = names();
    let lines = [
        l("Ambre incandescent", 700.0, 300.0),
        l("Emprunter la Voie de la Préservation", 760.0, 335.0),
        l("Terminé", 1600.0, 300.0),
        l("2026/04/12", 1600.0, 330.0),
        l("Passage à l'âge adulte", 700.0, 440.0),
        l("3/4", 1600.0, 450.0),
        // Partagé par trois succès : on ne sait pas lequel.
        l("C'est qui le patron ?", 700.0, 580.0),
        l("2025/01/02", 1600.0, 590.0),
    ];
    assert_eq!(parse_achievements(&n, &lines), [4010101]);
    assert!(is_achievements(&[l("Succès", 150.0, 60.0)]) && is_achievements(&[l("Achievements", 150.0, 60.0)]));
}

#[test]
fn the_bag_is_recognized_and_says_who_wears_a_relic() {
    assert!(is_bag(&[l("Inventory", 148.0, 50.0), l("Relics", 140.0, 79.0)]));
    assert!(is_bag(&[l("Inventaire", 148.0, 50.0), l("Reliques", 140.0, 79.0)]));
    assert!(!is_bag(&[l("Inventory", 148.0, 50.0), l("Light Cones", 140.0, 79.0)]));
    assert!(is_equipped(&[l("o Equipped", 1650.0, 897.0)]) && is_equipped(&[l("Équipé", 1650.0, 897.0)]));
    assert!(!is_equipped(&[l("2-Pc: Increases CRIT DMG", 1650.0, 860.0)]));
}

#[test]
fn viewport_keeps_side_panels_on_their_side() {
    let full = Viewport::new(3840, 2160);
    assert_eq!(full.to_pixels(PANEL), (2940.0, 210.0, 860.0, 1060.0));
    let wide = Viewport::new(2560, 1080);
    assert_eq!(wide.to_pixels(PANEL).0, 2110.0);
    assert_eq!(wide.to_pixels(HEADER).0, 96.0);
    let back = wide.line(Anchor::Right, String::new(), (2110.0, 105.0, 430.0, 530.0), 1.0);
    assert_eq!((back.left(), back.y), (1470.0, 370.0));
}

#[test]
fn session_wants_two_identical_readings() {
    let mut s = Session::default();
    let r = |e| Reading::Eidolon { eidolon: e };
    assert_eq!(s.push(1, r(2)), Pending::Wait);
    assert_eq!(s.push(1, r(3)), Pending::Wait);
    assert_eq!(s.push(1, r(3)), Pending::Confirmed(r(3)));
    assert_eq!(s.push(1, r(3)), Pending::Known);
    assert_eq!(s.push(2, r(3)), Pending::Wait);
}

/// Ligne à partir de son bord droit, comme les noms de l'équipe.
fn r(text: &str, right: f32, y: f32) -> Line {
    l(text, right - text.chars().count() as f32 * 11.0, y)
}

#[test]
fn lineup_from_the_exploration_screen() {
    let mut n = names();
    // Positions relevées sur une vraie capture (en anglais).
    let mut lines = vec![
        r("Silver Wolf", 1727.0, 266.0),
        r("Dan Heng •", 1727.0, 336.0),
        r("Imbibitor", 1727.0, 361.0),
        r("Lunae", 1727.0, 385.0),
        r("Luocha", 1727.0, 500.0),
        r("Fu Xuan", 1727.0, 617.0),
        r("3", 1890.0, 500.0),
    ];
    let team = parse_lineup(&n, &lines, false).unwrap();
    assert_eq!(team, [vec![1006], vec![1213], vec![1203], vec![1208]]);

    // Deux March 7th possibles, et le Pionnier reconnu à son pseudo.
    lines[0].text = "March 7th".into();
    lines[4].text = "Bébou".into();
    assert_eq!(parse_lineup(&n, &lines, false), None);
    n.nicknames = vec!["bebou".into()];
    let team = parse_lineup(&n, &lines, true).unwrap();
    assert_eq!(team[0], [1001, 1224]);
    assert!(team[2].len() > 3 && team[2].iter().all(|id| *id >= 8000 && id % 2 == 0));

    // Un nom manquant : on ne devine pas.
    lines.remove(5);
    assert_eq!(parse_lineup(&n, &lines, true), None);
}

#[test]
fn a_run_keeps_its_last_separate_teams() {
    let t = |ids: [u32; 4]| ids.map(|i| vec![i]).to_vec();
    let (old, first, second) = (t([1, 2, 3, 9]), t([1, 2, 3, 4]), t([5, 6, 7, 8]));
    let seen = [old.clone(), first.clone(), second.clone()];
    assert_eq!(teams_of_run(&seen, 2), [first.clone(), second.clone()]);
    assert_eq!(teams_of_run(&[old, first.clone()], 2), [first]);
}
