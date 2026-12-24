// État du planning de farm : objectifs, stock, ce qui est fait aujourd'hui.
// Le calcul est dans farm-plan.ts ; tout est gardé dans un réglage par compte.

import { api, type OwnedCharacter, type RelicRank } from "./api";
import {
  aim, ascensionFor, CONE_BOOK, CONE_EXP, cost, CREDITS, DAILY_ENERGY, dailyGains, daysToWeek, energyFor, ENERGY, EXP, EXP_BOOK, gains, gameDay, gameWeek, isAverage,
  reserve, schedule, WEEKLY_BOSSES,
  type Amounts, type Need, type Place, type Plan, type Progress, type Sheets, type Target,
} from "./farm-plan";
import placeNames from "./farm-places.json";
import { app, catalogue } from "./store.svelte";
import type { Kit, Tier } from "./types";

export interface FarmGoal extends Target {
  id: number;
  /** Kit d'où viennent les niveaux visés ; « custom » une fois retouchés. */
  tier: Tier | "custom";
}

interface Done { day: number; runs: Record<string, number>; relics: number; daily: boolean; energy: number }

interface Saved {
  goals: FarmGoal[];
  /** Objets en réserve. Les EXP sont en points. */
  stock: Amounts;
  stockAt: number;
  energy: number;
  relics: number;
  daily: boolean;
  /** Niveau d'Équilibre saisi à la main ; sinon celui de la vitrine. */
  balance: number | null;
  done: Done;
  bosses: { week: number; claims: number };
  /** Dernier état connu des personnages suivis, pour déduire du stock ce qu'ils ont consommé. */
  seen: Record<number, Progress>;
}

const start = (): Saved => ({
  goals: [], stock: {}, stockAt: 0, energy: DAILY_ENERGY, relics: 0, daily: true, balance: null,
  done: { day: 0, runs: {}, relics: 0, daily: false, energy: 0 }, bosses: { week: 0, claims: 0 }, seen: {},
});

const fresh: Progress = { level: 1, promotion: 0, traces: {}, cone: null };
const num = (x: unknown, min: number, max: number, or: number) => (Number.isFinite(Number(x)) && x !== null && x !== "" ? Math.min(max, Math.max(min, Math.round(Number(x)))) : or);

function clean(s: Saved): Saved {
  const stock: Amounts = {};
  for (const [k, v] of Object.entries(s.stock ?? {})) if (Number(k) > 0 && Number(v) > 0) stock[Number(k)] = Math.min(Number(v), 1e9);
  return {
    ...s, stock,
    energy: num(s.energy, 0, 1200, DAILY_ENERGY), relics: num(s.relics, 0, 1200, 0), balance: s.balance === null ? null : num(s.balance, 0, 6, 6),
    goals: s.goals.map((g) => ({ ...g, level: num(g.level, 1, 80, 80), basic: num(g.basic, 1, 6, 6), skills: num(g.skills, 1, 10, 8), coneLevel: num(g.coneLevel, 1, 80, 80), cone: num(g.cone, 0, 1e6, 0) })),
  };
}

/** Bonus de traces : une lecture à l'écran ne les donne pas. */
const isBonus = (point: number) => point > 100 && point < 300;

export function progressOf(o: OwnedCharacter | undefined): Progress {
  if (!o) return fresh;
  return {
    level: o.level,
    promotion: Math.max(o.promotion, ascensionFor(o.level)),
    traces: Object.fromEntries(o.traces.map(([id, n]) => [id % 1000, n])),
    cone: o.light_cone && { id: o.light_cone.id, level: o.light_cone.level, promotion: Math.max(o.light_cone.promotion, ascensionFor(o.light_cone.level)) },
  };
}

function sheetsOf(id: number, cone: number): Sheets | null {
  const s = catalogue.sheets.get(id);
  if (!s) return null;
  return { promotions: s.promotions, points: (s.enhanced ?? s.base).points, cone: catalogue.coneSheets.get(cone), coneRarity: catalogue.lightCones.get(cone)?.rarity };
}

