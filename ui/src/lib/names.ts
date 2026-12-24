// Recherche et affichage des noms du jeu, en français et en anglais.

import english from "../../../src-tauri/catalogue/noms-en.json";
import type { Pack } from "./types";

type Table = Record<string, string>;
const en = english as { characters: Table; light_cones: Table; relic_sets: Table };

/** Texte comparable : sans accents, majuscules ni ponctuation. */
export const flat = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ").trim();

/** Le catalogue avec les noms anglais ; ceux qu'on ne connaît pas restent en français. */
export function inEnglish(p: Pack): Pack {
  const swap = <T extends { id: number; name: string }>(list: T[], names: Table) => list.map((x) => (names[x.id] ? { ...x, name: names[x.id] } : x));
  return { ...p, characters: swap(p.characters, en.characters), light_cones: swap(p.light_cones, en.light_cones), relic_sets: swap(p.relic_sets, en.relic_sets) };
}

/** Vrai si la recherche correspond au nom affiché ou au nom anglais du personnage. */
export function matches(query: string, id: number, name: string): boolean {
  const q = flat(query);
  return !q || flat(name).includes(q) || flat(en.characters[id] ?? "").includes(q);
}

export const englishName = (id: number): string => en.characters[id] ?? "";
