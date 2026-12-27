// Construit le paquet de la carte d'exploration (src-tauri/catalogue/carte.json) :
// mondes, zones, étages, et tout ce qu'on y trouve (coffres, énigmes, ancres…).
//
// Usage : node tools/carte/construire.mjs [sortie] [--tout]
//
// Source : la carte interactive officielle de HoYoLAB, publique et sans compte
// (https://act.hoyolab.com/sr/app/interactive-map/). Seules les adresses des
// images sont gardées ici : l'app les charge chez HoYoverse.
//
// Les captures d'emplacement se demandent point par point. Celles du paquet
// précédent sont reprises ; on ne redemande que les points nouveaux, déplacés ou
// sans capture, et un dixième des autres à chaque passage. --tout redemande tout.

import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";

const FORMAT = 1;
const PAGE = "https://act.hoyolab.com/sr/app/interactive-map/";
const API = "https://sg-act-public-api-static.hoyolab.com/common/srmap/sr_map/v1/map/";
const EN_MEME_TEMPS = 10;

const args = process.argv.slice(2);
const tout = args.includes("--tout");
const sortie = args.find((a) => !a.startsWith("--")) ?? "src-tauri/catalogue/carte.json";

const exiger = (x, quoi) => {
  if (!x) throw new Error(`carte : ${quoi}`);
  return x;
};
const attendre = (ms) => new Promise((f) => setTimeout(f, ms));

async function texte(url) {
  for (let essai = 1; ; essai++) {
    try {
      const r = await fetch(url, { signal: AbortSignal.timeout(30_000) });
      if (r.ok) return await r.text();
      throw new Error(`code ${r.status}`);
    } catch (e) {
      if (essai === 5) throw new Error(`${url} : ${e.message}`);
      await attendre(essai * 1500);
    }
  }
}

/** L'interface de la carte exige le numéro de sa version, inscrit dans son script. */
async function version() {
  const page = await texte(`${PAGE}index.html`);
  const script = exiger(page.match(/bundle_[0-9a-f]+\.js/)?.[0], "script de la page introuvable");
  return exiger((await texte(PAGE + script)).match(/app_version:"([0-9a-f]{32})"/)?.[1], "numéro de version introuvable");
}
const VERSION = await version();

async function demander(quoi, params = {}, langue = "fr-fr") {
  const q = new URLSearchParams({ map_id: 38, ...params, app_sn: "sr_map", lang: langue, app_version: VERSION });
  for (let essai = 1; ; essai++) {
    const r = JSON.parse(await texte(`${API}${quoi}?${q}`));
    if (r.retcode === 0) return r.data;
    if (essai === 4) throw new Error(`${quoi} ${JSON.stringify(params)} : ${r.retcode} ${r.message}`);
    await attendre(essai * 1500);
  }
}

/** Traite une liste à plusieurs, sans surcharger le serveur. */
async function chacun(liste, faire) {
  const res = Array(liste.length);
  let i = 0;
  await Promise.all(Array.from({ length: EN_MEME_TEMPS }, async () => {
    while (i < liste.length) {
      const n = i++;
      res[n] = await faire(liste[n]);
    }
  }));
  return res;
}

const propre = (s) => (s ?? "").replace(/[\u00a0\u202f\s]+/g, " ").trim();
/** Certains noms n'ont pas été traduits par HoYoLAB. */
const lisible = (s) => !!s && !/[\u3400-\u9fff\uac00-\ud7af\u3040-\u30ff]/.test(s);

// --- Adresses d'images : le début, commun à beaucoup, est écrit une seule fois. ---
/** Hébergeurs officiels des images, les mêmes que dans station-core/src/carte.rs. */
const SITES = ["act.hoyoverse.com", "act-webstatic.hoyoverse.com", "act-upload.hoyoverse.com", "webstatic.hoyoverse.com", "uploadstatic.mihoyo.com"];
const hotes = [];
const refuses = new Set();
function image(url) {
  if (!url) return "";
  const u = new URL(url);
  if (u.protocol !== "https:" || !SITES.includes(u.hostname) || !/^[\w/.-]+\.(png|jpe?g|webp|gif)$/i.test(u.pathname)) {
    refuses.add(url);
    return "";
  }
  url = u.origin + u.pathname;
  const debut = `${u.origin}/${u.pathname.split("/")[1]}/`;
  let n = hotes.indexOf(debut);
  if (n < 0) n = hotes.push(debut) - 1;
  return `${n}:${url.slice(debut.length)}`;
}