/** Objectif tiré d'un kit : ses niveaux, avec le cône porté ou celui qu'il conseille. */
export function goalFrom(id: number, tier: Tier, owned?: OwnedCharacter, cone?: number): FarmGoal {
  const k: Kit["goals"] | undefined = catalogue.kits.get(id)?.kits.find((x) => x.tier === tier)?.goals;
  return { id, tier, level: k?.level ?? 80, basic: k?.basic ?? 6, skills: k?.skills ?? 8, bonuses: true, cone: cone ?? owned?.light_cone?.id ?? 0, coneLevel: k?.cone_level ?? 80 };
}

export interface GoalView {
  goal: FarmGoal;
  owned: boolean;
  /** Traces, ou seulement leurs bonus, jamais lues : comptées depuis le début. */
  unknown: "traces" | "bonuses" | null;
  from: Progress;
  to: Progress;
  need: Amounts;
  /** Énergie si l'on ne visait que lui, sans stock. */
  energy: number;
}

class Farm {
  saved = $state.raw<Saved>(start());
  characters = $state.raw<OwnedCharacter[]>([]);
  ready = $state(false);
  error = $state("");
  /** Ce que la dernière lecture des personnages a retiré du stock. */
  used = $state.raw<number[]>([]);
  /** Personnages que le joueur utilise, du plus au moins vu en équipe. */
  usage = $state.raw(new Map<number, number>());
  private ranks = $state.raw<Record<string, RelicRank>>({});
  private clock = $state(Math.floor(Date.now() / 1000));
  private account = "";
  private stamp = "";

  constructor() {
    // Le jour change à 4 h, heure du serveur, même si l'app reste ouverte.
    setInterval(() => (this.clock = Math.floor(Date.now() / 1000)), 60_000);
  }

