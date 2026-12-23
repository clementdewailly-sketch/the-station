// Personnages cités dans une analyse, pour les montrer sous le texte.

import { catalogue } from "./store.svelte";
import type { Character } from "./types";

/** Noms courts employés dans les analyses. */
const aliases: Record<string, number> = {
  Topaz: 1112,
  Dahlia: 1321,
  "Pionnier de l'Harmonie": 8005,
  "Pionnier du Souvenir": 8007,
  "Pionnier de l'Allégresse": 8009,
};

export function partners(text: string, self: number): Character[] {
  const names = new Map<string, number>(Object.entries(aliases));
  for (const c of catalogue.characters.values()) if (c.id < 8000 && !names.has(c.name)) names.set(c.name, c.id);
  // Du plus long au plus court : « Blade Mortenax » avant « Blade ».
  const pattern = [...names.keys()].sort((a, b) => b.length - a.length).map((n) => n.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|");
  const ids = [...text.matchAll(new RegExp(pattern, "g"))].map((m) => names.get(m[0])!);
  return [...new Set(ids)].filter((id) => id !== self).flatMap((id) => catalogue.characters.get(id) ?? []);
}
