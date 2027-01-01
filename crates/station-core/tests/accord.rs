//! `combat.txt` (ce que le simulateur joue) contre `reference.json` (ce que le jeu fait).
//!
//! Chaque bonus ou malus écrit dans l'un est cherché dans l'autre : même facteur, même montant,
//! mêmes types de dégâts, même bénéficiaire, même durée. Un écart doit être corrigé, ou expliqué
//! dans `accord-ecarts.txt` ; un écart nouveau fait échouer l'essai, une explication devenue
//! inutile aussi.

mod commun;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use commun::*;
use serde_json::Value;
use station_core::combat::builds;
use station_core::combat::lang::{tag, Block, Entity, Expr, Func, Kind, Mask, Mod, Op, Script, Sel, Stat, Stmt, Who};
use station_core::combat::engine::Statics;
use station_core::combat::setup::{fighter, ConeRef, Data};
use station_core::kits::{Kits, Tier};

/// À qui profite un effet : au porteur seul, à d'autres que lui, ou à toute l'équipe parce que
/// l'ennemi le porte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum For {
    Own,
    Team,
    Foe,
}

#[derive(Debug, Clone)]
struct Effect {
    /// Noms du facteur dans la base qui peuvent dire la même chose.
    names: Vec<&'static str>,
    label: String,
    values: Vec<f64>,
    who: BTreeSet<For>,
    /// Types de dégâts et éléments ; vide : tous.
    kinds: BTreeSet<String>,
    turns: Vec<f64>,
    /// Ne fait pas un écart à lui seul : il montre seulement que le simulateur a bien l'effet.
    quiet: bool,
}

const LIMIT: usize = 200;

fn put(out: &mut Vec<f64>, x: f64) {
    if x.is_finite() && out.len() < LIMIT && !out.iter().any(|y| (y - x).abs() < 1e-9) {
        out.push(x);
    }
}

/// Montants que l'expression peut prendre : chaque branche, chaque statistique et chaque compteur
/// comptés pour 1. Les nombres écrits y sont aussi (un taux de conversion, un plafond).
fn amounts(e: &Expr) -> Vec<f64> {
    fn go(e: &Expr, atoms: &mut Vec<f64>) -> Vec<f64> {
        let mut out = Vec::new();
        match e {
            Expr::Num(x) => {
                put(atoms, *x);
                put(&mut out, *x);
            }
            Expr::Bin(op, a, b) => {
                let compare = matches!(op, Op::Lt | Op::Le | Op::Gt | Op::Ge | Op::Eq | Op::Ne | Op::And | Op::Or);
                if compare {
                    return vec![1.0, 0.0];
                }
                let (a, b) = (go(a, atoms), go(b, atoms));
                for x in &a {
                    for y in &b {
                        put(&mut out, match op {
                            Op::Add => x + y,
                            Op::Sub => x - y,
                            Op::Mul => x * y,
                            _ => x / y,
                        });
                    }
                }
            }
            Expr::Fn2(_, a, b) => {
                go(a, atoms).into_iter().chain(go(b, atoms)).for_each(|x| put(&mut out, x));
            }
            Expr::If(_, a, b) => go(a, atoms).into_iter().chain(go(b, atoms)).for_each(|x| put(&mut out, x)),
            Expr::Not(_) => return vec![1.0, 0.0],
            Expr::Call(Func::Floor, ..) => out.push(1.0),
            _ => out.push(1.0),
        }
        out
    }
    let mut atoms = Vec::new();
    let mut out = go(e, &mut atoms);
    atoms.into_iter().filter(|x| *x != 1.0).for_each(|x| put(&mut out, x));
    out.retain(|x| x.abs() > 1e-9);
    out
}

/// L'effet ne vaut que si le porteur est lui-même l'auteur du coup.
fn own_only(e: &Expr) -> bool {
    match e {
        Expr::Call(Func::Same, a, _) => matches!(a, Who::Src | Who::U | Who::Me),
        Expr::Bin(Op::And, a, b) => own_only(a) || own_only(b),
        _ => false,
    }
}

