// Lignes de la base de référence, dites en français simple : quoi, pour qui, quand.

import { catalogue } from "./store.svelte";
import { gendered } from "./format";
import { factorNames, isFlat, valueText, type KitLine, type Params, type RefValue } from "./reference";
import { elementIds } from "./simulation.svelte";

export interface EffectRow { what: string; who: string; when: string }

const typeNames: Record<string, string> = {
  basic: "attaque normale", skill: "compétence", ult: "ultime", fua: "attaque de suivi", dot: "dégâts sur la durée", brk: "Rupture", sup: "rupture extrême",
  memo: "mnémesprit", ela: "allégresse", reel: "dégâts réels", tech: "technique", assist: "compétence de soutien",
};
const targets: Record<string, string> = {
  soi: "Ce personnage", équipe: "Toute l'équipe", coéquipiers: "Ses coéquipiers", allié: "Un allié", "alliés voisins": "Les alliés voisins", esprit: "Son mnémesprit", "soi+esprit": "Ce personnage et son mnémesprit", maître: "Le personnage du mnémesprit",
  ennemi: "L'ennemi visé", ennemis: "Tous les ennemis", voisins: "Les ennemis voisins",
};
const bases: Record<string, string> = {
  atk: "de l'ATQ", pv: "des PV max", def: "de la DÉF", "pv(soigneur)": "de ses PV max", "pv(cible)": "des PV max de la cible", "atk(soigneur)": "de son ATQ", "def(soigneur)": "de sa DÉF", MaxHP: "des PV max", CurrentHP: "des PV actuels",
  "pv(maître)": "des PV max du personnage", "atk(lanceur)": "de son ATQ", "def(lanceur)": "de sa DÉF", pvm: "des PV manquants", "pv perdus(cible)": "des PV perdus par la cible", rupture: "des dégâts de Rupture", allégresse: "d'allégresse", bouclier: "du bouclier",
};
/** Facteurs qui baissent d'eux-mêmes : le signe est déjà dans leur nom. */
const lessens = new Set(["reduction", "affaiblissement"]);

