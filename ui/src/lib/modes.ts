// Univers parallèle et Guerres des monnaies : types du paquet et calculs.
// Fonctions pures, sans interface : testées par tools/modes/essai.mjs.

// ---------------------------------------------------------------------------
// Paquet (écrit par tools/modes/construire.mjs)
// ---------------------------------------------------------------------------

/** Nom français, et nom anglais s'il est différent. */
export interface Named {
  id: number;
  name: string;
  en?: string;
}

export interface Unit {
  id: number;
  /** Personnage du catalogue ; absent pour un invité du mode, qui a son nom. */
  character?: number;
  name?: string;
  en?: string;
  cost: number;
  /** Absent : jouable en première et en deuxième ligne. */
  place?: "front" | "back";
  bonds: number[];
  front: string;
  back: string;
  equips: number[];
  armors: number[];
}

export interface Bond extends Named {
  kind: "class" | "faction" | "unique" | "armor";
  /** Active seulement à l'effectif exact d'un palier. */
  exact: boolean;
  desc: string;
  tiers: { at: number; desc?: string }[];
  notes: string[];
}

export interface Item extends Named {
  kind: "Basic" | "Material" | "Crown" | "Trash" | "Craftable" | "Emblem";
  desc: string;
  parts?: number[];
  /** Synergie donnée au porteur par un emblème. */
  bond?: number;
}

export type Quality = "silver" | "gold" | "prismatic";
export interface Strategy extends Named {
  quality: Quality;
  desc: string;
  planes: number[];
  bonds: number[];
}

export interface Goal {
  id: number;
  text: string;
  en?: string;
  jades?: number;
  bond?: number;
  tier?: number;
}
export interface GoalGroup {
  name: string;
  en?: string;
  goals: Goal[];
}

export interface CurrencyPack {
  season: number;
  expansion: number;
  units: Unit[];
  bonds: Bond[];
  items: Item[];
  strategies: Strategy[];
  environments: (Named & { desc: string })[];
  armors: (Named & { desc: string; tags: string[]; units: number[] })[];
  companions: (Named & { effects: string[] })[];
  /** Par niveau du joueur : effectif, EXP pour le suivant, chances de la boutique par coût. */
  levels: { size: number; exp: number; odds: number[] }[];
  ranks: Named[];
  goals: GoalGroup[];
}

export interface Equation extends Named {
  /** De 1 à 3 étoiles ; 4 : équation critique. */
  rank: number;
  needs: [path: number, count: number][];
  desc: string;
  tags: string[];
}

export interface Week extends Named {
  /** Lundi, déduit de la numérotation des défis (la source n'a pas de dates). */
  begin: string;
  /** Par plan ; vide : tirage au hasard. */
  planes: { name: string; en: string; weak: string[] }[][];
  rules: string[];
  equations: number[];
  masks: number[];
}

export interface UniversePack {
  season: number;
  paths: (Named & { key: string })[];
  equations: Equation[];
  blessings: (Named & { path: number; rarity: number; desc: string; plus?: string; tags: string[] })[];
  curios: (Named & { kind: "common" | "rare" | "legendary" | "negative"; desc: string; icon?: number })[];
  wonders: (Named & { paths: string[]; elements: string[]; desc: string })[];
  masks: (Named & { story: string; effects: string[] })[];
  weeks: Week[];
  protocols: { level: number; desc: string }[];
  goals: GoalGroup[];
}

export interface ModesPack {
  info: { format: number; source: string; revision: string; built_at: number; fingerprint: string };
  currency: CurrencyPack;
  universe: UniversePack;
}

// ---------------------------------------------------------------------------
// Notes du joueur (tables mode_entries)
// ---------------------------------------------------------------------------

export type ModeId = "universe" | "currency";
export interface ModeEntry<T = Record<string, unknown>> {
  id: string;
  mode: ModeId;
  kind: "run" | "plan" | "goal";
  at: number;
  data: T;
}

/** Composition des Guerres des monnaies : rangs occupés et emblèmes portés. */
export interface Comp {
  name: string;
  front: number[];
  back: number[];
  /** Synergie → nombre d'emblèmes. */
  emblems: Record<number, number>;
  level: number;
}

