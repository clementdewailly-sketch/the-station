// Liste des illustrations proposées pour chaque personnage. Le fichier est
// construit par tools/artworks/construire.mjs.

import list from "./artworks.json";
import { otherForms, personOf, type ArtRef } from "./art";

export interface Artwork {
  ref: ArtRef;
  /** Titre de la publication, ou nom du cône si vide. */
  title: string;
  /** Publication sur HoYoLAB. */
  url: string;
  at: number;
  w: number;
  h: number;
}

type Post = { id: string; title: string; at: number; images: { n: number; file: string; w: number; h: number; who: number[] }[] };
const posts = list.posts as Post[];
const cones = list.cones as Record<string, number[]>;

/** Celles où il est seul ou au premier plan d'abord, puis les plus récentes. */
function featuring(person: number): Artwork[] {
  const rank = (who: number[]) => (who.length === 1 ? 0 : who[0] === person ? 1 : 2);
  const fromPosts = posts
    .flatMap((p) => p.images.filter((i) => i.who.includes(person)).map((i) => ({ p, i })))
    .sort((a, b) => rank(a.i.who) - rank(b.i.who) || b.p.at - a.p.at)
    .map(({ p, i }): Artwork => ({ ref: `hoyolab:${i.file}`, title: p.title, url: `https://www.hoyolab.com/article/${p.id}`, at: p.at, w: i.w, h: i.h }));
  const fromCones = Object.entries(cones)
    .filter(([, who]) => who.includes(person))
    .sort((a, b) => rank(a[1]) - rank(b[1]) || Number(b[0]) - Number(a[0]))
    .map(([id]): Artwork => ({ ref: `cone:${Number(id)}`, title: "", url: "", at: 0, w: 902, h: 1260 }));
  return [...fromPosts, ...fromCones];
}

export interface Gallery {
  own: Artwork[];
  /** Autres formes du même personnage, sans répéter les images déjà proposées. */
  forms: Artwork[];
}

export function galleryOf(id: number): Gallery {
  const own = featuring(personOf(id));
  const seen = new Set(own.map((a) => a.ref));
  const forms: Artwork[] = [];
  for (const a of otherForms(id).flatMap((f) => featuring(personOf(f)))) {
    if (!seen.has(a.ref)) forms.push(a);
    seen.add(a.ref);
  }
  return { own, forms };
}
