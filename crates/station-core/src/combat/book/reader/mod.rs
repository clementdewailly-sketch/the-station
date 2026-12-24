//! Traduit les données du jeu en instructions typées.

use super::*;

mod beasts;
mod conditions;
mod ops;
mod targets;

/// Ce qu'un morceau de script cite, et ce qu'on n'y comprend pas.
#[derive(Default, Clone)]
pub(super) struct Seen {
    pub(super) cites: BTreeSet<(u8, Sym)>,
    pub(super) gaps: BTreeSet<Sym>,
    pub(super) known: (u32, u32),
    /// Entame la robustesse d'un autre ennemi.
    pub(super) lever: bool,
}

#[derive(Default)]
pub(super) struct Reader {
    pub(super) book: Book,
    pub(super) seen: Seen,
    pub(super) groups: usize,
}

fn key(j: &J) -> i32 {
    j.as_str().and_then(|s| s.strip_prefix('#')).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0) as i32
}

fn element(s: &str) -> Option<u8> {
    tag::element_index(s)
}

/// Un bit par élément.
fn elements(j: &J) -> u8 {
    let Some(l) = j.as_array() else { return 0x7f };
    l.iter().filter_map(J::as_str).fold(0, |a, e| a | element(e).map_or(if e == "AllType" { 0x7f } else { 0 }, |i| 1 << i))
}

impl Reader {
    pub(super) fn sym(&mut self, s: &str) -> Sym {
        self.book.sym(s)
    }

    pub(super) fn take(&mut self) -> Seen {
        std::mem::take(&mut self.seen)
    }

    pub(super) fn miss(&mut self, what: &str) -> Sym {
        let s = self.sym(what);
        self.seen.gaps.insert(s);
        self.seen.known.0 -= 1;
        s
    }

    /// Marque un intervenant comme utilisé.
    pub(super) fn call(&mut self, id: u32) -> u32 {
        self.seen.cites.insert((EVENT, id as Sym));
        id
    }

    pub(super) fn cite(&mut self, kind: u8, name: &str) -> Sym {
        let s = self.sym(name);
        self.seen.cites.insert((kind, s));
        s
    }

    pub(super) fn flag(&mut self, s: &str) -> Flags {
        let n = self.book.flags.len() as u8;
        let i = *self.book.flags.entry(s.to_string()).or_insert(n);
        if i < 128 {
            1 << i
        } else {
            0
        }
    }

    pub(super) fn flags(&mut self, j: &J) -> Flags {
        match j {
            J::String(s) => self.flag(s),
            J::Array(l) => l.iter().filter_map(J::as_str).map(str::to_string).collect::<Vec<_>>().iter().fold(0, |a, s| a | self.flag(s)),
            _ => 0,
        }
    }

    pub(super) fn val(&mut self, j: &J) -> Val {
        match j {
            J::Number(n) => Val::K(n.as_f64().unwrap_or(0.0)),
            J::Bool(b) => Val::K(*b as u8 as f64),
            J::Object(o) => match o.get("x").and_then(J::as_array) {
                Some(l) => {
                    let mut out = Vec::with_capacity(l.len());
                    for t in l {
                        out.push(match t {
                            J::Number(n) => Tok::K(n.as_f64().unwrap_or(0.0)),
                            J::String(s) => match s.as_str() {
                                "+" => Tok::Add,
                                "-" => Tok::Sub,
                                "*" => Tok::Mul,
                                "/" => Tok::Div,
                                "mod" => Tok::Mod,
                                "neg" => Tok::Neg,
                                "max" => Tok::Max,
                                "min" => Tok::Min,
                                "floor" => Tok::Floor,
                                "ceil" => Tok::Ceil,
                                "round" => Tok::Round,
                                "abs" => Tok::Abs,
                                "int" => Tok::Trunc,
                                "pow" => Tok::Pow,
                                "clamp" => Tok::Clamp,
                                s if s.starts_with('#') => Tok::V(key(t)),
                                _ => {
                                    self.miss("formule");
                                    return Val::K(0.0);
                                }
                            },
                            _ => Tok::K(0.0),
                        });
                    }
                    Val::X(out.into())
                }
                None => Val::K(0.0),
            },
            _ => Val::K(0.0),
        }
    }

    pub(super) fn opt(&mut self, j: &J) -> Option<Val> {
        (!j.is_null()).then(|| self.val(j))
    }

    pub(super) fn vars(&mut self, j: &J) -> Box<[(i32, Val)]> {
        let Some(o) = j.as_object() else { return Box::default() };
        o.iter().map(|(k, x)| (key(&J::String(k.clone())), self.val(x))).collect()
    }

    pub(super) fn reads(&mut self, j: &J) -> Box<[(i32, Read)]> {
        let Some(o) = j.as_object() else { return Box::default() };
        o.iter()
            .map(|(k, x)| {
                let r = match x.get("p").and_then(J::as_array) {
                    Some(p) => Read::Param(p[0].as_str().unwrap_or("").into(), p[1].as_u64().unwrap_or(0) as usize),
                    None => Read::Val(self.val(x)),
                };
                (key(&J::String(k.clone())), r)
            })
            .collect()
    }

    pub(super) fn cmp(&self, j: &J) -> Cmp {
        match j.as_str().unwrap_or("") {
            "NotEqual" => Cmp::Ne,
            "Less" => Cmp::Lt,
            "LessEqual" => Cmp::Le,
            "Greater" => Cmp::Gt,
            "GreaterEqual" => Cmp::Ge,
            _ => Cmp::Eq,
        }
    }

    pub(super) fn scope(&self, j: &J) -> Scope {
        match j.as_str().unwrap_or("") {
            "TargetEntity" => Scope::Unit,
            "ContextModifier" => Scope::Mod,
            "ContextCaster" => Scope::Caster,
            "ContextOwner" => Scope::Owner,
            _ => Scope::Auto,
        }
    }

    // --- cibles ------------------------------------------------------------

    // --- propriétés --------------------------------------------------------

    // --- conditions --------------------------------------------------------

    // --- instructions ------------------------------------------------------

    // --- états et ennemis --------------------------------------------------
}

fn spot(j: &J) -> Spot {
    match j.as_str().unwrap_or("") {
        "First" | "KeepOnFirst" => Spot::First,
        "BeforeCaster" | "AroundCaster" => Spot::Before,
        "AfterCaster" => Spot::After,
        "KeepOnEdge" => Spot::Edge,
        _ => Spot::Last,
    }
}
