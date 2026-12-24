// Planning de farm : ce que coûte un objectif, où l'obtenir, et combien de
// jours il faut. Calcul pur, sans interface ni compte : voir farm.svelte.ts
// pour l'état, et tools/farm/plan.test.mjs pour les contrôles.
//
// Gains par lieu et par niveau d'Équilibre : relevés du wiki chinois du jeu
// (wiki.biligame.com/sr, pages 拟造花萼, 凝滞虚影 et 历战余响), recoupés avec les
// identifiants de récompense des données du jeu. Le jeu ne publie que les
// quantités fixes ; les traces et les boss de la semaine sont des moyennes.

import type { ConeSheet, Cost, Promotion, TracePoint } from "./types";

// ---------------------------------------------------------------------------
// Objets
// ---------------------------------------------------------------------------

export const CREDITS = 2;
/** EXP de personnage et de cône, comptées en points et non en objets. */
export const EXP = 211;
export const CONE_EXP = 221;
/** Le plus gros livre de chaque sorte, pour parler en objets. */
export const EXP_BOOK = 20000;
export const CONE_BOOK = 6000;

export type Amounts = Record<number, number>;
export type Kind = "exp" | "shadow" | "trace" | "cone" | "credits" | "boss";

/** Lieu où s'obtient un objet ; aucun pour ce qui ne coûte pas d'énergie. */
export function kindOf(item: number): Kind | null {
  if (item === CREDITS) return "credits";
  if (item === EXP) return "exp";
  if (item === CONE_EXP) return "cone";
  if (item > 110100 && item < 110400) return "trace";
  if (item > 110400 && item < 110500) return "shadow";
  if (item > 110500 && item < 110600) return "boss";
  return null;
}

/** Objets rangés par trois raretés : trois d'une rareté en font un de la suivante. */
const tiered = (item: number) => kindOf(item) === "trace" || item > 111000;

const add = (into: Amounts, item: number, n: number) => (into[item] = (into[item] ?? 0) + n);

// ---------------------------------------------------------------------------
// Coût
// ---------------------------------------------------------------------------

/** EXP pour passer du niveau 1 au 2, du 2 au 3… jusqu'à 80. */
const CHARACTER_LEVELS = [
  200, 300, 500, 600, 1050, 1670, 2320, 3060, 3860, 4740, 5710, 6730, 7830, 9000, 10240, 11550, 12920, 14360, 15870, 16580,
  16840, 17100, 17370, 17640, 17910, 18190, 18480, 18760, 19040, 19340, 19630, 19930, 20220, 20530, 20840, 21140, 21450, 21760, 22080, 22390,
  25550, 29140, 32830, 36600, 40470, 44430, 48480, 52630, 56870, 61190, 65620, 70130, 74740, 79450, 84240, 89120, 94110, 99190, 104350, 106240,
  111830, 117530, 123320, 129210, 135200, 141290, 147480, 153780, 160170, 179260, 199920, 220920, 242260, 263930, 285950, 308300, 331000, 354040, 377420,
];
/** Même chose pour un cône 5★, 4★ et 3★. */
const CONE_LEVELS: Record<number, number[]> = {
  5: [
    60, 100, 170, 260, 370, 500, 640, 800, 970, 1160, 1360, 1580, 1820, 2060, 2320, 2600, 2880, 3180, 3490, 3620,
    3760, 3910, 4050, 4200, 4360, 4510, 4670, 4830, 4990, 5160, 5330, 5500, 5670, 5850, 6030, 6210, 6390, 6580, 6760, 6950,
    7630, 8060, 8510, 8970, 9440, 9910, 10390, 10890, 11390, 11900, 12420, 12940, 13480, 14020, 14580, 15140, 15710, 16290, 16880, 17470,
    18290, 19270, 20260, 21260, 22290, 23320, 24370, 25440, 26520, 27620, 30810, 33710, 36660, 39650, 42680, 45750, 48870, 52030, 55230,
  ],
  4: [
    50, 80, 140, 210, 300, 400, 510, 640, 780, 930, 1090, 1260, 1460, 1650, 1860, 2080, 2300, 2540, 2790, 2900,
    3010, 3130, 3240, 3360, 3490, 3610, 3740, 3860, 3990, 4130, 4260, 4400, 4540, 4680, 4820, 4970, 5110, 5260, 5410, 5560,
    6100, 6450, 6810, 7180, 7550, 7930, 8310, 8710, 9110, 9520, 9940, 10350, 10780, 11220, 11660, 12110, 12570, 13030, 13500, 13980,
    14630, 15420, 16210, 17010, 17830, 18660, 19500, 20350, 21220, 22100, 24650, 26970, 29330, 31720, 34140, 36600, 39100, 41620, 44180,
  ],
  3: [
    40, 60, 100, 160, 220, 300, 380, 480, 580, 700, 820, 950, 1090, 1240, 1390, 1560, 1730, 1910, 2090, 2170,
    2260, 2350, 2430, 2520, 2620, 2710, 2800, 2900, 2990, 3100, 3200, 3300, 3400, 3510, 3620, 3730, 3830, 3950, 4060, 4170,
    4580, 4840, 5110, 5380, 5660, 5950, 6230, 6530, 6830, 7140, 7450, 7760, 8090, 8410, 8750, 9080, 9430, 9770, 10130, 10480,
    10970, 11560, 12160, 12760, 13370, 13990, 14620, 15260, 15910, 16570, 18490, 20230, 22000, 23790, 25610, 27450, 29320, 31220, 33140,
  ],
};
/** Crédits par point d'EXP donné à un personnage, puis à un cône. */
const CREDITS_PER_EXP = 0.1;
const CREDITS_PER_CONE_EXP = 0.5;