// --- Familles, dans l'ordre d'affichage ---
/** Repères à trouver un par un, comme les coffres. Numéros de HoYoLAB. */
const COLLECTIONS = new Set([306, 340, 341, 447, 673, 838, 839]);
const FAMILLES = { 656: "visible", 657: "hidden", 658: "puzzle", 16: "visible", 1: "reading", 21: "enemy", 22: "farm", 18: "farm", 394: "place", 23: "place" };

const SANS_NOM = { visible: "Coffre", hidden: "Coffre", puzzle: "Coffre", collect: "Objet", farm: "Lieu de farm", place: "Passage", enemy: "Ennemi", reading: "Élément de lecture" };

const [arbre, sortes, sortesEn] = await Promise.all([
  demander("tree"), demander("label/tree"), demander("label/tree", {}, "en-us"),
]);
const nomsEn = new Map(sortesEn.tree.flatMap((g) => g.children.map((c) => [c.id, propre(c.name)])));
const etiquettes = new Map();
for (const g of sortes.tree) {
  for (const c of g.children) {
    const famille = COLLECTIONS.has(c.id) ? "collect" : (FAMILLES[g.id] ?? "place");
    const name = [propre(c.name), nomsEn.get(c.id)].find(lisible) ?? SANS_NOM[famille];
    etiquettes.set(c.id, { id: c.id, name, icon: image(c.icon), kind: famille });
  }
}

const etages = arbre.tree.flatMap((w) => w.children.flatMap((z) => z.children));
const lus = await chacun(etages, async ({ id }) => {
  const [{ info }, { point_list }] = await Promise.all([demander("info", { map_id: id }), demander("point/list", { map_id: id })]);
  return { id, detail: JSON.parse(info.detail || "{}"), points: point_list ?? [] };
});
const parEtage = new Map(lus.map((l) => [l.id, l]));

// --- Coffres comptés par HoYoLAB, zone par zone : le total public ---
const principales = arbre.tree.flatMap((w) => w.children.filter((z) => !z.is_hide));
const coffres = new Map(await chacun(principales, async ({ id }) => [id, (await demander("info", { map_id: id })).info.map_all_treasure_count || 0]));

// --- Captures d'emplacement ---
const ancien = !tout && existsSync(sortie) ? JSON.parse(readFileSync(sortie, "utf8")) : null;
const connus = new Map();
// Un relevé dure une vingtaine de minutes : ses captures sont gardées de côté,
// pour ne pas tout redemander si la suite échoue.
const reprise = "target/carte-captures.json";
if (ancien?.info.format === FORMAT) {
  for (const p of ancien.worlds.flatMap((w) => w.zones.flatMap((z) => z.floors.flatMap((f) => f.points)))) {
    const [n, reste] = [p[4].split(":", 1)[0], p[4].slice(p[4].indexOf(":") + 1)];
    connus.set(p[0], { x: p[2], y: p[3], img: p[4] ? ancien.hosts[n] + reste : "" });
  }
}
const tour = Math.floor(Date.now() / (7 * 86_400_000)) % 10;
const arrondi = (n) => Math.round(n * 10) / 10;
const points = lus.flatMap((l) => l.points.map((p) => ({ p, etage: l.id })));
let demandes = 0;
const gardees = existsSync(reprise) && Date.now() - statSync(reprise).mtimeMs < 86_400_000 ? new Map(JSON.parse(readFileSync(reprise, "utf8"))) : new Map();
const captures = new Map(await chacun(points, async ({ p, etage }) => {
  if (gardees.get(p.id)) return [p.id, gardees.get(p.id)];
  const c = connus.get(p.id);
  if (c?.img && c.x === arrondi(p.x_pos) && c.y === arrondi(p.y_pos) && p.id % 10 !== tour) return [p.id, c.img];
  if (++demandes % 1000 === 0) console.log(`${demandes} captures demandées…`);
  // Une capture manquante n'empêche pas de publier la carte.
  const r = await demander("point/info", { map_id: etage, point_id: p.id }).catch(() => null);
  return [p.id, r ? r.info.img : (c?.img ?? "")];
}));

mkdirSync("target", { recursive: true });
writeFileSync(reprise, JSON.stringify([...captures]));

