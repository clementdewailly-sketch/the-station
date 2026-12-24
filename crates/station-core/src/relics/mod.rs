//! Optimisation des reliques : note de chaque relique, meilleure répartition
//! entre les personnages, quoi garder, monter ou recycler, où farmer.
//!
//! - [`value`] : ce que vaut une relique pour un personnage, d'après son kit ;
//! - [`dist`] : ce que le hasard peut encore donner ;
//! - [`assign`] : qui porte quoi ;
//! - [`farm`] : où dépenser son énergie.
//!
//! Les conseils sont tirés des kits (poids des sous-stats, ensembles, stats
//! visées) et non d'un combat simulé : ils classent bien les reliques entre
//! elles, mais un écart d'un ou deux points ne veut rien dire.

pub mod assign;
pub mod dist;
pub mod farm;
pub mod value;

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

pub use crate::combat::builds::{SLOTS, SUBS};
use crate::catalogue::{Catalogue, Slot};
use crate::combat::setup::{Build, Data};
use crate::enka::{main_value, sub_value, Relic, Stat, SubStat};
use crate::error::{Error, Result};
use crate::kits::Kits;
use assign::{Pool, Worn};
use farm::{Aim, Craft, Place};
use value::{Profile, Rank, Rel};

/// Relique du joueur, portée ou non.
#[derive(Debug, Clone)]
pub struct Piece {
    pub id: String,
    pub owner: Option<u32>,
    pub set_id: u32,
    pub slot: Slot,
    pub rarity: u8,
    pub level: u32,
    pub main: String,
    pub subs: Vec<(String, f64)>,
}

/// Tout ce qu'il faut savoir du compte.
pub struct Account {
    /// Personnages du joueur (niveau, cône, traces).
    pub builds: Vec<Build>,
    pub pieces: Vec<Piece>,
    /// Place choisie par le joueur pour certains personnages.
    pub ranks: HashMap<u32, Rank>,
    /// Personnages vus dans ses équipes : un peu plus importants.
    pub played: HashSet<u32>,
}

/// Que faire d'une relique.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// À donner à un autre personnage.
    Give,
    /// À sa place.
    Keep,
    /// À monter : elle a de bonnes chances de servir.
    Level,
    /// Portée faute de mieux.
    Replace,
    /// Bonne relique sans porteur pour l'instant.
    Reserve,
    /// Ne sert à personne.
    Salvage,
}

