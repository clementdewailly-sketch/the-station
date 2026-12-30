//! Chaque facteur des formules contre chaque type de dégâts.
//!
//! Un facteur qui vaut 100 % ne change aucun nombre : une erreur sur son domaine reste
//! invisible. Ici, aucun ne vaut 100 %, et chaque case du tableau est vérifiée.

mod commun;

use commun::*;
use station_core::combat::engine::{Outcome, Sim};
use station_core::combat::lang::parse;
use station_core::combat::setup::{fighter, Attack, Build, Fight, Foe, Shape, Style, Wave};

fn foe(toughness: f64) -> Foe {
    Foe {
        id: 1,
        hp: 1e9,
        atk: 0.0,
        speed: 100.0,
        level: 80.0,
        def: 1000.0,
        weak: 0x7f,
        res: [0.0; 7],
        toughness,
        phases: 1,
        elite: true,
        boss: true,
        effect_res: 0.0,
        effect_hit: 0.0,
        delay: None,
        attacks: vec![Attack { mult: 1.0, side: 0.0, shape: Shape::Single, energy: 0.0 }].into(),
        quirk: Default::default(),
    }
}

/// Dégâts d'une sorte donnée, du premier au dernier.
fn blows(kit: &str, toughness: f64, scale: &str) -> Vec<f64> {
    let mut f = fixtures();
    f.lib = parse(&format!("char 1102 {{ role dps\n var n\n use basic\n {kit} }}")).unwrap_or_else(|e| panic!("{e}\n{kit}"));
    let b = Build { character: 1102, level: 80, promotion: 6, traces: Some(Default::default()), ..Default::default() };
    let team = [fighter(&f.data(), &b).unwrap()];
    let fight = Fight {
        fiction: false,
        waves: vec![Wave { boost: [1.0; 2], chip: 0.0, horde: false, foes: vec![foe(toughness)] }],
        modes: Vec::new(),
        limit: 400.0,
        first: 150.0,
        renew: false,
        minions: Vec::new(),
        guest_atk: 1.0,
        guest_spd: 1.0,
        book: None,
    };
    let o = Sim::new(&fight, &team, &f.lib.names, Style::default(), true).run();
    o.film.iter().flat_map(|x| &x.blows).filter(|b| b.scale == scale).map(|b| b.dmg).collect()
}

const KINDS: [&str; 9] = ["attaque", "supplémentaires", "continus", "rupture", "brûlure de rupture", "gel de rupture", "rupture extrême", "comidégâts", "réels"];

/// Un seul coup de chaque type, avec cet effet en plus.
fn hit(kind: usize, pass: &str) -> f64 {
    let one = |act: &str, tough: f64, scale: &str, nth: usize| {
        let all = blows(&format!("basic {{ {act} }}\n {pass}"), tough, scale);
        *all.get(nth).unwrap_or_else(|| panic!("{} : aucun coup, {pass}", KINDS[kind]))
    };
    match kind {
        0 => one("hit one 1 atk", 6000.0, "atk", 0),
        1 => one("hit one 1 atk as add", 6000.0, "atk", 0),
        2 => one("dot one poison 1 atk el Fire dur 3", 6000.0, "atk", 0),
        3 => one("hit one 0.0001 atk el Fire t 100", 60.0, "break", 0),
        4 => one("hit one 0.0001 atk el Fire t 100", 60.0, "break", 1),
        5 => one("hit one 0.0001 atk el Ice t 100", 60.0, "break", 1),
        6 => one("n += 1; if n == 1 { hit one 0.0001 atk el Quantum t 100 } else { hit one 0.0001 atk el Fire t 10 }", 60.0, "super", 0),
        7 => one("hit one 1 ela punch 100", 6000.0, "ela", 0),
        _ => one("hit one 1000 true", 6000.0, "true", 0),
    }
}