// --- Assemblage ---
const zones = new Map(arbre.tree.flatMap((w) => w.children.map((z) => [z.id, z])));
const zoneDe = new Map([...zones.values()].flatMap((z) => z.children.map((e) => [e.id, z.id])));
/** Salle dont la source ne dit pas la zone : celle d'où un point y mène. */
const accesDe = new Map();
for (const { p, etage } of points) {
  const vers = zoneDe.get(+p.related_jump_id);
  if (vers && vers !== zoneDe.get(etage) && !zones.get(zoneDe.get(etage)).is_hide) accesDe.set(vers, zoneDe.get(etage));
}
const utiles = new Set();
const worlds = arbre.tree.map((w) => {
  const salles = new Map();
  return {
    id: w.id,
    name: propre(w.name),
    icon: image(w.icon),
    zones: w.children.map((z) => {
      const parent = !z.is_hide ? 0 : zones.has(+z.related_id) ? +z.related_id : (accesDe.get(z.id) ?? 0);
      const nom = propre(z.name).replace("_", " : ");
      let name = nom;
      // Les salles n'ont pas de nom propre : elles sont numérotées par zone.
      if (z.is_hide && (!nom || nom === "Salle spéciale")) {
        salles.set(parent, (salles.get(parent) ?? 0) + 1);
        // À Amphoreus, une même salle change selon le moment.
        const moment = w.id === 329 ? { 1: " (Aube)", 2: " (Éternuitée)" }[z.map_group_type] ?? "" : "";
        name = `Salle ${salles.get(parent)}${moment}`;
      }
      const floors = z.children.map((e, i) => {
        const { detail, points } = parEtage.get(e.id);
        const url = detail.slices?.[0]?.[0]?.url;
        exiger(url && detail.slices.length === 1 && detail.slices[0].length === 1, `image en plusieurs morceaux, étage ${e.id}`);
        const nomEtage = propre(e.name);
        return {
          id: e.id,
          name: z.children.length === 1 ? "" : !nomEtage || nomEtage === propre(z.name) ? `Vue ${i + 1}` : nomEtage,
          img: exiger(image(url), `image de l'étage ${e.id} : ${url}`),
          size: detail.total_size,
          origin: detail.origin,
          pad: detail.padding,
          points: points.filter((p) => p.display_state === 1).map((p) => {
            utiles.add(exiger(etiquettes.has(p.label_id) && p.label_id, `sorte inconnue : ${p.label_id}`));
            const vers = +p.related_jump_id || 0;
            return [p.id, p.label_id, arrondi(p.x_pos), arrondi(p.y_pos), image(captures.get(p.id)), zoneDe.has(vers) ? vers : 0, p.point_num, p.day_night_status];
          }),
        };
      });
      return { id: z.id, name: exiger(name, `zone ${z.id} sans nom`), parent, chests: coffres.get(z.id) ?? 0, floors };
    }),
  };
});

const contenu = { hosts: hotes, labels: [...etiquettes.values()].filter((e) => utiles.has(e.id)), worlds };
const total = points.length;
exiger(total > 5000 && worlds.length >= 9, `relevé incomplet (${total} points)`);
const comptees = principales.filter((z) => coffres.get(z.id)).length;
exiger(comptees > principales.length / 2, `coffres comptés dans ${comptees} zones seulement`);
const avecCapture = worlds.flatMap((w) => w.zones.flatMap((z) => z.floors.flatMap((f) => f.points))).filter((p) => p[4]).length;
exiger(avecCapture > total * 0.7, `trop peu de captures (${avecCapture} sur ${total})`);

// Le numéro de version en fait partie : l'app s'en sert pour lire les coffres du joueur.
const fingerprint = createHash("sha256").update(VERSION + JSON.stringify(contenu)).digest("hex").slice(0, 16);
if (ancien?.info.fingerprint === fingerprint) {
  console.log("Carte inchangée.");
} else {
  const info = { format: FORMAT, source: "HoYoLAB", revision: VERSION, built_at: Math.floor(Date.now() / 1000), fingerprint };
  writeFileSync(sortie, JSON.stringify({ info, ...contenu }));
}
console.log(`${worlds.length} mondes, ${zones.size} zones et salles, ${etages.length} étages, ${total} points, ${avecCapture} captures (${demandes} demandées), coffres comptés dans ${comptees} zones.`);
if (refuses.size) console.log(`${refuses.size} images écartées (autre site ou autre format) : ${[...refuses].slice(0, 5).join(" ")}`);
