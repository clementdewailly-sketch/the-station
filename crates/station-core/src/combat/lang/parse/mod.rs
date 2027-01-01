//! Lit `combat.txt`.

use super::*;

mod exprs;
mod stmts;

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Id(String),
    Num(f64),
    /// $1 ou $02.1
    Param(u32, u8),
    Str(String),
    Sym(&'static str),
}

struct Parser {
    toks: Vec<(Tok, u32)>,
    pos: usize,
    names: Names,
    vars: Vec<(String, Expr, Option<Expr>)>,
    /// Lecture d'un ensemble ou d'un mode : pas de compétence par défaut.
    err_id: u32,
}

fn lex(src: &str) -> Result<Vec<(Tok, u32)>> {
    const SYMS: [&str; 25] = [
        "<=", ">=", "==", "!=", "&&", "||", "+=", "-=", "{", "}", "(", ")", ",", "+", "-", "*", "/", "<", ">", "=",
        "!", "?", ":", ".", ";",
    ];
    let mut out = Vec::new();
    for (n, line) in src.lines().enumerate() {
        let n = n as u32 + 1;
        let line = match line.find('#') {
            Some(i) => &line[..i],
            None => line,
        };
        let b = line.as_bytes();
        let mut i = 0;
        while i < b.len() {
            let c = b[i] as char;
            if c.is_whitespace() {
                i += 1;
            } else if c == '"' {
                let end = line[i + 1..].find('"').ok_or_else(|| bad(n, "guillemet non fermé"))?;
                out.push((Tok::Str(line[i + 1..i + 1 + end].to_string()), n));
                i += end + 2;
            } else if c.is_ascii_digit() {
                let s = i;
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                    i += 1;
                }
                let v: f64 = line[s..i].parse().map_err(|_| bad(n, "nombre illisible"))?;
                if i < b.len() && b[i] == b'%' {
                    i += 1;
                    out.push((Tok::Num(v / 100.0), n));
                } else {
                    out.push((Tok::Num(v), n));
                }
            } else if c == '$' {
                let s = i + 1;
                i = s;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                let a: u32 = line[s..i].parse().map_err(|_| bad(n, "paramètre illisible"))?;
                if i + 1 < b.len() && b[i] == b'.' && b[i + 1].is_ascii_digit() {
                    let s = i + 1;
                    i = s;
                    while i < b.len() && b[i].is_ascii_digit() {
                        i += 1;
                    }
                    let p: u8 = line[s..i].parse().map_err(|_| bad(n, "paramètre illisible"))?;
                    out.push((Tok::Param(a, p), n));
                } else {
                    out.push((Tok::Param(0, a as u8), n));
                }
            } else if c.is_ascii_alphabetic() || c == '_' {
                let s = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                if i < b.len() && b[i] == b'%' {
                    i += 1;
                }
                out.push((Tok::Id(line[s..i].to_string()), n));
            } else {
                let sym = SYMS
                    .iter()
                    .find(|s| line[i..].starts_with(**s))
                    .ok_or_else(|| bad(n, &format!("caractère inattendu : {c}")))?;
                out.push((Tok::Sym(sym), n));
                i += sym.len();
            }
        }
    }
    Ok(out)
}

fn bad(line: u32, what: &str) -> Error {
    Error::Catalogue(format!("combat.txt, ligne {line} : {what}"))
}

/// Lit la bibliothèque complète.
pub fn parse(src: &str) -> Result<Library> {
    let mut names = Names::default();
    for n in ["basic", "skill", "ult", "els"] {
        names.id(n);
    }
    // Effets de rupture : posés par le moteur, aucun kit ne les cite.
    for n in RUPTURES {
        names.id(n);
    }
    let mut p = Parser { toks: lex(src)?, pos: 0, names, vars: Vec::new(), err_id: 0 };
    let mut scripts = HashMap::new();
    while p.pos < p.toks.len() {
        let kind = match p.ident()?.as_str() {
            "char" => Kind::Character,
            "former" => Kind::Former,
            "cone" => Kind::Cone,
            "set" => Kind::Set,
            "mode" => Kind::Mode,
            other => return Err(p.fail(&format!("bloc inconnu : {other}"))),
        };
        // Plusieurs identifiants peuvent partager le même comportement.
        let mut ids = Vec::new();
        while let Some(Tok::Num(v)) = p.peek() {
            ids.push(*v as u32);
            p.pos += 1;
        }
        let Some(&first) = ids.first() else { return Err(p.fail("identifiant attendu")) };
        p.err_id = first;
        p.vars = Vec::new();
        let mut s = Script { id: first, ..Default::default() };
        p.script(&mut s)?;
        s.vars = std::mem::take(&mut p.vars);
        for id in ids {
            let s = Script { id, ..s.clone() };
            if scripts.insert((kind, id), Arc::new(s)).is_some() {
                return Err(p.fail(&format!("{id} décrit deux fois")));
            }
        }
    }
    Ok(Library { scripts, names: p.names })
}

impl Parser {
    fn line(&self) -> u32 {
        self.toks.get(self.pos.min(self.toks.len().saturating_sub(1))).map_or(0, |t| t.1)
    }