/// Une relique vue par un personnage.
#[derive(Debug, Clone, Serialize)]
pub struct Fit {
    pub id: u32,
    /// Note sur 100, telle qu'elle est puis en moyenne une fois montée.
    pub note: f64,
    pub full: f64,
    pub main_ok: bool,
    pub set_ok: bool,
    /// Probabilité qu'une fois montée elle batte ce qu'il porte (1 pour son porteur).
    pub chance: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Judged {
    pub id: String,
    pub owner: Option<u32>,
    pub verdict: Verdict,
    /// Personnage concerné par le conseil.
    pub to: Option<u32>,
    /// À monter après l'avoir donnée.
    pub unfinished: bool,
    /// Le personnage concerné n'est pas encore dans le compte.
    pub later: bool,
    /// Pour son porteur, s'il y en a un.
    pub worn: Option<Fit>,
    /// Personnages à qui elle va le mieux.
    pub best: Vec<Fit>,
    /// Sous-stats dont les améliorations comptent, pour le personnage concerné.
    pub watch: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Change {
    pub slot: Slot,
    pub relic: String,
    /// Porteur actuel ; vide si elle n'est portée par personne.
    pub from: Option<u32>,
    /// Relique remplacée.
    pub old: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CharReport {
    pub id: u32,
    pub rank: Rank,
    /// Équipement sur 100, avant et après la répartition.
    pub now: f64,
    pub after: f64,
    pub changes: Vec<Change>,
    /// Ensembles visés.
    pub sets: Vec<u32>,
    pub ornament: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub characters: Vec<CharReport>,
    /// Personnages dont aucune relique n'est connue : laissés de côté.
    pub unknown: Vec<u32>,
    pub relics: Vec<Judged>,
    pub places: Vec<Place>,
    pub crafts: Vec<Craft>,
}

/// En dessous de cette note, une relique montée mérite d'être remplacée.
const WEAK: f64 = 35.0;
/// À partir de cette note, une relique sans porteur mérite d'être gardée.
const GOOD: f64 = 60.0;
/// Hors des ensembles du personnage, elle peut encore servir de pièce libre.
const GOOD_OFF_SET: f64 = 75.0;
/// Pour un personnage pas encore obtenu.
const GREAT: f64 = 85.0;
/// Probabilité à partir de laquelle monter une relique vaut l'investissement.
const WORTH_LEVELING: f64 = 0.2;
/// Même chose hors des ensembles du personnage : il faut presque être sûr.
const WORTH_OFF_SET: f64 = 0.5;

fn weight(level: u32, rank: Rank, played: bool) -> f64 {
    let base = match level {
        70.. => 1.0,
        60..=69 => 0.7,
        40..=59 => 0.35,
        _ => 0.15,
    };
    match rank {
        Rank::First => 4.0,
        Rank::Donor => 0.02,
        _ if played => base * 1.4,
        _ => base,
    }
}

/// Compte préparé pour le calcul.
struct Prepared {
    chars: Vec<Profile>,
    unknown: Vec<u32>,
    /// Personnages que le joueur n'a pas, ou dont on ne connaît pas les reliques.
    absent: Vec<Profile>,
    rels: Vec<Rel>,
    start: Vec<Worn>,
    rolls: [f64; 12],
}

fn rel_of(cat: &Catalogue, rolls: &[f64; 12], p: &Piece) -> Rel {
    Rel::new(cat, rolls, p.set_id, p.slot, p.rarity, p.level, &p.main, &p.subs)
}

fn prepare(d: &Data, kits: &Kits, a: &Account) -> Prepared {
    let rolls = value::roll_values(d.catalogue);
    let bonus = value::set_stats(d.library);
    let mut dressed: HashSet<u32> = a.pieces.iter().filter_map(|p| p.owner).collect();
    dressed.extend(a.ranks.iter().filter(|r| *r.1 == Rank::First).map(|r| r.0));
    let mut chars = Vec::new();
    let mut unknown = Vec::new();
    for b in &a.builds {
        let Some(k) = kits.character(b.character) else { continue };
        if !dressed.contains(&b.character) {
            unknown.push(b.character);
            continue;
        }
        let Some(mut p) = Profile::new(d, k, b, &bonus, &rolls) else { continue };
        p.rank = a.ranks.get(&b.character).copied().unwrap_or_default();
        p.weight = weight(b.level, p.rank, a.played.contains(&b.character));
        chars.push(p);
    }
    let known: HashSet<u32> = chars.iter().map(|c| c.id).collect();
    let absent = kits
        .pack
        .characters
        .iter()
        // Le Pionnier a deux identifiants par voie : inutile de le compter deux fois.
        .filter(|k| !known.contains(&k.id) && k.id < 8000)
        .filter_map(|k| {
            let b = Build { character: k.id, level: 80, promotion: 6, ..Default::default() };
            Profile::new(d, k, &b, &bonus, &rolls)
        })
        .collect();
    let rels: Vec<Rel> = a.pieces.iter().map(|p| rel_of(d.catalogue, &rolls, p)).collect();
    let start = chars
        .iter()
        .map(|c| {
            let mut w: Worn = [None; 6];
            for (i, p) in a.pieces.iter().enumerate().filter(|(_, p)| p.owner == Some(c.id)) {
                w[p.slot as usize] = Some(i);
            }
            w
        })
        .collect();
    Prepared { chars, unknown, absent, rels, start, rolls }
}

fn aims<'a>(p: &'a Prepared, worn: &[Worn]) -> Vec<Aim<'a>> {
    p.chars.iter().zip(worn).map(|(c, w)| Aim::new(c, w.map(|r| r.map(|r| &p.rels[r])))).collect()
}

/// Une relique vue par un personnage qui porte `aim`.
fn fit(aim: &Aim, r: &Rel) -> Fit {
    let c = aim.who;
    let set_ok = c.wanted.contains(&r.set);
    // Ce qu'il manque en sous-stats pour battre la relique en place.
    let bar = aim.have(r.slot) + 0.3 - aim.credit(r.slot, r.set) - c.main_value(r);
    let have = c.useful(&r.now);
    let chance = if r.left == 0 {
        (have > bar) as u8 as f64
    } else {
        onward(c, r, have).above(bar)
    };
    Fit {
        id: c.id,
        note: c.note(r, have),
        full: c.note(r, c.useful(&r.full)),
        main_ok: c.main_ok(r.slot, &r.main),
        set_ok,
        chance,
    }
}

fn onward(c: &Profile, r: &Rel, have: f64) -> dist::Dist {
    dist::onward(&c.weights, value::sub_index(&r.main), &r.lines, have, r.left, r.scale)
}

/// Ce qui classe les personnages à qui proposer une relique.
fn appeal(f: &Fit) -> f64 {
    f.full * if f.set_ok { 1.0 } else { 0.7 } * if f.main_ok { 1.0 } else { 0.6 }
}

/// Sous-stats de la relique qui comptent vraiment pour le personnage.
fn watch(c: &Profile, r: &Rel) -> Vec<String> {
    let mut w: Vec<usize> = r.lines.iter().copied().filter(|i| c.weights[*i] >= 0.5).collect();
    w.sort_by(|a, b| c.weights[*b].total_cmp(&c.weights[*a]));
    w.into_iter().map(|i| SUBS[i].to_string()).collect()
}

/// Juge une relique. `aims` : ce que chacun porte dans la répartition
/// conseillée, `before` : ce qu'il porte aujourd'hui, `after` : le porteur conseillé.
fn judge(p: &Prepared, aims: &[Aim], before: &[Aim], piece: &Piece, r: &Rel, after: Option<usize>) -> Judged {
    let owner = piece.owner.and_then(|o| p.chars.iter().position(|c| c.id == o));
    let mut fits: Vec<(usize, Fit)> = aims
        .iter()
        .enumerate()
        .filter(|(_, a)| a.who.rank != Rank::Donor)
        // Son futur porteur la compare à ce qu'il porte aujourd'hui, pas à elle-même.
        .map(|(i, a)| (i, fit(if after == Some(i) { &before[i] } else { a }, r)))
        .collect();
    fits.sort_by(|a, b| appeal(&b.1).total_cmp(&appeal(&a.1)).then(a.0.cmp(&b.0)));
    let unfinished = r.left > 0;
    let worn = owner.map(|o| Fit { chance: 1.0, ..fit(&aims[o], r) });

    let mut later = false;
    let (verdict, to) = match after {
        Some(c) if owner != Some(c) => (Verdict::Give, Some(p.chars[c].id)),
        Some(c) => {
            let f = worn.as_ref().expect("porteur connu");
            let to = Some(p.chars[c].id);
            // Un personnage laissé de côté : inutile d'y investir.
            let idle = p.chars[c].weight < 0.3;
            if f.full < WEAK && !idle {
                (Verdict::Replace, to)
            } else if unfinished && !idle {
                (Verdict::Level, to)
            } else {
                (Verdict::Keep, to)
            }
        }
        // Portée par un personnage dont on ne connaît pas le kit.
        None if piece.owner.is_some() && owner.is_none() => (Verdict::Keep, piece.owner),
        None => {
            let level = fits
                .iter()
                .filter(|(i, f)| {
                    let bar = if f.set_ok { WORTH_LEVELING } else { WORTH_OFF_SET };
                    let c = &p.chars[*i];
                    unfinished && f.main_ok && f.chance >= bar && c.weight >= 0.5 && c.rank != Rank::Locked
                })
                .max_by(|a, b| (a.1.chance * p.chars[a.0].weight).total_cmp(&(b.1.chance * p.chars[b.0].weight)));
            let good = |f: &Fit, bar: f64| f.set_ok && f.main_ok && f.full >= bar;
            if let Some((_, f)) = level {
                (Verdict::Level, Some(f.id))
            } else if let Some((_, f)) = fits.iter().find(|(_, f)| good(f, GOOD) || (f.main_ok && f.full >= GOOD_OFF_SET)) {
                (Verdict::Reserve, Some(f.id))
            } else {
                let absent = p
                    .absent
                    .iter()
                    .map(|c| fit(&Aim::new(c, [None; 6]), r))
                    .filter(|f| good(f, if p.unknown.contains(&f.id) { GOOD } else { GREAT }))
                    // D'abord un personnage déjà obtenu.
                    .max_by(|a, b| {
                        let owned = |f: &Fit| p.unknown.contains(&f.id);
                        owned(a).cmp(&owned(b)).then(a.full.total_cmp(&b.full))
                    });
                later = absent.as_ref().is_some_and(|f| !p.unknown.contains(&f.id));
                match absent {
                    Some(f) => (Verdict::Reserve, Some(f.id)),
                    None => (Verdict::Salvage, None),
                }
            }
        }
    };
    let target = to.and_then(|id| p.chars.iter().chain(&p.absent).find(|c| c.id == id));
    let mut best: Vec<Fit> = fits.into_iter().map(|f| f.1).filter(|f| f.full >= 20.0).take(4).collect();
    // Le personnage conseillé vient toujours en premier.
    if let Some(i) = to.and_then(|id| p.chars.iter().position(|c| c.id == id)) {
        let at = best.iter().position(|f| f.id == p.chars[i].id);
        let f = match at {
            Some(at) => best.remove(at),
            None => fit(if after == Some(i) { &before[i] } else { &aims[i] }, r),
        };
        best.insert(0, f);
        best.truncate(4);
    }
    Judged {
        id: piece.id.clone(),
        owner: piece.owner,
        verdict,
        to,
        unfinished,
        later,
        worn,
        best,
        watch: target.map(|c| watch(c, r)).unwrap_or_default(),
    }
}

/// Analyse complète d'un compte.
pub fn report(d: &Data, kits: &Kits, a: &Account) -> Report {
    let p = prepare(d, kits, a);
    let pool = Pool::new(&p.chars, &p.rels);
    let after = pool.solve(&p.start);
    let mut owner: Vec<Option<usize>> = vec![None; p.rels.len()];
    for (c, w) in after.iter().enumerate() {
        for r in w.iter().flatten() {
            owner[*r] = Some(c);
        }
    }
    let before = aims(&p, &p.start);
    let aims = aims(&p, &after);
    let relics = a.pieces.iter().zip(&p.rels).enumerate().map(|(i, (x, r))| judge(&p, &aims, &before, x, r, owner[i])).collect();

    let mut characters: Vec<CharReport> = p
        .chars
        .iter()
        .enumerate()
        .map(|(c, x)| {
            let changes = (0..6)
                .filter(|s| after[c][*s] != p.start[c][*s])
                .filter_map(|s| {
                    let r = after[c][s]?;
                    Some(Change {
                        slot: SLOTS[s],
                        relic: a.pieces[r].id.clone(),
                        from: a.pieces[r].owner,
                        old: p.start[c][s].map(|o| a.pieces[o].id.clone()),
                    })
                })
                .collect();
            CharReport {
                id: x.id,
                rank: x.rank,
                now: x.score(pool.value(c, &p.start[c])),
                after: x.score(pool.value(c, &after[c])),
                changes,
                sets: aims[c].sets.clone(),
                ornament: aims[c].ornament,
            }
        })
        .collect();
    characters.sort_by(|a, b| (b.after - b.now).total_cmp(&(a.after - a.now)).then(a.id.cmp(&b.id)));
    let hunting: Vec<Aim> = aims.into_iter().filter(|a| a.who.weight >= 0.3).collect();
    Report {
        characters,
        unknown: p.unknown.clone(),
        relics,
        places: farm::places(d.catalogue, &kits.pack.farms, &hunting),
        crafts: farm::crafts(&hunting, 6),
    }
}

/// Juge une relique que l'app ne connaît pas encore, sans refaire la répartition.
pub fn judge_one(d: &Data, kits: &Kits, a: &Account, piece: &Piece) -> Judged {
    let p = prepare(d, kits, a);
    let aims = aims(&p, &p.start);
    let r = rel_of(d.catalogue, &p.rolls, piece);
    let mut j = judge(&p, &aims, &aims, piece, &r, None);
    // Déjà montée et meilleure que ce que porte quelqu'un : à lui donner.
    if !j.unfinished {
        let taker = p
            .chars
            .iter()
            .zip(&aims)
            .filter(|(c, _)| c.rank != Rank::Locked && c.weight >= 0.3)
            .map(|(c, a)| {
                let gain = c.alone(&r) + a.credit(r.slot, r.set) - a.have(r.slot);
                (gain * c.weight, gain, a)
            })
            .filter(|x| x.1 > 0.5)
            .max_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, _, aim)) = taker {
            j.verdict = Verdict::Give;
            j.to = Some(aim.who.id);
            j.later = false;
            j.watch = Vec::new();
            j.best.retain(|f| f.id != aim.who.id);
            j.best.insert(0, fit(aim, &r));
            j.best.truncate(4);
        }
    }
    j
}