fn names(s: Stat) -> Vec<&'static str> {
    match s {
        Stat::Atk => vec!["atk", "atk.conv"],
        Stat::AtkP => vec!["atk%", "atk.conv", "atk"],
        Stat::Hp => vec!["pv", "pv.conv"],
        Stat::HpP => vec!["pv%", "pv.conv"],
        Stat::Def => vec!["def", "def.conv", "def%"],
        Stat::DefP => vec!["def%", "def.conv"],
        Stat::Spd => vec!["vit", "vit.conv"],
        Stat::SpdP => vec!["vit%", "vit.conv"],
        Stat::Cr => vec!["tc", "tc.conv", "tc.fixe"],
        Stat::Cd => vec!["dc", "dc.conv", "dc.fixe"],
        Stat::Dmg => vec!["dgt", "dgt.dot", "vuln"],
        Stat::Pen => vec!["pen", "res"],
        Stat::DefIgn | Stat::DefDown => vec!["def%"],
        Stat::Vuln => vec!["vuln"],
        Stat::ResDown => vec!["res", "pen"],
        // Le simulateur ne suit pas l’ATQ des ennemis : une ATQ réduite y vaut autant de dégâts en moins.
        Stat::DmgDown => vec!["affaiblissement", "atk%"],
        Stat::Be => vec!["er", "er.conv"],
        Stat::Wbe => vec!["efficacite"],
        Stat::BrkDmg => vec!["dgt.rupture", "vuln", "mult+"],
        Stat::Err => vec!["regen"],
        Stat::Ehr => vec!["ehr", "ehr.conv"],
        Stat::Eres => vec!["eres"],
        Stat::Steady => vec!["controle"],
        Stat::Ohb => vec!["soins", "soins.conv"],
        Stat::InHeal => vec!["soins.recus"],
        Stat::ShieldB => vec!["boucliers"],
        Stat::Ela | Stat::ElaConv => vec!["allegresse", "allegresse.conv"],
        Stat::Merry => vec!["egaiement"],
        Stat::Mult => vec!["initiaux", "mult+"],
        Stat::True | Stat::SBreak | Stat::SbHit => vec!["dégâts"],
        Stat::Dr => vec!["reduction", "vuln", "res"],
        // Marques, état du moteur, dégâts réels (une ligne « dégâts » de la base), exo-rupture.
        _ => vec![],
    }
}

fn kinds(mask: Mask) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if mask & tag::TAGS != 0 {
        for (n, m) in tag::NAMES {
            if mask & m != 0 {
                let n = match n {
                    "break" => "brk",
                    "sb" => "sup",
                    n => n,
                };
                out.insert(n.to_string());
            }
        }
    }
    for (i, n) in tag::ELEMENT_NAMES.iter().enumerate() {
        if mask & tag::element(i as u8) != 0 {
            out.insert(n.to_string());
        }
    }
    out
}

#[derive(Default)]
struct Reader {
    out: Vec<Effect>,
}

impl Reader {
    fn mods(&mut self, sel: Sel, mods: &[Mod], cond: Option<&Expr>, turns: Vec<f64>) {
        let foe = matches!(sel, Sel::Foes | Sel::Adj | Sel::Rest | Sel::Blast | Sel::Rnd | Sel::Split | Sel::One(Who::Tgt | Who::U));
        let own = matches!(sel, Sel::One(Who::Me | Who::Owner | Who::Memo) | Sel::Pair);
        for m in mods {
            let names = names(m.stat);
            if names.is_empty() {
                continue;
            }
            let values = amounts(&m.value);
            if values.is_empty() {
                continue;
            }
            let who = if names == ["dégâts"] {
                For::Team
            } else if own || cond.is_some_and(own_only) {
                For::Own
            } else if foe && !matches!(m.stat, Stat::Cr | Stat::Cd | Stat::Dmg) {
                For::Foe
            } else {
                For::Team
            };
            let mut kinds = if names == ["dégâts"] { BTreeSet::new() } else { kinds(m.mask) };
            match m.stat {
                Stat::BrkDmg => drop(kinds.remove("brk")),
                Stat::Merry => drop(kinds.remove("ela")),
                _ => {}
            }
            self.out.push(Effect { names, label: format!("{:?}", m.stat).to_lowercase(), values, who: if sel == Sel::Memos { [For::Own, For::Team].into() } else { [who].into() }, kinds, turns: turns.clone(), quiet: false });
        }
    }

