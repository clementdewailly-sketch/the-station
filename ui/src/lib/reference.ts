// Base de référence tirée des scripts du jeu : effets des kits et fiches des ennemis.
// Format : tools/reference/LISEZMOI.md.

import type { Variant } from "./types";

type Amount = number | string;
/** Montant tiré d'une stat : `taux` × stat, ou `gain` par tranche de `pas` au-delà de `seuil`, plus `plus`, sans dépasser `max`. */
export interface StatShare {
  stat: string;
  /** À qui est la stat ; absent : au personnage du kit. */
  de?: string;
  taux?: Amount;
  seuil?: Amount;
  pas?: Amount;
  gain?: Amount;
  /** Au plus tant de points de la stat comptés, au-delà du seuil ou en tout. */
  excedent?: Amount;
  statMax?: Amount;
  plus?: Amount;
  max?: Amount;
  plafond?: StatShare;
  aussi?: StatShare;
  note?: string;
}
/** Formule en « n », et ce que « n » compte. */
export interface CountShare { n: Amount | Amount[]; par?: string; note?: string }
/** Nombre, formule (« $131003.1 * n »), plusieurs valeurs selon le cas, ou montant qui dépend d'une stat. */
export type RefValue = Amount | Amount[] | StatShare | CountShare;

export interface KitLine {
  /** Ce qui le donne : compétence (« 131003 »), « t1 » à « t3 », « e1 » à « e6 », « ex », « c » (cône), « s2 »/« s4 ». */
  de: string[];
  /** Effet : le facteur du calcul où il entre. */
  f?: string;
  /** Action : dégâts, soin, bouclier, action, tour, énergie, pc, purge, perte, altération, détail (`nom` : ce que vaut `v`). */
  a?: string;
  /** Altération posée : brûlure, stupéfaction, faille du vent, saignement, gel, faiblesse, provocation… */
  nom?: string;
  /** Saignement : au plus cette part de l'ATQ. */
  plafond?: RefValue;
  el?: string;
  v?: RefValue;
  /** Le montant dépend du combat : la valeur n'est pas donnée. */
  var?: 1;
  plus?: RefValue;
  /** Détail compté en points, en tours, en cumuls… et non en pourcentage. */
  unite?: string;
  sur?: string | string[];
  /** Lu pendant le calcul d'un coup : ceux que le porteur donne, ou ceux qu'il reçoit. */
  coups?: "donnés" | "reçus";
  /** Agit sur les valeurs de l'ennemi (DÉF, RÉS, vulnérabilité), pour les seuls coups du porteur. */
  champ?: "ennemi";
  types?: string[];
  type?: string;
  base?: string;
  malus?: true;
  /** Ne vaut que pendant l'action qui le donne. */
  pendant?: true;
  duree?: RefValue;
  /** Le tour est compté au début du tour du porteur, et non à la fin. */
  baisse?: "début";
  chance?: RefValue;
  max?: RefValue;
  /** Deux porteurs du même kit le cumulent. */
  parPorteur?: 1;
  part?: 1;
  /** Énergie : `part` = part de l'énergie max ; `fixe` = la régénération d'énergie n'y change rien. */
  fixe?: 1;
  mode?: "fixe";
  /** Donné tant de fois, au montant entier à chaque fois. */
  n?: number;
  /** Montant partagé entre plusieurs coups : la part de chacun (somme 1). */
  parts?: number[];
  si?: string[];
  /** Conditions du script sans traduction : le texte de la compétence les dit. */
  reste?: number;
}

export interface PackInfo { format: number; source: string; built_at: number; fingerprint: string }

export interface ReferencePack {
  info: PackInfo;
  /** Par numéro de personnage ; la version renforcée porte un 1 devant (« 11005 »). */
  persos: Record<string, KitLine[]>;
  cones: Record<string, KitLine[]>;
  ensembles: Record<string, Record<"2" | "4", KitLine[]>>;
}