// ---------------------------------------------------------------------------
// Synergies
// ---------------------------------------------------------------------------

/** Règles du terrain, lues dans les constantes du jeu. */
export const FRONT_MAX = 4;
export const BACK_MAX = 9;
export const BACK_START = 6;

export interface BondState {
  bond: Bond;
  /** Membres sur le terrain, emblèmes compris. */
  count: number;
  /** Palier actif, ou rien. */
  tier: Bond["tiers"][number] | null;
  /** Prochain palier, ou rien. */
  next: Bond["tiers"][number] | null;
}

export function bondState(bond: Bond, count: number): BondState {
  const tier = bond.exact ? bond.tiers.find((t) => t.at === count) : bond.tiers.filter((t) => t.at <= count).at(-1);
  return { bond, count, tier: tier ?? null, next: bond.tiers.find((t) => t.at > count) ?? null };
}

/** Membres par synergie. Un emblème ne sert qu'à un personnage qui n'a pas déjà la synergie. */
export function bondCounts(units: readonly Unit[], emblems: Record<number, number> = {}): Map<number, number> {
  const counts = new Map<number, number>();
  for (const u of units) for (const b of u.bonds) counts.set(b, (counts.get(b) ?? 0) + 1);
  for (const [b, n] of Object.entries(emblems)) {
    const members = counts.get(Number(b)) ?? 0;
    const worn = Math.min(n, units.length - members);
    if (worn > 0) counts.set(Number(b), members + worn);
  }
  return counts;
}

/** Synergies présentes : les actives d'abord, puis les plus proches de s'activer. */
export function bondStates(pack: CurrencyPack, units: readonly Unit[], emblems: Record<number, number> = {}): BondState[] {
  const counts = bondCounts(units, emblems);
  const rank = (s: BondState) => (s.tier ? 1000 + s.tier.at * 10 + s.count : 100 - (s.next ? s.next.at - s.count : 0));
  return pack.bonds
    .filter((b) => counts.has(b.id))
    .map((b) => bondState(b, counts.get(b.id)!))
    .sort((a, b) => rank(b) - rank(a));
}

/** Peut-on placer tout le monde ? Quatre places au plus devant, `back` derrière. */
export function fits(units: readonly Unit[], back = BACK_START): boolean {
  const front = units.filter((u) => u.place === "front").length;
  const behind = units.filter((u) => u.place === "back").length;
  return front <= FRONT_MAX && behind <= back && units.length <= FRONT_MAX + back;
}

/** Répartit une équipe sur les deux lignes ; ceux qui jouent partout complètent la première. */
export function arrange(units: readonly Unit[]): { front: number[]; back: number[] } {
  const front = units.filter((u) => u.place === "front").map((u) => u.id);
  const back = units.filter((u) => u.place === "back").map((u) => u.id);
  // Les plus chers devant : ce sont en général eux qui portent les combats.
  for (const u of units.filter((x) => !x.place).sort((a, b) => b.cost - a.cost)) (front.length < FRONT_MAX ? front : back).push(u.id);
  return { front, back };
}

// ---------------------------------------------------------------------------
// Recherche d'équipe
// ---------------------------------------------------------------------------

export interface Wish {
  /** Synergies à atteindre, avec l'effectif voulu. */
  targets: { bond: number; at: number }[];
  /** Personnages imposés, et écartés. */
  keep: number[];
  avoid: number[];
  /** Places sur le terrain. */
  size: number;
  /** Coût maximal d'un personnage. */
  maxCost: number;
  emblems: Record<number, number>;
}

export interface Proposal {
  units: Unit[];
  states: BondState[];
  /** Personnes qui comptent dans au moins un palier actif, additionnées par synergie. */
  score: number;
  cost: number;
  /** Emblèmes qui manquent pour atteindre les objectifs. */
  missing: { bond: number; count: number }[];
}

/**
 * Valeur des synergies d'une équipe : somme des paliers actifs, plus une petite
 * part pour un palier entamé (elle guide la recherche sans jamais l'emporter
 * sur un palier atteint). C'est un compte, pas un avis sur la force des synergies.
 */
