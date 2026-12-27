// Construit ui/src/lib/art/artworks.json : les illustrations proposées pour
// chaque personnage (page personnelle, images à partager).
//
// Usage : node tools/artworks/construire.mjs            refait le fichier
//         node tools/artworks/construire.mjs --nouveau  liste les publications récentes à trier
//
// Deux sources, toutes deux officielles :
// - les publications du compte Honkai: Star Rail sur HoYoLAB, choisies à la main
//   dans choix.txt. Seule l'adresse des images est gardée, jamais les images ;
// - les illustrations des cônes de lumière du jeu, associées dans cones.json.

import { existsSync, readFileSync, writeFileSync } from "node:fs";

const API = "https://bbs-api-os.hoyolab.com/community/post/wapi/";
const COMPTE = 172534910;
const HOTE = "https://upload-os-bbs.hoyolab.com/upload/";
const ici = new URL(".", import.meta.url);
const SORTIE = new URL("../../ui/src/lib/art/artworks.json", ici);

async function demander(quoi) {
  for (let essai = 1; ; essai++) {
    try {
      const r = await fetch(API + quoi, { headers: { "x-rpc-language": "fr-fr" }, signal: AbortSignal.timeout(20_000) });
      const { retcode, message, data } = await r.json();
      if (retcode !== 0) throw new Error(`${retcode} ${message}`);
      return data;
    } catch (e) {
      if (essai === 3) throw new Error(`${quoi} : ${e.message}`);
      await new Promise((f) => setTimeout(f, essai * 1500));
    }
  }
}

/** Même adresse que dans crates/station-core/src/artwork.rs. */
const FICHIER = /^(community\/)?\d{4}\/\d\d\/\d\d\/(\d+\/)?[0-9a-z_]+\.(png|jpe?g|webp)$/i;

const lignes = readFileSync(new URL("choix.txt", ici), "utf8").split("\n").filter((l) => l && !l.startsWith("#"));
const choix = new Map(lignes.map((l) => {
  const [post, images] = l.split("|").map((x) => x.trim());
  return [post, images.split(/\s+/).map((x) => {
    const [place, qui] = x.split("=");
    return { place: Number(place), who: qui.split(",").map(Number) };
  })];
}));

if (process.argv.includes("--nouveau")) {
  const connu = Math.max(...[...choix.keys()].map(Number));
  let suite = "";
  for (let page = 0; page < 10; page++) {
    const { list, next_offset } = await demander(`userPost?size=50&uid=${COMPTE}&offset=${suite}`);
    const neufs = list.filter((p) => Number(p.post.post_id) > connu);
    for (const p of neufs) {
      if (p.image_list?.length) console.log(`${p.post.post_id} | ${p.post.subject.trim()}\n${p.image_list.map((i, n) => `   ${n} ${i.width}×${i.height} ${i.url}`).join("\n")}`);
    }
    if (neufs.length < list.length || !next_offset) break;
    suite = next_offset;
  }
  process.exit();
}

const avant = existsSync(SORTIE) ? JSON.parse(readFileSync(SORTIE, "utf8")) : { posts: [] };
const dejaLus = new Map(avant.posts.map((p) => [p.id, p]));
const posts = [];
const file = [...choix];
await Promise.all(Array.from({ length: 8 }, async () => {
  for (let x; (x = file.shift()); ) {
    const [id, images] = x;
    const ancien = dejaLus.get(id);
    const toutes = ancien && images.every((i) => ancien.images.some((a) => a.n === i.place));
    let titre = ancien?.title;
    let at = ancien?.at;
    let source = ancien?.images;
    if (!toutes) {
      const { post } = await demander(`getPostFull?post_id=${id}`);
      if (String(post.post.uid) !== String(COMPTE)) throw new Error(`${id} : pas une publication du compte officiel`);
      titre = post.post.subject.replace(/\s+/g, " ").trim();
      at = post.post.created_at;
      source = post.image_list.map((i, n) => ({ n, file: i.url.replace(HOTE, ""), w: i.width, h: i.height }));
    }
    posts.push({
      id, title: titre, at,
      images: images.map(({ place, who }) => {
        const i = source.find((a) => a.n === place);
        if (!i || !FICHIER.test(i.file)) throw new Error(`${id}, image ${place} : absente ou adresse inattendue (${i?.file})`);
        return { n: place, file: i.file, w: i.w, h: i.h, who };
      }),
    });
  }
}));
posts.sort((a, b) => b.at - a.at || Number(b.id) - Number(a.id));

const cones = JSON.parse(readFileSync(new URL("cones.json", ici), "utf8"));
const texte = `{"posts":[\n${posts.map((p) => JSON.stringify(p)).join(",\n")}\n],"cones":${JSON.stringify(cones)}}\n`;
writeFileSync(SORTIE, texte);

const connus = JSON.parse(readFileSync(new URL("../../src-tauri/catalogue/fr.json", ici), "utf8")).characters;
const vus = new Set([...posts.flatMap((p) => p.images.flatMap((i) => i.who)), ...Object.values(cones).flat()]);
const sans = connus.filter((c) => c.id < 8000 && !vus.has(c.id)).map((c) => c.name);
console.log(`${posts.reduce((n, p) => n + p.images.length, 0)} illustrations, ${Object.keys(cones).length} cônes, ${(texte.length / 1024).toFixed(0)} Ko`);
if (sans.length) console.log(`Sans autre illustration que celle du jeu : ${sans.join(", ")}`);
