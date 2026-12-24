// Ce que chaque personnage à obtenir changerait en fin de jeu, selon la simulation.

import { api, type Gain } from "./api";
import { modeNames, percent, simulation, type Mode } from "./simulation.svelte";
import { app } from "./store.svelte";

export interface Candidate { character: number; cone: number | null }
export const keyOf = (c: Candidate) => `${c.character}/${c.cone ?? ""}`;

/** Gains d'un candidat, par mode ; un mode absent n'a pas encore été calculé. */
export type Gains = Partial<Record<Mode, Gain | null>>;

class GainStore {
  all = $state.raw<Record<string, Gains>>({});
  error = $state("");
  private stamp = "";
  private turn = 0;

  /** Calcule ce qui manque, un mode à la fois pour afficher au fur et à mesure. */
  async need(candidates: Candidate[]) {
    const acc = app.account?.id;
    if (!acc || !candidates.length) return;
    const stamp = `${acc}/${app.revision}`;
    if (stamp !== this.stamp) {
      this.stamp = stamp;
      this.all = {};
      this.turn++;
    }
    const turn = this.turn;
    this.error = "";
    try {
      if (!simulation.now) await simulation.load();
      for (const mode of (simulation.now?.modes ?? []).map((m) => m.mode)) {
        const list = candidates.filter((c) => this.all[keyOf(c)]?.[mode] === undefined);
        if (!list.length) continue;
        const found = new Map((await api.combatGains(acc, mode, list)).map((g) => [keyOf(g), g]));
        if (turn !== this.turn) return;
        const next = { ...this.all };
        for (const c of list) next[keyOf(c)] = { ...next[keyOf(c)], [mode]: found.get(keyOf(c)) ?? null };
        this.all = next;
      }
    } catch (e) {
      if (turn === this.turn) this.error = e instanceof Error ? e.message : String(e);
    }
  }

  of(c: Candidate): Gains {
    return this.all[keyOf(c)] ?? {};
  }
}

export const gains = new GainStore();

const values = (g: Gains) => Object.values(g).filter((x): x is Gain => !!x);

/** Vrai si tous les modes en cours sont calculés. */
export const complete = (g: Gains) => (simulation.now?.modes ?? []).every((m) => g[m.mode] !== undefined) && Object.keys(g).length > 0;
export const simulated = (g: Gains) => values(g).length > 0;

/** Note d'ensemble : un combat jouable de plus vaut un mode terminé deux fois plus vite, et plus. */
export function score(g: Gains): number {
  const v = values(g);
  return v.length ? v.reduce((n, x) => n + Math.min(1, x.opened) + x.gain, 0) / v.length : 0;
}

/** `short` : pour les colonnes étroites du classement. */
export function gainText(g: Gain, short = false): string {
  if (g.opened && short) return `+${g.opened} combat${g.opened > 1 ? "s" : ""}`;
  if (g.opened) return `${g.opened} combat${g.opened > 1 ? "s" : ""} jouable${g.opened > 1 ? "s" : ""} en plus`;
  if (g.gain >= 0.02 && short) return `−${percent(g.gain)}`;
  if (g.gain >= 0.02) return `${percent(g.gain)} plus rapide`;
  return short ? "–" : "aucun changement";
}

export function worth(s: number): { text: string; tone: "ok" | "accent" | "" } {
  if (s >= 0.3) return { text: "Très utile pour toi", tone: "ok" };
  if (s >= 0.1) return { text: "Utile pour toi", tone: "accent" };
  if (s >= 0.02) return { text: "Petit plus", tone: "" };
  return { text: "Rien de plus en fin de jeu", tone: "" };
}

export const modeName = (m: string) => modeNames[m as Mode];