function value(bonds: readonly Bond[], counts: ArrayLike<number>, partial: number): number {
  let s = 0;
  for (let i = 0; i < bonds.length; i++) {
    const n = counts[i];
    if (!n) continue;
    const b = bonds[i];
    let at = 0;
    let next = 0;
    for (const t of b.tiers) {
      if (b.exact ? t.at === n : t.at <= n) at = t.at;
      else if (t.at > n && !next) next = t.at;
    }
    s += at;
    if (next) s += (partial * (n - at)) / (next - at + 1);
  }
  return s;
}

/**
 * Cherche les équipes qui remplissent les objectifs et activent le plus de
 * paliers à côté. Recherche en faisceau puis échanges un à un : rapide, et le
 * résultat ne dépend que des réglages (aucun tirage).
 */
export function compose(pack: CurrencyPack, wish: Wish, results = 4): Proposal[] {
  const { bonds } = pack;
  const index = new Map(bonds.map((b, i) => [b.id, i]));
  const goal = new Array<number>(bonds.length).fill(0);
  for (const t of wish.targets) if (index.has(t.bond)) goal[index.get(t.bond)!] = Math.max(goal[index.get(t.bond)!], t.at);

  const pool = pack.units.filter((u) => !wish.avoid.includes(u.id) && (u.cost <= wish.maxCost || wish.keep.includes(u.id)));
  const at = pool.map((u) => u.bonds.map((b) => index.get(b)!));
  const kept = wish.keep.map((id) => pool.findIndex((u) => u.id === id)).filter((i) => i >= 0);

  const emblems = Object.entries(wish.emblems).flatMap(([b, n]) => (n > 0 && index.has(Number(b)) ? [[index.get(Number(b))!, n]] : []));

  interface State { team: number[]; counts: Uint8Array; score: number }
  const score = (counts: Uint8Array, team: number[], partial: number) => {
    let s = value(bonds, counts, partial);
    // Les objectifs passent avant tout le reste.
    for (let i = 0; i < goal.length; i++) if (goal[i]) s += 100 * Math.min(counts[i], goal[i]);
    // À égalité, l'équipe la moins chère : plus rapide à réunir.
    for (const u of team) s -= pool[u].cost * 0.01;
    return s;
  };
  const make = (team: number[], partial: number): State => {
    const counts = new Uint8Array(bonds.length);
    for (const u of team) for (const b of at[u]) counts[b]++;
    // Comme dans bondCounts : un porteur au plus par personnage qui n'est pas membre.
    for (const [b, n] of emblems) counts[b] += Math.max(0, Math.min(n, team.length - counts[b]));
    return { team, counts, score: score(counts, team, partial) };
  };
  const legal = (team: number[]) => fits(team.map((i) => pool[i]), Math.max(BACK_START, wish.size - FRONT_MAX));
  const key = (team: number[]) => [...team].sort((a, b) => a - b).join();

  if (!legal(kept) || kept.length > wish.size) return [];
  let beam = [make(kept, 0.8)];
  for (let n = kept.length; n < Math.min(wish.size, pool.length); n++) {
    const seen = new Map<string, State>();
    for (const s of beam) {
      for (let u = 0; u < pool.length; u++) {
        if (s.team.includes(u)) continue;
        const team = [...s.team, u];
        const k = key(team);
        if (!seen.has(k) && legal(team)) seen.set(k, make(team, 0.8));
      }
    }
    beam = [...seen.values()].sort((a, b) => b.score - a.score).slice(0, 160);
  }

  // Échanges un à un, sur le score final, jusqu'à ne plus rien gagner.
  const done = new Map<string, State>();
  for (const start of beam.slice(0, 40)) {
    let best = make(start.team, 0);
    for (let turn = 0; turn < 12; turn++) {
      let better: State | null = null;
      for (let i = 0; i < best.team.length; i++) {
        if (kept.includes(best.team[i])) continue;
        for (let u = 0; u < pool.length; u++) {
          if (best.team.includes(u)) continue;
          const team = best.team.slice();
          team[i] = u;
          if (!legal(team)) continue;
          const s = make(team, 0);
          if (s.score > (better ?? best).score + 1e-9) better = s;
        }
      }
      if (!better) break;
      best = better;
    }
    done.set(key(best.team), best);
  }

  const out: State[] = [];
  for (const s of [...done.values()].sort((a, b) => b.score - a.score)) {
    // Des propositions vraiment différentes : au moins deux personnages changent.
    if (out.every((o) => s.team.filter((u) => !o.team.includes(u)).length >= 2)) out.push(s);
    if (out.length === results) break;
  }
  return out.map((s) => {
    const units = s.team.map((i) => pool[i]).sort((a, b) => b.cost - a.cost);
    return {
      units,
      states: bondStates(pack, units, wish.emblems),
      score: value(bonds, s.counts, 0),
      cost: units.reduce((n, u) => n + u.cost, 0),
      missing: bonds.flatMap((b, i) => (goal[i] > s.counts[i] ? [{ bond: b.id, count: goal[i] - s.counts[i] }] : [])),
    };
  });
}

