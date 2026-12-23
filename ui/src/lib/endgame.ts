// Résumé des résultats de fin de jeu, mode par mode.

import type { EndgameMode, EndgameRun } from "./api";
import { endgameNames, int } from "./format";
import type { Mode } from "./simulation.svelte";

const simulated: Record<EndgameMode, Mode> = {
  memory_of_chaos: "moc",
  pure_fiction: "pf",
  apocalyptic_shadow: "as",
  anomaly_arbitration: "aa",
};

export interface ModeSummary {
  mode: EndgameMode;
  /** Le même mode dans la page de simulation. */
  simulated: Mode;
  last?: EndgameRun;
  best?: EndgameRun;
  /** Écart avec le résultat précédent, au même étage. */
  trend?: { better: boolean; text: string };
}

/** Négatif si `a` est meilleur que `b` : étage le plus haut, puis cycles ou points. */
function compare(a: EndgameRun, b: EndgameRun): number {
  return (b.stage ?? 0) - (a.stage ?? 0) || (a.cycles ?? 99) - (b.cycles ?? 99) || (b.score ?? 0) - (a.score ?? 0);
}

function trend(last: EndgameRun, before: EndgameRun): ModeSummary["trend"] {
  if (last.stage !== before.stage) return undefined;
  if (last.cycles !== null && before.cycles !== null) {
    const gain = before.cycles - last.cycles;
    if (!gain) return { better: false, text: "Autant de cycles que la fois d'avant" };
    const n = Math.abs(gain);
    return { better: gain > 0, text: `${n} cycle${n > 1 ? "s" : ""} de ${gain > 0 ? "moins" : "plus"} que la fois d'avant` };
  }
  if (last.score !== null && before.score !== null) {
    const gain = last.score - before.score;
    if (!gain) return { better: false, text: "Même score que la fois d'avant" };
    return { better: gain > 0, text: `${int(Math.abs(gain))} points de ${gain > 0 ? "plus" : "moins"} que la fois d'avant` };
  }
  return undefined;
}

/** `runs` : du plus récent au plus ancien, comme le renvoie le cœur. */
export function summary(runs: EndgameRun[]): ModeSummary[] {
  return (Object.keys(endgameNames) as EndgameMode[]).map((mode) => {
    const won = runs.filter((r) => r.mode === mode && r.success);
    const [last, before] = won;
    return { mode, simulated: simulated[mode], last, best: [...won].sort(compare)[0], trend: last && before && trend(last, before) };
  });
}