/// Note de chaque relique portée par un personnage, pour sa page.
pub fn notes(d: &Data, kits: &Kits, build: &Build, pieces: &[Piece]) -> Vec<(String, Fit)> {
    let rolls = value::roll_values(d.catalogue);
    let Some(p) = kits
        .character(build.character)
        .and_then(|k| Profile::new(d, k, build, &value::set_stats(d.library), &rolls))
    else {
        return Vec::new();
    };
    let aim = Aim::new(&p, [None; 6]);
    pieces.iter().map(|x| (x.id.clone(), fit(&aim, &rel_of(d.catalogue, &rolls, x)))).collect()
}

// ---------------------------------------------------------------------------
// Saisie à la main
// ---------------------------------------------------------------------------

/// Relique recopiée depuis l'écran du jeu. Les pourcentages sont en fraction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelicInput {
    pub set_id: u32,
    pub slot: Slot,
    pub rarity: u8,
    pub level: u32,
    pub main: String,
    pub subs: Vec<(String, f64)>,
}

/// Vérifie une saisie et retrouve les jets de chaque sous-stat : une valeur que
/// le jeu ne peut pas afficher est refusée, avec la raison.
pub fn from_input(cat: &Catalogue, x: &RelicInput) -> Result<Relic> {
    let bad = |m: String| Error::Invalid(m);
    let piece = cat
        .pack
        .relics
        .iter()
        .find(|p| p.set_id == x.set_id && p.slot == x.slot && p.rarity == x.rarity)
        .ok_or_else(|| bad("cette pièce n'existe pas dans cet ensemble".into()))?;
    if x.level > piece.max_level as u32 {
        return Err(bad(format!("le niveau maximal est +{} pour une relique {}★", piece.max_level, x.rarity)));
    }
    let main = cat
        .pack
        .main_affixes
        .iter()
        .find(|g| g.id == piece.main_group)
        .and_then(|g| g.affixes.iter().find(|a| a.property == x.main))
        .ok_or_else(|| bad("cette stat principale n'existe pas à cet emplacement".into()))?;
    let start = (x.rarity as u32).saturating_sub(1);
    let ups = x.level / 3;
    // Une relique arrive avec une sous-stat de moins, ou au complet.
    let (few, many) = ((start.saturating_sub(1) + ups).min(4), (start + ups).min(4));
    let n = x.subs.len() as u32;
    if n < few || n > many {
        return Err(bad(if few == many {
            format!("une relique {}★ à +{} a {few} sous-stats", x.rarity, x.level)
        } else {
            format!("une relique {}★ à +{} a {few} ou {many} sous-stats", x.rarity, x.level)
        }));
    }
    let group = cat.pack.sub_affixes.iter().find(|g| g.id == piece.sub_group);
    let mut options = Vec::with_capacity(4);
    for (i, (property, shown)) in x.subs.iter().enumerate() {
        if *property == x.main || x.subs[..i].iter().any(|s| s.0 == *property) {
            return Err(bad("la même stat apparaît deux fois".into()));
        }
        let a = group
            .and_then(|g| g.affixes.iter().find(|a| a.property == *property))
            .ok_or_else(|| bad("sous-stat inconnue".into()))?;
        // Le jeu coupe après la première décimale (l'unité pour les valeurs fixes).
        let unit = match property.as_str() {
            "HPDelta" | "AttackDelta" | "DefenceDelta" => 1.0,
            "SpeedDelta" if shown.fract() == 0.0 => 1.0,
            "SpeedDelta" => 0.1,
            _ => 0.001,
        };
        let fits: Vec<(u32, u32)> = (1..=6)
            .flat_map(|r| (0..=a.step_num.max(1) * r).map(move |s| (r, s)))
            .filter(|(r, s)| {
                let v = sub_value(a.base, a.step, *r, *s);
                v >= shown - unit * 0.05 && v < shown + unit * 1.02
            })
            .collect();
        if fits.is_empty() {
            return Err(Error::Invalid(format!("sous-stat n° {} : cette valeur n'existe pas en jeu, vérifie-la", i + 1)));
        }
        options.push((a, fits));
    }
    // Total de jets possible : ceux de départ, plus un tous les trois niveaux.
    let totals = (start.saturating_sub(1) + ups).max(n)..=start + ups;
    let mut best: Option<(f64, Vec<(u32, u32)>)> = None;
    let mut stack: Vec<Vec<(u32, u32)>> = vec![Vec::new()];
    while let Some(got) = stack.pop() {
        if got.len() < options.len() {
            for o in &options[got.len()].1 {
                let mut next = got.clone();
                next.push(*o);
                stack.push(next);
            }
            continue;
        }
        if !totals.contains(&got.iter().map(|g| g.0).sum()) {
            continue;
        }
        // La combinaison la plus ordinaire : paliers proches de la moyenne.
        let odd: f64 = got.iter().map(|(r, s)| (*s as f64 - *r as f64).powi(2) / *r as f64).sum();
        if best.as_ref().is_none_or(|b| odd < b.0) {
            best = Some((odd, got));
        }
    }
    let (_, got) = best.ok_or_else(|| {
        bad(format!("ces sous-stats ne vont pas avec une relique {}★ à +{} : vérifie le niveau et les valeurs", x.rarity, x.level))
    })?;
    Ok(Relic {
        piece_id: piece.id,
        set_id: x.set_id,
        slot: x.slot,
        rarity: x.rarity,
        level: x.level,
        main: Stat { property: x.main.clone(), value: main_value(main.base, main.step, x.level) },
        subs: options
            .iter()
            .zip(got)
            .map(|((a, _), (rolls, steps))| SubStat {
                property: a.property.clone(),
                value: sub_value(a.base, a.step, rolls, steps),
                rolls,
                steps,
            })
            .collect(),
    })
}

/// Relique lue ou saisie, sous la forme utilisée par le calcul.
impl Piece {
    pub fn of(id: String, owner: Option<u32>, r: &Relic) -> Self {
        Self {
            id,
            owner,
            set_id: r.set_id,
            slot: r.slot,
            rarity: r.rarity,
            level: r.level,
            main: r.main.property.clone(),
            subs: r.subs.iter().map(|s| (s.property.clone(), s.value)).collect(),
        }
    }
}
