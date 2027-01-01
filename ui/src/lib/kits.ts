// Textes et repères des kits recommandés.

import { characterName, gendered, slotNames, statName } from "./format";
import { catalogue } from "./store.svelte";
import type { Improvement, Kit, LightCone, Target, Tier, TraceName } from "./types";

export const tiers: { id: Tier; name: string; hint: string }[] = [
  { id: "casual", name: "Casu", hint: "Sans vœux limités, objectifs modérés" },
  { id: "recommended", name: "Recommandé", hint: "Les conseils affichés en jeu, build complet" },
  { id: "expert", name: "Expert", hint: "Optimisé pour le contenu de fin de jeu" },
];

export const tierName = (t: Tier) => tiers.find((x) => x.id === t)!.name;

export const sourceNames: Record<Kit["source"], string> = {
  game: "Conseils du jeu",
  guide: "guide Prydwen, poids des sous-stats et équipes de Fribbels hsr-optimizer",
  fribbels: "Fribbels hsr-optimizer",
  mixed: "Sous-stats de Fribbels, reliques conseillées par le jeu",
};

export const effortNames: Record<Improvement["effort"], string> = {
  materials: "Matériaux",
  farm: "Reliques",
  cone: "Cône",
};

const traceNames = ["", "l'attaque normale", "la compétence", "l'ultime", "le talent"];
const nf1 = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 1 });

/** Cône obtenu sans vœux limités : 3★, 4★ ou boutique d'Herta. */
export const isAccessible = (c: LightCone) => c.rarity < 5 || (c.id >= 24000 && c.id < 25000);

const list = (items: string[], max = 2) => items.slice(0, max).join(" ou ");
const coneNames = (ids: number[]) => ids.flatMap((id) => gendered(catalogue.lightCones.get(id)?.name ?? "") || []);
export const setName = (id: number) => gendered(catalogue.relicSets.get(id)?.name ?? `Ensemble ${id}`);

/** Phrase courte : quoi faire, avec l'état actuel et l'objectif. */
export function improvementText(i: Improvement): string {
  switch (i.kind) {
    case "level":
      return `Monter le personnage du niveau ${i.from} au niveau ${i.to}`;
    case "trace":
      return `Monter ${traceNames[i.index]} du niveau ${i.from} au niveau ${i.to}`;
    case "cone": {
      const to = list(coneNames(i.to));
      const from = i.from === null ? "" : (gendered(catalogue.lightCones.get(i.from)?.name ?? "le cône actuel"));
      return from ? `Remplacer « ${from} » par ${to}` : `Équiper un cône de lumière\u00a0: ${to}`;
    }
    case "cone_level":
      return `Monter le cône du niveau ${i.from} au niveau ${i.to}`;
    case "missing_relic":
      return `${slotNames[i.slot]} : équiper une relique`;
    case "main_stat":
      return `${slotNames[i.slot]} : viser ${list(i.to.map(statName), 3)} en stat principale, au lieu de ${statName(i.from)}`;
    case "set":
      return i.to.length > 1
        ? `Réunir 2 + 2 pièces parmi : ${i.to.map(setName).join(", ")} (${i.have} sur ${i.need})`
        : `Réunir ${i.need} pièces de « ${setName(i.to[0])} » (${i.have} sur ${i.need})`;
    case "relic_level":
      return `${slotNames[i.slot]} : monter la relique de +${i.from} à +${i.to}`;
    case "relic_rarity":
      return `${slotNames[i.slot]} : passer d'une relique ${i.from}★ à une ${i.to}★`;
    case "sub_stats":
      return `${slotNames[i.slot]} : trouver de meilleures sous-stats (${nf1.format(i.rolls)} jets utiles, ${nf1.format(i.goal)} visés)`;
  }
}

/** Sous-stats du kit, de la plus utile à la moins utile, sans les valeurs fixes en double. */
export function subPriority(kit: Kit): { property: string; weight: number }[] {
  const flat: Record<string, string> = { HPDelta: "HPAddedRatio", AttackDelta: "AttackAddedRatio", DefenceDelta: "DefenceAddedRatio" };
  return Object.entries(kit.weights)
    .filter(([p]) => !(flat[p] && kit.weights[flat[p]]))
    .map(([property, weight]) => ({ property, weight }))
    .sort((a, b) => b.weight - a.weight);
}

const traceLabels: Record<TraceName, string> = {
  basic: "attaque normale", skill: "compétence", ult: "ultime", talent: "talent",
  memo_skill: "compétence du mnémesprit", memo_talent: "talent du mnémesprit", elation: "comicompétence",
};

/** « A, B ou C » */
export const either = (items: string[]) => new Intl.ListFormat("fr", { type: "disjunction" }).format(items);

/** Un groupe de traces à égalité : « Ultime et compétence ». */
export const traceGroup = (g: TraceName[]) => {
  const s = new Intl.ListFormat("fr", { type: "conjunction" }).format(g.map((t) => traceLabels[t]));
  return s[0].toUpperCase() + s.slice(1);
};

/** Valeur d'une stat visée : « 2 500 à 2 900 », « 134 ou plus, puis 160 », « moins de 95 ». */
export function targetText(t: Target): string {
  const v = (x: number) => (/Delta$/.test(t.property) ? nf1.format(x) : `${nf1.format(x * 100)} %`);
  if (t.min === undefined) return `moins de ${v(t.max!)}`;
  if (t.max !== undefined) return `${v(t.min)} à ${v(t.max)}`;
  const also = t.also?.length ? `, autres paliers\u00a0: ${t.also.map(v).join(", ")}` : "";
  return `${v(t.min)}${t.also?.length ? also : " ou plus"}`;
}

/** Regroupe « 2 X + 2 Y » et « 2 X + 2 Z » en une seule ligne : 2 X + 2 pièces parmi Y, Z. */
export function setChoices(sets: number[][]): { base: number; with: number[]; free?: boolean }[] {
  const out: { base: number; with: number[]; free?: boolean }[] = [];
  for (const s of sets) {
    const last = out.at(-1);
    if (s.length === 2 && last?.base === s[0] && last.with.length && !last.free) last.with.push(s[1]);
    else out.push({ base: s[0], with: s.slice(1), free: s.length > 2 });
  }
  return out;
}

export const nameOf = (id: number) => characterName(catalogue.characters.get(id));
