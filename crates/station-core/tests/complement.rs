use station_core::catalogue::{Catalogue, Pack};
use station_core::complement::Complement;
use station_core::sheets::{SheetPack, Sheets};

fn pack() -> Pack {
    serde_json::from_slice(include_bytes!("../../../src-tauri/catalogue/fr.json")).unwrap()
}
fn sheets() -> SheetPack {
    serde_json::from_slice(include_bytes!("../../../src-tauri/catalogue/fiches.json")).unwrap()
}
fn complement() -> Complement {
    Complement::from_json(include_bytes!("../../../src-tauri/catalogue/complement.json")).unwrap()
}

#[test]
fn additions_are_complete_and_usable() {
    let c = complement();
    let (mut p, mut s) = (pack(), sheets());
    c.fill_pack(&mut p);
    c.fill_sheets(&mut s);
    let cat = Catalogue::from_json(&serde_json::to_vec(&p).unwrap()).unwrap();
    let sheets = Sheets::from_json(&serde_json::to_vec(&s).unwrap()).unwrap();
    for x in &c.catalogue.characters {
        let sheet = sheets.character(x.id).unwrap();
        assert!(cat.character(x.id).is_some());
        assert_eq!((sheet.promotions.len(), sheet.base.eidolons.len()), (7, 6), "{}", x.name);
        assert!(cat.pack.paths.iter().any(|v| v.id == x.path), "voie de {}", x.name);
        assert!(cat.pack.elements.iter().any(|e| e.id == x.element), "élément de {}", x.name);
        for (item, _) in sheet.promotions.iter().flat_map(|p| &p.cost) {
            assert!(sheets.pack.items.iter().any(|i| i.id == *item), "objet {item} de {}", x.name);
        }
    }
    let total: u32 = cat.pack.achievement_series.iter().map(|s| s.count).sum();
    assert_eq!(total as usize, cat.pack.achievements.len());
    // Une seconde fusion n'ajoute rien.
    assert!(!c.fill_pack(&mut p) && !c.fill_sheets(&mut s));
}

#[test]
fn the_usual_source_wins_and_foreign_hosts_are_refused() {
    let mut c = complement();
    let mut p = pack();
    let first = p.characters[0].clone();
    let mut fake = first.clone();
    fake.name = "Autre nom".into();
    c.catalogue.characters.push(fake);
    c.fill_pack(&mut p);
    assert_eq!(p.characters.iter().find(|x| x.id == first.id).unwrap().name, first.name);
    assert_eq!(p.characters.iter().filter(|x| x.id == first.id).count(), 1);

    let mut raw = serde_json::to_value(complement()).unwrap();
    raw["images"]["icon/test.png"] = serde_json::json!(["https://exemple.org/x.png", "https://enka.network/ui/hsr/x.png"]);
    let c = Complement::from_json(&serde_json::to_vec(&raw).unwrap()).unwrap();
    assert_eq!(c.image_urls("icon/test.png"), ["https://enka.network/ui/hsr/x.png"]);
}

/// Le complément se vide quand la source habituelle rattrape son retard : le
/// catalogue embarqué doit alors suivre, sinon un personnage disparaît de l'app.
#[test]
fn nobody_falls_between_catalogue_and_additions() {
    let kits = station_core::kits::Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let mut p = pack();
    complement().fill_pack(&mut p);
    let lost: Vec<u32> = kits.pack.characters.iter().map(|k| k.id).filter(|id| p.characters.iter().all(|c| c.id != *id)).collect();
    assert!(lost.is_empty(), "personnages absents du catalogue : {lost:?}");
}
