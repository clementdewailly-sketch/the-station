// Carte d'exploration : types du paquet et calculs, sans rien d'affiché.

/** `visible`, `hidden`, `puzzle` : coffres. `collect` : objets à trouver un par un. */
export type Kind = "visible" | "hidden" | "puzzle" | "collect" | "place" | "farm" | "enemy" | "reading";

export interface Label { id: number; name: string; icon: string; kind: Kind }
/** Numéro, sorte, x, y, capture, étage où il mène, nombre, moment (1 : Aube, 2 : Éternuitée). */
export type RawPoint = [number, number, number, number, string, number, number, number];
export interface Floor { id: number; name: string; img: string; size: [number, number]; origin: [number, number]; pad: [number, number]; points: RawPoint[] }
export interface Zone { id: number; name: string; /** Zone dont cette salle dépend, ou 0. */ parent: number; /** Total de coffres d'après HoYoLAB, ou 0. */ chests: number; floors: Floor[] }
export interface World { id: number; name: string; icon: string; zones: Zone[] }
export interface CartePack {
  info: { built_at: number; fingerprint: string };
  hosts: string[];
  labels: Label[];
  worlds: World[];
}

export interface FoundEntry { id: string; mode: "map"; kind: "found"; at: number; data: { zone: number; points: number[] } }

export const kinds: readonly { id: Kind; name: string; one: string; tracked: boolean }[] = [
  { id: "visible", name: "Coffres visibles", one: "Coffre visible", tracked: true },
  { id: "hidden", name: "Coffres cachés", one: "Coffre caché", tracked: true },
  { id: "puzzle", name: "Coffres d'énigme", one: "Coffre d'énigme", tracked: true },
  { id: "collect", name: "Objets à collecter", one: "Objet à collecter", tracked: true },
  { id: "place", name: "Ancres et lieux", one: "Lieu", tracked: false },
  { id: "farm", name: "Calices, ombres et boss", one: "Lieu de farm", tracked: false },
  { id: "enemy", name: "Ennemis", one: "Ennemi", tracked: false },
  { id: "reading", name: "Textes à lire", one: "Texte à lire", tracked: true },
];
/** Ce qui compte dans la progression : les textes se cochent, sans y entrer. */
export const counted = (k: Kind) => k === "visible" || k === "hidden" || k === "puzzle" || k === "collect";
export const tracked = (k: Kind) => counted(k) || k === "reading";
export const kindOf = (k: Kind) => kinds.find((x) => x.id === k)!;

/** Chemin d'une image, pour catalogue.asset (voir station-core/src/carte.rs). */
export function imagePath(pack: CartePack, img: string, size: "icone" | "capture" | "plan"): string {
  const at = img.indexOf(":");
  if (at < 0) return "";
  return `carte/${size}/${pack.hosts[+img.slice(0, at)].slice("https://".length)}${img.slice(at + 1)}`;
}

/** La même image, demandée directement à HoYoverse (version web). */
export function imageUrl(path: string): string {
  const [, size, rest] = /^carte\/(\w+)\/(.+)$/.exec(path) ?? [];
  const resize = size === "icone" ? "resize,w_96/" : size === "capture" ? "resize,w_960/" : "";
  return `https://${rest}?x-oss-process=image/${resize}format,webp`;
}

export interface Tally { found: number; total: number }

/** Progression d'une ou de plusieurs zones. */
export function tally(zones: readonly Zone[], labels: Map<number, Label>, found: ReadonlySet<number>, kind?: Kind): Tally {
  const t = { found: 0, total: 0 };
  for (const z of zones) for (const f of z.floors) for (const p of f.points) {
    const k = labels.get(p[1])?.kind;
    if (!k || (kind ? k !== kind : !counted(k))) continue;
    t.total++;
    if (found.has(p[0])) t.found++;
  }
  return t;
}

/** Coffres ouverts d'après HoYoLAB : par zone, ouverts puis total. */
export interface ChestReads { at: number; zones: Record<string, [number, number]> }

/** Coffres ouverts dans ces zones d'après HoYoLAB. Celles jamais lues n'y entrent pas. */
export function opened(zones: readonly Zone[], reads: ChestReads | null): Tally {
  const t = { found: 0, total: 0 };
  for (const z of zones) {
    const r = reads?.zones[z.id];
    if (!r) continue;
    t.found += r[0];
    t.total += Math.max(r[0], r[1], z.chests ?? 0);
  }
  return t;
}
/** Zones finies d'après HoYoLAB, coffres ajoutés depuis compris. */
export const finished = (w: World, reads: ChestReads | null) => w.zones.filter((z) => {
  const t = opened([z], reads);
  return t.total > 0 && t.found >= t.total;
});
/** Coffres que HoYoLAB compte pour une zone : les visibles, salles comprises. Ni les énigmes ni les coffres cachés. */
export const chestPoints = (w: World, zone: number, labels: Map<number, Label>) =>
  family(w, zone).flatMap((z) => z.floors.flatMap((f) => f.points.filter((p) => labels.get(p[1])?.kind === "visible").map((p) => ({ zone: z.id, id: p[0] }))));

export interface Unfinished { world: World; zone: Zone; left: number }
/** Zones où il reste des coffres d'après HoYoLAB, des plus fournies aux presque finies. */
export function unfinished(pack: CartePack, reads: ChestReads | null): Unfinished[] {
  const all = pack.worlds.flatMap((world) => world.zones.map((zone) => {
    const t = opened([zone], reads);
    return { world, zone, left: t.total - t.found };
  }));
  return all.filter((u) => u.left > 0).sort((a, b) => b.left - a.left);
}

/** Étage d'un nom : N-1, RdC, N1, N2… Les vues sans étage gardent leur ordre. */
const level = (f: Floor) => (/^RdC$/i.test(f.name) ? 0 : Number(/^N(-?\d+)$/.exec(f.name)?.[1] ?? NaN));
/** Étages du plus bas au plus haut. */
export const byLevel = (floors: readonly Floor[]) => (floors.every((f) => !Number.isNaN(level(f))) ? [...floors].sort((a, b) => level(a) - level(b)) : floors);
/** Étage à ouvrir d'abord : celui où il y a le plus à voir. */
export const busiest = (z: Zone) => z.floors.reduce((best, f) => (f.points.length > best.points.length ? f : best));

/** Une zone et ses salles. */
export const family = (w: World, zone: number) => w.zones.filter((z) => z.id === zone || z.parent === zone);