  async load() {
    const acc = app.account?.id ?? "";
    const stamp = `${acc}/${app.revision}`;
    if (stamp === this.stamp) return;
    this.stamp = stamp;
    if (acc !== this.account) this.ready = false;
    if (!acc) return;
    this.error = "";
    try {
      const [text, characters, lineups, teams, runs, ranks] = await Promise.all([
        api.settingGet(`farm.${acc}`), api.characters(acc), api.lineups(acc), api.teams(acc), api.endgame(acc), api.settingGet(`relics.ranks.${acc}`), catalogue.needSheets(),
      ]);
      if (stamp !== this.stamp) return;
      let saved = start();
      try {
        if (text) saved = clean({ ...saved, ...JSON.parse(text) });
      } catch {
        // Réglage illisible : on repart d'un planning vide.
      }
      const usage = new Map<number, number>();
      for (const team of [...lineups.map((l) => l.characters), ...teams.map((t) => t.characters), ...runs.flatMap((r) => r.teams)]) for (const c of new Set(team)) usage.set(c, (usage.get(c) ?? 0) + 1);
      this.usage = usage;
      try {
        this.ranks = JSON.parse(ranks || "{}");
      } catch {
        this.ranks = {};
      }
      this.account = acc;
      this.characters = characters;
      this.clock = Math.floor(Date.now() / 1000);
      this.saved = saved;
      this.settle();
      this.ready = true;
    } catch (e) {
      if (stamp !== this.stamp) return;
      this.stamp = "";
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  /** Un personnage suivi a progressé : ce qu'il a coûté sort du stock. */
  private settle() {
    const stock = { ...this.saved.stock };
    const seen: Saved["seen"] = {};
    const used = new Set<number>();
    let changed = false;
    for (const g of this.saved.goals) {
      const o = this.owned(g.id);
      if (!o) {
        // Pas encore obtenu : tout ce qu'il coûtera viendra du stock.
        seen[g.id] = this.saved.seen[g.id] ?? fresh;
        continue;
      }
      const now = progressOf(o);
      const before = this.saved.seen[g.id];
      if (before) {
        // Une information apprise n'est pas une dépense : traces lues pour la première fois.
        const known = (test: (k: number) => boolean) => before.level < 2 || Object.keys(before.traces).some((k) => test(Number(k)));
        const paid = { ...now, traces: Object.fromEntries(Object.entries(now.traces).filter(([k]) => known((x) => isBonus(x) === isBonus(Number(k))))) };
        const s = sheetsOf(g.id, now.cone?.id ?? 0);
        // Un autre cône était peut-être déjà monté : on ne sait pas ce qu'il a coûté.
        if (before.cone?.id !== now.cone?.id) paid.cone = null;
        const spent = s ? cost(before, paid, s) : {};
        if (Object.keys(spent).length) {
          for (const id of Object.keys(spent).map(Number)) if (stock[id]) used.add(id);
          reserve(stock, spent);
        }
      }
      if (JSON.stringify(before) !== JSON.stringify(now)) changed = true;
      seen[g.id] = now;
    }
    this.used = [...used];
    if (changed || Object.keys(this.saved.seen).length !== Object.keys(seen).length) this.change({ stock, seen });
  }

  change(p: Partial<Saved>) {
    this.saved = clean({ ...this.saved, ...p });
    const key = `farm.${this.account}`;
    if (this.account) void app.run(() => api.settingSet(key, JSON.stringify(this.saved)));
  }

  owned = (id: number) => this.characters.find((c) => c.character_id === id);

  // --- Objectifs ------------------------------------------------------------

  has = (id: number) => this.saved.goals.some((g) => g.id === id);

  private withSeen(goals: FarmGoal[]): Partial<Saved> {
    const seen: Saved["seen"] = {};
    for (const g of goals) seen[g.id] = this.saved.seen[g.id] ?? progressOf(this.owned(g.id));
    return { goals, seen };
  }

  add(id: number, tier: Tier = "recommended") {
    if (!this.has(id)) this.change(this.withSeen([...this.saved.goals, goalFrom(id, tier, this.owned(id))]));
  }

  remove(id: number) {
    this.change(this.withSeen(this.saved.goals.filter((g) => g.id !== id)));
  }

  replace(goals: FarmGoal[]) {
    this.change(this.withSeen(goals));
  }

  edit(goal: FarmGoal) {
    this.change({ goals: this.saved.goals.map((g) => (g.id === goal.id ? goal : g)) });
  }

  move(i: number, step: number) {
    const goals = [...this.saved.goals];
    const [g] = goals.splice(i, 1);
    goals.splice(i + step, 0, g);
    this.change({ goals });
  }

  view(goal: FarmGoal): GoalView | null {
    const o = this.owned(goal.id);
    const s = sheetsOf(goal.id, goal.cone);
    if (!s) return null;
    const from = progressOf(o);
    const to = aim(from, goal, s.points);
    const need = cost(from, to, s);
    const known = Object.keys(from.traces).map(Number);
    const unknown = !o || o.level < 2 ? null : !known.length ? "traces" : goal.bonuses && !known.some(isBonus) ? "bonuses" : null;
    return { goal, owned: !!o, unknown, from, to, need, energy: energyFor(need, {}, this.balance) };
  }

  views = $derived.by(() => (catalogue.sheetPack ? this.saved.goals.flatMap((g) => this.view(g) ?? []) : []));

  /** Du plus utile au plus long : priorités des reliques, équipes jouées, puis énergie. */
  advised(views: GoalView[]): GoalView[] {
    const rank = (v: GoalView) => ({ first: 0, normal: 1, locked: 1, donor: 2 })[this.ranks[v.goal.id] ?? "normal"];
    return [...views].sort((a, b) => rank(a) - rank(b) || (this.usage.get(b.goal.id) ?? 0) - (this.usage.get(a.goal.id) ?? 0) || a.energy - b.energy || a.goal.id - b.goal.id);
  }

  get isAdvised(): boolean {
    return this.advised(this.views).every((v, i) => v === this.views[i]);
  }

  /** Personnages du compte qu'il reste à monter, les plus utiles d'abord. */
  suggestions = $derived.by((): GoalView[] => {
    if (!catalogue.sheetPack) return [];
    const list = this.characters
      .filter((o) => !this.has(o.character_id) && this.ranks[o.character_id] !== "donor" && (o.level >= 40 || this.usage.has(o.character_id)))
      .flatMap((o) => this.view(goalFrom(o.character_id, "recommended", o)) ?? [])
      .filter((v) => v.energy > 0);
    return this.advised(list).slice(0, 4);
  });

  // --- Réglages et jour -----------------------------------------------------

  get balance(): number {
    const a = app.account;
    return this.saved.balance ?? (a && a.level > 0 ? a.world_level : 6);
  }

  day = $derived(gameDay(this.clock, app.account?.server ?? ""));

  get done(): Done {
    return this.saved.done.day === this.day ? this.saved.done : { day: this.day, runs: {}, relics: 0, daily: false, energy: 0 };
  }

  get bossesLeft(): number {
    const b = this.saved.bosses;
    return b.week === gameWeek(this.day) ? Math.max(0, WEEKLY_BOSSES - b.claims) : WEEKLY_BOSSES;
  }

  setBosses(left: number) {
    this.change({ bosses: { week: gameWeek(this.day), claims: WEEKLY_BOSSES - left } });
  }

  needs = $derived.by((): Need[] => this.views.map((v) => ({ id: v.goal.id, need: v.need })));

  plan = $derived.by((): Plan => {
    const s = this.saved;
    const done = this.done;
    return schedule(this.needs, s.stock, {
      balance: this.balance, energy: s.energy, today: Math.max(0, s.energy - done.energy),
      relics: Math.min(s.relics, s.energy), relicsToday: Math.max(0, Math.min(s.relics, s.energy) - done.relics),
      daily: s.daily, dailyToday: !done.daily, bosses: this.bossesLeft, week: daysToWeek(this.day),
    });
  });

  /** Ce qui manque, tous objectifs réunis, stock déduit. */
  missing = $derived.by((): Amounts => {
    const left = { ...this.saved.stock };
    const out: Amounts = {};
    for (const n of this.needs) for (const [k, v] of Object.entries(reserve(left, n.need))) out[Number(k)] = (out[Number(k)] ?? 0) + v;
    return out;
  });

  /** Besoin total, avant de retirer le stock. */
  total = $derived.by((): Amounts => {
    const out: Amounts = {};
    for (const n of this.needs) for (const [k, v] of Object.entries(n.need)) out[Number(k)] = (out[Number(k)] ?? 0) + v;
    return out;
  });

  /** Midi d'un jour du planning, en millisecondes : le jour de jeu, pas celui de l'horloge. */
  dateOf = (index: number) => ((this.day + index) * 86400 + 43200) * 1000;

  /** Part de l'énergie déjà couverte par le stock, sur 100, dans l'ordre des priorités. */
  gathered = $derived.by(() => {
    const left = { ...this.saved.stock };
    return new Map(this.views.map((v) => {
      const still = energyFor(v.need, left, this.balance);
      reserve(left, v.need);
      return [v.goal.id, v.energy ? 100 * (1 - still / v.energy) : 100];
    }));
  });

  // --- Fait -----------------------------------------------------------------

  private bank(gain: Amounts, times: number): Amounts {
    const stock = { ...this.saved.stock };
    for (const [k, n] of Object.entries(gain)) stock[Number(k)] = Math.max(0, (stock[Number(k)] ?? 0) + n * times);
    return stock;
  }

  /** Coche des passages : le stock reçoit le gain moyen. Un nombre négatif annule. */
  mark(place: Place, runs: number) {
    const done = this.done;
    const count = Math.max(0, (done.runs[place.key] ?? 0) + runs);
    const list = { ...done.runs, [place.key]: count };
    if (!count) delete list[place.key];
    const week = gameWeek(this.day);
    const claims = this.saved.bosses.week === week ? this.saved.bosses.claims : 0;
    this.change({
      stock: this.bank(gains(place, this.balance), runs),
      done: { ...done, runs: list, energy: Math.max(0, done.energy + runs * ENERGY[place.kind]) },
      bosses: { week, claims: Math.max(0, claims + (place.kind === "boss" ? runs : 0)) },
    });
  }

  markDaily(on: boolean) {
    this.change({ stock: this.bank(dailyGains(this.balance), on ? 1 : -1), done: { ...this.done, daily: on } });
  }

  markRelics(energy: number) {
    const done = this.done;
    this.change({ done: { ...done, relics: Math.max(0, done.relics + energy), energy: Math.max(0, done.energy + energy) } });
  }

  setStock(item: number, n: number) {
    this.change({ stock: { ...this.saved.stock, [item]: n }, stockAt: this.clock });
  }
}

export const farm = new Farm();

// ---------------------------------------------------------------------------
// Textes
// ---------------------------------------------------------------------------

const nf = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 0 });
const short = new Intl.NumberFormat("fr-FR", { notation: "compact", maximumFractionDigits: 1 });

