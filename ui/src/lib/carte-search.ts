// Recherche dans la carte : zones, objets, ennemis, textes.

import { busiest, type CartePack, type Floor, type Label, type World, type Zone } from "./carte";
import { fold } from "./search";

export interface Hit { world: World; zone: Zone; floor: Floor; /** Nom trouvé : la zone, ou ce qui s'y trouve. */ name: string; label: Label | null; count: number }

/** Zones et objets dont le nom contient les mots cherchés. */
export function search(pack: CartePack, labels: Map<number, Label>, query: string, max = 40): Hit[] {
  const words = fold(query).split(" ").filter(Boolean);
  if (!words.length || words.join("").length < 2) return [];
  const has = (s: string) => {
    const t = fold(s);
    return words.every((w) => t.includes(w));
  };
  const wanted = new Set([...labels.values()].filter((l) => has(l.name)).map((l) => l.id));
  const zones: Hit[] = [];
  const things: Hit[] = [];
  for (const world of pack.worlds) for (const zone of world.zones) {
    if (!zone.parent && has(`${world.name} ${zone.name}`)) zones.push({ world, zone, floor: busiest(zone), name: zone.name, label: null, count: 0 });
    const here = new Map<number, Hit>();
    for (const floor of zone.floors) for (const p of floor.points) {
      if (!wanted.has(p[1])) continue;
      const h = here.get(p[1]);
      if (h) h.count++;
      else here.set(p[1], { world, zone, floor, name: labels.get(p[1])!.name, label: labels.get(p[1])!, count: 1 });
    }
    things.push(...here.values());
  }
  return [...zones, ...things].slice(0, max);
}