/** Première ascension où ce niveau est possible. */
export const ascensionFor = (level: number) => Math.min(6, Math.max(0, Math.ceil((level - 20) / 10)));

export interface ConeState { id: number; level: number; promotion: number }
/** Où en est un personnage, ou où on veut l'amener. */
export interface Progress {
  level: number;
  promotion: number;
  /** Niveau par trace, selon les trois derniers chiffres de son numéro. */
  traces: Record<number, number>;
  cone: ConeState | null;
}
export interface Target { level: number; basic: number; skills: number; bonuses: boolean; cone: number; coneLevel: number }

export const isSkill = (p: TracePoint) => p.levels.length > 1;

/** Point d'arrivée d'un objectif, sans jamais redescendre sous l'état actuel. */
export function aim(from: Progress, t: Target, points: TracePoint[]): Progress {
  const level = Math.max(from.level, t.level);
  const promotion = Math.max(from.promotion, ascensionFor(level));
  const traces: Record<number, number> = {};
  for (const p of points) {
    const wanted = isSkill(p) ? Math.min(p.max_level, p.max_level > 6 ? t.skills : t.basic) : t.bonuses ? 1 : 0;
    // L'ascension visée limite les traces accessibles.
    let reach = 0;
    while (reach < wanted && p.levels[reach].promotion <= promotion && p.levels[reach].level <= level) reach++;
    traces[p.id % 1000] = Math.max(reach, from.traces[p.id % 1000] ?? 0);
  }
  const same = from.cone && from.cone.id === t.cone ? from.cone : null;
  const coneLevel = Math.max(same?.level ?? 1, t.coneLevel);
  const cone = t.cone ? { id: t.cone, level: coneLevel, promotion: Math.max(same?.promotion ?? 0, ascensionFor(coneLevel)) } : null;
  return { level, promotion, traces, cone };
}

const between = (table: number[], from: number, to: number) => table.slice(Math.max(1, from) - 1, Math.max(1, to) - 1).reduce((a, b) => a + b, 0);

export interface Sheets { promotions: Promotion[]; points: TracePoint[]; cone?: ConeSheet; coneRarity?: number }

/** Tout ce que coûte le passage d'un état à un autre. */
export function cost(from: Progress, to: Progress, s: Sheets): Amounts {
  const out: Amounts = {};
  const pay = (c?: Cost[]) => c?.forEach(([id, n]) => add(out, id, n));
  const exp = between(CHARACTER_LEVELS, from.level, to.level);
  if (exp) { add(out, EXP, exp); add(out, CREDITS, exp * CREDITS_PER_EXP); }
  s.promotions.slice(from.promotion, to.promotion).forEach((p) => pay(p.cost));
  for (const p of s.points) p.levels.slice(from.traces[p.id % 1000] ?? 0, to.traces[p.id % 1000] ?? 0).forEach((l) => pay(l.cost));
  if (to.cone && s.cone) {
    const have = from.cone?.id === to.cone.id ? from.cone : { level: 1, promotion: 0 };
    const cexp = between(CONE_LEVELS[s.coneRarity ?? 5] ?? CONE_LEVELS[5], have.level, to.cone.level);
    if (cexp) { add(out, CONE_EXP, cexp); add(out, CREDITS, cexp * CREDITS_PER_CONE_EXP); }
    s.cone.promotions.slice(have.promotion, to.cone.promotion).forEach((p) => pay(p.cost));
  }
  return out;
}