export interface ItemText { name: string; icon: string; rarity: number; /** Points par objet affiché. */ unit: number }

export function itemText(id: number): ItemText {
  if (id === EXP) return { name: "Guide du voyageur", icon: "icon/item/213.png", rarity: 4, unit: EXP_BOOK };
  if (id === CONE_EXP) return { name: "Éther purifié", icon: "icon/item/223.png", rarity: 4, unit: CONE_BOOK };
  const i = catalogue.items.get(id);
  return { name: i?.name ?? `Objet ${id}`, icon: i?.icon ?? "", rarity: i?.rarity ?? 3, unit: 1 };
}

/** Quantité lisible : objets entiers, crédits abrégés. */
export function amount(id: number, n: number): string {
  const x = n / itemText(id).unit;
  return id === CREDITS && x >= 10000 ? short.format(x) : nf.format(Math.ceil(x - 1e-6));
}

export interface PlaceText { name: string; en: string; where: string; icon: string; rarity: number }

const fixed: Record<string, [string, string]> = {
  credits: ["Calice doré : Bourgeon des Trésors", "Calyx (Golden): Bud of Treasures"],
  exp: ["Calice doré : Bourgeon des Mémoires", "Calyx (Golden): Bud of Memories"],
  cone: ["Calice doré : Bourgeon d'Éther", "Calyx (Golden): Bud of Aether"],
};