/** « tous » : toute l'équipe du joueur ; « allies » : les autres ennemis ; « porteur » : plus tard, par l'état déjà posé. */
export type EnemyTarget = "cible" | "voisins" | "tous" | "soi" | "allies" | "porteur";
export interface EnemyHit { sur: EnemyTarget; pct?: number | number[]; variable?: 1; si?: 1; base?: string; n?: number }
export interface EnemyState {
  fr: string;
  malus?: true;
  sur: EnemyTarget;
  /** Chance de base : l'ennemi y ajoute ses chances d'effet, ta RÉS aux effets la réduit. */
  chance?: number | number[];
  duree?: number | number[];
  max?: number | number[];
  si?: 1;
  v?: { f: string; el?: string; v: number | number[] }[];
}
export interface EnemyAttack {
  id: number;
  fr: string;
  en: string;
  genre?: string;
  el?: number;
  texte?: string;
  /** Énergie donnée à chaque personnage touché. */
  energie?: number;
  /** Part de son tour avant d'agir à nouveau (1 par défaut). */
  delai?: number;
  phases?: number[];
  menace?: true;
  coups?: EnemyHit[];
  etats?: EnemyState[];
}
export interface EnemyPhase { n: number; faible: number[]; res: number[]; res_malus?: Record<string, number> }
export interface Enemy {
  id: number;
  fr: string;
  en: string;
  camp?: number;
  /** 0 ennemi ordinaire, 1 élite, 2 boss, 3 grand boss. */
  rang: 0 | 1 | 2 | 3;
  /** Image « monster/icon/<icone>.png », comme les boss en cours. */
  icone: string;
  /** La source des images n'a pas encore la sienne. */
  sans_image?: boolean;
  /** PV, ATQ, DÉF, VIT, à multiplier par la ligne du niveau. */
  base: [number, number, number, number];
  /** Robustesse d'une barre, comme sur les fiches du jeu. */
  robustesse: number;
  barres?: number;
  res_effets?: number;
  crit?: number;
  faible: number[];
  res: number[];
  res_malus?: Record<string, number>;
  /** Absent du bestiaire du jeu (invocation, variante). */
  hors?: true;
  /** Modèles des autres versions du même ennemi. */
  autres?: number[];
  phases?: EnemyPhase[];
  attaques: EnemyAttack[];
  /** Boss en cours dont les coups diffèrent de cette fiche : numéro du monstre dans rotations.json, puis de l'attaque. */
  versions?: Record<string, Record<string, EnemyHit[]>>;
  /** Mécanismes expliqués par le jeu en fin de jeu (Fantômes de l'apocalypse, Arbitre de l'instable). */
  guide?: { de: number; mecanismes: { fr: string; texte: string }[]; phases: { fr: string; texte: string; reponse: string }[] };
}
export interface EnemyPack {
  info: PackInfo;
  camps: Record<string, { fr: string; en: string }>;
  /** Par niveau (1 à 100) : multiplicateurs de PV, ATQ, DÉF, VIT, puis chances d'effet et RÉS aux effets ajoutées. */
  niveaux: [number, number, number, number, number, number][];
  ennemis: Enemy[];
}

/** Statistiques d'un ennemi à un niveau, hors multiplicateurs propres à un mode. */
export function enemyStats(pack: EnemyPack, e: Enemy, level: number) {
  const n = pack.niveaux[Math.min(100, Math.max(1, Math.round(level))) - 1];
  const [hp, atk, def, spd] = e.base.map((x, i) => x * n[i]);
  return { hp: Math.round(hp), atk: Math.round(atk), def: Math.round(def), spd: Math.round(spd * 10) / 10, effectHit: n[4], effectRes: (e.res_effets ?? 0) + n[5] };
}