export interface Addition {
  unit: Unit;
  /** Paliers que ce personnage fait passer. */
  opens: BondState[];
  /** Synergies qu'il rapproche du palier suivant. */
  feeds: BondState[];
}

/** Meilleurs personnages à ajouter à une équipe incomplète. */
export function additions(pack: CurrencyPack, units: readonly Unit[], emblems: Record<number, number>, count = 8): Addition[] {
  const before = bondCounts(units, emblems);
  const here = new Set(units.map((u) => u.id));
  const byId = new Map(pack.bonds.map((b) => [b.id, b]));
  return pack.units
    .filter((u) => !here.has(u.id) && fits([...units, u], BACK_MAX))
    .map((unit) => {
      const opens: BondState[] = [];
      const feeds: BondState[] = [];
      let gain = 0;
      for (const id of unit.bonds) {
        const bond = byId.get(id)!;
        const n = before.get(id) ?? 0;
        const was = bondState(bond, n);
        const now = bondState(bond, n + 1);
        if (now.tier && now.tier.at !== was.tier?.at) {
          opens.push(now);
          gain += now.tier.at - (was.tier?.at ?? 0) + 1;
        } else if (now.next && n) {
          feeds.push(now);
          gain += 0.5 / (now.next.at - now.count);
        }
        // Un palier exact dépassé est un palier perdu.
        if (was.tier && !now.tier) gain -= was.tier.at;
      }
      return { unit, opens, feeds, gain: gain - unit.cost * 0.01 };
    })
    .filter((a) => a.opens.length || a.feeds.length)
    .sort((a, b) => b.gain - a.gain)
    .slice(0, count);
}

/** Chance de voir au moins une fois un personnage de ce coût en `refreshes` boutiques. */
export function oddsOfCost(level: CurrencyPack["levels"][number], cost: number, refreshes: number, cards = 5): number {
  return 1 - (1 - (level.odds[cost - 1] ?? 0) / 100) ** (cards * refreshes);
}

/** Pièces d'or gagnées en `nodes` nœuds par les seuls intérêts, en gardant `gold`. */
export const interest = (gold: number) => Math.min(5, Math.floor(gold / 10));

// ---------------------------------------------------------------------------
// Équations de l'Univers parallèle
// ---------------------------------------------------------------------------

export type Counts = Record<number, number>;

/** Bénédictions encore à obtenir, par Voie. */
export const lacking = (e: Equation, have: Counts): [number, number][] =>
  e.needs.map(([p, n]): [number, number] => [p, Math.max(0, n - (have[p] ?? 0))]).filter(([, n]) => n > 0);

export const lackingTotal = (e: Equation, have: Counts) => lacking(e, have).reduce((s, [, n]) => s + n, 0);

/**
 * Bénédictions à réunir pour développer toutes les équations visées. Une même
 * bénédiction compte pour toutes : par Voie, c'est le plus grand besoin qui décide.
 */
