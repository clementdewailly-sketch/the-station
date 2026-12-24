// Construit le paquet du suivi des vœux et des succès (src-tauri/catalogue/suivi.json).
//
// Usage : node tools/suivi/construire.mjs [sortie] [--local dossier]
//
// Sources :
// - tables du jeu (TurnBasedGameData) : objet vedette de chaque bannière, jades et
//   ordre des succès, noms des séries, titres anglais ;
// - calendrier.json, tenu à la main : dates officielles des bannières ;
// - StarRailRes : liste de ce qui est sorti. Un objet ou un succès qui n'y est pas
//   n'est gardé que s'il appartient à la version annoncée dans calendrier.json.
//
// --local : dossier contenant les tables et TextMap*.json déjà téléchargés.

import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

const FORMAT = 1;
const RAW = "https://raw.githubusercontent.com";
const JEU = `${RAW}/DimbreathBot/TurnBasedGameData/main`;
const RES = `${RAW}/Mar-7th/StarRailRes/master/index_new/fr`;

const args = process.argv.slice(2);
const iL = args.indexOf("--local");
const local = iL >= 0 ? args.splice(iL, 2)[1] : null;
const sortie = args[0] ?? "src-tauri/catalogue/suivi.json";
const exiger = (ok, quoi) => {
  if (!ok) throw new Error(quoi);
  return ok;
};

async function lire(url) {
  const f = local && path.join(local, path.basename(url));
  // Les empreintes de texte dépassent la précision des nombres : lues comme du texte.
  const json = (s) => JSON.parse(s.replace(/"Hash":\s*(\d+)/g, '"Hash":"$1"'));
  if (f && existsSync(f)) return json(readFileSync(f, "utf8"));
  for (let essai = 1; ; essai++) {
    const r = await fetch(url);
    if (r.ok) return json(await r.text());
    if (essai === 4 || r.status === 404) throw new Error(`${url} : code ${r.status}`);
    await new Promise((f) => setTimeout(f, essai * 1500));
  }
}
const table = (n) => lire(`${JEU}/ExcelOutput/${n}.json`);

const [bannieres, succes, series, avatars, avatarsLD, equipements, FR, EN, resPersos, resCones, resSucces, resInfo] = await Promise.all([
  table("GachaBasicInfo"), table("AchievementData"), table("AchievementSeries"),
  table("AvatarConfig"), table("AvatarConfigLD"), table("EquipmentConfig"),
  lire(`${JEU}/TextMap/TextMapFR.json`), lire(`${JEU}/TextMap/TextMapEN.json`),
  lire(`${RES}/characters.json`), lire(`${RES}/light_cones.json`), lire(`${RES}/achievements.json`),
  lire(`${RAW}/Mar-7th/StarRailRes/master/info.json`),
]);
const calendrier = JSON.parse(readFileSync(new URL("calendrier.json", import.meta.url), "utf8"));
const ancien = existsSync(sortie) ? JSON.parse(readFileSync(sortie, "utf8")) : null;

/** Texte du jeu avec ses valeurs, sans mise en forme ; les marques de genre sont gardées. */
function dire(h, langue, params = []) {
  return ((h && langue[h.Hash]) || "")
    .replace(/<unbreak>|<\/unbreak>/g, "")
    .replace(/#(\d+)(?:\[(\w*)\])?(%?)/g, (tout, i, _f, pct) => {
      const p = params[i - 1];
      const x = p && typeof p === "object" ? p.Value : p;
      if (x === undefined) return tout;
      const n = Number((pct ? x * 100 : x).toFixed(1));
      return (langue === FR ? String(n).replace(".", ",") : String(n)) + (pct ? (langue === FR ? " %" : "%") : "");
    })
    .replace(/<[^>]+>/g, "")
    .replace(/\\n/g, "\n")
    .trim();
}

// ---------------------------------------------------------------------------
// Bannières
// ---------------------------------------------------------------------------

const persos = new Map([...avatars, ...avatarsLD].map((a) => [a.AvatarID, a]));
const cones = new Map(equipements.map((e) => [e.EquipmentID, e]));
const sorti = (id) => String(id) in resPersos || String(id) in resCones;

const annonces = calendrier.phases.flatMap((p) => p.sauts);
const derniere = Math.max(...annonces);
/** Bannière de personnage 2xxx et bannière de cône 3xxx de même numéro : sorties ensemble. */
const annoncee = (id) => id < 4000 && id % 1000 <= derniere % 1000;

const vedettes = {};
const signatures = {};
for (const g of bannieres) {
  if (!/Up$/.test(g.GachaType)) continue;
  const item = Number(exiger(/_(\d+)\.prefab$/.exec(g.PrefabPath), `bannière ${g.GachaID} : objet vedette introuvable`)[1]);
  if (!sorti(item) && !annoncee(g.GachaID)) continue;
  vedettes[g.GachaID] = item;
}
for (const [id, item] of Object.entries(vedettes)) {
  const cone = vedettes[Number(id) + 1000];
  // La première sortie d'un personnage est accompagnée de son cône.
  if (persos.has(item) && cone && !(item in signatures) && persos.get(item).AvatarBaseType === cones.get(cone)?.AvatarBaseType) signatures[item] = cone;
}

const parNom = (liste, champ, cle) => (nom) =>
  exiger(liste.find((x) => dire(x[champ], EN) === nom), `introuvable : ${nom}`)[cle];
const perso4 = parNom(avatars, "AvatarName", "AvatarID");
const cone4 = parNom(equipements, "EquipmentName", "EquipmentID");

