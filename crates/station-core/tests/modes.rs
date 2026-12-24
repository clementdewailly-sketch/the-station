//! Paquet des modes embarqué : cohérent, et refusé s'il est abîmé.

use serde_json::Value;
use station_core::modes::check;

fn pack() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/catalogue/modes.json");
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn verdict(v: &Value) -> Result<(), String> {
    check(&serde_json::to_vec(v).unwrap()).map(|_| ()).map_err(|e| e.to_string())
}

#[test]
fn embedded_pack_is_valid() {
    assert_eq!(verdict(&pack()), Ok(()));
}

#[test]
fn damaged_packs_are_refused() {
    let damage = |f: &dyn Fn(&mut Value)| {
        let mut p = pack();
        f(&mut p);
        verdict(&p).unwrap_err()
    };
    assert!(damage(&|p| p["info"]["format"] = 99.into()).contains("format 99"));
    assert!(damage(&|p| p["currency"]["units"][0]["bonds"][0] = 1.into()).contains("synergies"));
    assert!(damage(&|p| p["currency"]["levels"][0]["odds"][0] = 1.into()).contains("boutique"));
    assert!(damage(&|p| p["universe"]["equations"][0]["needs"][0][0] = 1.into()).contains("équations"));
    assert!(check(b"{}").is_err());
}
