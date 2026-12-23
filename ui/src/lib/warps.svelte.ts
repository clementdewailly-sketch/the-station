// Plan de tirages : stock, compteurs, objectifs et rentrées prévues.
// Le calcul des chances est fait par le cœur (station-core/src/odds.rs).

import { api, type Banner, type Counters, type PlanOdds, type PoolStats } from "./api";
import { characterName, gendered } from "./format";
import { app, catalogue } from "./store.svelte";

const DAY = 86400;
export const JADES_PER_WARP = 160;

export interface Goal {
  id: string;
  kind: "character" | "light_cone";
  item: number;
  copies: number;
  /** Dates en secondes. Sans bannière datée, `until` est choisie par le joueur. */
  begin: number;
  until: number;
  /** Date fixée par une bannière. */
  dated: boolean;
}

export interface WarpPlan {
  jades: number;
  passes: number;
  /** Date de la dernière saisie du stock, en secondes. */
  stockAt: number;
  /** Compteurs saisis à la main. */
  counters: Counters;
  /** Compteurs tirés de l'historique importé, quand il existe. */
  fromHistory: boolean;
  daily: boolean;
  supply: boolean;
  shop: boolean;
  /** Jades par semaine : univers et fin de jeu. */
  weekly: number;
  endgame: number;
  /** Rentrées uniques déjà encaissées. */
  received: string[];
  goals: Goal[];
}

const start = (): WarpPlan => ({
  jades: 0, passes: 0, stockAt: 0,
  counters: { character: { pity: 0, guaranteed: false }, light_cone: { pity: 0, guaranteed: false } },
  fromHistory: true, daily: true, supply: false, shop: true, weekly: 225, endgame: 300, received: [], goals: [],
});

export const now = () => Math.floor(Date.now() / 1000);
const whole = (x: unknown, max: number) => Math.max(0, Math.min(max, Math.floor(Number(x) || 0)));

/** Remet dans les clous une valeur saisie ou enregistrée. */
function clean(p: WarpPlan): WarpPlan {
  const counter = (c: Counters["character"] | undefined, max: number) => ({ pity: whole(c?.pity, max), guaranteed: !!c?.guaranteed });
  return {
    ...p,
    jades: whole(p.jades, 9_999_999), passes: whole(p.passes, 99_999),
    weekly: whole(p.weekly, 5000), endgame: whole(p.endgame, 5000),
    counters: { character: counter(p.counters?.character, 89), light_cone: counter(p.counters?.light_cone, 79) },
    goals: p.goals.map((g) => ({ ...g, copies: Math.max(1, whole(g.copies, g.kind === "character" ? 7 : 5)) })),
  };
}

export interface ItemInfo { id: number; name: string; icon: string; rarity: number; path: string; element?: string; cone: boolean }

/** Nom et image d'un personnage ou d'un cône, même absent du catalogue. */
export function itemInfo(id: number): ItemInfo {
  const c = catalogue.characters.get(id);
  if (c) return { id, name: characterName(c), icon: c.icon, rarity: c.rarity, path: c.path, element: c.element, cone: false };
  const l = catalogue.lightCones.get(id);
  if (l) return { id, name: gendered(l.name), icon: l.icon, rarity: l.rarity, path: l.path, cone: true };
  const x = catalogue.suivi?.items.find((i) => i.id === id);
  return { id, name: x ? gendered(x.name) : "Objet inconnu", icon: "", rarity: 5, path: x?.path ?? "", element: x?.element, cone: id >= 20000 };
}

class Warps {
  plan = $state<WarpPlan>(start());
  stats = $state.raw<PoolStats[]>([]);
  banners = $state.raw<Banner[]>([]);
  odds = $state.raw<PlanOdds | null>(null);
  ready = $state(false);
  private account = "";
  private turn = 0;
  private timer = 0;

  /** Compteurs utilisés par le calcul. */
  get counters(): Counters {
    if (!this.usesHistory) return this.plan.counters;
    const of = (pool: string) => {
      const s = this.stats.find((x) => x.pool === pool);
      return { pity: s?.pity5 ?? 0, guaranteed: s?.guaranteed ?? false };
    };
    return { character: of("character"), light_cone: of("light_cone") };
  }

  get hasHistory(): boolean {
    return this.stats.some((s) => s.pool === "character" || s.pool === "light_cone");
  }

  get usesHistory(): boolean {
    return this.plan.fromHistory && this.hasHistory;
  }

  async load() {
    const acc = app.account?.id ?? "";
    const [saved, warps, banners] = await Promise.all([
      api.settingGet(`warps.plan.${acc}`),
      acc ? api.warps(acc) : null,
      api.warpsBanners(acc || null),
      catalogue.needSuivi(),
    ]);
    if (acc !== (app.account?.id ?? "")) return;
    let plan = start();
    try {
      if (saved) plan = clean({ ...plan, ...JSON.parse(saved) });
    } catch {
      // Réglage illisible : on repart du plan vide.
    }
    // Une bannière terminée sort du plan ; ses dates suivent le calendrier publié.
    plan.goals = plan.goals.flatMap((g) => {
      const b = banners.find((x) => x.item === g.item);
      if (b) return [{ ...g, begin: b.begin, until: b.end, dated: true }];
      return g.until > now() ? [g] : [];
    });
    this.account = acc;
    this.plan = plan;
    this.stats = warps?.stats ?? [];
    this.banners = banners;
    this.ready = true;
    this.compute();
  }