    fn block(&mut self, b: &Block) {
        for s in b.iter() {
            match s {
                Stmt::Buff { sel, filter, mods, dur, .. } => {
                    self.mods(*sel, mods, filter.as_ref(), dur.as_ref().map(amounts).unwrap_or_default());
                }
                Stmt::If { yes, no, .. } => {
                    self.block(yes);
                    self.block(no);
                }
                Stmt::Repeat { body, .. } | Stmt::Bounce { body, .. } | Stmt::Each { body, .. } => self.block(body),
                Stmt::Ward { sel, n, .. } => self.act("controle", *sel, n),
                Stmt::Energy { sel, n, .. } => self.act("énergie", *sel, n),
                Stmt::Sp(n) => self.act("pc", Sel::Allies, n),
                Stmt::Stay { sel, by } => self.act("action", *sel, by),
                Stmt::Adv { sel, by, .. } => self.act("action", *sel, by),
                Stmt::Heal { sel, n } | Stmt::Mend { sel, n } => self.act("soin", *sel, n),
                Stmt::Shield { sel, n, .. } => self.act("bouclier", *sel, n),
                Stmt::Hit { sel, mult, .. } | Stmt::Dot { sel, mult, .. } | Stmt::Shatter { sel, mult, .. } => self.act("dégâts", *sel, mult),
                Stmt::Proc { sel, frac, .. } => self.act("dégâts", *sel, frac),
                Stmt::Extra { sel, .. } => self.act("tour", *sel, &Expr::Num(1.0)),
                Stmt::AhaAdv(n) => self.act("action", Sel::One(Who::Me), n),
                Stmt::Aha { .. } => self.act("tour", Sel::One(Who::Me), &Expr::Num(1.0)),
                _ => {}
            }
        }
    }

    /// Ce qu'une capacité fait sur le moment : dégâts, soin, énergie, point de compétence…
    fn act(&mut self, name: &'static str, sel: Sel, n: &Expr) {
        let mut values = amounts(n);
        if values.is_empty() {
            return;
        }
        // Avancer de 100 % ou plus : agir immédiatement.
        if name == "action" {
            values.iter_mut().for_each(|x| *x = x.abs().min(1.0));
        }
        // Des dégâts frappent toujours l'ennemi, les points de compétence sont à toute l'équipe.
        let who = match sel {
            _ if matches!(name, "dégâts" | "pc") => For::Team,
            Sel::One(Who::Me | Who::Owner | Who::Memo) | Sel::Pair => For::Own,
            _ => For::Team,
        };
        let names = if name == "tour" { vec!["tour", "action"] } else { vec![name] };
        self.out.push(Effect { names, label: name.into(), values, who: [who].into(), kinds: BTreeSet::new(), turns: vec![], quiet: false });
    }

    fn entity(&mut self, e: &Entity) {
        for (stat, e) in [(Stat::Hp, &e.hp), (Stat::Spd, &e.spd)] {
            if let Some(e) = e.as_ref().filter(|e| !amounts(e).is_empty()) {
                let own = if stat == Stat::Hp { "pv.conv" } else { "vit.base" };
                self.out.push(Effect { names: [names(stat), vec![own]].concat(), label: format!("{stat:?} esprit").to_lowercase(), values: amounts(e), who: [For::Own].into(), kinds: BTreeSet::new(), turns: vec![], quiet: false });
            }
        }
        for p in &e.passives {
            self.mods(p.sel, &p.mods, p.cond.as_ref(), vec![]);
        }
        e.handlers.iter().for_each(|h| self.block(&h.body));
        for a in &e.abilities {
            self.block(&a.body);
            // L'énergie d'une attaque vient des fiches du jeu : la base n'en parle que si le texte le fait.
            if let Some(n) = &a.energy {
                self.act("énergie", Sel::One(Who::Me), n);
                self.out.last_mut().unwrap().quiet = true;
            }
        }
    }

    fn script(&mut self, s: &Script) {
        self.entity(&s.main);
        s.memos.iter().for_each(|m| self.entity(m));
        s.techs.iter().for_each(|t| self.block(&t.body));
    }
}

// ---------------------------------------------------------------------------
// Côté base
// ---------------------------------------------------------------------------

