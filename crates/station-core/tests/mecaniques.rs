//! Mécaniques vérifiées dans les scripts du jeu ou en vidéo, sur des combats figés.

mod commun;

use commun::*;
use station_core::combat::engine::Sim;
use station_core::combat::setup::fighter;

#[test]
fn bras_avant_le_boss() {
    use station_core::combat::builds;
    use station_core::kits::{Kits, Tier};
    let f = frozen();
    let book = f.rot.book.as_ref().unwrap();
    let lever = |id: u32| book.beasts[&id].lever;
    assert!(lever(401207604) && lever(401207704), "bras du Guide");
    assert!(!lever(3021022), "statue de l'Honneur");
    let d = f.data();
    let n = f.rot.rotations.iter().flat_map(|r| &r.nodes).find(|n| n.waves.iter().any(|w| w.foes.iter().any(|x| x.0 == 401403604))).unwrap();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let archer = fighter(&d, &builds::model(&d, kits.character(1015).unwrap(), Tier::Expert, None, 5.0).unwrap()).unwrap();
    let fight = f.rot.fight(n, None, &f.lib);
    let o = Sim::new(&fight, &[archer], &f.lib.names, station_core::combat::setup::Style::default(), true).run();
    let shot = o.film.iter().find(|x| x.label == "fleche").unwrap();
    let foe = |u: usize| shot.state.iter().find(|s| s.unit == u).unwrap().foe;
    let target = shot.blows.iter().find(|h| h.from == 0).unwrap().to;
    assert!([401207604, 401207704].contains(&foe(target)), "première flèche sur {}", foe(target));
}

#[test]
fn reve_fletri_des_allies() {
    use station_core::combat::builds;
    use station_core::kits::{Kits, Tier};
    let f = frozen();
    let d = f.data();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let team: Vec<_> = [1308, 1507, 1504, 1409]
        .iter()
        .map(|i| fighter(&d, &builds::model(&d, kits.character(*i).unwrap(), Tier::Expert, None, 5.0).unwrap()).unwrap())
        .collect();
    let n = &f.rot.rotations.iter().find(|r| r.id == 3022).unwrap().nodes[1];
    let fight = f.rot.fight(n, None, &f.lib);
    let o = Sim::new(&fight, &team, &f.lib.names, station_core::combat::setup::Style::default(), true).run();
    let energy = |x: &station_core::combat::engine::Frame| x.state.iter().find(|s| s.unit == 0).unwrap().energy;
    // Blade compte lui aussi ces attaques : sa réaction clôt chacune d'elles.
    let gained = o.film.windows(2).filter(|w| w[1].who == 1 && w[1].label == "plein" && energy(&w[1]) > energy(&w[0])).count();
    assert!(gained >= 40, "{gained} charges venues de Blade");
}

#[test]
fn crane_divin() {
    use station_core::combat::{builds, team};
    use station_core::kits::{Kits, Tier};
    let f = frozen();
    let d = f.data();
    let n = f.rot.rotations.iter().flat_map(|r| &r.nodes).find(|n| n.waves.iter().any(|w| w.foes.iter().any(|x| x.0 == 503501202))).unwrap();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let team: Vec<_> = [1501, 1502, 1506, 1503]
        .iter()
        .map(|i| fighter(&d, &builds::model(&d, kits.character(*i).unwrap(), Tier::Expert, None, 40.0).unwrap()).unwrap())
        .collect();
    let fight = f.rot.fight(n, None, &f.lib);
    // Mesuré en vidéo : la dernière forme a 2,35 fois les PV des deux premières.
    let foe = n.waves[0].foes.iter().find(|x| x.0 == 503501202).unwrap();
    assert!((fight.total_hp() / foe.1 - 4.35).abs() < 1e-6 && (f.rot.life(foe) / foe.1 - 4.35).abs() < 1e-6);
    let style = team::Bench::new(&fight, &f.lib).play(&team).unwrap().style;
    let (mut played, mut called) = (0, 0);
    for seed in 1..=12 {
        let o = Sim::new(&fight, &team, &f.lib.names, style, true).with_dice(seed).run();
        // Vu en vidéo : le combat s'ouvre avec un point de Panache par personnage d'Allégresse.
        assert!(o.film[0].punch >= 4.0, "{} de Panache", o.film[0].punch);
        // Vu en vidéo : « Restes corrompus » retire la moitié des PV à l'entrée, et rien ne les rend.
        let open = o.film.iter().find(|x| x.at > 0.0).unwrap();
        assert!(open.state.iter().filter(|s| s.foe == 0 && s.max_hp > 0.0).all(|s| s.hp < 0.6 * s.max_hp), "équipe entière au départ");
        // Vu en vidéo : une barre de PV vidée ramène aussitôt « Instant d'indulgence ».
        let full = o.film.iter().filter(|x| x.marks.iter().any(|m| m.0 == "soin" && m.2 > 0.3 * o.total_hp / 3.0));
        for x in full {
            called += o.film.iter().any(|y| y.label == "Instant d'indulgence" && y.at == x.at) as usize;
        }
        for x in o.film.iter().filter(|x| x.label == "Roulette du destin") {
            played += 1;
            let shots = x.marks.iter().filter(|m| m.0 == "touche").count();
            assert!(shots <= 5, "{shots} tirs");
        }
        let steps = || o.film.iter().flat_map(|x| &x.marks);
        let refills = steps().filter(|m| m.0 == "soin" && m.2 > 0.3 * o.total_hp / 3.0).count();
        assert!(!o.cleared || refills >= 1, "PV jamais refaits");
    }
    assert!(played > 0 && called > 0, "{played} roulettes, {called} rappels");
}

#[test]
fn ascension_de_l_allegresse() {
    use station_core::combat::{builds, team};
    use station_core::kits::{Kits, Tier};
    let f = frozen();
    let d = f.data();
    let n = f.rot.rotations.iter().flat_map(|r| &r.nodes).find(|n| n.waves.iter().any(|w| w.foes.iter().any(|x| x.0 == 503501202))).unwrap();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let team: Vec<_> = [8009, 1505, 1503, 1511]
        .iter()
        .map(|i| fighter(&d, &builds::model(&d, kits.character(*i).unwrap(), Tier::Expert, None, 40.0).unwrap()).unwrap())
        .collect();
    let fight = f.rot.fight(n, None, &f.lib);
    let style = team::Bench::new(&fight, &f.lib).play(&team).unwrap().style;
    let o = Sim::new(&fight, &team, &f.lib.names, style, true).run();
    let film: Vec<_> = o.film.iter().filter(|x| x.who < 4).collect();
    let ascended = film.windows(3).any(|w| {
        (w[0].kind, w[0].who, w[1].kind, w[1].who, w[2].kind, w[2].who) == ("ult", 0, "ela", 0, "ela", 3)
    });
    assert!(ascended, "l'ultime du Pionnier ne suit pas l'Ascension");
}
