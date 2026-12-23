//! Fiches détaillées embarquées : complètes et accordées au catalogue.

use station_core::catalogue::Catalogue;
use station_core::sheets::{promotion_for, Sheets};

fn sheets() -> Sheets {
    Sheets::from_json(include_bytes!("../../../src-tauri/catalogue/fiches.json")).unwrap()
}

#[test]
fn every_character_and_cone_has_a_sheet() {
    let s = sheets();
    let cat = Catalogue::from_json(include_bytes!("../../../src-tauri/catalogue/fr.json")).unwrap();
    for c in &cat.pack.characters {
        let sheet = s.character(c.id).unwrap_or_else(|| panic!("fiche absente : {} {}", c.id, c.name));
        for v in [Some(&sheet.base), sheet.enhanced.as_ref()].into_iter().flatten() {
            for kind in ["Normal", "BPSkill", "Ultra", "Talent"] {
                assert!(v.skills.iter().any(|k| k.kind == kind), "{} : {kind} absente", c.id);
            }
            assert_eq!(v.eidolons.len(), 6, "{}", c.id);
            assert_eq!(v.points.iter().filter(|p| p.is_stat()).count(), 10, "{}", c.id);
            for k in &v.skills {
                assert!(!k.desc.contains(['<', '\\']) && !k.desc.contains("series_ref"), "{} : {}", k.id, k.desc);
            }
        }
    }
    for c in &cat.pack.light_cones {
        assert_eq!(s.cone(c.id).unwrap().params.len(), 5, "{}", c.id);
    }
}

#[test]
fn base_stats_match_the_game() {
    let s = sheets();
    // Luciole au niveau 80, telle qu'affichée en jeu : 814 PV, 523 ATQ, 776 DÉF, 104 VIT.
    let f = s.character(1310).unwrap();
    let [hp, atk, def] = f.base_stats(80, 6).unwrap();
    assert_eq!((hp as u32, atk as u32, def as u32, f.speed as u32), (814, 523, 776, 104));
    assert_eq!([20, 21, 30, 31, 70, 71, 80].map(promotion_for), [0, 1, 1, 2, 5, 6, 6]);
}

#[test]
fn enhanced_versions_are_separate() {
    let s = sheets();
    let f = s.character(1310).unwrap();
    let e = f.enhanced.as_ref().unwrap();
    assert!(e.skills.iter().all(|k| k.id > 1_000_000) && f.base.skills.iter().all(|k| k.id < 1_000_000));
    // Cyrène a des compétences de mnémesprit au même préfixe, mais pas de version renforcée.
    let c = s.character(1415).unwrap();
    assert!(c.enhanced.is_none() && c.base.skills.iter().any(|k| k.kind == "MemospriteSkill"));
}