// ---------------------------------------------------------------------------
// Gains
// ---------------------------------------------------------------------------

/** Un tableau par niveau d'Équilibre, de 0 à 6. Un zéro : rien à ce niveau. */
const GAINS = {
  credits: [9500, 12500, 16000, 20000, 24000, 24000, 24000],
  exp: [18000, 24000, 30000, 37500, 45000, 45000, 45000],
  cone: [4500, 6000, 7500, 9250, 11250, 11250, 11250],
  /** Crédits en plus des livres d'EXP. */
  goldSide: [500, 600, 800, 1000, 1200, 1200, 1200],
  trace: [[0, 0, 0], [2.25, 0, 0], [2.25, 0.25, 0], [2.25, 0.5, 0], [1.25, 1, 0.055], [1.25, 1, 0.155], [1.25, 1, 0.155]],
  traceSide: [400, 500, 600, 800, 1000, 1200, 1200],
  shadow: [0, 0, 2, 3, 4, 5, 5],
  shadowSide: [0, 0, 1800, 2300, 2900, 3400, 3400],
  boss: [0, 1.33, 1.67, 2, 2.33, 2.67, 3],
  bossSide: [0, 5000, 6000, 7000, 8000, 9000, 10000],
  /** Entraînement quotidien, les 500 points atteints. */
  dailyCredits: [35400, 39900, 44500, 49100, 53700, 58200, 62700],
  dailyExp: [30000, 35000, 40000, 45000, 50000, 55000, 60000],
};
export const ENERGY: Record<Kind, number> = { credits: 10, exp: 10, cone: 10, trace: 10, shadow: 30, boss: 30 };
export const RELIC_ENERGY = 40;
/** Énergie rendue par jour, et récompenses de boss par semaine. */
export const DAILY_ENERGY = 240;
export const WEEKLY_BOSSES = 3;
/** Lieux dont la quantité varie d'une fois à l'autre. */
export const isAverage = (k: Kind) => k === "trace" || k === "boss";

export interface Place { key: string; kind: Kind; /** Premier objet de la famille. */ item: number }

export function placeOf(item: number): Place | null {
  const kind = kindOf(item);
  if (!kind) return null;
  const first = kind === "trace" ? Math.floor(item / 10) * 10 + 1 : item;
  return { key: `${kind}-${first}`, kind, item: first };
}

export function placeFrom(key: string): Place | null {
  const p = placeOf(Number(key.split("-")[1]));
  return p?.key === key ? p : null;
}

/** Ce que donne un passage, en moyenne. */
export function gains(p: Place, balance: number): Amounts {
  const b = Math.min(6, Math.max(0, Math.floor(balance)));
  switch (p.kind) {
    case "credits": return { [CREDITS]: GAINS.credits[b] };
    case "exp": return { [EXP]: GAINS.exp[b], [CREDITS]: GAINS.goldSide[b] };
    case "cone": return { [CONE_EXP]: GAINS.cone[b], [CREDITS]: GAINS.goldSide[b] };
    case "trace": {
      const [low, mid, high] = GAINS.trace[b];
      return { [p.item]: low, [p.item + 1]: mid, [p.item + 2]: high, [CREDITS]: GAINS.traceSide[b] };
    }
    case "shadow": return { [p.item]: GAINS.shadow[b], [CREDITS]: GAINS.shadowSide[b] };
    case "boss": return { [p.item]: GAINS.boss[b], [CREDITS]: GAINS.bossSide[b] };
  }
}

export const dailyGains = (balance: number): Amounts => {
  const b = Math.min(6, Math.max(0, Math.floor(balance)));
  return { [CREDITS]: GAINS.dailyCredits[b], [EXP]: GAINS.dailyExp[b] };
};

