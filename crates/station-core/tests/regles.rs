//! Règles de calcul du jeu, vérifiées une à une avec de petits kits écrits pour l'essai.

mod commun;

use commun::*;
use station_core::combat::builds;
use station_core::combat::engine::{Outcome, Sim};
use station_core::combat::lang::parse;
use station_core::combat::rotations::foe_def;
use station_core::combat::setup::{fighter, mode_script, Attack, Build, ConeRef, Fight, Fighter, Foe, Shape, Style, Wave};
use station_core::kits::{Kits, Tier};

/// Dégâts de rupture de base au niveau 80.
const BREAK: f64 = 3767.5533;

fn dummy(boss: bool) -> Foe {
    Foe {
        id: 1,
        hp: 1e9,
        atk: 0.0,
        speed: 100.0,
        level: 80.0,
        def: 1000.0,
        weak: 0x7f,
        res: [0.0; 7],
        toughness: 60.0,
        phases: 1,
        elite: boss,
        boss,
        effect_res: 0.0,
        effect_hit: 0.0,
        delay: None,
        attacks: vec![Attack { mult: 1.0, side: 0.0, shape: Shape::Single, energy: 0.0 }].into(),
        quirk: Default::default(),
    }
}

/// Un personnage de niveau 80 sans équipement, avec le kit donné, contre ces ennemis.
fn duel(kit: &str, foes: Vec<Foe>, limit: f64) -> Outcome {
    duel_at(80, kit, foes, limit)
}

fn duel_at(level: u32, kit: &str, foes: Vec<Foe>, limit: f64) -> Outcome {
    waves(1102, level, kit, vec![foes], limit, false)
}

fn waves(id: u32, level: u32, kit: &str, foes: Vec<Vec<Foe>>, limit: f64, renew: bool) -> Outcome {
    let mut f = fixtures();
    f.lib = parse(kit).unwrap_or_else(|e| panic!("{e}"));
    let b = Build { character: id, level, promotion: 6, traces: Some(Default::default()), ..Default::default() };
    let team = [fighter(&f.data(), &b).unwrap()];
    let fight = Fight { fiction: false,
        waves: foes.into_iter().map(|foes| Wave { boost: [1.0; 2], chip: 0.0, horde: false, foes }).collect(),
        modes: Vec::new(),
        limit,
        first: 150.0,
        renew,
        minions: Vec::new(),
        guest_atk: 1.0,
        guest_spd: 1.0,
        book: None,
    };
    Sim::new(&fight, &team, &f.lib.names, Style::default(), true).run()
}

/// Rompt l'ennemi au premier coup, avec cet élément.
fn broken(el: &str, foe: Foe) -> Outcome {
    let kit = format!("char 1102 {{ role dps\n var n\n use basic\n basic {{ hit one 0.001 atk el {el} t (n == 0 ? 20 : 0); n = 1 }} }}");
    duel(&kit, vec![foe], 140.0)
}

/// Premier dégât continu de rupture subi par l'ennemi, défense retirée.
fn tick(o: &Outcome) -> f64 {
    let turn = o.film.iter().position(|f| f.kind == "turn" && f.who != 0).unwrap();
    o.film[turn].blows.iter().find(|b| b.scale == "break").map_or(0.0, |b| b.dmg / 0.5)
}

/// Quelques niveaux de `AvatarBreakDamage`, dont ceux que les joueurs montent encore.
#[test]
fn la_rupture_suit_le_niveau() {
    let kit = "char 1102 { role dps\n var n\n use basic\n basic { hit one 0.001 atk el Fire t (n == 0 ? 20 : 0); n = 1 } }";
    let mut last = 0.0;
    for level in 1..=80 {
        let o = duel_at(level, kit, vec![dummy(true)], 140.0);
        let l = level as f64 + 20.0;
        let base = tick(&o) * 0.5 / (l / (l + 100.0));
        assert!(base > last, "niveau {level} : {base:.1} après {last:.1}");
        last = base;
        let known = match level {
            1 => 54.0,
            10 => 85.86844,
            50 => 774.9041,
            80 => BREAK,
            _ => continue,
        };
        assert!((base / known - 1.0).abs() < 1e-3, "niveau {level} : {base:.1} au lieu de {known:.1}");
    }
}

#[test]
fn la_rupture_laisse_son_effet() {
    let near = |a: f64, b: f64, what: &str| assert!((a / b - 1.0).abs() < 1e-3, "{what} : {a:.1} au lieu de {b:.1}");
    near(tick(&broken("Fire", dummy(true))), BREAK, "brûlure");
    near(tick(&broken("Thunder", dummy(true))), 2.0 * BREAK, "choc");
    near(tick(&broken("Wind", dummy(true))), 3.0 * BREAK, "érosion d'un boss");
    near(tick(&broken("Wind", dummy(false))), BREAK, "érosion d'un ennemi ordinaire");
    near(tick(&broken("Physical", dummy(true))), 2.0 * BREAK, "saignement plafonné");
    let small = Foe { hp: 20_000.0, ..dummy(true) };
    near(tick(&broken("Physical", small)), 0.07 * 20_000.0, "saignement d'un boss à peu de PV");
    let small = Foe { hp: 20_000.0, ..dummy(false) };
    near(tick(&broken("Physical", small)), 0.16 * 20_000.0, "saignement d'un ennemi ordinaire");
}

#[test]
fn le_gel_fait_passer_un_tour() {
    let hits = |o: &Outcome| o.film.iter().filter(|f| f.kind == "foe").count();
    let (ice, fire) = (hits(&broken("Ice", dummy(false))), hits(&broken("Fire", dummy(false))));
    assert!(ice < fire, "gelé : {ice} attaques, brûlé : {fire}");
}

#[test]
fn enchevetrement_et_emprisonnement() {
    // Deux attaques reçues avant le tour de l'ennemi : un cumul au départ, un de plus à chacune.
    let kit = "char 1102 { role dps\n var n\n use basic\n basic { hit one 0.001 atk el Quantum t (n == 0 ? 20 : 0); n += 1; if n < 3 { adv self 1 } } }";
    // Le retard de base (25 %) et celui de l'enchevêtrement (20 %) mènent son tour à 145.
    let o = duel(kit, vec![dummy(true)], 149.0);
    assert!((tick(&o) / (0.6 * 3.0 * BREAK) - 1.0).abs() < 1e-3, "{}", tick(&o) / BREAK);
    let o = broken("Imaginary", dummy(true));
    let foe = |f: &station_core::combat::engine::Frame| f.state.iter().find(|s| s.foe == 1).map(|s| s.speed);
    assert!(o.film.iter().filter_map(foe).any(|v| (v - 90.0).abs() < 1e-6), "jamais ralenti");
}