/// Calcule une formule de la base (« $131003.1 * n ») ; `param` rend les paramètres, `n` les cumuls.
fn formula(s: &str, param: &dyn Fn(&str, usize) -> Option<f64>, n: f64) -> Option<f64> {
    struct P<'a> {
        s: &'a [u8],
        i: usize,
        param: &'a dyn Fn(&str, usize) -> Option<f64>,
        n: f64,
    }
    impl P<'_> {
        fn peek(&mut self) -> u8 {
            while self.s.get(self.i) == Some(&b' ') {
                self.i += 1;
            }
            self.s.get(self.i).copied().unwrap_or(0)
        }
        fn sum(&mut self) -> Option<f64> {
            let mut x = self.product()?;
            while matches!(self.peek(), b'+' | b'-') {
                let c = self.peek();
                self.i += 1;
                let y = self.product()?;
                x = if c == b'+' { x + y } else { x - y };
            }
            Some(x)
        }
        fn product(&mut self) -> Option<f64> {
            let mut x = self.atom()?;
            while matches!(self.peek(), b'*' | b'/') {
                let c = self.peek();
                self.i += 1;
                let y = self.atom()?;
                x = if c == b'*' { x * y } else { x / y };
            }
            Some(x)
        }
        fn word(&mut self) -> String {
            let start = self.i;
            while self.s.get(self.i).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'.') {
                self.i += 1;
            }
            String::from_utf8_lossy(&self.s[start..self.i]).into()
        }
        fn atom(&mut self) -> Option<f64> {
            match self.peek() {
                b'(' => {
                    self.i += 1;
                    let x = self.sum()?;
                    (self.peek() == b')').then(|| self.i += 1)?;
                    Some(x)
                }
                b'-' => {
                    self.i += 1;
                    self.atom().map(|x| -x)
                }
                b'$' => {
                    self.i += 1;
                    let w = self.word();
                    let (s, i) = w.split_once('.')?;
                    (self.param)(s, i.parse().ok()?)
                }
                b'n' => {
                    self.i += 1;
                    Some(self.n)
                }
                _ => self.word().parse().ok(),
            }
        }
    }
    let mut p = P { s: s.as_bytes(), i: 0, param, n };
    let x = p.sum()?;
    (p.peek() == 0).then_some(x)
}

/// Une façon de lire les paramètres : par compétence et numéro, à un niveau donné.
type Param<'a> = Box<dyn Fn(&str, usize) -> Option<f64> + 'a>;

fn read_values(v: &Value, max: &Value, levels: &[Param], out: &mut Vec<f64>) {
    match v {
        Value::Number(x) => put(out, x.as_f64().unwrap()),
        Value::Array(l) => l.iter().for_each(|x| read_values(x, max, levels, out)),
        Value::Object(o) => o.iter().filter(|(k, _)| !matches!(k.as_str(), "stat" | "de" | "note" | "par" | "seuil" | "pas")).for_each(|(_, x)| read_values(x, max, levels, out)),
        Value::String(s) => {
            for p in levels {
                let top = match max {
                    Value::Number(x) => x.as_f64(),
                    Value::String(m) => formula(m, p, 1.0),
                    _ => None,
                };
                let mut stacks: Vec<f64> = (0..=top.unwrap_or(1.0).min(12.0) as u32).map(f64::from).collect();
                stacks.extend(top);
                for n in stacks {
                    if let Some(x) = formula(s, p, n) {
                        put(out, x);
                    }
                }
                for piece in s.split('$').skip(1) {
                    let w: String = piece.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '.').collect();
                    if let Some(x) = w.split_once('.').and_then(|(s, i)| p(s, i.parse().ok()?)) {
                        put(out, x);
                    }
                }
            }
        }
        _ => {}
    }
}

fn list(v: &Value) -> Vec<&str> {
    match v {
        Value::String(s) => vec![s],
        Value::Array(l) => l.iter().filter_map(Value::as_str).collect(),
        _ => vec![],
    }
}

struct Line {
    f: String,
    values: Vec<f64>,
    who: BTreeSet<For>,
    kinds: BTreeSet<String>,
    turns: Vec<f64>,
    /// La base sait que l'effet ne vaut que dans certains cas, sans toujours nommer le type d'attaque.
    partial: bool,
    /// Le montant n'est pas connu, ou l'effet demande un réglage que l'essai n'active pas.
    loose: bool,
    eidolon: bool,
    text: String,
}

/// Actions de la base qui ont leur instruction dans `combat.txt`.
const ACTS: [&str; 7] = ["tour", "dégâts", "soin", "bouclier", "énergie", "pc", "action"];