// ---------------------------------------------------------------------------
// Réserver le stock
// ---------------------------------------------------------------------------

const EPS = 1e-6;

/** Prend dans le stock, en synthétisant la rareté du dessous s'il le faut. Rend ce qui manque. */
function take(stock: Amounts, item: number, n: number): number {
  const used = Math.min(stock[item] ?? 0, n);
  if (used > 0) stock[item] -= used;
  const left = n - used;
  if (left <= EPS) return 0;
  return tiered(item) && item % 10 > 1 ? take(stock, item - 1, left * 3) / 3 : left;
}

/** Met de côté ce qu'il faut pour un objectif ; modifie le stock et rend ce qui manque. */
export function reserve(stock: Amounts, need: Amounts): Amounts {
  const missing: Amounts = {};
  // Des plus communs aux plus rares : on ne synthétise que le surplus.
  for (const item of Object.keys(need).map(Number).sort((a, b) => a - b)) {
    const n = take(stock, item, need[item]);
    if (n > EPS) missing[item] = n;
  }
  return missing;
}

/** Passages nécessaires pour ce qui manque dans un lieu, synthèse comprise ; infini s'il ne donne rien. */
export function runsFor(p: Place, missing: Amounts, balance: number): number {
  const g = gains(p, balance);
  if (p.kind !== "trace") return g[p.item] ? (missing[p.item] ?? 0) / g[p.item] : Infinity;
  let want = 0, get = 0, runs = 0;
  for (const [i, item] of [p.item, p.item + 1, p.item + 2].entries()) {
    want += (missing[item] ?? 0) * 3 ** i;
    get += g[item] * 3 ** i;
    // Le surplus d'une rareté monte, jamais l'inverse : chaque palier se vérifie.
    if (missing[item]) runs = Math.max(runs, get ? want / get : Infinity);
  }
  return runs;
}

/** Lieux utiles pour ce qui manque, dans l'ordre où y aller. */
const ORDER: Kind[] = ["boss", "exp", "shadow", "trace", "cone", "credits"];
export function placesFor(missing: Amounts): Place[] {
  const found = new Map<string, Place>();
  for (const item of Object.keys(missing).map(Number)) {
    const p = placeOf(item);
    if (p) found.set(p.key, p);
  }
  return [...found.values()].sort((a, b) => ORDER.indexOf(a.kind) - ORDER.indexOf(b.kind) || a.item - b.item);
}

const roundUp = (n: number) => Math.ceil(n - EPS);

/** Énergie pour un besoin, pris seul. */
export function energyFor(need: Amounts, stock: Amounts, balance: number): number {
  const left = { ...stock };
  let missing = reserve(left, need);
  let total = 0;
  // Les crédits en dernier : les autres lieux en donnent aussi.
  for (const p of placesFor(missing)) {
    if (p.kind === "credits") missing = reserve({ [CREDITS]: left[CREDITS] ?? 0 }, { [CREDITS]: missing[CREDITS] });
    const n = roundUp(runsFor(p, missing, balance));
    if (!Number.isFinite(n) || !n) continue;
    total += n * ENERGY[p.kind];
    if (p.kind !== "credits") add(left, CREDITS, n * (gains(p, balance)[CREDITS] ?? 0));
  }
  return total;
}

// ---------------------------------------------------------------------------
// Jour par jour
// ---------------------------------------------------------------------------

export interface Need { id: number; need: Amounts }
export interface Settings {
  balance: number;
  /** Énergie dépensée par jour. */
  energy: number;
  /** Ce qu'il en reste aujourd'hui. */
  today: number;
  /** Énergie gardée chaque jour pour les reliques, et ce qu'il en reste aujourd'hui. */
  relics: number;
  relicsToday: number;
  /** Récompenses de l'entraînement quotidien, et si elles sont encore à prendre aujourd'hui. */
  daily: boolean;
  dailyToday: boolean;
  /** Boss de la semaine encore disponibles, et jours avant leur retour. */
  bosses: number;
  week: number;
}
export interface Task { place: Place; runs: number; energy: number; for: number[] }
export interface Day { index: number; tasks: Task[]; /** Énergie pour les reliques. */ relics: number }
export interface Plan {
  days: Day[];
  /** Jour où tout ce qui coûte de l'énergie est réuni ; absent si ce n'est pas calculable. */
  ready: Map<number, number>;
  energy: Map<number, number>;
  /** Lieux qui ne donnent rien au niveau d'Équilibre actuel. */
  locked: Place[];
}
/** Au-delà, une date ne veut plus rien dire. */
export const HORIZON = 365;
/** L'énergie non dépensée passe au lendemain, tant que la jauge ne déborde pas. */
const CARRY = 60;

