// Ce qui a changé entre deux états d'un build.

import type { BuildData } from "./api";
import { catalogue } from "./store.svelte";
import { finalStat, finalStats, gendered, slotNames, statName, traceNames } from "./format";

export interface Change {
  label: string;
  from: string;
  to: string;
}

const cone = (d: BuildData) => {
  const l = d.light_cone;
  return l ? `${gendered(catalogue.lightCones.get(l.id)?.name ?? "Cône inconnu")} S${l.superimposition} Niv. ${l.level}` : "aucun";
};

function relic(r: BuildData["relics"][number] | undefined): string {
  if (!r) return "vide";
  const set = gendered(catalogue.relicSets.get(r.set_id)?.name ?? "Ensemble inconnu");
  return `${gendered(set)} +${r.level} (${statName(r.main.property)})`;
}

const subs = (r: BuildData["relics"][number]) => r.subs.map((s) => `${s.property}:${s.value.toFixed(4)}`).sort().join();

/** Changements de `before` vers `after`. Ce qui n'était pas connu avant n'est
    signalé que s'il s'agit de l'équipement. */
export function changes(before: BuildData, after: BuildData): Change[] {
  const out: Change[] = [];
  const add = (label: string, from: string, to: string) => {
    if (from !== to) out.push({ label, from, to });
  };
  add("Niveau", String(before.level), String(after.level));
  add("Eidolon", `E${before.eidolon}`, `E${after.eidolon}`);
  // Seulement si les deux états sont connus : l'apprendre n'est pas un changement.
  const flag = (label: string, a: boolean | undefined, b: boolean | undefined, yes: string, no: string) => {
    if (a !== undefined && b !== undefined) add(label, a ? yes : no, b ? yes : no);
  };
  flag("Ex-eidolon", before.ex_eidolon, after.ex_eidolon, "débloqué", "non débloqué");
  flag("Novaflare", before.novaflare, after.novaflare, "activé", "désactivé");
  add("Cône", cone(before), cone(after));

  for (const slot of Object.keys(slotNames)) {
    const a = before.relics.find((r) => r.slot === slot);
    const b = after.relics.find((r) => r.slot === slot);
    const [from, to] = [relic(a), relic(b)];
    if (from !== to) out.push({ label: slotNames[slot], from, to });
    else if (a && b && subs(a) !== subs(b)) out.push({ label: slotNames[slot], from, to: "autre pièce, sous-stats différentes" });
  }

  const traces = new Map(before.traces);
  for (const [id, level] of after.traces) {
    const name = traceNames[id % 1000];
    const old = traces.get(id);
    if (name && old !== undefined) add(name, String(old), String(level));
  }
  for (const [key, label, percent] of finalStats) {
    const [a, b] = [before.stats?.[key], after.stats?.[key]];
    if (a !== undefined && b !== undefined) add(label, finalStat(a, percent), finalStat(b, percent));
  }
  return out;
}