/// Avec 100 % de RÉS aux effets, la rupture ne laisse rien.
#[test]
fn resistance_de_l_ennemi() {
    let tough = || Foe { effect_res: 1.0, ..dummy(true) };
    assert_eq!(tick(&broken("Fire", tough())), 0.0);
}

/// Deux réductions de 50 % laissent un quart des dégâts, pas zéro.
#[test]
fn les_reductions_se_multiplient() {
    let hit = |passives: &str| {
        let o = duel(&format!("char 1102 {{ role dps\n use basic\n basic {{ hit one 0.001 atk }}\n {passives} }}"), vec![Foe { atk: 100.0, ..dummy(true) }], 140.0);
        o.allies[0].taken
    };
    let ratio = hit("pass dr 0.5\n pass dr 0.5") / hit("");
    assert!((ratio - 0.25).abs() < 1e-6, "{ratio}");
}

/// Une compétence de zone n'entame pas autant la robustesse des voisins que celle de la cible.
#[test]
fn robustesse_des_voisins() {
    let mut f = fixtures();
    f.lib = parse("char 8001 { role dps\n use skill\n basic { hit one 0.001 atk }\n skill sp 0 { hit blast 0.001 atk } }").unwrap();
    let b = Build { character: 8001, level: 80, promotion: 6, traces: Some(Default::default()), ..Default::default() };
    let team = [fighter(&f.data(), &b).unwrap()];
    let foes = vec![Foe { toughness: 300.0, ..dummy(true) }; 3];
    let fight = Fight { fiction: false, waves: vec![Wave { boost: [1.0; 2], chip: 0.0, horde: false, foes }], modes: Vec::new(), limit: 101.0, first: 150.0, renew: false, minions: Vec::new(), guest_atk: 1.0, guest_spd: 1.0, book: None };
    let o = Sim::new(&fight, &team, &f.lib.names, Style::default(), true).run();
    let shot = o.film.iter().find(|x| x.kind == "skill").unwrap();
    let mut lost: Vec<f64> = shot.state.iter().filter(|s| s.foe == 1).map(|s| s.max_tough - s.tough).collect();
    lost.sort_by(f64::total_cmp);
    assert_eq!(lost, [30.0, 30.0, 60.0]);
}

fn expert(f: &Fixtures, ids: &[u32]) -> Vec<Fighter> {
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let d = f.data();
    ids.iter()
        .map(|i| {
            let k = kits.character(*i).unwrap();
            let cone = k.kits.iter().find(|k| k.tier == Tier::Expert).and_then(|k| k.cones.first()).copied();
            fighter(&d, &builds::model(&d, k, Tier::Expert, cone, 5.0).unwrap()).unwrap()
        })
        .collect()
}

/// Mydei : « Dieu déicide » coûte 150 points de charge et n'en rend aucun, même si
/// son cône lui retire des PV avant chaque attaque.
#[test]
fn mydei_ne_se_relance_pas_sans_fin() {
    let f = frozen();
    let team = expert(&f, &[1404, 1415, 1512, 1409]);
    let mut most = 0;
    for n in f.rot.rotations.iter().flat_map(|r| &r.nodes) {
        let fight = f.rot.fight(n, n.choices.first().copied(), &f.lib);
        let o = Sim::new(&fight, &team, &f.lib.names, Style::default(), true).with_dice(1).run();
        assert!(o.snags.is_empty(), "{:?}", o.snags);
        let mut row = 0;
        for x in o.film.iter().filter(|x| matches!(x.kind, "turn" | "skill" | "ult")) {
            row = if x.label == "godslayer" { row + 1 } else { 0 };
            most = most.max(row);
        }
    }
    assert!((1..=2).contains(&most), "{most} de suite");
}

/// La Protection inébranlable du boss, une fois rompue, rend leur ultime à toute l'équipe.
#[test]
fn recompense_de_la_protection() {
    let mut f = frozen();
    let n = f.rot.rotations.iter().find(|r| r.id == 3022).unwrap().nodes[1].clone();
    assert!(n.effects.contains(&3110018));
    let ults = |f: &Fixtures| {
        let team = expert(f, &[1501, 1511, 1502, 1503]);
        let fight = f.rot.fight(&n, n.choices.first().copied(), &f.lib);
        let o = Sim::new(&fight, &team, &f.lib.names, Style::default(), true).run();
        let full = |x: &station_core::combat::engine::Frame| x.state.iter().filter(|s| s.cap > 0.0 && s.energy >= s.cap).count();
        (o.film.iter().map(full).max().unwrap(), o.allies.iter().map(|a| a.ults).sum::<u32>(), o.time)
    };
    let with = ults(&f);
    let plain = include_str!("../../../src-tauri/catalogue/combat.txt").replace("stage MStrongChallengeEX_BEMark_SP;", "");
    f.lib = parse(&plain).unwrap();
    let without = ults(&f);
    assert!(with.0 > without.0 || with.1 > without.1, "{with:?} contre {without:?}");
}

/// Mémoire du chaos : une nouvelle vague rend à chacun un tour complet, comme un nouveau combat.
/// Ailleurs (Fiction pure), chacun garde sa place dans l'ordre d'action.
#[test]
fn une_vague_du_chaos_remet_les_valeurs_d_action() {
    // Le choc achève l'ennemi à son propre tour, au milieu de l'attente du personnage.
    let kit = "char 1102 { role dps\n use basic\n basic { hit one 0.001 atk; dot one choc 1000 atk el Thunder dur 3 } }";
    let small = || Foe { hp: 5000.0, toughness: 1e6, speed: 160.0, ..dummy(true) };
    let next = |renew| {
        let o = waves(1102, 80, kit, vec![vec![small()], vec![dummy(true)]], 300.0, renew);
        let wave = o.film.iter().position(|f| f.kind == "wave").expect("seconde vague");
        let turn = o.film[wave..].iter().find(|f| f.kind == "turn" && f.who == 0).unwrap();
        let before: Vec<f64> = o.film[..wave].iter().filter(|f| f.kind == "turn" && f.who == 0).map(|f| f.at).collect();
        (before, o.film[wave].at, turn.at)
    };
    let (before, wave, turn) = next(true);
    let full = before[0];
    assert!(wave > before[before.len() - 1] + 1.0, "la vague doit finir hors du tour du personnage");
    assert!((turn - wave - full).abs() < 0.01, "tour complet : {turn:.1} après une vague à {wave:.1}");
    let (before, _, turn) = next(false);
    assert!((turn - before[before.len() - 1] - full).abs() < 0.01, "la place dans l'ordre est gardée : {turn:.1}");
}

