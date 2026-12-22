// Lit des données déclarées dans des fichiers TypeScript SANS les exécuter.
//
// Les fiches de Fribbels sont du code. Plutôt que de lancer du code tiers, on
// parcourt son arbre syntaxique et on n'évalue que des formes inoffensives :
// littéraux, tableaux, objets, constantes importées et fonctions fléchées sans
// argument. Tout le reste vaut INCONNU.

import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import ts from "typescript";

export const INCONNU = Symbol("inconnu");

/** Objet dont chaque champ n'est évalué qu'à la demande (imports circulaires). */
class Objet {
  champs = new Map();
  get(cle) {
    return this.champs.has(cle) ? this.champs.get(cle)() : undefined;
  }
}

/** Convertit une valeur évaluée en données JavaScript ordinaires. */
export function brut(v) {
  if (v instanceof Objet) return Object.fromEntries([...v.champs.keys()].map((k) => [k, brut(v.get(k))]));
  if (Array.isArray(v)) return v.map(brut);
  return v;
}

export class Lecteur {
  modules = new Map();

  /** @param racine dossier `src` du dépôt lu ; @param fonctions implémentations locales de fonctions nommées */
  constructor(racine, fonctions = {}) {
    this.racine = racine;
    this.fonctions = fonctions;
  }

  module(fichier) {
    let m = this.modules.get(fichier);
    if (m) return m;
    const arbre = ts.createSourceFile(fichier, readFileSync(fichier, "utf8"), ts.ScriptTarget.Latest, true);
    m = { fichier, noms: new Map(), cache: new Map() };
    this.modules.set(fichier, m);
    for (const s of arbre.statements) {
      if (ts.isImportDeclaration(s) && s.importClause?.namedBindings && ts.isNamedImports(s.importClause.namedBindings)) {
        for (const e of s.importClause.namedBindings.elements) {
          m.noms.set(e.name.text, { import: s.moduleSpecifier.text, nom: (e.propertyName ?? e.name).text });
        }
      } else if (ts.isVariableStatement(s)) {
        for (const d of s.declarationList.declarations) {
          if (ts.isIdentifier(d.name) && d.initializer) m.noms.set(d.name.text, { noeud: d.initializer });
        }
      } else if (ts.isEnumDeclaration(s)) {
        m.noms.set(s.name.text, { enum: s });
      }
    }
    return m;
  }

  resoudre(depuis, cible) {
    const base = cible.startsWith(".") ? path.resolve(path.dirname(depuis), cible) : path.join(this.racine, cible);
    return [`${base}.ts`, path.join(base, "index.ts")].find(existsSync);
  }

  nom(m, nom) {
    if (m.cache.has(nom)) return m.cache.get(nom);
    const d = m.noms.get(nom);
    let v = INCONNU;
    if (d?.noeud) v = this.eval(m, d.noeud);
    else if (d?.enum) v = this.enumeration(m, d.enum);
    else if (d?.import) {
      const f = this.resoudre(m.fichier, d.import);
      if (f) v = this.nom(this.module(f), d.nom);
    }
    m.cache.set(nom, v);
    return v;
  }

  enumeration(m, s) {
    const o = new Objet();
    let suivant = 0;
    for (const e of s.members) {
      const v = e.initializer ? this.eval(m, e.initializer) : suivant;
      if (typeof v === "number") suivant = v + 1;
      o.champs.set(e.name.text, () => v);
    }
    return o;
  }

  cle(m, n) {
    return ts.isComputedPropertyName(n) ? this.eval(m, n.expression) : n.text;
  }

  /** Seul filtre reconnu : `liste.filter(([x]) => x !== CONSTANTE)`. */
  filtrer(m, liste, f) {
    if (!Array.isArray(liste) || !f || !ts.isArrowFunction(f) || !ts.isBinaryExpression(f.body)) return INCONNU;
    const { left, right, operatorToken } = f.body;
    const motif = f.parameters[0]?.name;
    const premier = motif && ts.isArrayBindingPattern(motif) ? motif.elements[0]?.name?.text : undefined;
    if (operatorToken.kind !== ts.SyntaxKind.ExclamationEqualsEqualsToken || !premier || left.text !== premier) return INCONNU;
    const v = this.eval(m, right);
    return v === INCONNU ? INCONNU : liste.filter((l) => l[0] !== v);
  }

  eval(m, n) {
    if (ts.isAsExpression(n) || ts.isSatisfiesExpression(n) || ts.isParenthesizedExpression(n) || ts.isNonNullExpression(n)) {
      return this.eval(m, n.expression);
    }
    if (ts.isStringLiteralLike(n)) return n.text;
    if (ts.isNumericLiteral(n)) return Number(n.text);
    if (ts.isPrefixUnaryExpression(n) && n.operator === ts.SyntaxKind.MinusToken) {
      const v = this.eval(m, n.operand);
      return typeof v === "number" ? -v : INCONNU;
    }
    switch (n.kind) {
      case ts.SyntaxKind.TrueKeyword: return true;
      case ts.SyntaxKind.FalseKeyword: return false;
      case ts.SyntaxKind.NullKeyword: return null;
    }
    if (ts.isIdentifier(n)) return n.text === "undefined" ? undefined : this.nom(m, n.text);
    if (ts.isArrayLiteralExpression(n)) {
      const out = [];
      for (const e of n.elements) {
        if (!ts.isSpreadElement(e)) out.push(this.eval(m, e));
        else {
          const v = this.eval(m, e.expression);
          if (Array.isArray(v)) out.push(...v);
          else out.push(INCONNU);
        }
      }
      return out;
    }
    if (ts.isObjectLiteralExpression(n)) {
      const o = new Objet();
      for (const p of n.properties) {
        if (ts.isPropertyAssignment(p)) {
          const k = this.cle(m, p.name);
          if (k !== INCONNU) o.champs.set(String(k), () => this.eval(m, p.initializer));
        } else if (ts.isShorthandPropertyAssignment(p)) {
          o.champs.set(p.name.text, () => this.nom(m, p.name.text));
        } else if (ts.isGetAccessorDeclaration(p)) {
          const r = p.body?.statements.find(ts.isReturnStatement);
          if (r?.expression) o.champs.set(p.name.text, () => this.eval(m, r.expression));
        } else if (ts.isSpreadAssignment(p)) {
          const v = this.eval(m, p.expression);
          if (v instanceof Objet) for (const [k, f] of v.champs) o.champs.set(k, f);
        }
      }
      return o;
    }
    if (ts.isPropertyAccessExpression(n) || ts.isElementAccessExpression(n)) {
      const o = this.eval(m, n.expression);
      const k = ts.isPropertyAccessExpression(n) ? n.name.text : this.eval(m, n.argumentExpression);
      if (o instanceof Objet && o.champs.has(String(k))) return o.get(String(k));
      return INCONNU;
    }
    if (ts.isArrowFunction(n) && n.parameters.length === 0 && !ts.isBlock(n.body)) {
      return { fonction: () => this.eval(m, n.body) };
    }
    if (ts.isCallExpression(n) && ts.isPropertyAccessExpression(n.expression) && n.expression.name.text === "filter") {
      return this.filtrer(m, this.eval(m, n.expression.expression), n.arguments[0]);
    }
    if (ts.isCallExpression(n) && ts.isIdentifier(n.expression)) {
      const locale = this.fonctions[n.expression.text];
      if (locale) return locale(...n.arguments.map((a) => brut(this.eval(m, a))));
      const f = this.eval(m, n.expression);
      if (n.arguments.length === 0 && typeof f?.fonction === "function") return f.fonction();
    }
    return INCONNU;
  }
}
