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
  /** Part du calcul en cours déjà faite, de 0 à 1. */
  progress = $state(0);
  private stamp = "";
  private turn = 0;
  private queue = Promise.resolve();

  /** Calcule ce qui manque, un mode à la fois ; chaque résultat s'affiche dès qu'il est prêt. */
  need(candidates: Candidate[]): Promise<void> {
    const acc = app.account?.id;
    if (!acc || !candidates.length) return Promise.resolve();
    const stamp = `${acc}/${app.revision}`;
    if (stamp !== this.stamp) {
      this.stamp = stamp;
      this.all = {};
      this.turn++;
    }
    // Une demande à la fois : chacune occupe déjà tous les cœurs.
    const turn = this.turn;
    return (this.queue = this.queue.then(() => this.work(acc, turn, candidates)));
  }

  private async work(acc: string, turn: number, candidates: Candidate[]) {
    if (turn !== this.turn) return;
    this.error = "";
    try {
      if (!simulation.now) await simulation.load();
      const modes = (simulation.now?.modes ?? []).map((m) => m.mode);
      const lacks = (c: Candidate, mode: Mode) => this.all[keyOf(c)]?.[mode] === undefined;
      const total = modes.reduce((n, m) => n + candidates.filter((c) => lacks(c, m)).length, 0);
      let done = 0;
      this.progress = 0;
      for (const mode of modes) {
        const list = candidates.filter((c) => lacks(c, mode));
        if (!list.length) continue;
        await api.combatGains(acc, mode, list, (g) => {
          if (turn !== this.turn) return;
          const k = keyOf(g);
          this.all = { ...this.all, [k]: { ...this.all[k], [mode]: g.gain } };
          this.progress = ++done / total;
        });
        if (turn !== this.turn) return;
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