const list = new Intl.ListFormat("fr-FR", { type: "conjunction" });
const either = new Intl.ListFormat("fr-FR", { type: "disjunction" });
const element = (id: string | number | undefined) => catalogue.elements.get(typeof id === "number" ? elementIds[id] : (id ?? ""))?.name ?? "";
const minus = (s: string) => s.replace(/-(?=\d)/g, "−").replace(/\+ −/g, "− ");
const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** Bénéficiaires que la base range sous « autre » : leur nom se lit dans la condition. */
const named: [RegExp, string][] = [
  [/^(Compti|Fuyuan|Requinbou|Seigneur de la foudre)$/, "$1"], [/^(compte à rebours (?:de |du )[^,:]+)/, "Le $1"], [/^compte à rebours,/, "Le compte à rebours"],
  [/le (compte à rebours (?:de |du ).+)$/, "Le $1"], [/Reconnaissance de dette touchée/, "Compti"], [/Fuyuan/, "Fuyuan"], [/frappe au-delà de trois/, "Seigneur de la foudre"],
  [/Khaslana/, "Khaslana"], [/^l'Alter ego$/, "L'Alter ego"], [/Draco spiritus/, "Le Draco spiritus"], [/, pour Aha$|^VIT d'Aha/, "Aha"], [/(Astra Yao|Ellen) dans l'équipe/, "$1"],
];

/** Qui reçoit un effet dont la base ne nomme pas le bénéficiaire. */
function receiver(l: KitLine): string {
  const si = l.si ?? [];
  if (l.a === "dégâts" || l.a === "altération" || l.coups === "reçus") return si.some((c) => /aux voisins|^voisins/.test(c)) ? "Les ennemis voisins" : "L'ennemi touché";
  for (const c of si) for (const [re, name] of named) { const m = re.exec(c); if (m) return name.replace("$1", m[1]); }
  if (l.malus) return "L'ennemi visé";
  // Aucune condition ici : le texte de la compétence nomme celui dont l'action avance.
  if (l.a === "action" && l.de.includes("1800706")) return "Le Pionnier";
  if (l.a === "action" && l.de.includes("151103")) return "Aha";
  if (l.a === "purge" && l.de.includes("151202")) return "Ce personnage";
  return "Un allié";
}

/** Condition qui ne dit que le nom du bénéficiaire, déjà affiché devant. */
const onlyName = (c: string, who: string) => c.replace(/, VIT fixe$/, "").toLowerCase() === who.toLowerCase() || `le ${c.replace(/, VIT fixe$/, "")}`.toLowerCase() === who.toLowerCase();

function condition(s: string, params: Params): string {
  return s
    .replace(/\$[\w.]+/g, (v) => valueText(v, false, params) ?? "un bonus")
    .replace(/, pour Aha$/, "")
    .replace(/^ATQ normale ou compétence ou ultime$/, "ATQ normale, compétence ou ultime")
    .replace(/^n alliés lui accordent/, "selon le nombre d'alliés qui lui accordent")
    .replace(/\((\w+)\)/, (all, el: string) => (element(el) ? `à l'élément ${element(el)}` : all))
    .replace(/\bT([123])\b/g, "la trace majeure $1")
    .replace(/\bE([1-6])\b/g, "l'eidolon $1")
    .replace(/^(la trace|l'eidolon)/, "avec $1")
    .replace(/^sans première vague$/, "hors de la première vague")
    .replace(/^(ATQ normale|compétence|ultime|attaque de suivi)\b/, "lors de : $1")
    .replace(/^sans PV > /, "PV ≤ ");
}

function whoOf(l: KitLine): string {
  const all = [l.sur ?? []].flat();
  const names = [...new Set(all.map((s) => targets[s.replace("?", "")]).filter(Boolean))];
  // Un « malus » lu dans les seuls coups du porteur n'aide personne d'autre.
  if (l.champ === "ennemi" && l.coups === "donnés") return all.length === 1 && all[0] === "soi" ? "Ses propres coups seulement" : `Coups donnés : ${list.format(names).toLowerCase()}`;
  if (l.f && l.f !== "barre" && all.length && all.every((s) => /^(ennemis?|voisins)\??$/.test(s))) return `${list.format(names)} : toute l'équipe en profite`;
  if (!names.length && all.length) return receiver(l);
  return names.length ? names.join(", ").replace(/, (\p{Lu})/gu, (_, c: string) => ` ou ${c.toLowerCase()}`) : "";
}

/** La même condition lue à deux endroits du script : la première des deux est de trop. */
const twins = [["cible ralentie", "contre un ennemi ralenti"], ["contre l'ennemi en Confrontation", "coups de l'ennemi en Confrontation"], ["état amélioré", "état renforcé"]];

/** « avec l'eidolon 1 » puis « avec l'eidolon 4 » : une seule mention. */
function merged(all: string[]): string[] {
  const ranks = all.flatMap((c) => /^avec l'eidolon (\d)$/.exec(c)?.[1] ?? []);
  all = all.filter((c) => !twins.some(([less, more]) => c === less && all.includes(more)));
  return ranks.length < 2 ? all : [`avec les eidolons ${list.format(ranks)}`, ...all.filter((c) => !/^avec l'eidolon \d$/.test(c))];
}

function whenOf(l: KitLine, params: Params, who: string): string {
  const say = (v: RefValue | undefined, flat: boolean) => valueText(v, flat, params);
  const turns = say(l.duree, true);
  const chance = say(l.chance, false);
  const max = say(l.max, true);
  return [
    l.pendant ? "pendant cette action seulement" : "",
    // Une durée négative veut dire « sans limite » dans les scripts.
    turns && turns !== "0" && !/^[-−]/.test(turns) ? `${turns} tour${turns === "1" ? "" : "s"}${l.baisse ? ", comptés au début du tour" : ""}` : "",
    chance && chance !== "100 %" ? `${chance} de chances de base` : "",
    // « n » ou un très grand nombre : pas de limite connue.
    max && max !== "1" && l.max !== "n" && l.max !== 9999 ? `${max} cumuls au plus` : "",
    l.coups === "reçus" ? "quand il est frappé" : "",
    ...merged((l.si ?? []).filter((c) => !onlyName(c, who)).map((c) => condition(c, params))),
    l.reste ? "sous conditions, voir le texte" : "",
  ].filter(Boolean).join(" · ");
}

function whatOf(l: KitLine, params: Params): string {
  const text = l.var ? null : valueText(l.v, isFlat(l), params);
  // « par ennemi touché » dans la condition dit déjà de quoi on compte les cumuls.
  const amount = l.si?.some((c) => /^par /.test(c)) ? text?.replace(/^([^+]+) par cumul$/, "$1") ?? null : text;
  const value = amount === null ? null : minus(amount);
  if (l.f) {
    const name = factorNames[l.f];
    if (!name) return "";
    const on = l.champ === "ennemi" ? " de l'ennemi" : "";
    const el = element(l.el);
    const kinds = l.types?.map((t) => typeNames[t]).filter(Boolean) ?? [];
    if (l.f === "robustesse.hors.faiblesse") return `Réduit la robustesse même sans la bonne faiblesse${value ? `, à ${value}` : ""}`;
    if (l.f === "agressivite.base" && !value) return "Moins souvent visé par les ennemis";
    // « +25 % par cumul DGT CRIT » se lit mieux « +25 % DGT CRIT par cumul ».
    const each = / par cumul$/.exec(value ?? "")?.[0];
    const sign = value && /^\d/.test(value) && !lessens.has(l.f) && !/fixe$|force$/.test(l.f) ? "+" : "";
    // Un montant tiré d'une stat est déjà une phrase : le nom de l'effet passe devant.
    if (value && l.v && typeof l.v === "object" && !Array.isArray(l.v)) return `${capital(name)}${el ? ` (${el})` : ""}${on}${kinds.length ? `, pour : ${list.format(kinds)}` : ""} : ${sign}${value}`;
    if (value && lessens.has(l.f)) return `${value} ${/^[aeiou]/.test(name) ? "d'" : "de "}${name}${el ? ` (${el})` : ""}${on}`;
    return `${value ? `${sign}${each ? value.slice(0, -each.length) : value} ` : ""}${value ? name : capital(name)}${el ? ` (${el})` : ""}${on}${each ?? ""}${kinds.length ? `, pour : ${list.format(kinds)}` : ""}${value ? "" : ", montant selon le combat"}`;
  }
  const plus = valueText(Array.isArray(l.plus) ? l.plus.filter((x) => x !== 0) : l.plus, true, params);
  const base = `${value && l.base && bases[l.base] ? ` ${bases[l.base]}` : ""}${value && plus ? ` + ${plus}` : ""}`;
  // « 75 % + 14 % par point » : la base suit le premier montant.
  const split = base && /^([\d\s,.]+ %)( \+ .+ par .+)$/.exec(value ?? "");
  const share = value ?? "Montant selon le combat";
  const full = split ? `${split[1]}${base}${split[2]}` : share + base;
  const less = value?.startsWith("−") ?? false;
  const bare = value?.replaceAll("−", "") ?? "";
  switch (l.a) {
    case "dégâts": {
      // Ces dégâts sont « additionnels » dans les textes du jeu, sauf ceux tirés de la Rupture.
      const kind = [l.type === "sup" && l.base !== "rupture" ? "dégâts additionnels" : l.type && typeNames[l.type], element(l.el)].filter(Boolean).join(", ");
      return `Dégâts : ${value ? full : "montant selon le combat"}${kind ? ` (${kind})` : ""}${l.n ? `, ${l.n} fois` : ""}${l.parts ? `, en ${l.parts.length} coups (${l.parts.map((p) => nf.format(p * 100)).join(" + ")} %)` : ""}`;
    }
    case "soin": return `Soin : ${value ? full : plus ? `${plus} PV` : "montant selon le combat"}`;
    case "bouclier": return `Bouclier : ${value ? full : "montant selon le combat"}`;
    case "perte": return `Perte de PV : ${value ? full : "montant selon le combat"}`;
    case "énergie": return value ? `${less ? "−" : "+"}${bare}${l.part ? " de l'énergie max" : " d'énergie"}${l.fixe ? ", sans effet de la régénération d'énergie" : ""}` : "Énergie, montant selon le combat";
    case "pc": return value ? `${less ? "−" : "+"}${bare} point${bare === "1" ? "" : "s"} de compétence` : "Points de compétence";
    case "action": return l.v === 0 && l.mode === "fixe" ? "Agit immédiatement" : value ? `Action ${less ? "avancée" : "retardée"} de ${bare}` : "Action avancée ou retardée";
    case "tour": return "Tour supplémentaire";
    case "purge": return l.v === "tous" ? "Retire tous les malus" : "Retire des effets";
    case "détail": return `${capital(l.nom ?? "")} : ${l.unite ? `${valueText(l.v, true, params)} ${l.unite}` : share}`;
    case "altération": {
      if (!l.nom) return "";
      // Le montant d'une faiblesse posée est la RÉS qu'elle retire à son élément.
      if (l.nom === "faiblesse") return `Ajoute une faiblesse${value ? `, et −${value} de RÉS à cet élément` : ""}`;
      // Les altérations sans dégâts (gel, imprisonnement…) n'ont pas de montant.
      if (!value) return capital(l.nom);
      const most = l.plafond === undefined ? null : valueText(l.plafond, false, params);
      return `${capital(l.nom)} : ${value} ${l.nom === "saignement" ? "des PV max de la cible" : "de l'ATQ"} par tour${most ? `, au plus ${most} de l'ATQ` : ""}`;
    }
    default: return "";
  }
}

/** Effets donnés par une compétence, une trace (« t1 ») ou un eidolon (« e1 »), sans doublon. */
export function effectRows(lines: KitLine[] | undefined, from: string, params: Params): EffectRow[] {
  const seen = new Set<string>();
  const own = (lines ?? []).filter((l) => l.de.includes(from));
  const bare = (l: KitLine) => JSON.stringify({ ...l, si: l.si?.filter((c) => !/^(sans )?E[1-6]$/.test(c)) ?? [] });
  const without = new Set(own.filter((l) => l.si?.some((c) => /^sans E[1-6]$/.test(c))).map(bare));
  const withOne = new Set(own.filter((l) => l.si?.some((c) => /^E[1-6]$/.test(c))).map(bare));
  return own
    // Le même effet avec et sans un eidolon n'en dépend pas.
    .map((l) => (without.has(bare(l)) && withOne.has(bare(l)) ? { ...l, si: l.si?.filter((c) => !/^(sans )?E[1-6]$/.test(c)) } : l))
    // Une valeur nulle ou un décalage d'action sans montant n'apprend rien.
    .filter((l) => !(typeof l.v === "string" && /^0 \*/.test(l.v)) && (l.v !== 0 || (l.a === "action" && l.mode === "fixe")) && !(l.a === "action" && valueText(l.v, false, params) === null))
    .map((l) => { const who = l.a === "pc" ? "" : whoOf(l); return { what: whatOf(l, params), who, when: whenOf(l, params, who) }; })
    .filter((r) => {
      const key = `${r.what}|${r.who}|${r.when}`;
      return r.what && !seen.has(key) && !!seen.add(key);
    })
    .filter((r, _, all) => !all.some((o) => o !== r && o.what === r.what && o.who === r.who && repeats(r.when, o.when)));
}

/** Vrai quand la ligne `when` ne dit rien de plus que la même ligne déjà dite avec `other`. */
function repeats(when: string, other: string): boolean {
  const [mine, theirs] = [when, other].map((t) => t.split(" · ").filter(Boolean));
  if (theirs.length < mine.length) {
    const more = mine.filter((c) => !theirs.includes(c));
    return theirs.every((c) => mine.includes(c)) && more.every((c) => /^sans (l'eidolon|la trace)|^voisins de la cible/.test(c));
  }
  // « 90 % ou 60 % » : la ligne qui dit quand vaut mieux que celle qui ne le dit pas.
  return theirs.some((c) => c.startsWith("valeur haute")) && mine.every((c) => theirs.includes(c)) && mine.length < theirs.length;
}

// ---------------------------------------------------------------------------
// Ennemis
// ---------------------------------------------------------------------------

export const rankNames = ["Ordinaire", "Élite", "Boss", "Grand boss"] as const;
const hitTargets: Record<string, string> = { cible: "la cible", voisins: "les voisins de la cible", tous: "toute l'équipe", soi: "lui-même", allies: "les autres ennemis", porteur: "la cible marquée" };
export const hitTarget = (s: string) => hitTargets[s] ?? s;
const nf = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 2 });
const many = (v: number | number[], say: (n: number) => string) => either.format([...new Set([v].flat())].map(say));
export const percentText = (v: number | number[]) => many(v, (n) => `${nf.format(n * 100)} %`);
export const plainText = (v: number | number[]) => many(v, (n) => nf.format(n));

const controls: Record<string, string> = {
  STAT_CTRL: "Contrôle", STAT_CTRL_Frozen: "Gel", STAT_Entangle: "Enchevêtrement", Entangle: "Enchevêtrement", STAT_Confine: "Emprisonnement", STAT_DOT: "Dégâts sur la durée", STAT_DOT_Burn: "Brûlure", STAT_DOT_Bleed: "Saignement",
  STAT_DOT_Electric: "Choc", STAT_DOT_Poison: "Érosion",
};
export const controlName = (id: string) => controls[id] ?? controls[`STAT_${id}`] ?? controls[`STAT_CTRL_${id}`] ?? controls[`STAT_DOT_${id}`] ?? id;

export function stateEffect(v: { f: string; el?: string; v: number | number[] }): string {
  const name = factorNames[v.f];
  if (!name) return "";
  const flat = v.f === "vit";
  const text = minus(flat ? plainText(v.v) : percentText(v.v));
  return `${/^\d/.test(text) && !lessens.has(v.f) ? "+" : ""}${text} ${name}${v.el && element(v.el) ? ` (${element(v.el)})` : ""}`;
}

/** Recherche d'un ennemi en français ou en anglais, sans tenir compte des accents. */
export const enemyName = (e: { fr: string }) => gendered(e.fr);