export function placeText(p: Place): PlaceText {
  const key = p.kind === "trace" ? Math.floor(p.item / 10) : p.item;
  const known = fixed[p.kind] ?? (placeNames as unknown as Record<string, [string, string]>)[key];
  // L'icône : l'objet le plus rare que le lieu donne.
  const item = itemText(p.kind === "trace" ? p.item + 2 : p.item);
  const from = catalogue.items.get(p.item)?.from?.find((f) => !/échange|synth|récompense|omni/i.test(f)) ?? "";
  return { name: known?.[0] || from || item.name, en: known?.[1] ?? "", where: p.kind in fixed || !known ? "" : from, icon: item.icon, rarity: item.rarity };
}

export const inDays = (n: number) => (n <= 0 ? "aujourd'hui" : n === 1 ? "demain" : `dans ${n} jours`);

const count = (n: number, one: string, many: string) => `${nf.format(n)} ${n > 1 ? many : one}`;
/** « 14 vagues », « 3 combats ». */
export const runsText = (p: Place, n: number) => (ENERGY[p.kind] === 10 ? count(n, "vague", "vagues") : count(n, "combat", "combats"));

/** Ce que rapportent des passages, sans les crédits donnés en plus. */
export function gainText(p: Place, runs: number, balance: number): string {
  const all = Object.entries(gains(p, balance)).map(([k, n]) => [Number(k), n * runs] as const).filter(([k, n]) => n > 0 && (k !== CREDITS || p.kind === "credits"));
  const x = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: runs * 1 < 10 ? 1 : 0 });
  if (p.kind === "trace") return `environ ${all.reverse().map(([k, n]) => `${x.format(n)} en ${itemText(k).rarity}★`).join(", ")}`;
  const [[id, n]] = all;
  if (id === EXP || id === CONE_EXP) return `${short.format(n)} d'EXP`;
  if (id === CREDITS) return `${short.format(n)} crédits`;
  return `${isAverage(p.kind) ? "environ " : ""}${x.format(n)} × ${itemText(id).name}`;
}
