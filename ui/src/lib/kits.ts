// Textes et repères des kits recommandés.

import { characterName, slotNames, statName } from "./format";
import { catalogue } from "./store.svelte";
import type { Improvement, Kit, LightCone, Tier } from "./types";

export const tiers: { id: Tier; name: string; hint: string }[] = [
  { id: "casual", name: "Casu", hint: "Sans vœux limités, objectifs modérés" },
  { id: "recommended", name: "Recommandé", hint: "Les conseils affichés en jeu, build complet" },
  { id: "expert", name: "Expert", hint: "Optimisé pour le contenu de fin de jeu" },
];

export const tierName = (t: Tier) => tiers.find((x) => x.id === t)!.name;

export const sourceNames: Record<Kit["source"], string> = {
  game: "Conseils du jeu",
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
const coneNames = (ids: number[]) => ids.flatMap((id) => catalogue.lightCones.get(id)?.name ?? []);
export const setName = (id: number) => catalogue.relicSets.get(id)?.name ?? `Ensemble ${id}`;

/** Phrase courte : quoi faire, avec l'état actuel et l'objectif. */
export function improvementText(i: Improvement): string {
  switch (i.kind) {
    case "level":
      return `Monter le personnage du niveau ${i.from} au niveau ${i.to}`;
    case "trace":
      return `Monter ${traceNames[i.index]} du niveau ${i.from} au niveau ${i.to}`;
    case "cone": {
      const to = list(coneNames(i.to));
      const from = i.from === null ? "" : (catalogue.lightCones.get(i.from)?.name ?? "le cône actuel");
      return from ? `Remplacer « ${from} » par ${to}` : `Équiper un cône de lumière : ${to}`;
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

export const nameOf = (id: number) => characterName(catalogue.characters.get(id));
