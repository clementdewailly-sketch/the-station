//! Forme d'une réponse : noms des champs et nature des valeurs, pour comprendre
//! une page qui a changé sans demander au joueur ses données.

use serde_json::Value;

/// Seuls champs dont la valeur est montrée : des réglages du jeu et des
/// niveaux, rien qui désigne le joueur.
const SHOWN: &[&str] = &[
    "property_type", "value", "times", "pos", "rarity", "level", "rank", "point_type", "is_activated", "is_rank_work",
    "is_preview", "maze_id", "schedule_id", "group_id", "star_num", "extra_star_num", "round_num", "is_fast",
    "is_tierce", "hard_mode", "boss_defeated", "has_data", "status", "base", "add", "final",
];

pub fn shape(v: &Value) -> String {
    let mut out = String::new();
    write(v, "", 0, &mut out);
    out
}

fn write(v: &Value, key: &str, depth: usize, out: &mut String) {
    match v {
        Value::Object(map) => {
            out.push('{');
            for (i, (k, v)) in map.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                // Un dictionnaire rangé par numéro : le premier suffit.
                if i > 0 && k.bytes().all(|b| b.is_ascii_digit()) {
                    out.push('…');
                    break;
                }
                out.push_str(k);
                out.push_str(": ");
                write(v, k, depth + 1, out);
            }
            out.push('}');
        }
        Value::Array(list) => {
            out.push_str(&format!("[{}", list.len()));
            if let Some(first) = list.first().filter(|_| depth < 12) {
                out.push_str(" × ");
                write(first, key, depth + 1, out);
            }
            out.push(']');
        }
        _ if SHOWN.contains(&key) && !v.is_null() => out.push_str(&v.to_string().chars().take(24).collect::<String>()),
        Value::String(_) => out.push_str("texte"),
        Value::Number(_) => out.push_str("nombre"),
        Value::Bool(_) => out.push_str("oui/non"),
        Value::Null => out.push_str("vide"),
    }
}