/// « Chemin de la réalisation » : la technique d'Achéron rend un point après l'ultime.
#[test]
fn la_technique_d_acheron_rend_un_point() {
    let kit = include_str!("../../../src-tauri/catalogue/combat.txt");
    let o = waves(1308, 80, kit, vec![vec![dummy(true)]], 2000.0, false);
    let ults: Vec<f64> = o.film.iter().filter(|f| f.kind == "ult").map(|f| f.state[0].energy).collect();
    assert_eq!(ults[..2], [1.0, 0.0], "seul l'ultime qui suit la technique rend un point");
}

/// Cassure (Fiction pure) : posée par l'ATQ normale, elle frappe la cible au début de son
/// tour, puis disparaît. La Ferveur combative l'étend aux voisins, une fois sa jauge pleine
/// et pendant 100 VA seulement.
#[test]
fn cassure_frappe_au_tour_de_l_ennemi() {
    let run = |basic: &str, modes: &[(u32, &[f64])], limit: f64| {
        let mut f = fixtures();
        let real = include_str!("../../../src-tauri/catalogue/combat.txt");
        let effects = &real[real.find("mode 3031212").unwrap()..real.find("mode 3031353").unwrap()];
        f.lib = parse(&format!("char 1102 {{ role dps\n var n\n use basic\n basic {{ {basic} }} }}\n{effects}")).unwrap();
        let modes = modes.iter().map(|(id, p)| mode_script(&f.lib, *id, p).expect("effet décrit")).collect();
        let b = Build { character: 1102, level: 80, promotion: 6, traces: Some(Default::default()), ..Default::default() };
        let team = [fighter(&f.data(), &b).unwrap()];
        let foe = || Foe { toughness: 1e6, speed: 90.0, ..dummy(false) };
        let waves = vec![Wave { boost: [1.0; 2], chip: 0.0, horde: false, foes: vec![foe(), foe(), foe()] }];
        let fight = Fight { fiction: true, waves, modes, limit, first: 150.0, renew: false, minions: Vec::new(), guest_atk: 1.0, guest_spd: 1.0, book: None };
        Sim::new(&fight, &team, &f.lib.names, Style::default(), true).run()
    };
    let blows = |o: &Outcome| -> Vec<(f64, usize, f64)> {
        o.film.iter().flat_map(|f| f.blows.iter().map(|b| (f.at, b))).filter(|(_, b)| b.scale == "true").map(|(at, b)| (at, b.to, b.dmg)).collect()
    };
    let (truce, fervour): ((u32, &[f64]), (u32, &[f64])) = ((3031213, &[3.0, 0.35]), (3031214, &[0.3, 0.5, 0.25]));

    // Un seul tour chacun : une attaque, puis les trois ennemis jouent.
    for modes in [&[truce][..], &[truce, fervour]] {
        let o = run("hit one 0.001 atk", modes, 140.0);
        assert_eq!(o.film.iter().filter(|f| f.kind == "turn" && f.who != 0).count(), 3);
        let own = blows(&o);
        assert!(own.len() == 1 && (own[0].2 - 0.35 * 16944.0).abs() < 1e-6, "seul l'ennemi marqué est frappé : {own:?}");
        assert_eq!(o.allies[0].by_kind[9], 0.0, "aucun équipier n'en est crédité");
    }

    // Douze attaques de suite sur trois ennemis remplissent la jauge : 12 × 3 × 3 = 108.
    let o = run("hit foes 0.001 atk; n += 1; if n < 12 { adv self 1 }", &[truce, fervour], 300.0);
    let start = o.film.iter().filter(|f| f.label == "basic").nth(11).unwrap().at;
    let beside: Vec<_> = blows(&o).into_iter().filter(|b| (b.2 / 16944.0 / 0.25).fract() < 1e-6).collect();
    assert!(!beside.is_empty() && beside.iter().all(|b| b.0 >= start && b.0 <= start + 100.0), "début à {start} : {beside:?}");
    let late = blows(&o).into_iter().filter(|b| b.0 > start + 100.0).count();
    assert!(late > 0, "Cassure continue de frapper sa cible après la Ferveur");
}

/// Bonus « Délire » (Fiction pure) : chaque ennemi touché par une ATQ normale ajoute 3 points
/// à la jauge, et le point de Panache 2 de plus. Trois ennemis : 11 points par attaque.
#[test]
fn delire_remplit_la_ferveur() {
    let first_boosted = |choice: u32, p: &[f64]| {
        let mut f = fixtures();
        let real = include_str!("../../../src-tauri/catalogue/combat.txt");
        let part = |a: &str, b: &str| &real[real.find(a).unwrap()..real.find(b).unwrap()];
        let effects = [part("mode 3031224", "# Jauge remplie par les malus"), part("mode 3031353", "mode 3031366")].concat();
        f.lib = parse(&format!("char 1102 {{ role dps\n var n\n use basic\n basic {{ hit foes 0.001 atk; n += 1; if n < 14 {{ adv self 1 }} }} }}\n{effects}")).unwrap();
        let modes = vec![mode_script(&f.lib, 3031224, &[20.0, 0.5, 0.5, 40.0]).unwrap(), mode_script(&f.lib, choice, p).unwrap()];
        let b = Build { character: 1102, level: 80, promotion: 6, traces: Some(Default::default()), ..Default::default() };
        let team = [fighter(&f.data(), &b).unwrap()];
        let foe = || Foe { toughness: 1e6, speed: 90.0, ..dummy(false) };
        let waves = vec![Wave { boost: [1.0; 2], chip: 0.0, horde: false, foes: vec![foe(), foe(), foe()] }];
        let fight = Fight { fiction: true, waves, modes, limit: 140.0, first: 150.0, renew: false, minions: Vec::new(), guest_atk: 1.0, guest_spd: 1.0, book: None };
        let o = Sim::new(&fight, &team, &f.lib.names, Style::default(), true).run();
        let dmg: Vec<f64> = o.film.iter().filter(|x| x.label == "basic").map(|x| x.blows.iter().map(|b| b.dmg).sum()).collect();
        assert!(dmg.len() >= 12, "{dmg:?}");
        dmg.iter().position(|d| *d > 1.2 * dmg[0])
    };
    assert_eq!(first_boosted(3031354, &[0.5, 1.0, 3.0]), Some(10), "110 points après la dixième attaque");
    assert_eq!(first_boosted(3031353, &[0.3, 20.0, 0.0]), None, "Euphorie n'ajoute rien à la jauge");
}