fn lines(l: &Value, levels: &[Param]) -> Vec<Line> {
    l.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| {
            // Un dégât sur la durée posé sur l'ennemi : `dot` dans combat.txt.
            let act = x["a"].as_str().map(|a| if a == "altération" && !x["v"].is_null() { "dégâts" } else { a }).filter(|a| ACTS.contains(a));
            let f = x["f"].as_str().or(act)?.to_string();
            let mut values = Vec::new();
            read_values(&x["v"], &x["max"], levels, &mut values);
            values.retain(|v| v.abs() > 1e-9);
            if act.is_some() {
                read_values(&x["plus"], &Value::Null, levels, &mut values);
            }
            // « Agit immédiatement ».
            if f == "action" && x["mode"] == "fixe" {
                values = vec![1.0];
            }
            let mut turns = Vec::new();
            read_values(&x["duree"], &Value::Null, levels, &mut turns);
            let foe_field = x["champ"] == "ennemi";
            let memo = list(&x["sur"]) == ["esprit"];
            let who = list(&x["sur"])
                .into_iter()
                .map(|s| match s.trim_end_matches('?') {
                    "soi" | "esprit" | "soi+esprit" | "maître" | "autre" => For::Own,
                    "ennemi" | "ennemis" | "voisins" if !foe_field => For::Foe,
                    _ => For::Team,
                })
                .collect();
            let who = if matches!(act, Some("dégâts" | "pc")) { [For::Team].into() } else { who };
            let mut kinds: BTreeSet<String> = list(&x["types"]).into_iter().map(Into::into).collect();
            if let Some(e) = x["el"].as_str() {
                kinds.insert(e.into());
            }
            if act.is_some() {
                kinds.clear();
            }
            // Le nom du facteur dit déjà le type de dégâts.
            match f.as_str() {
                "dgt.dot" => drop(kinds.insert("dot".into())),
                "dgt.rupture" => drop(kinds.remove("brk")),
                "egaiement" => drop(kinds.remove("ela")),
                _ => {}
            }
            let memo = memo && act.is_none() && f != "vit.base" && f != "pv.conv" && f != "vit.conv" && f != "pv";
            // Une rupture extrême est aussi une rupture pour le moteur.
            if kinds.contains("brk") {
                kinds.remove("sup");
            }
            if memo && kinds.is_empty() {
                kinds.insert("memo".into());
            }
            let loose = x["var"] == 1 || values.is_empty() || list(&x["si"]).iter().any(|s| s.starts_with("sans T") || s.starts_with("sans E"));
            let partial = x["pendant"] == true || !x["reste"].is_null() || list(&x["si"]).iter().any(|s| !matches!(s.as_bytes(), [b'T' | b'E', b'1'..=b'6']));
            let eidolon = list(&x["si"]).iter().any(|s| matches!(s.as_bytes(), [b'E', b'1'..=b'6']));
            Some(Line { f, values, who, kinds, turns, partial, loose, eidolon, text: x.to_string() })
        })
        .collect()
}

fn near(a: &[f64], b: &[f64]) -> bool {
    a.iter().any(|x| b.iter().any(|y| (x.abs() - y.abs()).abs() <= 0.002 * x.abs().max(y.abs())))
}

/// L'ennemi qui porte un malus et l'équipe qui en a le bonus donnent les mêmes dégâts.
fn same_people(a: &BTreeSet<For>, b: &BTreeSet<For>) -> bool {
    let wide = |s: &BTreeSet<For>| s.iter().any(|x| *x != For::Own);
    let own = |s: &BTreeSet<For>| s.contains(&For::Own);
    (wide(a) && wide(b)) || (own(a) && own(b))
}

fn show(v: &[f64]) -> String {
    v.iter().take(4).map(|x| format!("{}", (x * 1e4).round() / 1e4)).collect::<Vec<_>>().join("/")
}

/// Mêmes types de dégâts. Le simulateur ne nomme pas l'élément d'un bonus que son porteur garde
/// pour lui (il n'en a qu'un), et nomme l'attaque là où la base dit « pendant cette action ».
fn same_kinds(e: &Effect, l: &Line, element: &str) -> bool {
    let strip = |k: &BTreeSet<String>| k.iter().filter(|x| *x != element).cloned().collect::<BTreeSet<_>>();
    let (a, b) = (strip(&e.kinds), strip(&l.kinds));
    a == b || (b.is_empty() && l.partial) || (a.is_empty() && b.iter().eq(["memo"]))
}