    fn fail(&self, what: &str) -> Error {
        bad(self.line(), &format!("{what} (bloc {})", self.err_id))
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos).map(|t| &t.0)
    }

    fn is_sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Sym(x)) if *x == s)
    }

    fn eat(&mut self, s: &str) -> bool {
        let ok = self.is_sym(s);
        if ok {
            self.pos += 1;
        }
        ok
    }

    fn need(&mut self, s: &str) -> Result<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(self.fail(&format!("« {s} » attendu, trouvé {:?}", self.peek())))
        }
    }

    fn is_word(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Id(x)) if x == s)
    }

    fn word(&mut self, s: &str) -> bool {
        let ok = self.is_word(s);
        if ok {
            self.pos += 1;
        }
        ok
    }

    fn ident(&mut self) -> Result<String> {
        match self.peek() {
            Some(Tok::Id(s)) => {
                let s = s.clone();
                self.pos += 1;
                Ok(s)
            }
            other => Err(self.fail(&format!("mot attendu, trouvé {other:?}"))),
        }
    }

    fn name(&mut self) -> Result<u16> {
        let s = self.ident()?;
        Ok(self.names.id(&s))
    }

    fn script(&mut self, s: &mut Script) -> Result<()> {
        self.need("{")?;
        self.declare();
        let mut main = Entity::default();
        self.items(&mut main, Some(s), Gate::Always)?;
        s.main = main;
        Ok(())
    }

    /// Repère les variables du bloc, utilisables avant leur déclaration.
    fn declare(&mut self) {
        let mut depth = 1;
        let mut i = self.pos;
        while depth > 0 && i + 1 < self.toks.len() {
            match (&self.toks[i].0, &self.toks[i + 1].0) {
                (Tok::Sym("{"), _) => depth += 1,
                (Tok::Sym("}"), _) => depth -= 1,
                (Tok::Id(v), Tok::Id(n)) if v == "var" => self.vars.push((n.clone(), Expr::Num(0.0), None)),
                _ => {}
            }
            i += 1;
        }
    }

    /// Éléments d'une entité jusqu'à l'accolade fermante.
    fn items(&mut self, ent: &mut Entity, mut top: Option<&mut Script>, gate: Gate) -> Result<()> {
        loop {
            if self.eat("}") {
                return Ok(());
            }
            if self.eat(";") {
                continue;
            }
            // 2 { … } et 4 { … } : effets d'ensemble.
            if let Some(Tok::Num(v)) = self.peek() {
                let v = *v as u8;
                self.pos += 1;
                self.need("{")?;
                self.items(ent, top.as_deref_mut(), Gate::Pieces(v))?;
                continue;
            }
            let w = self.ident()?;
            match w.as_str() {
                "e1" | "e2" | "e4" | "e6" => {
                    let n = w.as_bytes()[1] - b'0';
                    self.need("{")?;
                    self.items(ent, top.as_deref_mut(), Gate::Eidolon(n))?;
                }
                "ex" => {
                    self.need("{")?;
                    self.items(ent, top.as_deref_mut(), Gate::Ex)?;
                }
                "t1" | "t2" | "t3" => {
                    let n = w.as_bytes()[1] - b'0';
                    self.need("{")?;
                    self.items(ent, top.as_deref_mut(), Gate::Trace(n))?;
                }
                "var" => {
                    let n = self.ident()?;
                    let init = if self.eat("=") { self.expr()? } else { Expr::Num(0.0) };
                    let max = if self.word("max") { Some(self.expr()?) } else { None };
                    if self.vars.iter().filter(|v| v.0 == n).count() != 1 {
                        return Err(self.fail(&format!("variable {n} déclarée deux fois")));
                    }
                    if let Some(v) = self.vars.iter_mut().find(|v| v.0 == n) {
                        (v.1, v.2) = (init, max);
                    }
                }
                "pass" => {
                    let shown = self.word("shown");
                    let mods = if shown && self.is_word("to") { Vec::new() } else { self.mods()? };
                    let sel = if self.word("to") { self.sel()? } else { Sel::One(Who::Me) };
                    let cond = self.cond()?;
                    ent.passives.push(Passive { gate, mods, sel, cond, shown });
                }
                "on" => {
                    let e = self.ident()?;
                    let event = EVENTS
                        .iter()
                        .find(|(n, _)| *n == e)
                        .map(|(_, e)| *e)
                        .ok_or_else(|| self.fail(&format!("événement inconnu : {e}")))?;
                    let cond = self.cond()?;
                    let body = self.block()?;
                    ent.handlers.push(Handler { gate, event, cond, body });
                }
                "use" => {
                    let ab = self.name()?;
                    let cond = self.cond()?;
                    ent.uses.push(Use { gate, ab, cond });
                }
                "ab" | "basic" | "skill" | "ult" | "els" => {
                    let (name, mut tags, mut skill) = match w.as_str() {
                        "basic" => (BASIC, tag::BASIC, 1),
                        "skill" => (SKILL, tag::SKILL, 2),
                        "ult" => (ULT, tag::ULT, 3),
                        "els" => (ELS, tag::ELS | tag::ELA, 20),
                        _ => (self.name()?, 0, 0),
                    };
                    let (mut sp, mut energy) = (None, None);
                    loop {
                        if self.word("sp") {
                            sp = Some(self.expr()?);
                        } else if self.word("en") {
                            energy = Some(self.expr()?);
                        } else if let Some(&Tok::Param(0, n)) = self.peek() {
                            skill = n as u32;
                            self.pos += 1;
                        } else if let Some(&Tok::Num(n)) = self.peek() {
                            skill = n as u32;
                            self.pos += 1;
                        } else if self.is_sym("{") {
                            break;
                        } else {
                            let t = self.ident()?;
                            tags |= tag::by_name(&t).ok_or_else(|| self.fail(&format!("étiquette inconnue : {t}")))?;
                        }
                    }
                    if gate != Gate::Always {
                        return Err(self.fail("une compétence ne peut pas dépendre d'un eidolon : utiliser e(n)"));
                    }
                    let body = self.block()?;
                    ent.abilities.push(Ability { name, tags, skill, sp, energy, body });
                }
                _ => {
                    let Some(s) = top.as_deref_mut() else { return Err(self.fail(&format!("élément inconnu : {w}"))) };
                    match w.as_str() {
                        "role" => {
                            s.role = match self.ident()?.as_str() {
                                "dps" => Role::Dps,
                                "sub" => Role::Sub,
                                "support" => Role::Support,
                                "sustain" => Role::Sustain,
                                r => return Err(self.fail(&format!("rôle inconnu : {r}"))),
                            }
                        }
                        "special" => s.special = true,
                        "cap" => s.cap = Some(self.expr()?),
                        "over" => s.overflow = Some(self.expr()?),
                        "ultpaused" => s.ult_paused = true,
                        "vise" => {
                            while let Some(k) = ["skill", "ult"].iter().position(|w| self.word(w)) {
                                s.aims[k] = match self.ident()?.as_str() {
                                    "soi" => 1,
                                    "un" => 2,
                                    "tous" => 3,
                                    r => return Err(self.fail(&format!("cible inconnue : {r}"))),
                                };
                            }
                        }
                        "ultif" => s.ult_if = Some(self.expr()?),
                        "tech" => {
                            let kind = if self.word("zone") {
                                TechKind::Zone
                            } else if self.word("hit") {
                                TechKind::Hit
                            } else {
                                TechKind::Free
                            };
                            let rank = if self.word("first") { 1 } else { 0 };
                            let each = self.word("each");
                            s.techs.push(Tech { kind, rank, each, body: self.block()? });
                        }
                        "note" => match self.peek() {
                            Some(Tok::Str(t)) => {
                                s.notes.push(t.clone());
                                self.pos += 1;
                            }
                            _ => return Err(self.fail("texte attendu après note")),
                        },
                        "memo" | "timer" => {
                            let mut m = Entity { name: self.name()?, timer: w == "timer", ..Default::default() };
                            loop {
                                if self.word("hp") {
                                    m.hp = Some(self.expr()?);
                                } else if self.word("now") {
                                    m.now = true;
                                } else if self.word("spd") {
                                    m.spd = Some(self.expr()?);
                                } else {
                                    break;
                                }
                            }
                            self.need("{")?;
                            self.items(&mut m, None, Gate::Always)?;
                            s.memos.push(m);
                        }
                        _ => return Err(self.fail(&format!("élément inconnu : {w}"))),
                    }
                }
            }
        }
    }

    fn cond(&mut self) -> Result<Option<Expr>> {
        if self.word("if") {
            Ok(Some(self.expr()?))
        } else {
            Ok(None)
        }
    }

    fn block(&mut self) -> Result<Block> {
        self.need("{")?;
        let mut out = Vec::new();
        loop {
            if self.eat("}") {
                return Ok(out.into());
            }
            if self.eat(";") {
                continue;
            }
            out.push(self.stmt()?);
        }
    }

    /// Liste d'effets : `atk% 0.4, cd.fua 0.2`.
    fn mods(&mut self) -> Result<Vec<Mod>> {
        let mut out = Vec::new();
        loop {
            let s = self.ident()?;
            let stat = Stat::by_name(&s).ok_or_else(|| self.fail(&format!("stat inconnue : {s}")))?;
            let mut mask = 0;
            if self.eat(".") {
                loop {
                    let t = self.ident()?;
                    mask |= tag::by_name(&t).ok_or_else(|| self.fail(&format!("étiquette inconnue : {t}")))?;
                    // « + » suivi d'une étiquette prolonge la liste.
                    let more = self.is_sym("+")
                        && matches!(self.toks.get(self.pos + 1), Some((Tok::Id(n), _)) if tag::by_name(n).is_some());
                    if !more {
                        break;
                    }
                    self.pos += 1;
                }
            }
            let value = if stat == Stat::Mark { Expr::Num(1.0) } else { self.expr()? };
            out.push(Mod { stat, mask, value });
            if !self.eat(",") {
                return Ok(out);
            }
        }
    }
}
