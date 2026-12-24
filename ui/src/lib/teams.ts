// Remplaçants d'un membre d'équipe : même rôle, et déjà associés aux autres membres
// dans une équipe conseillée ou dans une synergie écrite pour l'app.

import { app, catalogue } from "./store.svelte";

/** Le Pionnier a deux identifiants par voie : l'impair sert de repère. */
export const sameAs = (id: number) => (id > 8000 && id % 2 === 0 ? id - 1 : id);
/** Identifiant à montrer : le Pionnier choisi dans les réglages. */
export const shownAs = (id: number) => (id > 8000 ? sameAs(id) + (app.prefs.trailblazer === "F" ? 1 : 0) : id);
/** Personnages qui n'en font qu'un dans le jeu : jamais deux dans la même équipe. */
const person = (id: number) => (id > 8000 ? 8000 : id === 1224 ? 1001 : id);

/** Personnages du compte. Qui a le Pionnier a toutes ses voies. */
export function ownedSet(ids: number[], all: number[]): Set<number> {
  const out = new Set(ids.map(sameAs));
  if (ids.some((id) => id > 8000)) for (const id of all) if (id > 8000) out.add(sameAs(id));
  return out;
}

type Links = Map<number, Map<number, number>>;

/** À quel point deux personnages vont ensemble, d'après les équipes et les synergies. */
export function links(): Links {
  const out: Links = new Map();
  const add = (a: number, b: number, n: number) => {
    const [x, y] = [sameAs(a), sameAs(b)];
    if (x === y) return;
    for (const [p, q] of [[x, y], [y, x]]) {
      const row = out.get(p) ?? new Map<number, number>();
      row.set(q, (row.get(q) ?? 0) + n);
      out.set(p, row);
    }
  };
  for (const k of catalogue.kits.values()) {
    if (sameAs(k.id) !== k.id) continue;
    for (const s of k.review?.synergies ?? []) for (const b of s.ids) add(k.id, b, 3);
    // Les équipes les plus citées ne doivent pas tout écraser : un point par paire et par page.
    const pairs = new Set<string>();
    for (const t of k.teams) for (const a of t) for (const b of t) if (a.id < b.id) pairs.add(`${a.id} ${b.id}`);
    for (const p of pairs) add(Number(p.split(" ")[0]), Number(p.split(" ")[1]), 1);
  }
  return out;
}

const family: Record<string, string> = {
  "DPS principal": "dps", "DPS secondaire": "dps", Amplificateur: "aide", Affaiblisseur: "aide", Survie: "survie",
};

/** Remplaçants possibles de `out` dans `team`, du meilleur au moins bon. */
export function replacements(all: Links, team: number[], out: number, self: number, owned: Set<number>, max = 3): number[] {
  const role = catalogue.kits.get(out)?.review?.role;
  if (!role) return [];
  const others = team.filter((id) => id !== out);
  const taken = new Set(others.map(person));
  const found: { id: number; score: number }[] = [];
  for (const k of catalogue.kits.values()) {
    const his = k.review?.role;
    if (!his || sameAs(k.id) !== k.id || k.id === sameAs(out) || taken.has(person(k.id)) || family[his] !== family[role]) continue;
    if (owned.size && !owned.has(k.id)) continue;
    const row = all.get(k.id);
    const withSelf = Math.min(6, row?.get(sameAs(self)) ?? 0);
    const rest = others.filter((id) => id !== self).reduce((s, id) => s + Math.min(4, row?.get(sameAs(id)) ?? 0), 0);
    // Un soutien peut n'aller qu'avec les autres membres, un soigneur va presque partout ;
    // un attaquant sans lien direct avec le personnage de la page ferait une autre équipe.
    if (!withSelf && role !== "Survie" && (family[role] === "dps" || rest < 3)) continue;
    found.push({ id: k.id, score: withSelf * 1.5 + rest + (his === role ? 3 : 0) + (catalogue.characters.get(k.id)?.rarity === 5 ? 0.5 : 0) });
  }
  return found.sort((a, b) => b.score - a.score || b.id - a.id).slice(0, max).map((f) => f.id);
}