#[test]
fn chaque_facteur_ne_touche_que_ses_degats() {
    // Défense ignorée de 30 % : le facteur passe de 100/200 à 100/170.
    let def = 200.0 / 170.0;
    // 5 % de taux critique et 50 % de dégâts critiques de base, en moyenne.
    let (cr, cd) = (1.0 + 0.45 * 0.5, 1.0 + 0.05 * 0.9);
    let none = 1.0 + 0.05 * 0.5;
    //                       attaque sup  dot  rupt brûl gel  extr comi réels
    let table: [(&str, [f64; 9]); 24] = [
        ("dmg 0.3",             [1.3, 1.3, 1.3, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]),
        ("dmg.basic 0.3",       [1.3, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]),
        ("dmg.skill+ult+fua 0.3", [1.0; 9]),
        ("dmg.dot 0.3",         [1.0, 1.0, 1.3, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]),
        ("cr 0.4",              [cr / none, cr / none, 1.0, 1.0, 1.0, 1.0, 1.0, cr / none, 1.0]),
        ("cd 0.4",              [cd / none, cd / none, 1.0, 1.0, 1.0, 1.0, 1.0, cd / none, 1.0]),
        ("atk% 0.3",            [1.3, 1.3, 1.3, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]),
        ("be 0.3",              [1.0, 1.0, 1.0, 1.3, 1.3, 1.3, 1.3, 1.0, 1.0]),
        ("brkdmg 0.3",          [1.0, 1.0, 1.0, 1.3, 1.0, 1.0, 1.3, 1.0, 1.0]),
        ("elation 0.3",         [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.3, 1.0]),
        ("merry 0.3",           [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.3, 1.0]),
        ("vuln 0.3 to foes",    [1.3, 1.3, 1.3, 1.3, 1.3, 1.3, 1.3, 1.3, 1.0]),
        ("vuln.basic 0.3 to foes", [1.3, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]),
        ("vuln.dot 0.3 to foes", [1.0, 1.0, 1.3, 1.0, 1.3, 1.0, 1.0, 1.0, 1.0]),
        ("vuln.brk 0.3 to foes", [1.0, 1.0, 1.0, 1.3, 1.0, 1.0, 1.3, 1.0, 1.0]),
        ("vuln.ela 0.3 to foes", [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.3, 1.0]),
        ("defign 0.3",          [def, def, def, def, def, def, def, def, 1.0]),
        ("defign.brk 0.3",      [1.0, 1.0, 1.0, def, 1.0, 1.0, def, 1.0, 1.0]),
        ("defign.sb 0.3",       [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, def, 1.0, 1.0]),
        ("defign.dot 0.3",      [1.0, 1.0, def, 1.0, def, 1.0, 1.0, 1.0, 1.0]),
        ("pen 0.3",             [1.3, 1.3, 1.3, 1.3, 1.3, 1.3, 1.3, 1.3, 1.0]),
        ("resdown 0.3 to foes", [1.3, 1.3, 1.3, 1.3, 1.3, 1.3, 1.3, 1.3, 1.0]),
        ("mult.basic 0.3",      [1.3, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]),
        ("mult.dot 0.3",        [1.0, 1.0, 1.3, 1.0, 1.3, 1.0, 1.0, 1.0, 1.0]),
    ];
    let mut wrong = Vec::new();
    for kind in 0..9 {
        // Une rupture extrême exige qu'un kit l'autorise.
        let need = if kind == 6 { "pass sbreak 0.6;" } else { "" };
        let base = hit(kind, need);
        for (pass, want) in &table {
            let got = hit(kind, &format!("{need} pass {pass}")) / base;
            if (got - want[kind]).abs() > 1e-6 {
                wrong.push(format!("{pass} sur « {} » : ×{got:.4} au lieu de ×{:.4}", KINDS[kind], want[kind]));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Le multiplicateur de l'attaque ne change ni la rupture, ni son effet, ni la rupture extrême.
#[test]
fn la_rupture_ignore_le_multiplicateur_de_l_attaque() {
    for el in ["Physical", "Fire", "Ice", "Thunder", "Wind", "Quantum", "Imaginary"] {
        let with = |m: f64| blows(&format!("basic {{ hit one {m} atk el {el} t 100 }}\n pass sbreak 0.6; pass mult.basic 0.7"), 60.0, "break");
        let (a, b) = (with(0.3), with(2.9));
        assert!(!a.is_empty() && a == b, "{el} : {a:?} puis {b:?}");
    }
    let extra = |m: f64| blows(&format!("basic {{ hit one {m} atk el Fire t 100 }}\n pass sbreak 0.6"), 60.0, "super");
    assert!(!extra(0.3).is_empty() && extra(0.3) == extra(2.9));
}

/// Un kit qui inflige lui-même des dégâts de rupture y met son multiplicateur, l'élément,
/// la robustesse de la cible et parfois une limite à celle-ci.
#[test]
fn la_rupture_d_un_kit_a_son_multiplicateur() {
    let first = |act: &str, tough: f64| blows(&format!("basic {{ {act} }}"), tough, "break")[0];
    // Personnage quantique : 0,5 fois la base, comme la rupture normale au même élément.
    let (soft, hard) = (first("shatter one 1", 120.0), first("shatter one 1", 960.0));
    assert!((soft / hard - 1.5 / 8.5).abs() < 1e-9);
    assert!((first("shatter one 1.7", 960.0) / hard - 1.7).abs() < 1e-9);
    let real = first("hit one 0.0001 atk el Quantum t 100", 120.0);
    assert!((soft / real - 1.0).abs() < 1e-9, "{soft} {real}");
    // 160 points de fiche au plus : 480 en unités du jeu.
    assert!((first("shatter one 1 upto 160", 960.0) / hard - 4.5 / 8.5).abs() < 1e-9);
    assert!((first("shatter one 1 upto 160", 120.0) / soft - 1.0).abs() < 1e-9);
}

/// Les conditions sur la cible lisent le bon malus, pas n'importe lequel.
#[test]
fn les_conditions_lisent_le_bon_malus() {
    let gain = |setup: &str, cond: &str| {
        let shot = |pass: &str| blows(&format!("basic {{ {setup}; hit one 1 atk crit 0, 0 }}\n {pass}"), 6000.0, "atk")[0];
        (shot(&format!("pass dmg.basic {cond} ? 1 : 0")) / shot("") * 100.0).round() as u32
    };
    let burn = "dot one feu 0.1 atk el Fire dur 3";
    for (setup, cond, want) in [
        (burn, "dotof(tgt, Fire)", 200),
        (burn, "dotof(tgt, Thunder+Wind)", 100),
        (burn, "dotof(tgt, Physical+Fire)", 200),
        (burn, "tgt.slowed", 100),
        ("debuff one spd% -0.1 dur 2 id lent", "tgt.slowed", 200),
        ("debuff one spd% -0.1 dur 2 id lent", "tgt.defcut", 100),
        ("debuff one defdown 0 dur 2 id rien", "tgt.defcut", 100),
        ("debuff one def% -0.1 dur 2 id nu", "tgt.defcut", 200),
    ] {
        // La baisse de DÉF joue dans les deux mesures : seul le bonus compte ici.
        assert_eq!(gain(setup, cond), want, "{setup} / {cond}");
    }
}

/// Arbitrage d'anomalie : le compte à rebours du jeu donne 900 VA, 500 en Désespérance, et
/// la montée des dégâts commence à 500 VA, donc jamais en Désespérance.
#[test]
fn l_arbitrage_suit_le_compte_a_rebours_du_jeu() {
    let f = fixtures();
    let aa = f.rot.rotations.iter().find(|r| r.mode == "aa").unwrap();
    let (last, rest) = aa.nodes.split_last().unwrap();
    assert!(rest.iter().all(|n| n.first == 300.0 && n.limit == 900.0), "nœuds ordinaires");
    assert_eq!((last.first, last.limit), (300.0, 500.0), "Désespérance");
}

/// Robustesse : 0,9 tant que la barre tient, 1 sans barre ou en faille, sauf pour les dégâts réels.
#[test]
fn la_robustesse_touche_tout_sauf_les_degats_reels() {
    let up = 1.0 / 0.9;
    for (act, scale, want) in [
        ("hit one 1 atk", "atk", up),
        ("hit one 1 atk as add", "atk", up),
        ("dot one poison 1 atk el Fire dur 3", "atk", up),
        ("hit one 1 ela punch 100", "ela", up),
        ("hit one 1000 true", "true", 1.0),
    ] {
        let first = |tough: f64| blows(&format!("basic {{ {act} }}"), tough, scale)[0];
        assert!((first(0.0) / first(6000.0) - want).abs() < 1e-9, "{act}");
    }
    // La première part de l'attaque (30 %) vide la barre : sa rupture est à 0,9. Les 70 % qui
    // suivent, soit 210 de robustesse, donnent une rupture extrême de 210 / 30, à 1.
    let kit = "basic { hit one 0.0001 atk el Quantum t 100 }\n pass sbreak 1";
    let (brk, extra) = (blows(kit, 60.0, "break")[0], blows(kit, 60.0, "super")[0]);
    assert!((extra / brk - 7.0 / (0.5 * 0.9)).abs() < 1e-9, "{extra} {brk}");
}

/// Combat de 1500 VA avec les vrais kits, contre trois ennemis sans autre malus.
fn real(ids: &[(u32, u32)]) -> Outcome {
    let f = fixtures();
    let team: Vec<_> = ids
        .iter()
        .map(|&(character, eidolon)| {
            let b = Build { character, eidolon, level: 80, promotion: 6, traces: None, ..Default::default() };
            fighter(&f.data(), &b).unwrap()
        })
        .collect();
    let foes = (0..3).map(|_| foe(120.0)).collect();
    let fight = Fight {
        fiction: false,
        waves: vec![Wave { boost: [1.0; 2], chip: 0.0, horde: false, foes }],
        modes: Vec::new(),
        limit: 1500.0,
        first: 150.0,
        renew: false,
        minions: Vec::new(),
        guest_atk: 1.0,
        guest_spd: 1.0,
        book: None,
    };
    Sim::new(&fight, &team, &f.lib.names, Style::default(), true).run()
}

/// Ultime de Luciole : « augmente de 20 % les DGT de rupture que SAM inflige, jusqu'à la fin de
/// cette attaque ». Dans une équipe sans autre vulnérabilité, seules ses propres ruptures et
/// ruptures extrêmes en profitent : ni ses autres coups, ni la brûlure, ni les alliés.
#[test]
fn les_20_pour_cent_de_luciole_ne_servent_qu_a_elle() {
    // Luciole, Trailblazer Harmonie, Ruan Mei, Asta : tous infligent des dégâts de rupture.
    let o = real(&[(1310, 0), (8006, 0), (1303, 0), (1009, 0)]);
    // 17,5 % au niveau d'ultime supposé ici, 20 % au niveau 10.
    let bonus = 1.175;
    let (mut own, mut allies, mut burns) = (0, 0, 0);
    for (f, b) in o.film.iter().flat_map(|f| f.blows.iter().map(move |b| (f, b))) {
        let rupture = b.scale == "break" || b.scale == "super";
        let foe_turn = f.kind == "turn" && f.who >= 4;
        // Ses deux attaques renforcées ; hors de l'ultime, sa compétence n'a pas ce bonus.
        let assault = matches!(f.label.as_str(), "sam" | "samb");
        let want = if rupture && b.from == 0 && assault { bonus } else { 1.0 };
        if b.from < 4 {
            assert!((b.parts[6] - want).abs() < 1e-9, "{} de {} : {:?}", f.kind, f.who, b);
        }
        own += (want > 1.0) as u32;
        allies += (rupture && (1..4).contains(&b.from)) as u32;
        burns += (rupture && b.from == 0 && foe_turn) as u32;
    }
    assert!(own > 5 && allies > 5 && burns > 0, "{own} {allies} {burns}");
}

/// Eidolon 2 de Luciole : un tour supplémentaire par tour, jamais une suite sans fin.
#[test]
fn luciole_n_enchaine_pas_les_tours_supplementaires() {
    let o = real(&[(1310, 2), (8006, 0), (1303, 0), (1009, 0)]);
    let turns: Vec<usize> = o.film.iter().filter(|f| f.kind == "turn" && f.who == 0).map(|f| f.attack).collect();
    assert!(turns.contains(&1), "aucun tour supplémentaire");
    assert!(turns.windows(2).all(|w| w != [1, 1]), "{turns:?}");
}
