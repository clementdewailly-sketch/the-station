// Guides des succès : étapes, difficulté et vidéo. Construits par tools/succes.

import type { Ach } from "./achievements.svelte";
import { gendered } from "./format";

/** Vidéo YouTube : numéro, titre, chaîne et, si besoin, seconde de départ. */
type Video = [id: string, title: string, channel: string, start?: number];

export interface AchGuide {
  /** Étapes ; les noms du jeu y sont écrits [français|anglais], ou [nom] s'ils sont identiques. */
  s: string[];
  /** Difficulté : 1 facile, 2 moyenne, 3 difficile. */
  d?: 1 | 2 | 3;
  /** 1 : demande plusieurs jours. */
  t?: 1;
  /** 1 : étapes déduites de l'objectif du jeu, pas d'un guide de joueurs. */
  x?: 1;
  v?: Video;
}

export type Guides = Record<string, AchGuide>;

let loading: Promise<Guides> | null = null;

/** Chargés à la première ouverture de la page Succès seulement : le fichier est gros. */
export const loadGuides = (): Promise<Guides> =>
  (loading ??= import("../../../src-tauri/catalogue/guides-succes.json").then((m) => m.default as unknown as Guides).catch((e) => {
    loading = null;
    throw e;
  }));

export const difficulty = { 1: "Facile", 2: "Moyen", 3: "Difficile" } as const;

export interface Piece { text: string; term?: true; en?: string }

/** Découpe une étape en texte simple et en noms du jeu. */
export function pieces(step: string): Piece[] {
  return step.split(/(\[[^\]]+\])/).filter(Boolean).map((x) => {
    if (!x.startsWith("[")) return { text: x };
    const [text, en] = x.slice(1, -1).split("|");
    return { text, term: true, en };
  });
}

export const videoUrl = ([id, , , start]: Video) => `https://www.youtube.com/watch?v=${id}${start ? `&t=${start}s` : ""}`;

/** Recherche YouTube, en anglais : c'est là que se trouvent les guides de succès. */
export const searchUrl = (a: Ach) =>
  `https://www.youtube.com/results?search_query=${encodeURIComponent(`Honkai Star Rail ${gendered(a.en || a.title)} achievement`)}`;
