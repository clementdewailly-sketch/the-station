// Illustrations d'un personnage et réglages de sa page. Calculs purs, sans la
// liste des illustrations (gallery.ts), pour rester légers au démarrage.

/** Taille demandée à HoYoLAB : vignette pour choisir, grande pour afficher. */
export type ArtSize = "vignette" | "grande";

/**
 * D'où vient une illustration :
 * - "" : celle du jeu ;
 * - "hoyolab:<fichier>" : publiée par le compte officiel ;
 * - "cone:<numéro>" : cône de lumière ;
 * - "own" : image ajoutée par le joueur, gardée sur son appareil.
 */
export type ArtRef = "" | "own" | `hoyolab:${string}` | `cone:${number}`;

export const tabIds = ["build", "kits", "equipes", "competences", "eidolons", "traces", "materiaux", "moi"] as const;
export type CharacterTab = (typeof tabIds)[number];

/** Cadrage d'une illustration, en pour cent. */
export interface Focus {
  /** Partie de l'image à garder : 0 pour la gauche ou le haut, 100 pour la droite ou le bas. */
  x: number;
  y: number;
  zoom: number;
}
export const defaultFocus: Readonly<Focus> = { x: 50, y: 25, zoom: 100 };

/** Réglages de la page d'un personnage. */
export interface Look extends Focus {
  art: ArtRef;
  /** Illustration à droite du nom, ou sur toute la largeur. */
  banner: "side" | "full";
  tall: boolean;
  /** Couleur de la page : celle du thème (""), de l'élément, ou choisie (#rrggbb). */
  color: string;
  /** Illustration floutée derrière la page. */
  backdrop: boolean;
  motto: string;
  /** Onglet ouvert en premier, et onglets retirés. */
  first: CharacterTab;
  hidden: CharacterTab[];
  /** Auteur de l'image du joueur. */
  author: string;
}

export const defaultLook: Readonly<Look> = {
  art: "", ...defaultFocus, banner: "side", tall: false, color: "", backdrop: false, motto: "", first: "build", hidden: [], author: "",
};

const FILE = /^hoyolab:(?:\w+\/)+\w+\.(?:png|jpe?g|webp)$/i;
const isRef = (v: unknown): v is ArtRef => typeof v === "string" && (v === "" || v === "own" || FILE.test(v) || /^cone:\d{5}$/.test(v));

/** Réglages lus dans la base : ce qui est absent ou abîmé reprend sa valeur de départ. */
export function readLook(input: unknown): Look {
  const l: Look = { ...defaultLook, hidden: [] };
  if (!input || typeof input !== "object") return l;
  const o = input as Record<string, unknown>;
  const number = (v: unknown, min: number, max: number, or: number) => (typeof v === "number" && Number.isFinite(v) ? Math.max(min, Math.min(max, v)) : or);
  const isTab = (v: unknown): v is CharacterTab => (tabIds as readonly unknown[]).includes(v);
  if (isRef(o.art)) l.art = o.art;
  l.x = number(o.x, 0, 100, l.x);
  l.y = number(o.y, 0, 100, l.y);
  l.zoom = number(o.zoom, 100, 300, l.zoom);
  if (o.banner === "full") l.banner = "full";
  l.tall = o.tall === true;
  l.backdrop = o.backdrop === true;
  if (typeof o.color === "string" && (o.color === "element" || /^#[0-9a-f]{6}$/i.test(o.color))) l.color = o.color;
  if (typeof o.motto === "string") l.motto = o.motto.slice(0, 120);
  if (typeof o.author === "string") l.author = o.author.slice(0, 60);
  if (Array.isArray(o.hidden)) l.hidden = tabIds.filter((t) => (o.hidden as unknown[]).includes(t));
  if (isTab(o.first)) l.first = o.first;
  // Il reste toujours au moins un onglet, et celui qui s'ouvre en premier est visible.
  if (l.hidden.length === tabIds.length) l.hidden = [];
  if (l.hidden.includes(l.first)) l.first = tabIds.find((t) => !l.hidden.includes(t))!;
  return l;
}

/** Seulement ce qui diffère du départ : la base reste petite. */
export function slim(l: Look): Partial<Look> {
  return Object.fromEntries(Object.entries(l).filter(([k, v]) => JSON.stringify(v) !== JSON.stringify(defaultLook[k as keyof Look])));
}

/** Chemin d'une illustration, à passer à `catalogue.asset`. Vide : celle du jeu, ou image du joueur. */
export function artPath(ref: ArtRef, size: ArtSize = "grande"): string {
  if (ref.startsWith("hoyolab:")) return `artwork/${size}/${ref.slice(8)}`;
  if (ref.startsWith("cone:")) return `image/light_cone_${size === "vignette" ? "preview" : "portrait"}/${ref.slice(5)}.png`;
  return "";
}

/** Version web : adresse directe chez HoYoLAB (même règle que station-core/src/artwork.rs). */
export function artworkUrl(path: string): string {
  const [, size, file] = /^artwork\/(vignette|grande)\/(.+)$/.exec(path) ?? [];
  return file ? `https://upload-os-bbs.hoyolab.com/upload/${file}?x-oss-process=image/resize,w_${size === "vignette" ? 480 : 2048},limit_1/format,webp` : "";
}

/** Les formes d'un même personnage, qui peuvent se prêter leurs illustrations. */
const FORMS = [
  [1001, 1224, 1413], [1002, 1213, 1414], [1003, 1510], [1006, 1506], [1013, 1401], [1202, 1225], [1205, 1507], [1304, 1513], [1309, 1512],
];

/** Pionnier 8001, Pionnière 8002, quelle que soit la voie. */
export const personOf = (id: number) => (id > 8000 ? (id % 2 ? 8001 : 8002) : id);
export function otherForms(id: number): number[] {
  if (id > 8000) return [personOf(id) === 8001 ? 8002 : 8001];
  return FORMS.find((f) => f.includes(id))?.filter((x) => x !== id) ?? [];
}

/** Partie de l'image visible dans un cadre, en pixels de l'image : le même calcul à l'écran et sur l'image partagée. */
export function crop(iw: number, ih: number, w: number, h: number, f: Focus) {
  const k = Math.max(w / iw, h / ih) * (f.zoom / 100);
  const [sw, sh] = [w / k, h / k];
  return { sx: ((iw - sw) * f.x) / 100, sy: ((ih - sh) * f.y) / 100, sw, sh };
}