/// Un effet reçu pendant son propre tour ne compte pas ce tour, sauf `now` ; `early` baisse au
/// début du tour du porteur, et non à la fin.
#[test]
fn les_durees_suivent_le_moment_du_script() {
    let hits = |word: &str| {
        let kit = format!("use basic\n basic {{ hit one 1 atk; if n == 0 {{ buff self dmg 1 dur 1 {word} id essai }} n += 1; hit one 1 atk }}");
        let o = duel(&format!("char 1102 {{ role dps\n var n\n {kit} }}"), vec![dummy(false)], 400.0);
        o.film.iter().filter(|x| x.label == "basic").take(3).map(|x| {
            // Le jeu coupe chaque coup de ce kit en deux parts.
            let own: Vec<f64> = x.blows.iter().filter(|b| b.scale == "atk").map(|b| b.dmg).collect();
            own.chunks(2).map(|p| p.iter().sum::<f64>().round()).collect::<Vec<_>>()
        }).collect::<Vec<_>>()
    };
    let up = |w: &str| hits(w).iter().flatten().map(|d| (d / hits(w)[0][0]).round() as u32).collect::<Vec<_>>();
    assert_eq!(up(""), [1, 2, 2, 2, 1, 1], "le tour de pose ne compte pas");
    assert_eq!(up("now"), [1, 2, 1, 1, 1, 1], "le tour de pose compte");
    assert_eq!(up("early"), [1, 2, 1, 1, 1, 1], "fini au début du tour suivant");
}

/// Coups lus à l'écran par Prydwen (« Damage formula », Tingyun et Qingque au niveau 50).
#[test]
fn les_vrais_coups_tombent_au_point_pres() {
    // ATQ, multiplicateur, bonus de dégâts, RÉS, brisé, nombre affiché en jeu.
    for (atk, mult, more, res, open, seen) in [
        (1062.0, 0.6, 0.358, 0.2, false, 312.0),
        (1062.0, 0.6, 0.358, 0.2, true, 346.0),
        (1062.0, 0.6, 0.358, 0.0, false, 390.0),
        (1432.0, 0.7, 0.436, 0.2, false, 518.0),
        (1432.0, 0.7, 0.436, 0.0, false, 648.0),
    ] {
        let foe = Foe { level: 50.0, def: 700.0, res: [res; 7], toughness: if open { 0.0 } else { 60.0 }, ..dummy(false) };
        let kit = format!("char 1102 {{ role dps\n use basic\n basic {{ hit one {} flat crit 0, 0 }}\n pass dmg {more} }}", atk * mult);
        let o = duel_at(50, &kit, vec![foe], 140.0);
        let shot = o.film.iter().find(|x| x.label == "basic").unwrap();
        let sum: f64 = shot.blows.iter().map(|b| b.dmg).sum();
        // L'ATQ affichée est arrondie : un point d'écart au plus.
        assert!((sum - seen).abs() <= 1.0, "{sum} au lieu de {seen}");
    }
}

/// Ruptures lues à l'écran (HoYoLAB 18525394) : attaquant de niveau 60, ennemi de niveau 50.
#[test]
fn les_vraies_ruptures_tombent_au_point_pres() {
    for (el, be, tough, seen) in [("Quantum", 0.046, 20.0, 412.0), ("Physical", 0.425, 20.0, 2244.0), ("Wind", 0.353, 100.0, 4794.0)] {
        // Le moteur compte la robustesse en unités du jeu, trois fois le nombre de la fiche.
        let foe = Foe { level: 50.0, def: 700.0, toughness: 3.0 * tough, weak: 0x7f, ..dummy(true) };
        let kit = format!("char 1102 {{ role dps\n use basic\n basic {{ hit one 0.0001 atk el {el} t 100 }}\n pass be {be} }}");
        let o = duel_at(60, &kit, vec![foe], 300.0);
        let blows: Vec<f64> = o.film.iter().flat_map(|x| &x.blows).filter(|b| b.scale == "break").map(|b| b.dmg).collect();
        assert!((blows[0] - seen).abs() <= 1.0, "{el} : {} au lieu de {seen}", blows[0]);
        if el == "Wind" {
            // Faille du vent, trois cumuls sur un ennemi brisé.
            assert!((blows[1] - 3551.0).abs() <= 1.0, "{} au lieu de 3551", blows[1]);
        }
    }
}

/// Les DGT supplémentaires prennent les bonus à tous les dégâts, pas ceux du type d'attaque
/// qui les déclenche.
#[test]
fn les_degats_supplementaires_ignorent_les_bonus_de_type() {
    let ratio = |bonus: &str| {
        let o = duel(&format!("char 1102 {{ role dps\n use basic\n basic {{ hit one 1 atk; hit one 1 atk as add }}\n pass {bonus} 1 }}"), vec![dummy(false)], 140.0);
        let shot = o.film.iter().find(|x| x.label == "basic").unwrap();
        let (add, basic) = shot.blows.split_last().unwrap();
        add.dmg / basic.iter().map(|b| b.dmg).sum::<f64>()
    };
    assert!((ratio("dmg") - 1.0).abs() < 1e-9);
    assert!((ratio("dmg.basic") - 0.5).abs() < 1e-9);
}

/// La brûlure d'une rupture suit la vulnérabilité aux dégâts continus, le gel aucune des deux,
/// et ni l'un ni l'autre ne prend les bonus de dégâts de rupture.
#[test]
fn les_effets_d_une_rupture_ont_leur_propre_formule() {
    let after = |el: &str, pass: &str| {
        let kit = format!("char 1102 {{ role dps\n use basic\n basic {{ hit one 0.0001 atk el {el} t 100 }}\n {pass} }}");
        let o = duel(&kit, vec![Foe { weak: 0x7f, ..dummy(false) }], 300.0);
        let blows: Vec<f64> = o.film.iter().flat_map(|x| &x.blows).filter(|b| b.scale == "break").map(|b| b.dmg).collect();
        (blows[0], blows[1])
    };
    for el in ["Fire", "Ice"] {
        let plain = after(el, "");
        let brk = after(el, "pass vuln.brk 0.5 to foes; pass brkdmg 0.4");
        let dot = after(el, "pass vuln.dot 0.5 to foes");
        assert!((brk.0 / plain.0 - 1.5 * 1.4).abs() < 1e-9 && (brk.1 / plain.1 - 1.0).abs() < 1e-9, "{el} {plain:?} {brk:?}");
        let burn = if el == "Fire" { 1.5 } else { 1.0 };
        assert!((dot.0 / plain.0 - 1.0).abs() < 1e-9 && (dot.1 / plain.1 - burn).abs() < 1e-9, "{el} {plain:?} {dot:?}");
    }
}