/** Facteurs du calcul, dits comme dans le jeu. */
export const factorNames: Record<string, string> = {
  "atk%": "ATQ", atk: "ATQ fixe", "atk.conv": "ATQ convertie", "def%": "DÉF", def: "DÉF fixe", "def.fixe": "DÉF imposée", "pv%": "PV max", pv: "PV max fixes", "pv.conv": "PV max convertis",
  "pv.bloques": "PV max bloqués", "vit%": "VIT", vit: "VIT fixe", "vit.conv": "VIT convertie", "vit.base": "VIT de base", "vit.fixe": "VIT imposée", tc: "taux CRIT", "tc.conv": "taux CRIT converti", "tc.fixe": "taux CRIT imposé",
  "crit.force": "coup critique garanti", dc: "DGT CRIT", "dc.conv": "DGT CRIT convertis", "dc.fixe": "DGT CRIT imposés", dgt: "DGT infligés", "dgt.dot": "DGT sur la durée", "dgt.rupture": "DGT de Rupture",
  initiaux: "part des DGT initiaux", "mult+": "multiplicateur de l'attaque", controle: "résistance aux effets de contrôle", transfert: "des DGT subis reportés sur ce personnage", barre: "de la robustesse max, en barre supplémentaire", vuln: "DGT subis", reduction: "réduction des DGT subis", affaiblissement: "affaiblissement", pen: "PÉN de RÉS", res: "RÉS", er: "effet de Rupture", "er.conv": "effet de Rupture converti",
  efficacite: "efficacité de Rupture de faiblesse", "robustesse.hors.faiblesse": "robustesse réduite hors faiblesse", "robustesse.subie": "robustesse perdue", ehr: "chances d'application des effets", eres: "RÉS aux effets",
  regen: "régénération d'énergie", "energie.max": "énergie max", jauge: "gain de jauge", "jauge.max": "jauge max", "jauge2.max": "jauge max", soins: "soins prodigués", "soins.conv": "soins prodigués convertis", "soins.recus": "soins reçus",
  boucliers: "boucliers donnés", "agressivite%": "agressivité", "agressivite.base": "agressivité de base", allegresse: "allégresse", "allegresse.conv": "allégresse convertie", egaiement: "DGT d'allégresse",
  "panache.compte": "Panache compté", "panache.compte+": "Panache compté", "panache.actif": "Panache pris en compte", montant: "DGT ajoutés",
};
/** Facteurs dits en points, et non en pourcentage. */
const FLAT = new Set(["atk", "def", "pv", "vit", "vit.base", "vit.fixe", "atk.conv", "pv.conv", "vit.conv", "energie.max", "jauge.max", "jauge2.max", "agressivite.base", "panache.compte", "panache.compte+", "panache.actif", "def.fixe", "montant"]);

const nf = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 2 });

/** Paramètres d'une compétence au niveau voulu ; `variant` : `sheet.base` ou `sheet.enhanced`. */
export type Params = (skill: number) => number[] | undefined;
export function sheetParams(variant: Pick<Variant, "skills">, level: (skill: number, max: number) => number): Params {
  const all = new Map(variant.skills.map((s) => [s.id, s]));
  return (id) => {
    const p = all.get(id)?.params;
    return p?.[Math.min(p.length, Math.max(1, level(id, p.length))) - 1];
  };
}

/** Paramètres au niveau habituel d'un personnage monté : 6 pour l'attaque normale, 10 pour le reste. */
export const topParams = (variant: Pick<Variant, "skills">) => sheetParams(variant, (_, max) => (max <= 9 ? 6 : 10));

/** Une valeur dite au joueur : « 30 % », « 12 % par cumul » ; `null` s'il manque un paramètre. */
const either = new Intl.ListFormat("fr-FR", { type: "disjunction" });
export function valueText(v: RefValue | undefined, flat: boolean, params: Params, cone?: number[]): string | null {
  if (v === undefined) return null;
  if (typeof v === "object" && !Array.isArray(v)) return "stat" in v ? shareText(v, flat, params, cone) : countText(v, flat, params, cone);
  if (Array.isArray(v)) {
    const all = v.map((x) => valueText(x, flat, params, cone));
    return all.includes(null) ? null : either.format([...new Set(all)] as string[]);
  }
  const say = (n: number) => (flat ? nf.format(n) : `${nf.format(n * 100)} %`);
  if (typeof v === "number") return say(v);
  let missing = false;
  const text = v.replace(/\$(\w+)\.(\d+)/g, (_, id: string, i: string) => {
    const x = (id === "c" ? cone : params(Number(id)))?.[Number(i) - 1];
    missing ||= x === undefined;
    return String(x ?? 0);
  });
  if (missing) return null;
  // Avec « n » (le nombre de cumuls), la formule est droite : une part fixe et une part par cumul.
  const [none, one] = [calculate(text, 0), calculate(text, 1)];
  if (none === null || one === null) return null;
  if (!/\bn\b/.test(text)) return say(none);
  return none ? `${say(none)} + ${say(one - none)} par cumul` : `${say(one)} par cumul`;
}
/** Stats du jeu, avec l'article ; les autres mots sont déjà en clair. */
const statNames: Record<string, string> = {
  atk: "de l'ATQ", "atk.base": "de l'ATQ de base", def: "de la DÉF", pv: "des PV max", pvm: "des PV manquants", vit: "de la VIT", energie: "de l'énergie max",
  er: "de l'effet de Rupture", ehr: "des chances d'application des effets", eres: "de la RÉS aux effets", tc: "du taux CRIT", dc: "des DGT CRIT", allegresse: "de l'Allégresse",
};
const ownStats: Record<string, string> = {
  atk: "de son ATQ", "atk.base": "de son ATQ de base", def: "de sa DÉF", pv: "de ses PV max", pvm: "de ses PV manquants", vit: "de sa VIT", energie: "de son énergie max",
  er: "de son effet de Rupture", ehr: "de ses chances d'application des effets", eres: "de sa RÉS aux effets", tc: "de son taux CRIT", dc: "de ses DGT CRIT", allegresse: "de son Allégresse",
};
const percentStats = new Set(["er", "ehr", "eres", "tc", "dc", "allegresse", "pvm"]);
const owners: Record<string, string> = { cible: " de la cible", équipe: " de toute l'équipe", esprit: " du mnémesprit" };