/// Bonus fixes d'un cône : le moteur les lit dans les fiches, pas dans `combat.txt`.
fn fixed(with: &Statics, without: &Statics) -> Vec<Effect> {
    let effect = |s: Stat, x: f64, el: Option<usize>| {
        let kinds = el.map(|i| tag::ELEMENT_NAMES[i].to_string()).into_iter().collect();
        (x.abs() > 1e-9).then(|| Effect { names: names(s), label: format!("{s:?}").to_lowercase(), values: vec![x], who: [For::Own].into(), kinds, turns: vec![], quiet: false })
    };
    let stats = Stat::ALL.iter().filter_map(|&s| effect(s, with.add[s as usize] - without.add[s as usize], None));
    stats.chain((0..7).filter_map(|i| effect(Stat::Dmg, with.elem[i] - without.elem[i], Some(i)))).collect()
}

fn compare(id: &str, element: &str, sim: &[Effect], base: &[Line], out: &mut BTreeMap<String, String>) -> Vec<bool> {
    let mut seen = vec![false; base.len()];
    // Un eidolon qui monte le niveau d'une compétence ne fait pas un deuxième écart.
    let mut told = BTreeSet::new();
    let mut tell = |out: &mut BTreeMap<String, String>, about: String, key: String, text: String| {
        if told.insert((about, key.rsplit(" : ").next().unwrap_or("").to_string(), text.split(" ; ").nth(1).unwrap_or(&text).to_string())) {
            out.insert(key, text);
        }
    };
    for e in sim {
        let kinds = if e.kinds.is_empty() { String::new() } else { format!(".{}", e.kinds.iter().cloned().collect::<Vec<_>>().join("+")) };
        let what = format!("{id} {}{kinds} {}", e.label, show(&e.values[..1]));
        let same: Vec<usize> = (0..base.len()).filter(|&i| e.names.contains(&base[i].f.as_str())).collect();
        // « 130 % des DGT initiaux » dans la base, « +30 % » dans le simulateur.
        let value = |l: &Line| near(&e.values, &l.values) || (l.f == "initiaux" && near(&e.values.iter().map(|x| x + 1.0).collect::<Vec<_>>(), &l.values));
        let mut valued: Vec<usize> = same.iter().copied().filter(|&i| value(&base[i])).collect();
        // Le jeu calcule ce montant en combat : la base dit l'effet, pas le nombre.
        if valued.is_empty() && ACTS.contains(&e.names[0]) {
            valued = same.iter().copied().filter(|&i| base[i].values.is_empty()).collect();
        }
        // Un eidolon ajoute au montant de base : la base a deux lignes, le simulateur leur somme.
        let alone = valued.is_empty();
        {
            for &i in &same {
                for &j in same.iter().filter(|&&j| j != i && (alone || !seen[j]) && base[j].eidolon && base[i].f == base[j].f) {
                    let sums: Vec<f64> = base[i].values.iter().flat_map(|x| base[j].values.iter().map(move |y| x + y)).collect();
                    if near(&e.values, &sums) {
                        valued.push(j);
                        if !valued.contains(&i) {
                            valued.push(i);
                        }
                    }
                }
            }
        }
        valued.iter().for_each(|&i| seen[i] = true);
        if e.quiet {
            continue;
        }
        let about = format!("{}{kinds}", e.label);
        let why = |l: &[usize]| l.iter().map(|&i| base[i].text.clone()).collect::<Vec<_>>().join("\n      ");
        if valued.is_empty() {
            let kind = if same.is_empty() { "facteur" } else { "montant" };
            tell(out, about, format!("{what} : {kind}"), format!("simulateur {} ; base :\n      {}", show(&e.values), why(&same)));
            continue;
        }
        let people: Vec<usize> = valued.iter().copied().filter(|&i| same_people(&e.who, &base[i].who)).collect();
        if people.is_empty() {
            tell(out, about, format!("{what} : bénéficiaire"), format!("simulateur {:?} ; base :\n      {}", e.who, why(&valued)));
            continue;
        }
        let kinds: Vec<usize> = people.iter().copied().filter(|&i| same_kinds(e, &base[i], element)).collect();
        if kinds.is_empty() {
            tell(out, about, format!("{what} : types"), format!("base :\n      {}", why(&people)));
            continue;
        }
        if !e.turns.is_empty() && kinds.iter().all(|&i| !base[i].turns.is_empty() && !near(&e.turns, &base[i].turns)) {
            tell(out, about, format!("{what} : durée"), format!("simulateur {} ; base :\n      {}", show(&e.turns), why(&kinds)));
        }
    }
    const COUNTED: [&str; 40] = [
        "atk", "atk%", "atk.conv", "pv", "pv%", "pv.conv", "def%", "vit", "vit%", "vit.conv", "tc", "tc.conv", "dc", "dc.conv", "dgt", "dgt.dot", "dgt.rupture", "pen", "res", "vuln", "er", "er.conv",
        "efficacite", "regen", "ehr", "soins", "soins.recus", "allegresse", "allegresse.conv", "egaiement", "initiaux", "reduction", "controle", "dégâts", "soin", "bouclier", "énergie", "pc", "action", "tour",
    ];
    for (l, _) in base.iter().zip(&seen).filter(|(l, s)| !**s && !l.loose && COUNTED.contains(&l.f.as_str())) {
        out.insert(format!("{id} {} {} : absent du simulateur", l.f, show(&l.values[..1])), l.text.clone());
    }
    seen
}