/// Une attaque en plusieurs coups retire dégâts et robustesse coup par coup : la rupture
/// arrive en cours de route, et les coups suivants frappent un ennemi brisé.
#[test]
fn la_rupture_vient_au_milieu_d_une_attaque() {
    let mut f = fixtures();
    f.lib = parse("char 1204 { role dps\n use skill\n basic { hit one 0.001 atk }\n skill sp 0 { hit foes 1 atk } }").unwrap();
    // Compétence de Jing Yuan : 40 %, 30 %, puis 30 %.
    let total = f.rot.skills[&120402].tough.into_iter().fold(0.0, f64::max);
    let b = Build { character: 1204, level: 80, promotion: 6, traces: Some(Default::default()), ..Default::default() };
    let team = [fighter(&f.data(), &b).unwrap()];
    let foes = vec![Foe { toughness: 0.6 * total, ..dummy(true) }];
    let fight = Fight { fiction: false, waves: vec![Wave { boost: [1.0; 2], chip: 0.0, horde: false, foes }], modes: Vec::new(), limit: 110.0, first: 150.0, renew: false, minions: Vec::new(), guest_atk: 1.0, guest_spd: 1.0, book: None };
    let o = Sim::new(&fight, &team, &f.lib.names, Style::default(), true).run();
    let shot = o.film.iter().find(|x| x.label == "skill").unwrap();
    let order: Vec<&str> = shot.blows.iter().map(|b| b.scale).collect();
    assert_eq!(order, ["atk", "atk", "break", "atk"]);
    let d = |i: usize| shot.blows[i].dmg;
    assert!((d(1) / d(0) - 0.75).abs() < 1e-6, "30 % après 40 %");
    assert!((d(3) / d(1) - 1.0 / 0.9).abs() < 1e-6, "le dernier coup frappe un ennemi brisé");
}

/// La DÉF des ennemis ne monte plus après le niveau 100 : 1200, comme la fiche du jeu.
#[test]
fn la_defense_suit_le_niveau() {
    assert_eq!([80.0, 95.0, 100.0, 120.0].map(foe_def), [1000.0, 1150.0, 1200.0, 1200.0]);
    let kit = "char 1102 { role dps\n use basic\n basic { hit one 1 atk } }";
    let hit = |def| duel(kit, vec![Foe { def, ..dummy(true) }], 110.0).allies[0].total;
    assert!((hit(1200.0) / hit(1000.0) - 2000.0 / 2200.0).abs() < 1e-6);
}

/// Fiction pure : 5 d'énergie par ennemi vaincu au lieu de 10, 3 % des PV de l'élite en
/// moins, et un score sur 40 000.
#[test]
fn les_regles_de_la_fiction_pure() {
    let mut f = fixtures();
    f.lib = parse("char 1102 { role dps\n var n\n use basic\n basic { if n < 1 { hit foes 1000 atk; adv self 1 } if n == 1 { hit rest 1000 atk } n += 1 } }").unwrap();
    let b = Build { character: 1102, level: 80, promotion: 6, traces: Some(Default::default()), ..Default::default() };
    let team = [fighter(&f.data(), &b).unwrap()];
    let small = Foe { hp: 100.0, toughness: 1e6, ..dummy(false) };
    let play = |fiction| {
        let elite = Foe { hp: 1e6, elite: true, ..small.clone() };
        let wave = |chip, foes| Wave { boost: [1.0; 2], chip, horde: false, foes };
        let waves = vec![wave(0.0, vec![small.clone()]), wave(0.03, vec![elite, small.clone(), small.clone()])];
        let fight = Fight { fiction, waves, modes: Vec::new(), limit: 110.0, first: 150.0, renew: false, minions: Vec::new(), guest_atk: 1.0, guest_spd: 1.0, book: None };
        Sim::new(&fight, &team, &f.lib.names, Style::default(), true).run()
    };
    let energy = |o: &Outcome| o.film.iter().find(|x| x.kind == "wave").unwrap().state[0].energy;
    let (yes, no) = (play(true), play(false));
    assert_eq!(energy(&no) - energy(&yes), 5.0, "un ennemi vaincu");
    // Première vague finie (8 000), puis 6 % des PV de l'élite : 24 tranches de 0,25 % à 40 points.
    assert_eq!(yes.score, 8_960.0);
}

/// Plusieurs barres de robustesse : vider l'une des premières donne ses dégâts de rupture,
/// mais ni retard, ni malus, ni état brisé. Seule la dernière brise l'ennemi.
#[test]
fn les_barres_de_robustesse_se_vident_une_a_une() {
    let mut f = fixtures();
    f.lib = parse("char 1102 { role dps\n var n\n use basic\n basic { hit one 0.001 atk t 30; n += 1; if n < 3 { adv self 1 } } }").unwrap();
    let b = Build { character: 1102, level: 80, promotion: 6, traces: Some(Default::default()), ..Default::default() };
    let team = [fighter(&f.data(), &b).unwrap()];
    let node = &f.rot.rotations[0].nodes[0];
    let mut fight = f.rot.fight(node, None, &f.lib);
    // « Immortel crépusculaire » a trois barres.
    let foe = Foe { id: 202401604, toughness: 30.0, ..dummy(true) };
    fight.waves = vec![Wave { boost: [1.0; 2], chip: 0.0, horde: false, foes: vec![foe] }];
    (fight.modes, fight.limit) = (Vec::new(), 110.0);
    let o = Sim::new(&fight, &team, &f.lib.names, Style::default(), true).run();
    let shots: Vec<_> = o.film.iter().filter(|x| x.label == "basic").collect();
    let seen: Vec<_> = shots.iter().map(|x| {
        let foe = x.state.iter().find(|s| s.foe == 202401604).unwrap();
        (x.blows.iter().filter(|b| b.scale == "break").count(), foe.broken)
    }).collect();
    assert_eq!(seen, [(1, false), (1, false), (1, true)], "{seen:?}");
}

/// Un gel posé par un kit fait perdre son tour à l'ennemi, sauf s'il résiste aux contrôles.
#[test]
fn le_gel_d_un_kit_fait_perdre_un_tour() {
    let kit = |chance: f64| format!("char 1102 {{ role dps\n var n\n use basic\n basic {{ hit one 0.001 atk; if n == 0 {{ debuff one mark id gele_test dur 1 chance {chance} }} n = 1 }} }}");
    let first = |chance, eres| {
        let o = duel(&kit(chance), vec![Foe { effect_res: eres, toughness: 1e6, ..dummy(false) }], 210.0);
        o.film.iter().find(|f| f.kind == "foe").unwrap().at
    };
    // Le tour perdu avance le suivant de moitié.
    assert_eq!((first(0.0, 0.0), first(1.0, 0.0), first(1.0, 1.0)), (100.0, 150.0, 100.0));
}

