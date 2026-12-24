// Succès : liste complète, jades restants, épingles et import.

import { api } from "./api";
import { fold } from "./search";
import { app, catalogue } from "./store.svelte";

export interface Ach {
  id: number;
  series: number;
  title: string;
  desc: string;
  hideDesc: string;
  hidden: boolean;
  jades: number;
  /** Titre et description en anglais. */
  en: string;
  enDesc: string;
  since: string;
  /** Texte dans lequel on cherche, déjà simplifié. */
  text: string;
}

export interface Series { id: number; name: string; list: Ach[] }

/** Liste dans l'ordre du jeu : catalogue français, jades et anglais du suivi. */
function build(): Ach[] {
  const plain = (s: string) => s.replace(/\{[MF]#([^}]*)\}/g, "$1 ");
  const out: Ach[] = [];
  const seen = new Set<number>();
  const push = (id: number, fr: { series: number; title: string; desc: string; hide_desc?: string; hidden: boolean }, x?: { jades: number; title: string; desc: string; since?: string }) => {
    seen.add(id);
    out.push({
      id, series: fr.series, title: fr.title, desc: fr.desc, hideDesc: fr.hide_desc ?? "", hidden: fr.hidden,
      jades: x?.jades ?? 5, en: x?.title ?? "", enDesc: x?.desc ?? "", since: x?.since ?? "",
      text: fold([plain(fr.title), plain(fr.desc), x?.title, x?.desc].join(" ")),
    });
  };
  for (const x of catalogue.suivi?.achievements ?? []) {
    const fr = catalogue.achievements.get(x.id) ?? x.fr;
    if (fr) push(x.id, fr, x);
  }
  // Tout juste arrivés au catalogue, pas encore dans le suivi.
  for (const a of catalogue.pack?.achievements ?? []) if (!seen.has(a.id)) push(a.id, a);
  return out;
}

let cache: { pack: unknown; suivi: unknown; list: Ach[] } | null = null;

export function allAchievements(): Ach[] {
  if (!cache || cache.pack !== catalogue.pack || cache.suivi !== catalogue.suivi) cache = { pack: catalogue.pack, suivi: catalogue.suivi, list: build() };
  return cache.list;
}

export function allSeries(list: Ach[]): Series[] {
  const names = new Map((catalogue.suivi?.series ?? []).map((s) => [s.id, s.name]));
  const out = new Map<number, Series>();
  for (const a of list) {
    let s = out.get(a.series);
    if (!s) out.set(a.series, (s = { id: a.series, name: names.get(a.series) ?? catalogue.pack?.achievement_series.find((x) => x.id === a.series)?.name ?? `Série ${a.series}`, list: [] }));
    s.list.push(a);
  }
  return [...out.values()];
}

export async function loadDone(account: string | undefined): Promise<Map<number, number>> {
  await catalogue.needSuivi();
  return new Map(account ? await api.achievements(account) : []);
}

export const jadesLeft = (done: Map<number, number>) => allAchievements().reduce((n, a) => n + (done.has(a.id) ? 0 : a.jades), 0);

// ---------------------------------------------------------------------------
// Épingles et succès mis de côté
// ---------------------------------------------------------------------------

export interface Marks { pinned: number[]; aside: number[] }

export async function loadMarks(account: string): Promise<Marks> {
  try {
    const m = JSON.parse((await api.settingGet(`achievements.marks.${account}`)) ?? "{}");
    const ids = (x: unknown) => (Array.isArray(x) ? x.filter((n) => Number.isInteger(n)) : []);
    return { pinned: ids(m.pinned), aside: ids(m.aside) };
  } catch {
    return { pinned: [], aside: [] };
  }
}

export const saveMarks = (account: string, m: Marks) => app.run(() => api.settingSet(`achievements.marks.${account}`, JSON.stringify(m)));

// ---------------------------------------------------------------------------
// Import
// ---------------------------------------------------------------------------

/**
 * Retrouve des succès dans un texte : fichier JSON d'un autre outil (identifiants
 * en nombres, en texte ou en clés), ou liste de titres, un par ligne, en français
 * ou en anglais.
 */
export function recognise(input: string, list: Ach[]): { ids: number[]; unknown: string[] } {
  const known = new Set(list.map((a) => a.id));
  const ids = new Set<number>();
  try {
    const walk = (v: unknown) => {
      if (Array.isArray(v)) v.forEach(walk);
      else if (v && typeof v === "object") {
        const o = v as Record<string, unknown>;
        // Entrée marquée « pas obtenu » par l'autre outil.
        if ([o.done, o.completed, o.finished, o.checked, o.achieved].includes(false)) return;
        for (const [k, x] of Object.entries(o)) {
          const id = Number(k);
          if (known.has(id)) {
            // { "4010101": true } ou { "4010101": { … } } ; faux, zéro ou vide : pas obtenu.
            if (x && typeof x === "object") {
              const state = Object.values(x as object);
              if (!state.includes(false)) ids.add(id);
            } else if (x) ids.add(id);
          } else walk(x);
        }
      } else if (known.has(Number(v))) ids.add(Number(v));
    };
    walk(JSON.parse(input));
    return { ids: [...ids], unknown: [] };
  } catch {
    // Pas du JSON : liste de titres ou d'identifiants.
  }
  const plain = (s: string, g: "M" | "F") => fold(s.replace(/\{([MF])#([^}]*)\}/g, (_, k, v) => (k === g ? v : "")));
  const titles = new Map<string, number[]>();
  for (const a of list)
    for (const t of new Set([plain(a.title, "M"), plain(a.title, "F"), fold(a.en)])) if (t) titles.set(t, [...(titles.get(t) ?? []), a.id]);
  const unknown: string[] = [];
  for (const line of input.split(/\r?\n/)) {
    const t = line.trim();
    if (!t) continue;
    const id = Number(t);
    const found = titles.get(fold(t));
    if (known.has(id)) ids.add(id);
    // Deux succès de même titre : impossible de savoir lequel.
    else if (found?.length === 1) ids.add(found[0]);
    else unknown.push(t);
  }
  return { ids: [...ids], unknown };
}