const CYRENE: u32 = 1415;
/// Personnages à qui Cyrène donne une ode.
const CHRYSOS: [u32; 14] = [1402, 1403, 1404, 1405, 1406, 1407, 1408, 1409, 1410, 1412, 1413, 1414, 8007, 8008];

fn differences() -> BTreeMap<String, String> {
    let f = fixtures();
    let d: Data = f.data();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let base: Value = serde_json::from_slice(include_bytes!("../../../src-tauri/catalogue/reference.json")).unwrap();
    let mut out = BTreeMap::new();
    // Les odes de Cyrène sont dans sa fiche ; le simulateur en écrit une partie chez leur cible.
    let mut odes: Vec<String> = Vec::new();
    let read = |scripts: &[&Script]| {
        let mut r = Reader::default();
        scripts.iter().for_each(|s| r.script(s));
        r.out
    };
    let mut ids: Vec<_> = f.lib.scripts.keys().copied().collect();
    ids.sort_by_key(|(k, i)| (*k as u8, *i));
    for (kind, id) in ids {
        match kind {
            Kind::Character | Kind::Former => {
                let original = kind == Kind::Former;
                let (Some(k), Some(sheet)) = (kits.character(id), f.sheets.character(id)) else { continue };
                let key = sheet.prefix(original).to_string();
                let Some(l) = base["persos"].get(&key) else { continue };
                let mut skills: HashMap<String, Vec<Vec<f64>>> = HashMap::new();
                for s in &sheet.version(original).skills {
                    skills.insert(s.id.to_string(), s.params.clone());
                }
                if let Some(twin) = id.checked_sub(1).filter(|t| *t >= 8000).and_then(|t| f.sheets.character(t)) {
                    for s in &twin.latest().skills {
                        skills.entry(s.id.to_string()).or_insert(s.params.clone());
                    }
                }
                let ex = sheet.ex.as_ref().map(|e| e.params.clone());
                let levels: Vec<Param> = [6usize, 7, 8, 10, 11, 12]
                    .into_iter()
                    .map(|n| {
                        let (skills, ex) = (&skills, &ex);
                        Box::new(move |s: &str, i: usize| {
                            if s == "ex" {
                                return ex.as_ref()?.get(i - 1).copied();
                            }
                            let rows = skills.get(s)?;
                            rows.get(n.min(rows.len()).checked_sub(1)?)?.get(i - 1).copied()
                        }) as Param
                    })
                    .collect();
                let mut b = builds::model(&d, k, Tier::Expert, None, 3.0).unwrap();
                b.original = original;
                b.cone = None;
                b.relics.clear();
                let points = &sheet.version(original).points;
                b.traces = Some(points.iter().map(|p| (p.id, if p.max_level > 6 { 10 } else { p.max_level })).collect());
                let scripts: Vec<_> = [0, 1, 2, 4, 6]
                    .into_iter()
                    .map(|e| {
                        b.eidolon = e;
                        b.ex = e == 6;
                        fighter(&d, &b).unwrap().kit
                    })
                    .collect();
                let sim = read(&scripts.iter().map(|s| &**s).collect::<Vec<_>>());
                let element = f.cat.character(id).map_or(String::new(), |c| c.element.clone());
                let mut known = lines(l, &levels);
                let own = known.len();
                if CHRYSOS.contains(&id) {
                    let param = |n: usize| {
                        let sheet = f.sheets.character(CYRENE);
                        Box::new(move |s: &str, i: usize| {
                            let rows = &sheet?.latest().skills.iter().find(|x| x.id.to_string() == s)?.params;
                            rows.get(n.min(rows.len()).checked_sub(1)?)?.get(i - 1).copied()
                        }) as Param
                    };
                    let levels: Vec<Param> = [6, 7, 10, 12].map(param).into();
                    known.extend(lines(&base["persos"][CYRENE.to_string()], &levels).into_iter().filter(|l| l.text.contains("\"cible : ")).map(|l| Line { loose: true, who: [For::Own, For::Team].into(), ..l }));
                }
                let seen = compare(&if original { format!("{id} origine") } else { id.to_string() }, &element, &sim, &known, &mut out);
                odes.extend(known.iter().zip(&seen).skip(own).filter(|(_, s)| **s).map(|(l, _)| l.text.clone()));
            }
            Kind::Cone => {
                let (Some(c), Some(sheet)) = (f.cat.light_cone(id), f.sheets.cone(id)) else { continue };
                let Some(l) = base["cones"].get(id.to_string()) else { continue };
                let Some(who) = f.cat.pack.characters.iter().find(|x| x.path == c.path && kits.character(x.id).is_some()) else { continue };
                let mut b = builds::model(&d, kits.character(who.id).unwrap(), Tier::Expert, None, 3.0).unwrap();
                b.relics.clear();
                b.cone = Some(ConeRef { id, level: 80, promotion: 6, rank: 1 });
                let with = fighter(&d, &b).unwrap();
                let Some(s) = with.gear.first().cloned() else { continue };
                b.cone = None;
                let mut sim = read(&[&s]);
                sim.extend(fixed(&with.statics, &fighter(&d, &b).unwrap().statics));
                let row = sheet.params[0].clone();
                let levels: Vec<Param> = vec![Box::new(move |_: &str, i: usize| row.get(i - 1).copied())];
                compare(&format!("cône {id}"), "", &sim, &lines(l, &levels), &mut out);
            }
            Kind::Set => {
                let Some(l) = base["ensembles"].get(id.to_string()) else { continue };
                let all = Value::Array(l.as_object().unwrap().values().flat_map(|x| x.as_array().unwrap().clone()).collect());
                compare(&format!("ensemble {id}"), "", &read(&[&f.lib.scripts[&(kind, id)]]), &lines(&all, &[Box::new(|_: &str, _| None) as Param]), &mut out);
            }
            Kind::Mode => {}
        }
    }
    out.retain(|k, text| !(k.starts_with(&CYRENE.to_string()) && k.ends_with("absent du simulateur") && odes.contains(text)));
    out
}