/// « Chaque coéquipier qui accorde un bonus » : on compte les alliés, pas les bonus, et un bonus
/// éteint ne compte pas (première trace d'Ellen).
#[test]
fn les_allies_qui_ameliorent_sont_comptes() {
    let count = |second: &str| {
        let mut f = fixtures();
        f.lib = parse(&format!(
            "char 1102 {{ role dps\n use basic\n basic {{ hit one 1 atk }}\n pass dmg self.givers }}
             char 1001 {{ role support\n use basic\n basic {{ hit one 0 atk }}\n pass cd 0.1 to allies; pass cr 0.1 to allies }}
             char 1002 {{ role support\n use basic\n basic {{ hit one 0 atk }}\n {second} }}"
        ))
        .unwrap_or_else(|e| panic!("{e}"));
        let team: Vec<_> = [1102, 1001, 1002]
            .map(|id| fighter(&f.data(), &Build { character: id, level: 80, promotion: 6, traces: Some(Default::default()), ..Default::default() }).unwrap())
            .into();
        let fight = Fight {
            fiction: false, waves: vec![Wave { boost: [1.0; 2], chip: 0.0, horde: false, foes: vec![dummy(false)] }], modes: Vec::new(),
            limit: 140.0, first: 150.0, renew: false, minions: Vec::new(), guest_atk: 1.0, guest_spd: 1.0, book: None,
        };
        let o = Sim::new(&fight, &team, &f.lib.names, Style::default(), true).run();
        let x = o.film.iter().find(|x| x.label == "basic" && x.who == 0).unwrap();
        x.blows[0].parts[2]
    };
    let (none, one) = (count(""), count("pass atk% 0.1 to carry"));
    assert!((one - none - 1.0).abs() < 1e-9, "{none} {one}");
    assert!((count("pass atk% 0.1 to carry if 0 > 1") - none).abs() < 1e-9);
}

/// Fantômes de l'apocalypse : chaque phase du boss vaut autant, la phase en cours au prorata.
#[test]
fn les_phases_du_boss_comptent_au_prorata() {
    let run = |hp: f64, limit: f64| duel("char 1102 { role dps\n use basic\n basic { hit one 100 flat crit 0, 0 } }", vec![Foe { hp, phases: 2, ..dummy(true) }], limit);
    let o = run(1e4, 140.0);
    assert!(!o.cleared && (o.stages - o.damage / 2e4).abs() < 1e-6, "{} {}", o.stages, o.damage);
    assert_eq!(run(1.0, 90.0).stages, 0.5);
    assert_eq!(run(1.0, 400.0).stages, 1.0);
}

/// Même calcul contre les vrais boss des Fantômes de l'apocalypse : plus le combat dure, plus le
/// score monte, sans jamais dépasser les phases que le boss possède.
#[test]
fn le_score_des_fantomes_monte_avec_le_temps() {
    let f = fixtures();
    let team = expert(&f, &[1404, 1415, 1512, 1409]);
    let r = f.rot.rotations.iter().find(|r| r.mode == "as").unwrap();
    for node in &r.nodes {
        assert_eq!(node.limit, 2000.0, "le score de l'app repose sur cette durée");
        let mut before = 0.0;
        for limit in [150.0, 300.0, 600.0, 1200.0, 2000.0] {
            let mut fight = f.rot.fight(node, node.choices.first().copied(), &f.lib);
            fight.limit = limit;
            let o = Sim::new(&fight, &team, &f.lib.names, Style::default(), false).run();
            println!("{} {limit} {:.3} {:.3} {}", node.name, o.stages, o.done(), o.cleared);
            assert!(o.stages >= before - 0.05 && o.stages <= 1.0 && (o.stages == 1.0) == o.cleared, "{} {before}", o.stages);
            before = o.stages;
        }
    }
}

/// Plusieurs personnages aux kits écrits pour l'essai ; les cônes sont ceux de l'app.
fn squad(kits: &str, ids: &[u32], cone: Option<u32>, foes: Vec<Foe>, limit: f64) -> Outcome {
    let mut f = fixtures();
    let all = include_str!("../../../src-tauri/catalogue/combat.txt");
    let cones = cone.map_or(String::new(), |c| {
        let from = all.find(&format!("\ncone {c} {{")).unwrap();
        let end = all[from..].find("\n}\n").unwrap();
        all[from..from + end + 3].to_string()
    });
    f.lib = parse(&format!("{kits}{cones}")).unwrap_or_else(|e| panic!("{e}"));
    let team: Vec<_> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            let cone = cone.filter(|_| i == 0).map(|id| ConeRef { id, level: 80, promotion: 6, rank: 1 });
            fighter(&f.data(), &Build { character: *id, level: 80, promotion: 6, traces: Some(Default::default()), cone, ..Default::default() }).unwrap()
        })
        .collect();
    let fight = Fight {
        fiction: false, waves: vec![Wave { boost: [1.0; 2], chip: 0.0, horde: false, foes }], modes: Vec::new(),
        limit, first: 150.0, renew: false, minions: Vec::new(), guest_atk: 1.0, guest_spd: 1.0, book: None,
    };
    Sim::new(&fight, &team, &f.lib.names, Style::default(), true).run()
}

/// Rupture extrême : une fois par attaque, à la fin, pour toute la robustesse retirée ; coup par
/// coup seulement pour les kits qui le disent (Rappa, suivi du Dahlia).
#[test]
fn la_rupture_extreme_vient_a_la_fin_de_l_attaque() {
    let run = |stat: &str| {
        let kit = format!("char 1102 {{ role dps\n var n\n use basic\n pass {stat} 1\n basic {{ n += 1; if n == 1 {{ hit one 0.001 atk t 20 }} else {{ hit one 0.001 atk t 10; hit one 0.001 atk t 10; hit one 0.001 atk t 10 }} }} }}");
        let o = duel(&kit, vec![dummy(true)], 200.0);
        let act = o.film.iter().filter(|f| f.label == "basic").nth(1).unwrap();
        act.blows.iter().map(|b| (b.scale, b.dmg)).collect::<Vec<_>>()
    };
    let (whole, each) = (run("sbreak"), run("sbhit"));
    let pick = |v: &[(&str, f64)]| v.iter().enumerate().filter(|(_, b)| b.0 == "super").map(|(i, b)| (i, b.1)).collect::<Vec<_>>();
    let (a, b) = (pick(&whole), pick(&each));
    assert!(a.len() == 1 && a[0].0 == whole.len() - 1 && b.len() > 1, "{whole:?} {each:?}");
    assert!((a[0].1 / b.iter().map(|x| x.1).sum::<f64>() - 1.0).abs() < 1e-9);
}

/// Un nombre de cumuls négatif en retire, et l'effet s'en va à zéro.
#[test]
fn les_cumuls_se_retirent() {
    let kit = "char 1102 { role dps\n var n\n use basic\n basic { n += 1; if n == 1 { debuff one mark id pile max 5 add 3 } else { debuff one mark id pile add -2 } hit one 100 * stk(tgt, pile) flat crit 0, 0 } }";
    let o = duel(kit, vec![Foe { toughness: 1e6, ..dummy(true) }], 300.0);
    let n: Vec<_> = o.film.iter().filter(|f| f.label == "basic").map(|f| f.blows.iter().filter(|b| b.dmg.abs() > 0.0).map(|b| b.dmg).sum::<f64>()).collect();
    assert!((n[0] / n[1] - 3.0).abs() < 1e-9 && n[2] == 0.0, "3, 1 puis 0 cumul : {n:?}");
}

