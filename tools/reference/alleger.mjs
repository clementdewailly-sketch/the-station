// Réduit un kit lu par lire.mjs à ce que l'app garde : une ligne par effet, sans les états
// internes, les instructions d'affichage ni les noms de scripts. Format : voir LISEZMOI.md.

const uniq = (l) => [...new Set(l)];
/** Compteur du script : cumuls, cibles, coups. */
const COMPTE = /(Layer|Layers|Count|Stack|_Num)$/;
const seul = (l) => (l.length > 1 ? l : l[0]);

const NOM = /[A-Za-z_][\w]*/g;
/** Remplace une variable du script par ce qu'il y range ; plusieurs branches donnent plusieurs valeurs. */
export function developper(x, variables = {}, fond = 0) {
  if (Array.isArray(x)) return uniq(x.flatMap((y) => developper(y, variables, fond)));
  if (typeof x !== "string" || fond > 3) return [x];
  const nom = (x.match(NOM) ?? []).find((n) => variables[n] && !COMPTE.test(n) && !new RegExp(`[$.]${n}`).test(x));
  if (!nom) return [x.replace(NOM, (n, i) => (x[i - 1] !== "$" && COMPTE.test(n) ? "n" : n))];
  let l = uniq(variables[nom].map((d) => d.v));
  if (l.some((d) => typeof d === "string" && (/^[+*-]=/.test(d) || new RegExp(`\\b${nom}\\b`).test(d)))) return [x];
  // Une remise à zéro n'est pas une valeur de plus.
  if (l.some((d) => d !== 0)) l = l.filter((d) => d !== 0);
  return l.length > 4 ? [x] : uniq(l.flatMap((d) => developper(x.replace(new RegExp(`\\b${nom}\\b`, "g"), typeof d === "string" && /[ ]/.test(d) && x !== nom ? `(${d})` : String(d)), variables, fond + 1)));
}

/** Bénéficiaire d'un effet : « soi », « équipe », « coéquipiers », « allié », « ennemi », « ennemis »,
 *  « voisins », « esprit » (mnémesprit), « maître » ; suivi de « ? » si le script choisit parmi eux. */