  /** Modifie le plan, l'enregistre et recalcule les chances. */
  change(p: Partial<WarpPlan>) {
    this.plan = clean({ ...this.plan, ...p, ...("jades" in p || "passes" in p ? { stockAt: now() } : {}) });
    void app.run(() => api.settingSet(`warps.plan.${this.account}`, JSON.stringify(this.plan)));
    clearTimeout(this.timer);
    this.timer = window.setTimeout(() => this.compute(), 120);
  }

  /** Sauts disponibles à une date : stock, rentrées régulières et cadeaux. */
  budget(until: number, detail = false): { warps: number; lines: { name: string; jades: number; passes: number }[] } {
    const p = this.plan;
    const from = now();
    const days = Math.max(0, Math.floor((until - from) / DAY));
    const lines = [{ name: "Ton stock", jades: p.jades, passes: p.passes }];
    if (p.daily) lines.push({ name: "Entraînement quotidien", jades: 60 * days, passes: 0 });
    if (p.supply) lines.push({ name: "Pass d'approvisionnement", jades: 90 * days, passes: 0 });
    const weeks = Math.floor(days / 7);
    if (p.weekly) lines.push({ name: "Univers parallèle ou Guerres des monnaies", jades: p.weekly * weeks, passes: 0 });
    if (p.endgame) lines.push({ name: "Modes de fin de jeu", jades: p.endgame * weeks, passes: 0 });
    if (p.shop) {
      const a = new Date(from * 1000);
      const b = new Date(until * 1000);
      const months = Math.max(0, (b.getFullYear() - a.getFullYear()) * 12 + b.getMonth() - a.getMonth());
      lines.push({ name: "Boutique des Braises, chaque mois", jades: 0, passes: 5 * months });
    }
    for (const g of catalogue.suivi?.income ?? []) {
      if (!p.received.includes(g.id) && g.until > from && until >= from + DAY) lines.push({ name: g.name, jades: g.jades, passes: g.passes });
    }
    const jades = lines.reduce((n, l) => n + l.jades, 0);
    const passes = lines.reduce((n, l) => n + l.passes, 0);
    return { warps: Math.floor(jades / JADES_PER_WARP) + passes, lines: detail ? lines.filter((l) => l.jades || l.passes) : [] };
  }

  /** Une bannière finie avant le début d'une autre se tire forcément d'abord. */
  private sorted(goals: Goal[]): Goal[] {
    const out = [...goals];
    for (let pass = 0; pass < out.length; pass++)
      for (let i = 0; i + 1 < out.length; i++) if (out[i + 1].until <= out[i].begin) [out[i], out[i + 1]] = [out[i + 1], out[i]];
    return out;
  }

  private compute() {
    const goals = this.plan.goals;
    if (!goals.length) return void (this.odds = null);
    const turn = ++this.turn;
    const list = goals.map((g) => ({ pool: g.kind, copies: g.copies, budget: this.budget(g.until).warps }));
    void app.run(() => api.warpsPlan(this.counters, list)).then((r) => {
      if (r && turn === this.turn) this.odds = r;
    });
  }

  has(item: number): boolean {
    return this.plan.goals.some((g) => g.item === item);
  }

  add(item: number) {
    if (this.has(item) || this.plan.goals.length >= 12) return;
    const b = this.banners.find((x) => x.item === item);
    const goal: Goal = {
      id: `${item}`, kind: itemInfo(item).cone ? "light_cone" : "character", item, copies: 1,
      begin: b?.begin ?? now(), until: b?.end ?? now() + 42 * DAY, dated: !!b,
    };
    this.change({ goals: this.sorted([...this.plan.goals, goal]) });
  }

  remove(id: string) {
    this.change({ goals: this.plan.goals.filter((g) => g.id !== id) });
  }

  edit(id: string, p: Partial<Goal>) {
    this.change({ goals: this.sorted(this.plan.goals.map((g) => (g.id === id ? { ...g, ...p } : g))) });
  }

  move(i: number, step: number) {
    const goals = [...this.plan.goals];
    const [g] = goals.splice(i, 1);
    goals.splice(i + step, 0, g);
    this.change({ goals: this.sorted(goals) });
  }

  /** Vrai si l'objectif peut changer de place sans contredire les dates. */
  movable(i: number, step: number): boolean {
    const goals = this.plan.goals;
    const j = i + step;
    if (j < 0 || j >= goals.length) return false;
    const [first, second] = step < 0 ? [goals[j], goals[i]] : [goals[i], goals[j]];
    return first.until > second.begin;
  }
}

export const warps = new Warps();

/** « 63 % », sans jamais afficher 0 ni 100 pour un résultat incertain. */
export function chance(x: number): string {
  if (x >= 1) return "100\u00a0%";
  if (x > 0.99) return "plus de 99\u00a0%";
  if (x <= 0) return "0\u00a0%";
  if (x < 0.01) return "moins de 1\u00a0%";
  return `${Math.round(x * 100)}\u00a0%`;
}

/** Lecture simple d'une probabilité. */
export function mood(x: number): { text: string; tone: "ok" | "accent" | "danger" } {
  if (x >= 0.9) return { text: "Presque sûr", tone: "ok" };
  if (x >= 0.65) return { text: "Bien parti", tone: "ok" };
  if (x >= 0.35) return { text: "Incertain", tone: "accent" };
  return { text: "Peu probable", tone: "danger" };
}