export function schedule(needs: Need[], stock: Amounts, s: Settings): Plan {
  const own = { ...stock };
  const days: Day[] = [];
  const ready = new Map<number, number>();
  const energy = new Map<number, number>(needs.map((n) => [n.id, 0]));
  const locked = new Map<string, Place>();
  let bosses = s.bosses;
  let carry = 0;

  for (let index = 0; index < HORIZON; index++) {
    if (index > 0 && (index - s.week) % 7 === 0) bosses = WEEKLY_BOSSES;
    if (s.daily && (index > 0 || s.dailyToday)) for (const [k, n] of Object.entries(dailyGains(s.balance))) add(own, Number(k), n);

    let budget = (index ? s.energy : s.today) + carry;
    const kept = Math.min(index ? s.relics : s.relicsToday, budget);
    budget -= kept;
    const tasks = new Map<string, Task>();

    // À chaque tour : le premier lieu utile du premier objectif qui manque de quelque chose.
    let waiting = false;
    for (let turn = 0; turn < 200; turn++) {
      const left = { ...own };
      let next: { goal: number; place: Place; runs: number } | null = null;
      waiting = false;
      for (const g of needs) {
        const missing = reserve(left, g.need);
        const places = placesFor(missing);
        let stuck = false;
        for (const place of places) {
          const runs = roundUp(runsFor(place, missing, s.balance));
          if (!Number.isFinite(runs)) {
            locked.set(place.key, place);
            stuck = true;
            continue;
          }
          waiting = true;
          const most = Math.floor(budget / ENERGY[place.kind] + EPS);
          const n = Math.min(runs, most, place.kind === "boss" ? bosses : Infinity);
          // Les boss de la semaine passent d'abord : ce sont eux qui font attendre.
          if (n > 0 && (!next || (place.kind === "boss" && next.place.kind !== "boss"))) next = { goal: g.id, place, runs: n };
        }
        if (!places.length && !ready.has(g.id)) ready.set(g.id, index);
        else if (stuck) ready.delete(g.id);
      }
      if (!next) break;
      const { goal, place, runs } = next;
      const spent = runs * ENERGY[place.kind];
      budget -= spent;
      if (place.kind === "boss") bosses -= runs;
      energy.set(goal, energy.get(goal)! + spent);
      for (const [k, n] of Object.entries(gains(place, s.balance))) add(own, Number(k), n * runs);
      const t = tasks.get(place.key) ?? { place, runs: 0, energy: 0, for: [] };
      t.runs += runs;
      t.energy += spent;
      if (!t.for.includes(goal)) t.for.push(goal);
      tasks.set(place.key, t);
    }

    // Plus rien à faire ce jour-là : le reste de l'énergie va aux reliques.
    const spare = Math.floor(budget / RELIC_ENERGY + EPS) * RELIC_ENERGY;
    carry = Math.min(CARRY, budget - spare);
    days.push({ index, tasks: [...tasks.values()], relics: kept + spare });
    if (!waiting) break;
  }
  return { days, ready, energy, locked: [...locked.values()] };
}

// ---------------------------------------------------------------------------
// Jours du jeu
// ---------------------------------------------------------------------------

/** Heure des serveurs, sans heure d'été : la journée change à 4 h. */
const OFFSETS: Record<string, number> = { Europe: 1, Amérique: -5, Asie: 8, "TW, HK, MO": 8, Chine: 8, "Chine (Bilibili)": 8 };

/** Numéro du jour de jeu, à partir d'une heure en secondes. */
export const gameDay = (now: number, server: string) => Math.floor((now + ((OFFSETS[server] ?? 1) - 4) * 3600) / 86400);
/** Numéro de la semaine de jeu, qui commence le lundi. */
export const gameWeek = (day: number) => Math.floor((day + 3) / 7);
/** Jours avant le prochain lundi de jeu. */
export const daysToWeek = (day: number) => 7 - ((day + 3) % 7);