export function requirements(targets: readonly Equation[]): Map<number, number> {
  const need = new Map<number, number>();
  for (const e of targets) for (const [p, n] of e.needs) need.set(p, Math.max(need.get(p) ?? 0, n));
  return need;
}

/** Équations développées en chemin, ou presque, une fois les objectifs atteints. */
export function byproducts(all: readonly Equation[], targets: readonly Equation[], have: Counts, margin = 1): { equation: Equation; missing: number }[] {
  const total: Counts = { ...have };
  for (const [p, n] of requirements(targets)) total[p] = Math.max(total[p] ?? 0, n);
  const chosen = new Set(targets.map((e) => e.id));
  return all
    .filter((e) => !chosen.has(e.id))
    .map((equation) => ({ equation, missing: lackingTotal(equation, total) }))
    .filter((x) => x.missing <= margin)
    .sort((a, b) => a.missing - b.missing || b.equation.rank - a.equation.rank);
}

/** Ce que cherche une équipe, d'après les rôles que le jeu donne à ses personnages. */
export const tagOfClass: Record<string, string> = {
  "Follow-Up ATK": "followup", DoT: "dot", Break: "break", Summon: "summon", Elation: "elation", Energy: "energy", Heal: "heal", Defender: "shield",
};

/** Thèmes d'une équipe, du plus partagé au moins partagé. */
export function teamTags(pack: CurrencyPack, characters: readonly number[]): { tag: string; count: number }[] {
  const names = new Map(pack.bonds.filter((b) => b.kind === "class").map((b) => [b.id, tagOfClass[b.en ?? b.name]]));
  const n = new Map<string, number>();
  for (const id of characters) {
    const u = pack.units.find((x) => x.character === id);
    for (const t of new Set(u?.bonds.map((b) => names.get(b)))) if (t) n.set(t, (n.get(t) ?? 0) + 1);
  }
  return [...n].map(([tag, count]) => ({ tag, count })).sort((a, b) => b.count - a.count);
}

// ---------------------------------------------------------------------------
// Semaines
// ---------------------------------------------------------------------------

const DAY = 86400;
/** Le défi change le lundi à 4 h, heure du serveur : Europe UTC+1, Amérique UTC−5, Asie UTC+8. */
export const serverOffset = (server: string | undefined) => (server === "Amérique" ? -5 : /^(Asie|Chine|TW)/.test(server ?? "") ? 8 : 1);

/** Dernier lundi 4 h du serveur, en secondes. */
export function weekStart(now: number, offset: number): number {
  // 5 janvier 1970 : premier lundi après l'origine.
  const first = 4 * DAY + 4 * 3600 - offset * 3600;
  return first + Math.floor((now - first) / (7 * DAY)) * 7 * DAY;
}
export const nextWeek = (now: number, offset: number) => weekStart(now, offset) + 7 * DAY;

/** Date « AAAA-MM-JJ » du lundi en cours sur le serveur. */
export const mondayOf = (now: number, offset: number) => new Date((weekStart(now, offset) + offset * 3600) * 1000).toISOString().slice(0, 10);

/** Défi en cours et précédents ; ceux à venir ne sont jamais montrés. */
export function weeksUntil(weeks: readonly Week[], now: number, offset: number): { current: Week | null; past: Week[] } {
  const monday = mondayOf(now, offset);
  const past = weeks.filter((w) => w.begin < monday).sort((a, b) => b.begin.localeCompare(a.begin));
  return { current: weeks.find((w) => w.begin === monday) ?? null, past };
}

// ---------------------------------------------------------------------------
// Recherche
// ---------------------------------------------------------------------------

/** Sans accents ni casse, pour chercher « ecole » et trouver « École ». */
export const plain = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").replace(/[’'\u00a0]/g, " ").toLowerCase();

/** Tous les mots de la recherche sont présents, dans n'importe quel ordre. */
export function matches(query: string, ...texts: (string | undefined)[]): boolean {
  const words = plain(query).split(/\s+/).filter(Boolean);
  if (!words.length) return true;
  const all = plain(texts.filter(Boolean).join(" "));
  return words.every((w) => all.includes(w));
}
