// Lecture des fiches détaillées : stats par niveau, textes remplis, coûts.

import { gendered } from "./format";
import type { Cost, Promotion, Sheet, Skill, TracePoint, Variant } from "./types";

export const LEVEL_CAPS = [20, 30, 40, 50, 60, 70, 80];

/** Premier palier d'ascension où ce niveau est possible. */
export const promotionFor = (level: number) => Math.max(0, LEVEL_CAPS.findIndex((cap) => level <= cap));

export interface BaseStats { hp: number; atk: number; def: number }

export function statsAt(promotions: Promotion[], level: number, promotion = promotionFor(level)): BaseStats {
  const p = promotions[Math.min(promotion, promotions.length - 1)];
  const at = ([base, step]: [number, number]) => base + step * (level - 1);
  return { hp: at(p.hp), atk: at(p.atk), def: at(p.def) };
}

export interface Piece { text: string; /** Valeur chiffrée, et si elle change avec le niveau. */ value?: "fixed" | "scales" }

const nf = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 2 });

/** Remplit les repères « #1[i]% » d'un texte du jeu avec les valeurs du niveau choisi. */
export function fill(desc: string, rows: number[][], level = 1): Piece[] {
  const row = rows[Math.min(Math.max(level, 1), rows.length) - 1] ?? [];
  // Les textes du jeu collent parfois le « % » au nombre.
  const text = gendered(desc).replace(/(\d)\s?%/g, "$1\u00a0%");
  const out: Piece[] = [];
  let last = 0;
  for (const m of text.matchAll(/#(\d+)\[[if]\d?\](\s?%)?/g)) {
    const i = Number(m[1]) - 1;
    if (row[i] === undefined) continue;
    if (m.index > last) out.push({ text: text.slice(last, m.index) });
    const shown = nf.format(m[2] ? row[i] * 100 : row[i]);
    out.push({ text: m[2] ? `${shown}\u00a0%` : shown, value: rows.some((r) => r[i] !== rows[0][i]) ? "scales" : "fixed" });
    last = m.index + m[0].length;
  }
  if (last < text.length) out.push({ text: text.slice(last) });
  return out;
}

// ---------------------------------------------------------------------------
// Compétences
// ---------------------------------------------------------------------------

/** Niveau maximum d'une compétence sans eidolon, puis avec. */
export function skillCaps(v: Variant, s: Skill): { natural: number; full: number } {
  if (s.max_level <= 1) return { natural: 1, full: 1 };
  const natural = v.points.find((p) => p.id === s.point)?.max_level ?? s.max_level;
  return { natural, full: Math.min(natural + boost(v, s, 6), s.max_level) };
}

/** Niveaux gagnés par une compétence grâce aux eidolons débloqués. */
export function boost(v: Variant, s: Skill, eidolon: number): number {
  return v.eidolons
    .filter((e) => e.rank <= eidolon)
    .flatMap((e) => e.boosts ?? [])
    .reduce((n, [id, by]) => (id === s.id ? n + by : n), 0);
}

const groups: { id: string; title: string; kinds: Skill["kind"][] }[] = [
  { id: "basic", title: "Attaque normale", kinds: ["Normal"] },
  { id: "skill", title: "Compétence", kinds: ["BPSkill"] },
  { id: "ult", title: "Ultime", kinds: ["Ultra"] },
  { id: "talent", title: "Talent", kinds: ["Talent"] },
  { id: "memo", title: "Mnémesprit", kinds: ["MemospriteSkill", "MemospriteTalent"] },
  { id: "elation", title: "Comicompétence", kinds: ["ElationDamage"] },
  { id: "assist", title: "Compétence de soutien", kinds: ["Assist"] },
  { id: "technique", title: "Technique", kinds: ["Maze"] },
];

const placeholders = (s: Skill) => new Set(s.desc.match(/#\d+/g)).size;

/**
 * Compétences par famille. La source garde sous le même nom des résumés sans
 * valeurs, utiles à ses calculs seulement : on ne montre que le texte complet.
 * Deux textes complets de même nom : la seconde est la forme renforcée.
 */
export function skillGroups(v: Variant): { id: string; title: string; skills: (Skill & { stronger?: boolean })[] }[] {
  const kept: (Skill & { stronger?: boolean })[] = [];
  for (const s of v.skills) {
    if (!s.desc) continue;
    const same = v.skills.filter((x) => x.kind === s.kind && x.name === s.name);
    if (same.some((x) => placeholders(x) >= placeholders(s) + 2)) continue;
    const twin = kept.find((x) => x.kind === s.kind && x.name === s.name);
    if (twin?.desc === s.desc) continue;
    kept.push(twin ? { ...s, stronger: true } : s);
  }
  return groups
    .map((g) => ({ id: g.id, title: g.title, skills: kept.filter((s) => g.kinds.includes(s.kind)) }))
    .filter((g) => g.skills.length);
}

// ---------------------------------------------------------------------------
// Traces
// ---------------------------------------------------------------------------

export const isSkillPoint = (p: TracePoint) => p.levels.length > 1 || p.max_level > 1;
/** Bonus majeurs : les traces qui ont un effet écrit. */
export const majors = (v: Variant) => v.points.filter((p) => !isSkillPoint(p) && p.desc);
/** Petits bonus de stats. */
export const minors = (v: Variant) => v.points.filter((p) => !isSkillPoint(p) && p.levels[0]?.stats?.length);

/** Total de chaque stat donnée par les petits bonus. */
export function minorTotals(v: Variant): [string, number][] {
  const sum = new Map<string, number>();
  for (const p of minors(v)) for (const [k, n] of p.levels[0].stats!) sum.set(k, (sum.get(k) ?? 0) + n);
  return [...sum].sort((a, b) => b[1] - a[1]);
}

/** « Ascension 4 » ou « Niveau 75 » : quand une trace devient accessible. */
export function unlockText(p: TracePoint): string {
  const l = p.levels[0];
  return l?.promotion ? `Ascension ${l.promotion}` : l && l.level > 1 ? `Niveau ${l.level}` : "Dès le début";
}

// ---------------------------------------------------------------------------
// Matériaux
// ---------------------------------------------------------------------------

export interface Progress { promotion: number; traces: Map<number, number> }

/** Matériaux pour tout monter au maximum, depuis zéro ou depuis l'état du joueur. */
export function materials(sheet: Sheet, v: Variant, from?: Progress): { ascension: Cost[]; traces: Cost[] } {
  const add = (into: Map<number, number>, cost: Cost[] | undefined) => cost?.forEach(([id, n]) => into.set(id, (into.get(id) ?? 0) + n));
  const ascension = new Map<number, number>();
  const traces = new Map<number, number>();
  sheet.promotions.slice(from?.promotion ?? 0).forEach((p) => add(ascension, p.cost));
  for (const p of v.points) p.levels.slice(from?.traces.get(p.id) ?? 0).forEach((l) => add(traces, l.cost));
  return { ascension: [...ascension], traces: [...traces] };
}

/** Famille d'un objet, d'après son numéro, pour les ranger. */
export function itemGroup(id: number): string {
  if (id < 1000) return "Crédits et objets rares";
  if (id >= 110400 && id < 110500) return "Ascension du personnage";
  if (id >= 110500 && id < 110600) return "Boss de la semaine";
  if (id >= 110100 && id < 110400) return "Calices de la voie";
  return "Butin d'ennemis";
}
export const itemGroups = ["Ascension du personnage", "Boss de la semaine", "Crédits et objets rares", "Calices de la voie", "Butin d'ennemis"];