/** [secondes, vrai si c'est l'heure du serveur du joueur]. */
function moment(phase, cle) {
  const serveur = (phase.serveur ?? []).includes(cle);
  const t = Date.parse(serveur ? `${phase[cle]}Z` : phase[cle]);
  exiger(Number.isFinite(t) && serveur !== /[+-]\d\d:\d\d$|Z$/.test(phase[cle]), `date illisible : ${phase[cle]}`);
  return [t / 1000, serveur];
}

const vus = new Map();
for (const [id, item] of Object.entries(vedettes)) vus.set(item, [...(vus.get(item) ?? []), Number(id)]);

const banners = calendrier.phases.flatMap((p) =>
  p.sauts.flatMap((s) =>
    [[s, "character"], [s + 1000, "light_cone"]].map(([id, kind]) => {
      const item = exiger(vedettes[id], `bannière ${id} absente des tables du jeu`);
      return {
        id, kind, item,
        begin: moment(p, "debut"),
        end: moment(p, "fin"),
        rerun: vus.get(item).some((x) => x < id),
        fours: kind === "character" ? p.vedettes4.map(perso4) : calendrier.vedettes4_cones.map(cone4),
      };
    }),
  ),
);

/** Assez pour afficher un objet que le catalogue ne connaît pas encore. */
const items = [...new Set(banners.map((b) => b.item))].map((id) => {
  const a = persos.get(id);
  const e = cones.get(id);
  exiger(a || e, `objet ${id} inconnu`);
  return {
    id,
    name: exiger(dire(a?.AvatarName ?? e.EquipmentName, FR), `nom de ${id}`),
    path: (a ?? e).AvatarBaseType,
    element: a?.DamageType,
  };
});

// ---------------------------------------------------------------------------
// Succès
// ---------------------------------------------------------------------------

const JADES = { Low: 5, Mid: 10, High: 20 };
const connus = new Set(Object.keys(resSucces).map(Number));
/** Tant que la table contient une bannière non annoncée, ses nouveautés peuvent l'être aussi. */
const prochaine = bannieres.some((g) => /^(Avatar|Weapon)Up$/.test(g.GachaType) && !annoncee(g.GachaID));

const rang = new Map(series.map((s) => [s.SeriesID, s.Priority]));
const tries = succes
  .filter((a) => connus.has(a.AchievementID) || !prochaine)
  .sort((a, b) => rang.get(b.SeriesID) - rang.get(a.SeriesID) || a.SeriesID - b.SeriesID || b.Priority - a.Priority || a.AchievementID - b.AchievementID);

const deja = new Set(ancien?.achievements.map((a) => a.id) ?? []);
const depuis = new Map((ancien?.achievements ?? []).filter((a) => a.since).map((a) => [a.id, a.since]));
const achievements = tries.map((a) => {
  const id = a.AchievementID;
  // Version d'arrivée : notée à partir de la 4.8, première version suivie.
  const version = connus.has(id) ? String(resInfo.version).split(".").slice(0, 2).join(".") : calendrier.version;
  const since = depuis.get(id) ?? ((ancien ? !deja.has(id) : !connus.has(id)) ? version : undefined);
  return {
    id,
    jades: exiger(JADES[a.Rarity], `rareté ${a.Rarity}`),
    title: dire(a.AchievementTitle, EN, a.ParamList),
    desc: dire(a.AchievementDesc, EN, a.ParamList),
    since,
    // Pas encore au catalogue : le texte français est fourni ici.
    fr: connus.has(id) ? undefined : {
      series: a.SeriesID,
      title: dire(a.AchievementTitle, FR, a.ParamList),
      desc: dire(a.AchievementDesc, FR, a.ParamList),
      hide_desc: dire(a.HideAchievementDesc, FR, a.ParamList) || undefined,
      hidden: Boolean(a.ShowType),
    },
  };
});

const contenu = {
  version: calendrier.version,
  banners,
  items,
  featured: vedettes,
  signatures,
  gifts: calendrier.offerts.map((o) => ({ id: o.id, text: o.texte })),
  income: calendrier.revenus.map((r) => ({ id: r.id, name: r.nom, jades: r.jades, passes: r.sauts, until: Date.parse(r.jusque) / 1000 })),
  news: calendrier.annonces.map((a) => ({ text: a.texte, url: a.source, until: Date.parse(a.jusque) / 1000 })),
  series: series.map((s) => ({ id: s.SeriesID, name: dire(s.SeriesTitle, FR).replace(/\{([MF])#p/g, "{$1#P") , order: s.Priority })).sort((a, b) => b.order - a.order || a.id - b.id),
  achievements,
};

exiger(Object.keys(vedettes).length > 280, "trop peu de bannières");
exiger(achievements.length > 1900, "trop peu de succès");
exiger(achievements.every((a) => a.title && !/undefined|NaN/.test(a.title + a.desc)), "succès sans titre");
exiger(contenu.series.length >= 9 && contenu.series.every((s) => s.name), "séries incomplètes");
exiger(achievements.length >= (ancien?.achievements.length ?? 0) * 0.98, "des succès ont disparu");

const fingerprint = createHash("sha256").update(JSON.stringify(contenu)).digest("hex").slice(0, 16);
if (ancien?.info.fingerprint === fingerprint) {
  console.log("Suivi inchangé.");
} else {
  const info = { format: FORMAT, fingerprint, built_at: Math.floor(Date.now() / 1000) };
  writeFileSync(sortie, JSON.stringify({ info, ...contenu }));
  console.log(`${sortie} : ${banners.length} bannières datées, ${Object.keys(vedettes).length} connues, ${achievements.length} succès (${achievements.filter((a) => a.since === calendrier.version).length} de la ${calendrier.version}).`);
}