function qui(sur, malus) {
  if (!sur) return null;
  const choisi = / > |SortBy|au hasard/.test(sur) ? "?" : "";
  if (/^(lanceur|Caster)$/.test(sur)) return "soi";
  if (/^au hasard\(ennemis|^camp ennemi > .*Take/.test(sur)) return "ennemi?";
  if (/^(ennemis|camp ennemi)/.test(sur)) return "ennemis" + choisi;
  if (/^(coéquipiers|équipe(\.\w+)* - lanceur|camp allié(\.RemoveBattleEvent)? - (lanceur|porteur))/.test(sur)) return "coéquipiers" + choisi;
  if (/^(mnémesprit|porteur\.GetServant|camp allié\.GetServant)$/.test(sur)) return "esprit";
  if (/^(lanceur \+ mnémesprit|mnémesprit \+ lanceur|lanceur \+ maître|maître \+ lanceur|porteur \+ porteur\.GetServant)$/.test(sur)) return "soi+esprit";
  if (/^(équipe|camp allié|AllLightTeam|AllUnselectable)/.test(sur)) return "équipe" + choisi;
  if (sur === "maître") return "maître";
  if (/^(voisins|ModifierOwnerAdjoinEntity)$/.test(sur)) return malus ? "voisins" : "alliés voisins";
  if (/^(cible|cibles|cible\+voisins|cibles touchées|cible \+ .*|cibles \+ .*|défenseur)$/.test(sur)) return malus === true ? "ennemi" : malus === false ? "allié" : "cible";
  if (/^autre$/.test(sur)) return malus === true ? "ennemi" : "allié";
  return "autre";
}

/** Condition du script dite en clair ; null si elle n'a pas de traduction sûre. */
export function clair(s) {
  if (s.startsWith("!(") && s.endsWith(")")) { const c = clair(s.slice(2, -1)); return c && (/^(sans|hors) /.test(c) ? null : `sans ${c}`); }
  let m;
  if ((m = /^e\((\d)\)$/.exec(s))) return `E${m[1]}`;
  if ((m = /^tr\((\d)\)$/.exec(s))) return `T${m[1]}`;
  if ((m = /^WaveCount\(==, 1\)$/.exec(s))) return "première vague";
  if (/^MazeSkillAffectCurrentWave\(\)( && WaveCount\(==, 1\))?$/.test(s)) return "technique utilisée";
  if (/^action\((Normal|Skill|Ultra)\)( \|\| action\((Normal|Skill|Ultra)\))*$/.test(s)) return [...s.matchAll(/\((\w+)\)/g)].map((x) => ({ Normal: "ATQ normale", Skill: "compétence", Ultra: "ultime" })[x[1]]).join(" ou ");
  if (s === "type(fua)") return "attaque de suivi";
  if ((m = /^(vit|pv|atk|dc|tc|rupture|energie)\((porteur|lanceur|autre|cible)\) (>=|<=|>|<) (-?[\d.]+)$/.exec(s))) {
    const pct = m[1] === "pv" && Number(m[4]) <= 1;
    return `${{ vit: "VIT", pv: "PV", atk: "ATQ", dc: "DGT crit.", tc: "taux crit.", rupture: "effet de rupture", energie: "énergie" }[m[1]]}${m[2] === "autre" || m[2] === "cible" ? " de la cible" : ""} ${{ ">=": "≥", "<=": "≤" }[m[3]] ?? m[3]} ${pct ? `${Math.round(m[4] * 100)} %` : m[4].replace(".", ",")}`;
  }
  if ((m = /^faible\((?:autre|cible|défenseur), (\w+)\)$/.exec(s))) return `cible faible (${m[1]})`;
  if ((m = /^flag\((?:autre|cible|défenseur), Break\)$/.exec(s))) return "cible en Rupture de faiblesse";
  return null;
}

/** `constantes` : paramètres qui ne changent pas avec le niveau (traces, eidolons, ensembles). */
export function alleger(kit, constantes = kit.parametres ?? {}, genres = new Map()) {
  const chiffrer = (x) => {
    if (Array.isArray(x)) return uniq(x.map(chiffrer));
    if (typeof x !== "string") return typeof x === "number" ? Number(x.toPrecision(6)) : x;
    const s = x.replace(/\$(t\d|e\d|ex|s\d)\.(\d+)/g, (t, c, i) => (constantes[c]?.[i - 1] === undefined ? t : String(constantes[c][i - 1])));
    if (/^[\d\s+\-*/().]+$/.test(s)) {
      const n = Function(`"use strict";return (${s})`)();
      if (Number.isFinite(n)) return Number(n.toPrecision(6));
    }
    return s;
  };
  /** Une valeur lisible ne contient que des nombres, des paramètres et « n », le nombre de cumuls. */
  const lisible = (x) => (Array.isArray(x) ? x : [x]).every((y) => typeof y === "number" || (typeof y === "string" && /^([\d\s+\-*/().]|\$c|\$ex|\$|\bn\b)+$/.test(y)));
  const valeur = (x) => {
    const l = x === undefined || x === null ? [x] : uniq(developper(x, kit.variables).map(chiffrer));
    const y = seul(l);
    if (y === undefined || y === null) return {};
    return lisible(y) ? { v: y } : { var: 1 };
  };
  const { etats } = kit;
  const malus = (e) => (e.type === "malus" ? true : e.type === "bienfait" ? false : undefined);

  /** Qui porte un état : remonte de pose en pose jusqu'à une cible connue. */
  const memo = new Map();
  const porteurs = (n, vus = new Set()) => {
    if (memo.has(n)) return memo.get(n);
    if (vus.has(n)) return [];
    vus.add(n);
    const e = etats[n];
    if (!e?.poses?.length) return ["soi"];
    const l = uniq(e.poses.flatMap((p) => {
      if (p.sur !== "porteur") return [qui(p.sur, malus(e))];
      return p.etat && p.etat !== n ? porteurs(p.etat, vus) : [];
    }).filter(Boolean));
    if (vus.size === 1) memo.set(n, l);
    return l;
  };
  const conditions = (l) => {
    const dit = [], reste = [];
    for (const s of uniq(l)) { const c = clair(chiffrer(s)); (c ? dit : reste).push(c ?? s); }
    // « E6 » et « sans E6 » dans la même liste : deux branches du script, donc aucune condition.
    return { si: dit.filter((c) => !dit.includes(`sans ${c}`) && !(c.startsWith("sans ") && dit.includes(c.slice(5)))), reste: reste.length };
  };
  const lignes = [];
  for (const [n, e] of Object.entries(etats)) {
    if (/PreShow|_Hint|_Camera/i.test(n)) continue;
    for (const x of e.effets ?? []) {
      if (x.f.startsWith("?")) continue;
      const poses = e.poses ?? [];
      const de = uniq(poses.flatMap((p) => p.de ?? []).filter((d) => d !== "?"));
      const commune = poses.length ? (poses[0].si ?? []).filter((s) => poses.every((p) => p.si?.includes(s))) : [];
      const c = conditions([...commune, ...(x.si ?? [])]);
      // Posé puis retiré par la même action : ne vaut que pendant elle.
      const pendant = poses.length > 0 && poses.every((p) => p.par && (e.retraits ?? []).some((r) => r.par === p.par));
      const duree = chiffrer(uniq(poses.map((p) => p.duree ?? e.duree).filter((y) => y !== undefined)));
      const max = chiffrer(uniq(poses.map((p) => p.max ?? e.max).filter((y) => y !== undefined && y !== 1)));
      const chance = chiffrer(uniq(poses.map((p) => p.chance).filter((y) => y !== undefined)));
      const un = (l) => (l.length && lisible(l) ? (l.length === 1 ? l[0] : l) : undefined);
      const sur = x.sur && x.sur !== "porteur" ? [qui(x.sur, malus(e)) ?? "autre"] : porteurs(n);
      lignes.push({
        de: de.length ? de : undefined,
        f: x.f, el: x.el, ...valeur(x.v),
        sur: seul(sur),
        // Un effet lu pendant le calcul d'un coup : « donnés » par le porteur ou « reçus » par lui.
        coups: x.cote === "attaquant" ? "donnés" : x.cote ? "reçus" : undefined,
        champ: x.cote === "attaquant" && x.champ === "ennemi" ? "ennemi" : undefined,
        types: x.types,
        malus: e.type === "malus" || undefined,
        pendant: pendant || undefined,
        duree: un(duree), baisse: un(duree) && e.baisse === "début de tour" ? "début" : undefined,
        chance: un(chance), max: un(max),
        parPorteur: e.cumul === "ReplaceByCaster" && !sur.includes("soi") ? 1 : undefined,
        si: c.si.length ? c.si : undefined, reste: c.reste || undefined,
      });
    }
  }
  const GARDE = { dégâts: "dégâts", soin: "soin", bouclier: "bouclier", action: "action", énergie: "énergie", pc: "pc", purge: "purge", "perte de PV": "perte" };
  for (const a of kit.actions) {
    const g = GARDE[a.a];
    if (!g) continue;
    const de = (a.de ?? []).filter((d) => d !== "?");
    if (!de.length) continue;
    const c = conditions(a.si ?? []);
    const el = /^[A-Z]\w+$/.test(a.el ?? "") ? a.el : undefined;
    const energie = a.a === "énergie";
    const montant = a.pct ?? a.v ?? (energie ? undefined : a.part) ?? a.nombre ?? (energie ? a.fixe ?? a.partFixe : undefined);
    if (montant === undefined || montant === null) continue;
    const plus = valeur(energie ? undefined : (a.plus ?? a.fixe ?? a.partFixe));
    lignes.push({
      de, a: g, el, type: a.a === "dégâts" ? seul(a.type ? [a.type] : uniq(de.map((d) => genres.get(d)).filter(Boolean))) : undefined,
      base: typeof a.base === "string" && a.base.length < 24 ? a.base : undefined,
      ...(montant === "tous" ? { v: "tous" } : valeur(montant)), plus: plus.v || undefined,
      sur: a.sur === "porteur" ? (a.etat ? seul(porteurs(a.etat)) : "soi") : qui(a.sur, a.a === "dégâts" || a.a === "purge" && a.type === "Buff" ? true : false) ?? undefined,
      // L'énergie ordinaire de l'attaque (AddRatio) n'est pas un effet du kit : laissée de côté.
      // Énergie : part de l'énergie max, et montant que l'efficacité de régénération ne change pas.
      part: energie && a.v === undefined && a.fixe === undefined && a.partFixe !== undefined ? 1 : undefined,
      fixe: energie && (a.fixe ?? a.partFixe) !== undefined ? 1 : undefined,
      mode: a.a === "action" && a.mode === "Set" ? "fixe" : undefined,
      n: a.parts?.length > 1 ? a.parts.length : undefined,
      si: c.si.length ? c.si : undefined, reste: c.reste || undefined,
    });
  }
  // Une ligne sans origine vient d'une capacité que rien n'appelle : elle n'apprend rien au joueur.
  for (const l of lignes) if (!l.de && JSON.stringify(l.v ?? "").includes("$ex.")) l.de = ["ex"];
  const vues = new Set();
  return lignes.filter((l) => l.de).map((l) => JSON.parse(JSON.stringify(l))).filter((l) => { const s = JSON.stringify(l); return !vues.has(s) && vues.add(s); });
}
