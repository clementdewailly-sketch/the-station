//! Boss du moment, mis en forme pour l'interface.

use serde::Serialize;

use super::lang::{Kind, Library};
use super::rotations::{server_time, Node, Rotations, RotationsInfo, Text};

const MODES: [&str; 4] = ["moc", "pf", "as", "aa"];

#[derive(Serialize)]
pub struct FoeView {
    pub id: u32,
    pub name: String,
    pub icon: String,
    pub rank: u8,
    /// PV de la première phase, puis de toutes.
    pub hp: f64,
    pub life: f64,
    pub phases: u32,
    pub speed: f64,
    /// Robustesse telle qu'affichée en jeu ; 0 si l'ennemi a une barre spéciale.
    pub toughness: f64,
    pub weak: Vec<u8>,
    pub res: [f64; 7],
    pub abilities: Vec<Text>,
    /// Règles de l'ennemi que la simulation ne reproduit pas encore ; absent si
    /// elle ne connaît pas du tout son comportement.
    pub gaps: Option<usize>,
}

#[derive(Serialize)]
pub struct EffectView {
    pub id: u32,
    pub name: String,
    pub desc: String,
    pub params: Vec<f64>,
    /// Faux si l'effet est affiché mais pas compté dans la simulation.
    pub simulated: bool,
    pub note: Option<String>,
}

#[derive(Serialize)]
pub struct NodeView {
    pub name: String,
    pub level: u32,
    pub advised: Vec<u8>,
    pub goal: f64,
    pub first: f64,
    pub effects: Vec<EffectView>,
    pub choices: Vec<EffectView>,
    pub waves: Vec<Vec<FoeView>>,
    pub hp: f64,
}

#[derive(Serialize)]
pub struct ModeView {
    pub mode: String,
    pub id: u32,
    pub name: String,
    /// Secondes UTC ; absents si la source ne donne pas les dates.
    pub begin: Option<i64>,
    pub end: Option<i64>,
    pub nodes: Vec<NodeView>,
    /// Combats qui se partagent les personnages, à partir du premier.
    pub distinct: usize,
}

#[derive(Serialize)]
pub struct CombatView {
    pub info: RotationsInfo,
    pub modes: Vec<ModeView>,
    /// Personnages que la simulation sait jouer.
    pub covered: Vec<u32>,
}

/// L'échec et mat de l'Arbitrage laisse reprendre les personnages des Cavaliers.
pub fn distinct(mode: &str, nodes: usize) -> usize {
    if mode == "aa" {
        nodes.min(3)
    } else {
        nodes
    }
}

/// Rotations en cours. Celles qui n'ont pas commencé ne sortent pas d'ici.
pub fn view(rotations: &Rotations, library: &Library, now: i64, offset: i64) -> CombatView {
    let effect = |id: &u32| {
        let e = rotations.effects.get(id)?;
        let script = library.scripts.get(&(Kind::Mode, *id));
        Some(EffectView {
            id: *id,
            name: e.name.clone(),
            desc: e.desc.clone(),
            params: e.params.clone(),
            simulated: script.is_some(),
            note: script.and_then(|s| s.notes.first().cloned()),
        })
    };
    let node = |n: &Node| {
        let waves: Vec<Vec<FoeView>> = n
            .waves
            .iter()
            .map(|w| {
                w.foes
                    .iter()
                    .filter_map(|f| {
                        let m = rotations.monsters.get(&f.0)?;
                        Some(FoeView {
                            id: f.0,
                            name: m.name.clone(),
                            icon: m.icon.clone(),
                            rank: m.rank,
                            hp: f.1,
                            life: rotations.life(f),
                            phases: m.phases.max(1),
                            speed: f.3,
                            toughness: f.4 / 3.0,
                            weak: m.weak.clone(),
                            res: m.res,
                            abilities: m.abilities.clone(),
                            gaps: rotations.book.as_ref().and_then(|b| b.beasts.get(&f.0)).map(|b| b.gaps.len()),
                        })
                    })
                    .collect()
            })
            .collect();
        NodeView {
            name: n.name.clone(),
            level: n.level,
            advised: n.advised.clone(),
            goal: n.goal,
            first: n.first,
            effects: n.effects.iter().filter_map(effect).collect(),
            choices: n.choices.iter().filter_map(effect).collect(),
            hp: waves.iter().flatten().map(|f| f.life).sum(),
            waves,
        }
    };
    let modes = MODES
        .iter()
        .filter_map(|m| rotations.current(m, now, offset))
        .map(|r| ModeView {
            mode: r.mode.clone(),
            id: r.id,
            name: r.name.clone(),
            begin: r.begin.as_deref().and_then(|b| server_time(b, offset)),
            end: r.end.as_deref().and_then(|e| server_time(e, offset)),
            distinct: distinct(&r.mode, r.nodes.len()),
            nodes: r.nodes.iter().map(node).collect(),
        })
        .collect();
    let mut covered: Vec<u32> = library
        .scripts
        .iter()
        .filter(|((k, _), _)| *k == Kind::Character)
        .map(|((_, id), _)| *id)
        .collect();
    covered.sort_unstable();
    CombatView { info: rotations.info.clone(), modes, covered }
}
