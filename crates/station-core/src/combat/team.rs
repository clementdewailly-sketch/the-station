//! Joue une équipe contre un combat, en cherchant la meilleure façon de jouer.

use super::engine::{Outcome, Sim};
use super::lang::{Library, Role};
use super::setup::{Fight, Fighter, Style};

/// Résultat retenu pour une équipe.
#[derive(Debug, Clone)]
pub struct Played {
    pub style: Style,
    /// Essai représentatif (retard moyen des ennemis).
    pub outcome: Outcome,
    /// Valeur d'action moyenne pour tout vaincre.
    pub clear: f64,
    /// Écart entre le pire et le meilleur essai.
    pub spread: f64,
}

/// Retards des ennemis à leur arrivée : le vrai combat varie, on fait la moyenne.
const DELAYS: [f64; 3] = [0.8, 1.0, 0.6];

fn one(fight: &Fight, team: &[Fighter], lib: &Library, style: Style) -> Outcome {
    Sim::new(fight, team, &lib.names, style, false).run()
}

/// Joue l'équipe avec un style donné, sur plusieurs débuts de combat.
pub fn play_with(fight: &Fight, team: &[Fighter], lib: &Library, style: Style) -> Played {
    let runs: Vec<Outcome> = DELAYS.iter().map(|&d| one(fight, team, lib, Style { foe_delay: d, ..style })).collect();
    let t: Vec<f64> = runs.iter().map(|o| o.clear_time).collect();
    let clear = t.iter().sum::<f64>() / t.len() as f64;
    let spread = t.iter().copied().fold(0.0, f64::max) - t.iter().copied().fold(f64::MAX, f64::min);
    let outcome = runs.into_iter().next().unwrap_or_default();
    Played { style, outcome, clear, spread }
}

/// Façons de jouer à essayer pour une équipe.
fn styles(team: &[Fighter]) -> Vec<Style> {
    let mut carries: Vec<usize> = (0..team.len()).filter(|&i| team[i].role == Role::Dps).collect();
    if carries.is_empty() {
        carries = (0..team.len()).filter(|&i| team[i].role == Role::Sub).collect();
    }
    if carries.is_empty() {
        carries = (0..team.len()).collect();
    }
    let mut out = Vec::new();
    for c in carries {
        for reserve in [0.0, 1.0, 2.0] {
            for hold in [false, true] {
                out.push(Style { carry: c, reserve, hold, foe_delay: DELAYS[0] });
            }
        }
    }
    out
}

/// Cherche la meilleure façon de jouer, puis fait la moyenne des essais.
pub fn play(fight: &Fight, team: &[Fighter], lib: &Library) -> Option<Played> {
    let mut all: Vec<(f64, Style)> =
        styles(team).into_iter().map(|s| (one(fight, team, lib, s).clear_time, s)).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.iter()
        .take(2)
        .map(|(_, s)| play_with(fight, team, lib, *s))
        .min_by(|a, b| a.clear.total_cmp(&b.clear))
}