/// Un ennemi provoqué ne vise que celui qui l'a provoqué.
#[test]
fn la_provocation_choisit_la_cible() {
    let run = |taunt: &str| {
        let kits = format!(
            "char 1102 {{ role dps\n use basic\n basic {{ hit one 1 flat }}\n on struck {{ hit one 1000 * w flat crit 0, 0 }} }}
             char 1001 {{ role support\n use basic\n basic {{ hit one 1 flat; {taunt} }} }}\n"
        );
        let foe = Foe { atk: 1.0, speed: 60.0, toughness: 1e6, ..dummy(false) };
        let o = squad(&kits, &[1102, 1001], None, vec![foe], 300.0);
        o.film.iter().flat_map(|f| &f.blows).filter(|b| b.from == 0 && b.dmg > 20.0).count()
    };
    assert!(run("") > 0);
    assert_eq!(run("debuff one mark dur 5 id provoc_essai"), 0);
}

/// Un tour supplémentaire ne laisse partir l'ultime que si le kit le permet (Ellen, Astra Yao).
#[test]
fn l_ultime_attend_la_fin_d_un_tour_supplementaire() {
    let run = |free: &str| {
        let kit = format!("char 1102 {{ role dps\n var n\n use basic\n basic {{ n += 1; hit one 1 flat; if n == 1 {{ extra self {free} }} }}\n on allyturn if n == 1 {{ energy self 200 }}\n ult {{ hit one 1 flat }} }}");
        duel(&kit, vec![dummy(true)], 100.0).film.iter().map(|f| f.label.clone()).filter(|l| l == "basic" || l == "ult").collect::<Vec<_>>()
    };
    assert_eq!((run("").join(" "), run("free").join(" ")), ("basic basic ult".into(), "basic ult basic".into()));
}

/// Cône 21021 : un seul allié sous la moitié de son énergie en reçoit.
#[test]
fn un_cone_ne_sert_qu_un_allie() {
    let kits = "char 1105 { role support\n use basic\n pass spd 100 to self\n basic { hit one 1 flat } }
                char 1102 { role dps\n use basic\n on start { energy self -40 }\n basic { hit one 1 flat } }
                char 1002 { role dps\n use basic\n on start { energy self -40 }\n basic { hit one 1 flat } }\n";
    let total = |cone| {
        let o = squad(kits, &[1105, 1102, 1002], cone, vec![dummy(true)], 60.0);
        let s = &o.film.last().unwrap().state;
        (s[1].energy, s[2].energy)
    };
    let (a, b) = (total(None), total(Some(21021)));
    let gain = [b.0 - a.0, b.1 - a.1];
    assert!((gain[0] + gain[1] - 8.0).abs() < 1e-6 && gain.contains(&0.0), "{a:?} {b:?}");
}

/// Cône 21040 : il faut deux ennemis attaqués ayant la Faiblesse de l'élément du porteur.
#[test]
fn un_cone_compte_les_faiblesses_touchees() {
    let run = |weak: u8| {
        let kit = "char 1013 { role dps\n use basic\n basic { hit foes 1 atk } }\n";
        let foe = |w| Foe { weak: w, ..dummy(true) };
        let o = squad(kit, &[1013], Some(21040), vec![foe(0x7f), foe(weak)], 250.0);
        let hits: Vec<_> = o.film.iter().filter(|f| f.label == "basic").map(|f| f.blows[0].parts[3]).collect();
        hits[1] / hits[0]
    };
    assert!(run(0x7f) > 1.005 && (run(0) - 1.0).abs() < 1e-9, "{} {}", run(0x7f), run(0));
}

/// Cône 23047 : chaque malus du porteur compte, Enchantement compris ; l'allié qui attaque accélère.
#[test]
fn l_enchantement_compte_les_malus_du_porteur() {
    let kit = "char 1106 { role dps\n use basic\n basic { debuff one mark dur 3 id aa; debuff one mark dur 3 id bb; dot one cc 1 atk dur 3; hit one 1 flat } }\n";
    let o = squad(kit, &[1106], Some(23047), vec![Foe { toughness: 1e6, ..dummy(true) }], 110.0);
    let dot = o.film.iter().flat_map(|f| &f.blows).find(|b| b.parts[6] > 1.0).map(|b| b.parts[6]);
    assert!(dot.is_some_and(|x| (x - 1.2).abs() < 1e-6), "{dot:?}");
}

/// Un affaiblissement posé par un morceau de capacité (`do`) compte pour la capacité entière :
/// Achéron en gagne un point, une seule fois.
#[test]
fn un_morceau_de_capacite_compte_pour_la_capacite() {
    let kit = "char 1102 { role dps\n var n\n use basic\n basic { each foes { do pose } hit one 1 flat }\n ab pose { debuff tgt mark dur 2 id aa }\n on tainted { n += 1 }\n on turnend { hit one 1000 * n flat crit 0, 0 } }";
    let o = duel(kit, vec![Foe { toughness: 1e6, ..dummy(true) }, Foe { toughness: 1e6, ..dummy(true) }], 100.0);
    let d: f64 = o.film.iter().flat_map(|f| &f.blows).filter(|b| b.dmg > 100.0).map(|b| b.dmg).sum();
    assert!((400.0..600.0).contains(&d), "{d}");
}

/// Nombre relevé dans un combat d'essai : le kit l'écrit en coups de `1000 × n`, que la défense (0,5)
/// et la robustesse (0,9) réduisent.
fn told(o: &Outcome) -> f64 {
    o.film.iter().flat_map(|f| &f.blows).filter(|b| b.dmg > 100.0).map(|b| b.dmg / 0.45 / 1000.0).sum::<f64>().round()
}

const TELL: &str = "on turnend { if n > 0 { hit one 1000 * n flat crit 0, 0 } n = 0 }";

/// Une aura `pass shown` compte comme un affaiblissement, et son déploiement comme une pose :
/// une seule fois, et pas pour un ennemi qui arrive ensuite dedans.
#[test]
fn une_aura_montree_compte_comme_un_affaiblissement() {
    let run = |word: &str, n: &str| {
        let kit = format!("char 1102 {{ role dps\n var n; var zone; var tours\n use basic\n basic {{ zone = 1; hit one 1 flat }}\n pass {word} resdown 0 to foes if zone > 0\n {n}\n {TELL} }}");
        told(&duel(&kit, vec![Foe { toughness: 1e6, ..dummy(true) }], 250.0))
    };
    let (posed, seen) = ("on tainted { n += 1 }", "on turnend if tours == 0 { tours = 1; each foes { n = tgt.ndebuff } }");
    assert_eq!((run("shown", posed), run("", posed)), (1.0, 0.0));
    let seen = |word| run(word, seen);
    assert_eq!((seen("shown"), seen("")), (1.0, 0.0));
}