#[test]
fn le_simulateur_et_la_base_disent_la_meme_chose() {
    let found = differences();
    if std::env::var("LISTE").is_ok() {
        for (k, v) in &found {
            println!("{k}\n    {v}");
        }
        println!("{} écarts", found.len());
        return;
    }
    let mut explained = BTreeSet::new();
    for line in include_str!("../../../tools/reference/accord-ecarts.txt").lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        let parts: Vec<&str> = line.split('|').map(str::trim).collect();
        assert!(parts.len() == 3 && ["pareil", "moyenne", "simulateur"].contains(&parts[1]) && !parts[2].is_empty(), "accord-ecarts.txt, ligne mal écrite : {line}");
        assert!(explained.insert(parts[0]), "accord-ecarts.txt, écart expliqué deux fois : {}", parts[0]);
    }
    let new: Vec<String> = found.iter().filter(|(k, _)| !explained.contains(k.as_str())).map(|(k, v)| format!("{k}\n    {v}")).collect();
    let stale: Vec<&str> = explained.into_iter().filter(|k| !found.contains_key(*k)).collect();
    assert!(
        new.is_empty() && stale.is_empty(),
        "combat.txt et reference.json ne disent plus la même chose.\n\nÀ corriger, ou à expliquer dans tools/reference/accord-ecarts.txt :\n{}\n\nExplications à retirer, l'écart n'existe plus :\n{}",
        new.join("\n"),
        stale.join("\n")
    );
}