function countText(v: CountShare, flat: boolean, params: Params, cone?: number[]): string | null {
  const text = valueText(v.n, flat, params, cone);
  if (text === null) return null;
  return (v.par ? text.replaceAll("par cumul", `par ${v.par}`) : text) + (v.note ? (/^(des?|du) /.test(v.note) ? ` ${v.note}` : ` (${v.note})`) : "");
}
function shareText(v: StatShare, flat: boolean, params: Params, cone?: number[]): string | null {
  const own = percentStats.has(v.stat);
  const out = (x: Amount | undefined) => valueText(x, flat, params, cone);
  const points = (x: Amount | undefined) => valueText(x, !own, params, cone);
  const stat = (v.de ? statNames : ownStats)[v.stat] ?? `des ${v.stat}`;
  const owner = v.de ? (owners[v.de] ?? ` (${v.de})`) : "";
  const parts: (string | null)[] = [];
  if (v.gain !== undefined) {
    const step = points(v.pas ?? 1);
    parts.push(out(v.gain), ` par ${step === "1" ? "point" : `tranche de ${step}`} ${stat}${owner}`);
    if (v.seuil !== undefined) parts.push(" au-delà de ", points(v.seuil));
  } else {
    parts.push(valueText(v.taux, false, params, cone), ` ${stat}${owner}`);
    if (v.seuil !== undefined) parts.push(" au-delà de ", points(v.seuil));
  }
  if (v.aussi) parts.push(" + ", shareText(v.aussi, flat, params, cone));
  if (v.plus !== undefined) parts.push(" + ", out(v.plus));
  const most: (string | null)[] = [];
  if (v.max !== undefined) most.push("au plus ", out(v.max), v.plus !== undefined ? " par cette stat" : "");
  if (v.plafond) most.push("au plus ", shareText(v.plafond, flat, params, cone));
  if (v.excedent !== undefined) most.push("au plus ", points(v.excedent), " comptés au-delà");
  if (v.statMax !== undefined) most.push("au plus ", points(v.statMax), " comptés");
  if (v.note) most.push(most.length ? " ; " : "", v.note);
  const all = most.length ? [...parts, " (", ...most, ")"] : parts;
  return all.includes(null) ? null : all.join("");
}
export const isFlat = (l: KitLine) => (l.f ? FLAT.has(l.f) : l.a === "pc" || l.a === "purge" || (l.a === "énergie" && !l.part));

/** Calcule + - * / et parenthèses, sans rien exécuter d'autre. */
function calculate(text: string, n: number): number | null {
  const t = text.match(/\d+(?:\.\d+)?(?:e-?\d+)?|[-+*/()]|n/g) ?? [];
  if (t.join("") !== text.replace(/\s/g, "")) return null;
  let i = 0;
  const atom = (): number => {
    const x = t[i++];
    if (x === "-") return -atom();
    if (x === "(") {
      const r = sum();
      if (t[i++] !== ")") throw new Error(text);
      return r;
    }
    return x === "n" ? n : Number(x);
  };
  const product = () => {
    let r = atom();
    while (t[i] === "*" || t[i] === "/") r = t[i++] === "*" ? r * atom() : r / atom();
    return r;
  };
  const sum = (): number => {
    let r = product();
    while (t[i] === "+" || t[i] === "-") r = t[i++] === "+" ? r + product() : r - product();
    return r;
  };
  try {
    const r = sum();
    return i === t.length && Number.isFinite(r) ? r : null;
  } catch {
    return null;
  }
}