/// « Lorsqu'une cible ennemie entre en combat » : aussi pour les renforts d'une vague en cours.
#[test]
fn un_renfort_declenche_les_effets_d_entree() {
    let kit = format!("char 1102 {{ role dps\n var n\n use basic\n basic {{ hit foes 50 flat crit 0, 0 }}\n on arrive {{ n += 1 }}\n {TELL} }}");
    let o = duel(&kit, [vec![Foe { hp: 1.0, toughness: 1e6, ..dummy(false) }; 5], vec![Foe { toughness: 1e6, ..dummy(true) }; 2]].concat(), 100.0);
    assert_eq!(told(&o), 2.0);
}

/// `on kill` connaît l'attaque qui a donné le coup fatal (Dan Heng, Ashveil, Pionnier).
#[test]
fn un_ennemi_vaincu_l_est_par_une_attaque() {
    let run = |what: &str| {
        let kit = format!("char 1102 {{ role dps\n var n\n use basic\n basic {{ hit foes 50 flat crit 0, 0 }}\n on kill if is({what}) {{ n += 1 }}\n {TELL} }}");
        told(&duel(&kit, vec![Foe { hp: 1.0, ..dummy(false) }, Foe { toughness: 1e6, ..dummy(true) }], 100.0))
    };
    assert_eq!((run("basic"), run("ult")), (1.0, 0.0));
}

/// Une marque posée « avec 50 % de chances » l'est une fois sur deux, même dans un combat moyen.
#[test]
fn une_marque_au_hasard_ne_prend_pas_toujours() {
    let count = |p: f64| {
        let kit = format!("char 1102 {{ role dps\n var n\n use basic\n basic {{ hit one 1 flat; repeat 40 {{ drop foes aa; debuff one mark id aa dur 3 chance {p}; n += has(tgt, aa) }} }}\n {TELL} }}");
        told(&duel(&kit, vec![Foe { toughness: 1e6, ..dummy(true) }], 100.0))
    };
    assert!((18.0..=22.0).contains(&count(0.5)), "{} {} {}", count(0.1), count(0.5), count(1.0));
}

/// Les voisins d'un allié sont ceux qui jouent à côté de lui (soin de Huohuo).
#[test]
fn les_voisins_d_un_allie_suivent_l_ordre_de_l_equipe() {
    let kits = "char 1105 { role support\n use basic\n basic { hit one 1 flat; each carry { energy adj 7 raw } } }
                char 1002 { role support\n basic { hit one 1 flat } }
                char 1102 { role dps\n basic { hit one 1 flat } }
                char 1008 { role support\n basic { hit one 1 flat } }\n";
    let energy = |ids: &[u32], i: usize| {
        let o = squad(kits, ids, None, vec![dummy(true)], 1.0e-9 + 160.0);
        o.film.iter().rev().find_map(|f| f.state.get(i).map(|s| s.energy)).unwrap()
    };
    // Même personnage, à côté puis loin du porteur.
    assert!(energy(&[1105, 1002, 1102, 1008], 1) > energy(&[1002, 1105, 1008, 1102], 0) + 6.0);
}

/// Novaflare désactivé : le kit d'origine (`former`), avec ses propres multiplicateurs.
#[test]
fn sans_novaflare_le_kit_d_origine_joue() {
    let mut f = fixtures();
    f.lib = parse("char 1005 { role dps\n use basic\n basic { hit one 100 flat } }\nformer 1005 { role dps\n use basic\n basic { hit one 300 flat } }").unwrap();
    let hit = |original: bool| {
        let b = Build { character: 1005, level: 80, promotion: 6, original, traces: Some(Default::default()), ..Default::default() };
        let team = [fighter(&f.data(), &b).unwrap()];
        let foes = vec![Foe { toughness: 1e6, ..dummy(true) }];
        let fight = Fight { fiction: false, waves: vec![Wave { boost: [1.0; 2], chip: 0.0, horde: false, foes }], modes: Vec::new(), limit: 110.0, first: 150.0, renew: false, minions: Vec::new(), guest_atk: 1.0, guest_spd: 1.0, book: None };
        let o = Sim::new(&fight, &team, &f.lib.names, Style::default(), true).run();
        o.film.iter().flat_map(|f| &f.blows).map(|b| b.dmg).next().unwrap()
    };
    assert!((hit(true) / hit(false) - 3.0).abs() < 1e-6, "{} {}", hit(true), hit(false));
}

/// Un ultime gardé quelques occasions part plus tard ; sans attente demandée, dès qu'il est prêt,
/// même quand c'est l'ultime d'un équipier qui vient de le remplir.
#[test]
fn un_ultime_attend_le_nombre_d_occasions_voulu() {
    let kit = "char 1102 { role support\n use basic\n basic { hit one 1 atk }\n ult { energy allies 500 raw } }";
    let mut f = fixtures();
    f.lib = parse(kit).unwrap_or_else(|e| panic!("{e}"));
    let b = Build { character: 1102, level: 80, promotion: 6, traces: Some(Default::default()), ..Default::default() };
    let team = [fighter(&f.data(), &b).unwrap(), fighter(&f.data(), &b).unwrap()];
    let fight = Fight { fiction: false,
        waves: vec![Wave { boost: [1.0; 2], chip: 0.0, horde: false, foes: vec![dummy(true)] }],
        modes: Vec::new(),
        limit: 600.0,
        first: 150.0,
        renew: false,
        minions: Vec::new(),
        guest_atk: 1.0,
        guest_spd: 1.0,
        book: None,
    };
    // Instant du premier ultime de chacun.
    let first = |style: Style| {
        let o = Sim::new(&fight, &team, &f.lib.names, style, true).run();
        [0, 1].map(|u| o.film.iter().position(|x| x.kind == "ult" && x.who == u).expect("ultime"))
    };
    let free = first(Style::default());
    assert!(free[1] > free[0]);
    let mut late = Style::default();
    late.wait[0][0] = 4;
    late.wait[1][0] = 4;
    assert!(first(late)[0] > free[0], "l'attente ne retarde rien");
    // Le second attend l'ultime du premier, que celui-ci garde.
    let mut pair = Style::default();
    pair.wait[0][0] = 4;
    pair.cue[1] = Some(4);
    let p = first(pair);
    assert!(p[1] > p[0] && p[0] > free[0], "{p:?} après {free:?}");
}
