// Réduit un kit lu par lire.mjs à ce que l'app garde : une ligne par effet, sans les états
// internes, les instructions d'affichage ni les noms de scripts. Format : voir LISEZMOI.md.

const uniq = (l) => [...new Set(l)];
/** Compteur du script : cumuls, cibles, coups. */
const COMPTE = /(Layer|Layers|Count|Stack|_Num)$/;
const seul = (l) => (l.length > 1 ? l : l[0]);

const NOM = /[A-Za-z_][\w]*/g;
/** Eidolons et traces dont dépend ce qu'une variable reçoit : par sa condition, ou par le paramètre lu. */
const paliers = (d) => uniq([
  ...(d.si ?? []).flatMap((s) => { const m = /^(!\()?(e|tr)\((\d)\)\)?$/.exec(s); return m ? [`${m[1] ? "sans " : ""}${m[2] === "e" ? "E" : "T"}${m[3]}`] : []; }),
  ...[...String(d.v).matchAll(/\$([te])(\d)\./g)].map((m) => m[1].toUpperCase() + m[2]),
]);
/** Remplace une variable du script par ce qu'il y range : un cas par branche, avec son palier (« E6 »). */
export function cas(x, variables = {}, fond = 0) {
  if (typeof x !== "string" || fond > 3) return [{ v: x, si: [] }];
  x = x.replace(/#1662446059\b/g, "n"); // « nombre de cumuls de cet état », dans le langage du jeu
  const nom = (x.match(NOM) ?? []).find((n) => variables[n] && !COMPTE.test(n) && !new RegExp(`[$.]${n}`).test(x));
  if (!nom) return [{ v: x.replace(NOM, (n, i) => (x[i - 1] !== "$" && COMPTE.test(n) ? "n" : n)), si: [] }];
  let l = variables[nom].map((d) => ({ v: d.v, si: paliers(d) }));
  if (l.some((d) => typeof d.v === "string" && (/^[+*-]=/.test(d.v) || new RegExp(`\\b${nom}\\b`).test(d.v)))) return [{ v: x, si: [] }];
  // Sans son palier, la variable garde zéro ; sinon, une remise à zéro n'est pas une valeur de plus.
  const libres = l.filter((d) => d.v !== 0 && !d.si.length);
  l = l.filter((d) => d.v !== 0);
  if (!libres.length && !l.some((d) => d.si.some((y) => y.startsWith("sans ")))) l.push({ v: 0, si: [] });
  l = l.filter((d, i) => l.findIndex((y) => JSON.stringify(y) === JSON.stringify(d)) === i);
  if (l.length > 4) return [{ v: x, si: [] }];
  return l.flatMap((d) => cas(x.replace(new RegExp(`\\b${nom}\\b`, "g"), typeof d.v === "string" && / /.test(d.v) && x !== nom ? `(${d.v})` : String(d.v)), variables, fond + 1).map((y) => ({ v: y.v, si: uniq([...d.si, ...y.si]) })));
}
/** Les valeurs seules, sans leurs cas. */
export const developper = (x, variables) => uniq((Array.isArray(x) ? x : [x]).flatMap((y) => cas(y, variables).map((d) => d.v)));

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

/** Tests du script qui ne changent rien à l'effet : affichage, cible encore valable, camp déjà dit par « sur ». */
const NEUTRES = /^!?\(?(SimulateSpeedUp\(\)|TargetValid\(\w+\)|HitAllCallBackStack\(\)|ConvertDamage\(\)|ContainsParamFlag\(CallBack_\w+\)|camp\(\w+, (ennemi|allié)\)|_originalDamage > 0)\)?$/;
const FIXES = {
  "flag(lanceur, ElationEchoPoint)": "Banger absolu actif", "flag(lanceur, Shield)": "protégé par un bouclier", "flag(défenseur, STAT_SpeedDown)": "cible ralentie",
  "WaveCount(>, 1)": "vagues suivantes", "action(Elation)": "comicompétence", "action(Assist)": "compétence de soutien",
  "TurnOwnerEntity(lanceur)": "pendant son tour", "!(TurnOwnerEntity(lanceur))": "hors de son tour", "TurnOwnerActionPhaseEnd()": "à la fin de son action",
  "!(InsertAction() || InsertAction(UltraSkill))": "hors ultime et action insérée",
};

/** Condition du script dite en clair ; vide si elle ne change rien, null si elle n'a pas de traduction sûre. */
export function clair(s) {
  if (s.startsWith("!(") && s.endsWith(")")) { const c = clair(s.slice(2, -1)); if (c === "") return c; return c && (/^(sans|hors|cible|vagues|à|pendant|protégé|contre) /.test(c) ? null : `sans ${c}`); }
  let m;
  if ((m = /^e\((\d)\)$/.exec(s))) return `E${m[1]}`;
  if ((m = /^tr\((\d)\)$/.exec(s))) return `T${m[1]}`;
  if ((m = /^WaveCount\(==, 1\)$/.exec(s))) return "première vague";
  if (/^MazeSkillAffectCurrentWave\(\)( && WaveCount\(==, 1\))?$/.test(s)) return "technique utilisée";
  if (/^action\((Normal|Skill|Ultra)\)( \|\| action\((Normal|Skill|Ultra)\))*$/.test(s)) return [...s.matchAll(/\((\w+)\)/g)].map((x) => ({ Normal: "ATQ normale", Skill: "compétence", Ultra: "ultime" })[x[1]]).join(" ou ");
  if (s === "type(fua)") return "attaque de suivi";
  if (NEUTRES.test(s)) return "";
  if (FIXES[s] !== undefined) return FIXES[s];
  if ((m = /^StatusCount\((?:autre|cible|défenseur), >=, (\d)\)$/.exec(s))) return m[1] === "1" ? "cible affectée d'un malus" : `cible à ${m[1]} malus ou plus`;
  if ((m = /^!faible\((?:autre|cible|défenseur), (\w+)\)$/.exec(s))) return `cible sans faiblesse (${m[1]})`;
  if ((m = /^(vit|pv|atk|dc|tc|rupture|energie)\((porteur|lanceur|autre|cible)\) (>=|<=|>|<) (-?[\d.]+)$/.exec(s))) {
    const pct = m[1] === "pv" && Number(m[4]) <= 1;
    return `${{ vit: "VIT", pv: "PV", atk: "ATQ", dc: "DGT crit.", tc: "taux crit.", rupture: "effet de rupture", energie: "énergie" }[m[1]]}${m[2] === "autre" || m[2] === "cible" ? " de la cible" : ""} ${{ ">=": "≥", "<=": "≤" }[m[3]] ?? m[3]} ${pct ? `${Math.round(m[4] * 100)} %` : m[4].replace(".", ",")}`;
  }
  if ((m = /^faible\((?:autre|cible|défenseur), (\w+)\)$/.exec(s))) return `cible faible (${m[1]})`;
  if ((m = /^flag\((?:autre|cible|défenseur), Break\)$/.exec(s))) return "cible en Rupture de faiblesse";
  return null;
}

/** Altérations reconnues à l'étiquette que le script leur donne. */
const ALTERATIONS = {
  STAT_DOT_Burn: "brûlure", STAT_DOT_Electric: "stupéfaction", STAT_DOT_Poison: "faille du vent", STAT_DOT_Bleed: "saignement", 
  STAT_CTRL_Frozen: "gel", STAT_Confine: "imprisonnement", STAT_Entangle: "enchevêtrement", STAT_CTRL_Confine: "imprisonnement", STAT_CTRL_Entangle: "enchevêtrement",
  STAT_AttachWeakness: "faiblesse", STAT_DOT: "dégâts sur la durée",
};

const DOT = { brûlure: "Fire", stupéfaction: "Thunder", "faille du vent": "Wind", saignement: "Physical" };

/** Un coup entier répété (`n` : la valeur vaut pour chacun), ou une valeur partagée entre plusieurs coups
 *  (`parts`, dont la somme fait 1). Un partage incomplet dans le script n'est pas dit. */
function frappes(parts) {
  if (!(parts?.length > 1)) return {};
  const p = parts.map((x) => (typeof x === "string" && /^1 \/ \d+$/.test(x) ? 1 / Number(x.slice(4)) : x));
  if (p.every((x) => x === 1)) return { n: p.length };
  const total = p.reduce((s, x) => s + (typeof x === "number" ? x : NaN), 0);
  return Math.abs(total - 1) < 0.011 ? { parts: p.map((x) => Math.round(x * 1000) / 1000) } : {};
}

/** Montants que le script calcule pendant le combat, écrits à la main d'après le texte du jeu
 *  (kits-formules.json) : [« f=dc.conv de=130602 si=E6 var » (`reste` : a des tests non traduits ; `nu` : aucune condition hors traces et eidolons), ce qui change ou null], ou [« + », ligne].
 *  `quand` : condition écrite en clair, ajoutée à celles de la ligne ; elle remplace les tests du script non traduits (`reste`). */
function completer(lignes, formules, id, nom) {
  let l = lignes;
  const va = (x, y) => (Array.isArray(x) ? x : [x]).map(String).includes(y);
  for (const [choix, change] of formules) {
    if (choix === "+") { l = [...l, change]; continue; }
    const { quand, ...suite } = change ?? {};
    const mets = change && suite;
    const tests = choix.split(" ").map((t) => (t === "var" || t === "reste" ? (x) => x[t] : t === "nu" ? (x) => !x.reste && (x.si ?? []).every((y) => /^(sans )?[TE]\d$/.test(y)) : ((c, y) => (x) => va(x[c], y))(t.slice(0, t.indexOf("=")), t.slice(t.indexOf("=") + 1).replaceAll("_", " "))));
    const bon = (x) => tests.every((t) => t(x));
    if (!l.some(bon)) { console.warn(`kits-formules.json : ${nom ?? id} « ${choix} » ne correspond plus à rien`); continue; }
    l = l.flatMap((x) => (!bon(x) ? [x] : mets === null ? [] : [Object.fromEntries(Object.entries({ ...x, ...("v" in mets ? { var: undefined } : {}), ...mets, ...(quand ? { si: uniq([...(mets.si ?? x.si ?? []), quand]), reste: undefined } : {}) }).filter(([, y]) => y !== null && y !== undefined))]));
  }
  return l;
}

const FIN_DE_TOUR = ["pendant son tour", "à la fin de son action"];
/** Une même ligne n'est dite qu'une fois : le script l'écrit parfois deux fois (avance reportée à la fin de
 *  l'action, branche avec et sans un eidolon, deux compétences qui font la même chose). */
function reunir(lignes) {
  const cle = (x, si) => JSON.stringify(Object.entries({ ...x, de: 0, si: si?.length ? [...si].sort() : 0 }).filter(([, v]) => v !== undefined).sort(([a], [b]) => (a < b ? -1 : 1)));
  const joindre = (l) => {
    const m = new Map();
    for (const x of l) {
      const c = cle(x, x.si);
      const y = m.get(c);
      if (y) y.de = uniq([...(y.de ?? []), ...(x.de ?? [])]);
      else m.set(c, { ...x });
    }
    return [...m.values()];
  };
  let l = joindre(lignes);
  const cles = new Set(l.map((x) => cle(x, x.si)));
  l = l.filter((x) => !(x.si?.some((s) => FIN_DE_TOUR.includes(s)) && cles.has(cle(x, x.si.filter((s) => !FIN_DE_TOUR.includes(s))))));
  // Avec et sans l'eidolon, tout le reste égal : l'eidolon n'y change rien.
  for (const x of [...l]) {
    const e = x.si?.find((s) => /^sans [TE]\d$/.test(s) && x.si.filter((y) => /^sans /.test(y)).length === 1);
    if (!e) continue;
    const autre = x.si.map((s) => (s === e ? e.slice(5) : s));
    const y = l.find((z) => cle(z, z.si) === cle(x, autre));
    if (!y) continue;
    l = l.filter((z) => z !== y);
    x.si = x.si.filter((s) => s !== e);
    if (!x.si.length) delete x.si;
  }
  return joindre(l);
}

/** `constantes` : paramètres qui ne changent pas avec le niveau (traces, eidolons, ensembles). */
export function alleger(kit, constantes = kit.parametres ?? {}, genres = new Map(), { id = "", nom, formules = [], connus = (x) => x } = {}) {
  const chiffrer = (x) => {
    if (Array.isArray(x)) return uniq(x.map(chiffrer));
    if (x && typeof x === "object") return Object.fromEntries(Object.entries(x).map(([c, y]) => [c, chiffrer(y)]));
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
  /** Une ligne par cas quand la valeur change avec un eidolon ou une trace. */
  const decliner = (x, ligne) => {
    const l = (Array.isArray(x) ? x : [x]).flatMap((y) => cas(y, kit.variables)).map((d) => ({ v: chiffrer(d.v), si: uniq([...d.si, ...paliers({ v: d.v })]) }));
    const tous = uniq(l.flatMap((d) => d.si)).filter((c) => !c.startsWith("sans "));
    const groupes = new Map();
    for (const d of l) {
      const si = uniq([...d.si, ...tous.filter((c) => !d.si.includes(c) && !d.si.includes(`sans ${c}`)).map((c) => `sans ${c}`)]).sort();
      const cle = si.join();
      groupes.set(cle, { si, v: uniq([...(groupes.get(cle)?.v ?? []), d.v]) });
    }
    const dits = ligne.si ?? [];
    let g = [...groupes.values()];
    if (g.some((d) => !lisible(d.v))) g = [{ v: l.map((d) => d.v), si: [] }];
    for (const d of g) {
      if (d.si.some((c) => dits.includes(`sans ${c}`) || (c.startsWith("sans ") && dits.includes(c.slice(5))))) continue;
      const v = seul(d.v.length > 1 ? d.v.filter((y) => y !== 0 || d.v.length > 2) : d.v);
      if (v === 0 && g.length > 1) continue;
      const si = uniq([...dits, ...d.si]);
      lignes.push({ ...ligne, ...(lisible(v) ? { v } : { v: undefined, var: 1 }), si: si.length ? si : undefined });
    }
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
    for (const s of uniq(l)) { const c = clair(chiffrer(s)); if (c !== "") (c ? dit : reste).push(c ?? s); }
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
      decliner(x.v, {
        de: de.length ? de : undefined,
        f: x.f, el: x.el, v: undefined,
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
  // Altérations du jeu : dégâts sur la durée, contrôles, faiblesse posée. Leur montant est donné à la pose.
  for (const [n, e] of Object.entries(etats)) {
    const nom = Object.entries(ALTERATIONS).find(([d]) => e.flags?.includes(d))?.[1] ?? (n === "MCommon_CTRL_Taunt" ? "provocation" : undefined);
    if (!nom) continue;
    for (const p of e.poses ?? []) {
      const de = (p.de ?? []).filter((d) => d !== "?");
      if (!de.length) continue;
      const val = Object.entries(p.valeurs ?? {});
      const trouve = (r) => val.find(([c]) => r.test(c))?.[1];
      const v = nom === "faiblesse" ? trouve(/^MDF_PropertyValue$/) : trouve(/^(Modifier_\w+|Basic)_Damage(Percentage|Ratio)$/);
      const c = conditions(p.si ?? []);
      const un = (x) => { const y = x === undefined ? undefined : chiffrer(developper(x, kit.variables)); return y && lisible(y) ? seul(y) : undefined; };
      const ligne = {
        de, a: "altération", nom, v: undefined, plafond: un(trouve(/MaxPercentage$/)),
        sur: seul(p.sur === "porteur" ? (p.etat ? porteurs(p.etat) : ["soi"]) : [qui(p.sur, true)]),
        malus: true, duree: un(p.duree ?? e.duree), baisse: e.baisse === "début de tour" && un(p.duree ?? e.duree) ? "début" : undefined,
        chance: un(p.chance), max: un(p.max ?? e.max) === 1 ? undefined : un(p.max ?? e.max),
        si: c.si.length ? c.si : undefined, reste: c.reste || undefined,
      };
      if (v === undefined) lignes.push(ligne);
      else decliner(v, ligne);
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
    const ligne = {
      de, a: g, el, type: a.a === "dégâts" ? seul(a.type ? [a.type] : uniq(de.map((d) => genres.get(d)).filter(Boolean))) : undefined,
      base: typeof a.base === "string" && a.base.length < 24 ? a.base : undefined,
      v: undefined, plus: plus.v || undefined,
      sur: a.sur === "porteur" ? (a.etat ? seul(porteurs(a.etat)) : "soi") : qui(a.sur, a.a === "dégâts" || a.a === "purge" && a.type === "Buff" ? true : false) ?? undefined,
      // L'énergie ordinaire de l'attaque (AddRatio) n'est pas un effet du kit : laissée de côté.
      // Énergie : part de l'énergie max, et montant que l'efficacité de régénération ne change pas.
      part: energie && a.v === undefined && a.fixe === undefined && a.partFixe !== undefined ? 1 : undefined,
      fixe: energie && (a.fixe ?? a.partFixe) !== undefined ? 1 : undefined,
      mode: a.a === "action" && a.mode === "Set" ? "fixe" : undefined,
      ...frappes(a.parts),
      si: c.si.length ? c.si : undefined, reste: c.reste || undefined,
    };
    if (montant === "tous") lignes.push({ ...ligne, v: "tous" });
    else decliner(montant, ligne);
  }
  // Les dégâts sur la durée d'une altération sont dits par sa ligne.
  const alteres = new Set(lignes.filter((l) => l.a === "altération").map((l) => DOT[l.nom]));
  let l = lignes.filter((x) => !(x.a === "dégâts" && x.var && x.type === "dot" && alteres.has(x.el)));
  // Dans une compétence du mnémesprit, « soi » est le mnémesprit.
  const memo2 = (d) => /^\d{7}$/.test(d) && !d.startsWith(id);
  if (id) for (const x of l) if (x.de?.length && x.de.every(memo2)) x.sur = typeof x.sur === "string" ? x.sur.replace(/^soi$/, "esprit") : x.sur?.map((y) => (y === "soi" ? "esprit" : y));
  // Un cumul ajouté à des dégâts sur la durée déjà dits n'en est pas une autre.
  l = l.filter((x) => !(x.a === "altération" && x.nom === "dégâts sur la durée" && x.v === undefined));
  // Les dégâts d'une technique ne valent qu'au combat qu'elle ouvre.
  for (const x of l) if (x.a === "dégâts" && x.type === "tech" && x.reste) { x.si = uniq([...(x.si ?? []), "technique utilisée"]); delete x.reste; }
  // Une ligne qui ne vient que d'une trace ou d'un eidolon dit toujours laquelle.
  const nomme = (x) => {
    const [d, ...autres] = x.de ?? [];
    const e = /^[te]\d$/.test(d ?? "") && !autres.length && d.toUpperCase();
    return e && !(x.si ?? []).includes(e) ? { ...x, si: [e, ...(x.si ?? [])] } : x;
  };
  l = completer(connus(l), formules, id, nom).map(nomme).map((x) => ({ ...x, v: chiffrer(x.v), plus: chiffrer(x.plus), max: chiffrer(x.max), duree: chiffrer(x.duree), chance: chiffrer(x.chance) }));
  l = reunir(l);
  // Ce qu'un eidolon ou une trace ajoute à une compétence se lit aussi depuis cet eidolon ou cette trace.
  for (const x of l) for (const c of x.si ?? []) if (/^[ET]\d$/.test(c) && x.de && !x.de.includes(c.toLowerCase())) x.de = [...x.de, c.toLowerCase()];
  // Une ligne sans origine vient d'une capacité que rien n'appelle : elle n'apprend rien au joueur.
  for (const x of l) if (!x.de && JSON.stringify(x.v ?? "").includes("$ex.")) x.de = ["ex"];
  const vues = new Set();
  return l.filter((x) => x.de).map((x) => JSON.parse(JSON.stringify(x))).filter((x) => { const s = JSON.stringify(x); return !vues.has(s) && vues.add(s); });
}
