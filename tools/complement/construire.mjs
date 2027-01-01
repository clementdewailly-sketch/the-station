// Construit le complément du catalogue (src-tauri/catalogue/complement.json).
//
// Usage : node tools/complement/construire.mjs [sortie]
//         node tools/complement/construire.mjs --verifier 1512,1513
//
// Le catalogue et les fiches viennent de StarRailRes, qui met parfois plusieurs
// jours à suivre une nouvelle version du jeu. En attendant, ce script prépare
// les personnages, cônes, reliques et succès sortis mais encore absents, à
// partir de TurnBasedGameData, dans la forme exacte du catalogue de l'app.
// Dès que StarRailRes les connaît, ils disparaissent d'eux-mêmes du complément.
//
// « --verifier » reconstruit des personnages déjà connus et montre les écarts
// avec StarRailRes : à lancer après toute modification du script.

import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";

const FORMAT = 1;
const RAW = "https://raw.githubusercontent.com";
const JEU = "DimbreathBot/TurnBasedGameData";
const RES = "Mar-7th/StarRailRes";
const FRIBBELS = "fribbels/hsr-optimizer";
const ENKA = "https://enka.network/ui/hsr/";

const args = process.argv.slice(2);
const iV = args.indexOf("--verifier");
const verifier = iV >= 0 ? args.splice(iV, 2)[1].split(",").map(Number) : null;
const sortie = args[0] ?? "src-tauri/catalogue/complement.json";

// ---------------------------------------------------------------------------
// Lecture des sources
// ---------------------------------------------------------------------------

async function lire(url) {
  for (let essai = 1; ; essai++) {
    const r = await fetch(url).catch((e) => ({ ok: false, status: e.message }));
    if (r.ok) return r.text();
    if (essai === 4 || r.status === 404) throw new Error(`${url} : code ${r.status}`);
    await new Promise((f) => setTimeout(f, essai * 1500));
  }
}
/** Les empreintes de texte dépassent la précision des nombres de JavaScript : on les garde en texte. */
const duJeu = async (f, dossier = "ExcelOutput") =>
  JSON.parse((await lire(`${RAW}/${JEU}/main/${dossier}/${f}.json`)).replace(/("Hash"\s*:\s*)(-?\d+)/g, '$1"$2"'));
/** Le contenu tout récent est rangé dans des fichiers « LD » à part. */
const lesDeux = async (f) => [...Object.values(await duJeu(f)), ...Object.values(await duJeu(`${f}LD`).catch(() => ({})))];
const res = async (f) => JSON.parse(await lire(`${RAW}/${RES}/master/index_new/fr/${f}.json`));

// ---------------------------------------------------------------------------
// Textes
// ---------------------------------------------------------------------------

const M64 = (1n << 64n) - 1n;
const [P1, P2, P3, P4, P5] = [
  0x9e3779b185ebca87n, 0xc2b2ae3d27d4eb4fn, 0x165667b19e3779f9n, 0x85ebca77c2b2ae63n, 0x27d4eb2f165667c5n,
];
const tourne = (x, r) => ((x << r) | (x >> (64n - r))) & M64;
const melange = (acc, x) => (tourne((acc + x * P2) & M64, 31n) * P1) & M64;

/** XXH64 (graine 0) : le jeu range ses textes sous l'empreinte de leur clé. */
function xxh64(cle) {
  const o = new TextEncoder().encode(cle);
  const v = new DataView(o.buffer);
  let i = 0;
  let h;
  if (o.length >= 32) {
    const a = [(P1 + P2) & M64, P2, 0n, (M64 + 1n - P1) & M64];
    for (; i + 32 <= o.length; i += 32) for (let k = 0; k < 4; k++) a[k] = melange(a[k], v.getBigUint64(i + 8 * k, true));
    h = (tourne(a[0], 1n) + tourne(a[1], 7n) + tourne(a[2], 12n) + tourne(a[3], 18n)) & M64;
    for (const x of a) h = ((h ^ melange(0n, x)) * P1 + P4) & M64;
  } else h = P5;
  h = (h + BigInt(o.length)) & M64;
  for (; i + 8 <= o.length; i += 8) h = (tourne(h ^ melange(0n, v.getBigUint64(i, true)), 27n) * P1 + P4) & M64;
  if (i + 4 <= o.length) {
    h = (tourne(h ^ ((BigInt(v.getUint32(i, true)) * P1) & M64), 23n) * P2 + P3) & M64;
    i += 4;
  }
  for (; i < o.length; i++) h = (tourne(h ^ ((BigInt(o[i]) * P5) & M64), 11n) * P1) & M64;
  h = ((h ^ (h >> 33n)) * P2) & M64;
  h = ((h ^ (h >> 29n)) * P3) & M64;
  return h ^ (h >> 32n);
}

let textes = {};
/** Texte d'une référence du jeu : empreinte toute faite, ou clé à passer par XXH64. */
function texte(ref) {
  if (!ref) return "";
  const h = typeof ref === "string" ? xxh64(ref).toString() : ref.Hash;
  return textes[h] ?? "";
}
/** Mêmes règles que `clean` dans crates/station-core/src/sheets.rs, et espaces ordinaires comme StarRailRes. */
const net = (t) => t.replace(/<\/?[a-zA-Z][^>]*>/g, "").replace(/\{series_ref[^}]*\}/g, "").replace(/\\n/g, "\n").replace(/\u00a0/g, " ").trim();

/** Les nombres du jeu sont en simple précision : 0.026999999 vaut 0.027. */
const nombre = (x) => Number((x ?? 0).toPrecision(6));
const valeur = (x) => nombre(typeof x === "object" ? x?.Value : x);

/** Remplit les repères « #1[i]% » d'un texte : 0,2 s'écrit « 20 % ». */
const remplir = (t, vals) =>
  t.replace(/#(\d+)(?:\[([im]|f\d)\])?(%?)/g, (_, n, f = "i", pct) => {
    const v = (vals[n - 1] ?? 0) * (pct ? 100 : 1);
    return (f[0] !== "f" ? String(Math.round(v)) : v.toFixed(Number(f[1]))) + pct;
  });

// ---------------------------------------------------------------------------
// Conversion vers la forme du catalogue
// ---------------------------------------------------------------------------

const EMPLACEMENTS = { HEAD: ["head", 0], HAND: ["hands", 1], BODY: ["body", 2], FOOT: ["feet", 3], NECK: ["sphere", 0], OBJECT: ["rope", 1] };
const RARETES = { Normal: 1, NotNormal: 2, Rare: 3, VeryRare: 4, SuperRare: 5 };
const chiffre = (s) => Number(/\d+$/.exec(s)[0]);
/** Types de compétences : ceux du jeu, sauf les mnémesprits que StarRailRes distingue. */
const type = (s) => (s.AttackType === "Servant" ? "MemospriteSkill" : (s.AttackType ?? "Talent"));

const couts = (l) => (l ?? []).map((m) => [m.ItemID, m.ItemNum]);
/** Retire les champs vides, comme le fait le paquet. */
const compact = (o) =>
  Object.fromEntries(Object.entries(o).filter(([, v]) => v !== "" && v !== undefined && !(Array.isArray(v) && !v.length)));

function promotions(lignes, champs) {
  return lignes
    .sort((a, b) => (a.Promotion ?? 0) - (b.Promotion ?? 0))
    .map((p) =>
      compact({
        ...Object.fromEntries(
          Object.entries(champs).map(([k, [base, pas]]) => [k, [valeur(p[base]), valeur(p[pas])]]),
        ),
        cost: couts(p.PromotionCostList),
      }),
    );
}

/** Nom court d'une image de compétence, à la façon de StarRailRes. */
function imageCompetence(chemin, id, images) {
  const f = /([^/]+)\.png$/.exec(chemin ?? "")?.[1];
  if (!f) return "";
  // Bonus de stat : l'icône est commune à tous les personnages.
  if (chemin.includes("/UI/")) return `icon/property/${f}.png`;
  // « SkillIcon_1501_Normal02 » → « 1501_basic_atk2 ».
  const [, suffixe, rang] = /^(.*?)(\d*)$/.exec(f.replace(/^SkillIcon_\d+_?/, "").toLowerCase());
  const court = { normal: "basic_atk", bp: "skill", ultra: "ultimate", passive: "talent", maze: "technique", servant: "memosprite_skill", servantpassive: "memosprite_talent" };
  const nom = `icon/skill/${id}_${court[suffixe] ? court[suffixe] + rang.replace(/^0/, "") : suffixe + rang}.png`;
  images[nom] ??= [ENKA + chemin];
  return nom;
}

/** Tables du jeu rangées par identifiant. */
const grouper = (l, cle) => {
  const m = new Map();
  for (const x of l) m.set(x[cle], [...(m.get(x[cle]) ?? []), x]);
  return m;
};

async function charger() {
  const [avatars, rangs, comps, arbres, promos, servants, compsServants, cones, promosCones, effetsCones, ensembles, effetsEns, reliques, objetsR, objets, succes] =
    await Promise.all([
      lesDeux("AvatarConfig"), lesDeux("AvatarRankConfig"), lesDeux("AvatarSkillConfig"), lesDeux("AvatarSkillTreeConfig"),
      lesDeux("AvatarPromotionConfig"), lesDeux("AvatarServantConfig"), lesDeux("AvatarServantSkillConfig"),
      lesDeux("EquipmentConfig"), lesDeux("EquipmentPromotionConfig"), lesDeux("EquipmentSkillConfig"),
      lesDeux("RelicSetConfig"), lesDeux("RelicSetSkillConfig"), lesDeux("RelicConfig"), lesDeux("ItemConfigRelic"),
      lesDeux("ItemConfig"), lesDeux("AchievementData"),
    ]);
  textes = await duJeu("TextMapFR", "TextMap");
  return {
    avatars, cones, ensembles, reliques, succes,
    rangs: grouper(rangs, "RankID"),
    comps: grouper([...comps, ...compsServants], "SkillID"),
    arbres: grouper(arbres, "AvatarID"),
    promos: grouper(promos, "AvatarID"),
    servants: new Map(servants.map((s) => [s.ServantID, s])),
    promosCones: grouper(promosCones, "EquipmentID"),
    effetsCones: grouper(effetsCones, "SkillID"),
    effetsEns: grouper(effetsEns, "SetID"),
    objetsR: new Map(objetsR.map((o) => [o.ID, o])),
    objets: new Map(objets.map((o) => [o.ID, o])),
  };
}

function fiche(a, jeu, images) {
  const id = a.AvatarID;
  const servant = jeu.servants.get(10000 + id);
  const points = [...grouper(jeu.arbres.get(id) ?? [], "PointID")].map(([pid, l]) => {
    l.sort((x, y) => x.Level - y.Level);
    const p = l[0];
    return {
      point: compact({
        id: pid,
        name: net(texte(p.PointName)),
        desc: net(texte(p.PointDesc)),
        params: p.ParamList.map(valeur),
        icon: imageCompetence(p.IconPath, id, images),
        max_level: p.MaxLevel,
        after: p.PrePoint,
        levels: l.map((n) =>
          compact({
            promotion: n.AvatarPromotionLimit ?? 0,
            level: n.AvatarLevelLimit ?? 0,
            stats: n.StatusAddList.map((s) => [s.PropertyType, valeur(s.Value)]),
            cost: couts(n.MaterialList),
          }),
        ),
      }),
      comps: p.LevelUpSkillID ?? [],
    };
  });
  points.sort((x, y) => x.point.id - y.point.id);
  for (const { point } of points) point.name ??= "";
  const pointDe = new Map(points.flatMap(({ point, comps }) => comps.map((c) => [c, point.id])));

  const skills = [];
  for (const sid of [...a.SkillList, ...(servant?.SkillIDList ?? [])]) {
    const niveaux = (jeu.comps.get(sid) ?? []).sort((x, y) => x.Level - y.Level);
    const s = niveaux[0];
    const desc = s && net(texte(s.SkillDesc));
    if (!desc || type(s) === "MazeNormal") continue;
    const kind = servant?.SkillIDList.includes(sid) && !s.AttackType ? "MemospriteTalent" : type(s);
    skills.push(
      compact({
        id: sid,
        name: net(texte(s.SkillName)),
        kind,
        kind_text: net(texte(s.SkillTypeDesc)),
        effect: net(texte(s.SkillTag)),
        element: s.StanceDamageType,
        max_level: s.MaxLevel,
        desc,
        params: niveaux.map((n) => n.ParamList.map(valeur)),
        icon: imageCompetence(s.SkillIcon, id, images),
        point: pointDe.get(sid) ?? 0,
      }),
    );
  }

  const eidolons = a.RankIDList.map((r) => jeu.rangs.get(r)[0]).map((r) =>
    compact({
      rank: r.Rank,
      name: net(texte(r.Name)),
      desc: remplir(net(texte(r.Desc)), r.Param.map(valeur)),
      icon: imageCompetence(r.IconPath, id, images),
      boosts: Object.entries(r.SkillAddLevelList).map(([s, n]) => [Number(s), n]),
    }),
  );
  const lignes = jeu.promos.get(id).sort((x, y) => (x.Promotion ?? 0) - (y.Promotion ?? 0));
  const p = lignes[0];
  return compact({
    id,
    energy: valeur(a.SPNeed) || undefined,
    preview: `image/character_preview/${id}.png`,
    speed: valeur(p.SpeedBase),
    crit_rate: valeur(p.CriticalChance),
    crit_dmg: valeur(p.CriticalDamage),
    taunt: valeur(p.BaseAggro),
    promotions: promotions(lignes, { hp: ["HPBase", "HPAdd"], atk: ["AttackBase", "AttackAdd"], def: ["DefenceBase", "DefenceAdd"] }),
    base: { skills, eidolons, points: points.map((x) => x.point) },
  });
}

function ficheCone(c, jeu) {
  const effets = jeu.effetsCones.get(c.SkillID).sort((x, y) => x.Level - y.Level);
  return {
    id: c.EquipmentID,
    promotions: promotions(jeu.promosCones.get(c.EquipmentID), {
      hp: ["BaseHP", "BaseHPAdd"], atk: ["BaseAttack", "BaseAttackAdd"], def: ["BaseDefence", "BaseDefenceAdd"],
    }),
    skill: net(texte(effets[0].SkillName)),
    desc: net(texte(effets[0].SkillDesc)),
    params: effets.map((e) => e.ParamList.map(valeur)),
    stats: effets.map((e) => e.AbilityProperty.map((s) => [s.PropertyType, valeur(s.Value)])),
  };
}

function piece(r, jeu, images) {
  const [slot, n] = EMPLACEMENTS[r.Type];
  const o = jeu.objetsR.get(r.ID);
  const icon = `icon/relic/${r.SetID}_${n}.png`;
  if (o?.ItemIconPath) images[icon] ??= [ENKA + o.ItemIconPath];
  return {
    id: r.ID, set_id: r.SetID, name: net(texte(o?.ItemName)), rarity: chiffre(r.Rarity), slot,
    max_level: r.MaxLevel, main_group: r.MainAffixGroup, sub_group: r.SubAffixGroup, icon,
  };
}

// ---------------------------------------------------------------------------
// Contrôle du script sur des personnages déjà connus
// ---------------------------------------------------------------------------

function ecarts(a, b, chemin, out) {
  if (typeof a === "object" && typeof b === "object" && a && b) {
    for (const k of new Set([...Object.keys(a), ...Object.keys(b)])) ecarts(a[k], b[k], `${chemin}.${k}`, out);
  } else if (typeof a === "number" && typeof b === "number" ? Math.abs(a - b) > 1e-4 * Math.max(1, Math.abs(b)) : a !== b) {
    out.push(`${chemin} : ${JSON.stringify(a)?.slice(0, 110)} au lieu de ${JSON.stringify(b)?.slice(0, 110)}`);
  }
}

function controler(jeu, ids) {
  const lireLocal = (f) => JSON.parse(readFileSync(new URL(`../../src-tauri/catalogue/${f}.json`, import.meta.url)));
  const [cat, fiches] = [lireLocal("fr"), lireLocal("fiches")];
  const out = [];
  // L'ordre des compétences améliorées par un eidolon n'a pas de sens.
  const ranger = (f) => (f.base.eidolons.forEach((e) => e.boosts?.sort((a, b) => a[0] - b[0])), f);
  const parId = (l) => new Map(l.map((x) => [x.id, x]));
  const [parF, parC] = [parId(fiches.characters), parId(fiches.cones)];
  for (const id of ids) ecarts(ranger(fiche(jeu.avatars.find((a) => a.AvatarID === id), jeu, {})), ranger(parF.get(id)), String(id), out);
  for (const c of jeu.cones) if (parC.has(c.EquipmentID)) ecarts(ficheCone(c, jeu), parC.get(c.EquipmentID), `cône ${c.EquipmentID}`, out);
  const [parS, parR, parA] = [parId(cat.relic_sets), parId(cat.relics), parId(cat.achievements)];
  for (const s of jeu.ensembles) if (parS.has(s.SetID)) ecarts(ensemble(s, jeu, {}), parS.get(s.SetID), `ensemble ${s.SetID}`, out);
  for (const r of jeu.reliques) if (parR.has(r.ID)) ecarts(piece(r, jeu, {}), parR.get(r.ID), `relique ${r.ID}`, out);
  for (const a of jeu.succes) if (parA.has(a.AchievementID)) ecarts(leSucces(a), parA.get(a.AchievementID), `succès ${a.AchievementID}`, out);
  console.log(out.length ? `${out.length} écarts avec StarRailRes :\n- ${out.slice(0, 200).join("\n- ")}` : "Aucun écart avec StarRailRes.");
}

function ensemble(s, jeu, images) {
  const icon = `icon/relic/${s.SetID}.png`;
  images[icon] ??= [ENKA + s.SetIconPath];
  return {
    id: s.SetID,
    name: net(texte(s.SetName)),
    desc: jeu.effetsEns.get(s.SetID).sort((a, b) => a.RequireNum - b.RequireNum)
      .map((e) => remplir(net(texte(e.SkillDesc)), e.AbilityParamList.map(valeur))),
    icon,
    planar: s.SetID >= 300,
  };
}

function leSucces(a) {
  // Les pourcentages des succès sont écrits tantôt 0,64, tantôt 64.
  const lu = (ref) => remplir(net(texte(ref)), a.ParamList.map((v) => (v.Value > 1 && /%/.test(texte(ref)) ? v.Value / 100 : v.Value)));
  // Le texte complet tient sur deux lignes : l'accroche, puis ce qu'il fallait faire.
  const complet = lu(a.AchievementDesc);
  const accroche = lu(a.HideAchievementDesc);
  const suite = /\n([^]*)$/.exec(complet)?.[1];
  return compact({
    id: a.AchievementID,
    series: a.SeriesID,
    title: lu(a.AchievementTitle),
    desc: accroche || complet,
    hide_desc: accroche ? suite : "",
    hidden: a.ShowType === "ShowAfterFinish",
  });
}

// ---------------------------------------------------------------------------
// Images : Fribbels les reprend souvent dès la sortie, Enka pour le reste
// ---------------------------------------------------------------------------

const TEXTURES = `${RAW}/umaichanuwu/StarRailTextures/main/assets/asbres/spriteoutput`;
/** Ennemis récents que la source des textures n'a pas encore : images du wiki Fandom, tant qu'elles manquent. */
async function imagesEnnemis(images) {
  const wiki = JSON.parse(readFileSync(new URL("./images-ennemis.json", import.meta.url), "utf8"));
  const absente = async (u) => (await fetch(u, { method: "HEAD" }).catch(() => null))?.status === 404;
  await Promise.all(Object.entries(wiki).map(async ([icone, adresse]) => {
    if (await absente(`${TEXTURES}/monsterroundicon/${icone}.png`)) images[`monster/icon/${icone}.png`] = [`${adresse}/revision/latest/scale-to-width-down/160`];
    if (await absente(`${TEXTURES}/monsterfigure/${icone}.png`)) images[`monster/figure/${icone}.png`] = [`${adresse}/revision/latest/scale-to-width-down/640`];
  }));
  // StarRailRes n'a pas l'emblème de cette Voie, qu'aucun personnage ne suit.
  images["icon/path/Propagation.png"] = ["https://static.wikia.nocookie.net/houkai-star-rail/images/a/a0/Path_Propagation.png/revision/latest/scale-to-width-down/128"];
  // Deux versions de la Lance de glace, une seule image ronde.
  images["monster/icon/Monster_1002012.png"] = [`${TEXTURES}/monsterroundicon/Monster_1002011.png`];
}

/** Garde les adresses qui répondent. Un hébergeur injoignable d'ici n'est pas écarté : l'app essaiera. */
async function verifierImages(images) {
  const injoignables = new Set();
  await Promise.all(
    Object.entries(images).map(async ([nom, adresses]) => {
      const bonnes = [];
      for (const u of adresses) {
        const r = await fetch(u, { method: "HEAD" }).catch(() => null);
        if (!r || r.status === 403 || r.status >= 500) injoignables.add(new URL(u).host);
        if (!r || r.ok || r.status === 403 || r.status >= 500) bonnes.push(u);
      }
      if (bonnes.length) images[nom] = bonnes;
      else delete images[nom];
    }),
  );
  if (injoignables.size) console.log(`Images non vérifiées, hébergeur injoignable d'ici : ${[...injoignables].join(", ")}`);
}

/** Ex-eidolons (« Eidolons d'affinité »), par personnage. Le nom des champs de
 * cette table change à chaque version du jeu : on les reconnaît à leur contenu. */
function exEidolons(table, jeu, images) {
  const out = {};
  for (const l of table) {
    const v = Object.values(l);
    const rang = v.map((x) => /^AvatarExRankDesc_(\d+)(\d\d)$/.exec(x)).find(Boolean);
    const valeurs = v.find((x) => Array.isArray(x) && x.length && x.every((y) => typeof y?.Value === "number"));
    const image = v.find((x) => /SkillIcons\/.*ExRank/.test(x));
    if (!rang || !valeurs) throw new Error("Ex-eidolons : le format de la table a changé");
    const id = Number(rang[1]);
    // Un seul par personnage à ce jour : un second demanderait un autre format.
    if (out[id]) throw new Error(`Ex-eidolons : ${id} en a plusieurs`);
    if (!jeu.avatars.some((a) => a.AvatarID === id && a.Release)) continue;
    const icon = `icon/skill/${id}_ex1.png`;
    images[icon] = [ENKA + image];
    const params = valeurs.map(valeur);
    out[id] = {
      name: net(texte(`AvatarExRankName_${rang[1]}${rang[2]}`)),
      desc: remplir(net(texte(`AvatarExRankDesc_${rang[1]}${rang[2]}`)), params),
      icon,
      params,
    };
  }
  return out;
}

async function main() {
  const jeu = await charger();
  if (verifier) return controler(jeu, verifier);

  const [persosRes, conesRes, setsRes, reliquesRes, succesRes, objetsRes] = await Promise.all(
    ["characters", "light_cones", "relic_sets", "relics", "achievements", "items"].map(res),
  );
  const images = {};
  const fribbels = (chemin) => `${RAW}/${FRIBBELS}/main/public/assets/${chemin.replace(/\.png$/, ".webp")}`;
  const image = (chemin, source) => {
    images[chemin] = [fribbels(chemin), ...(source ? [ENKA + source] : [])];
    return chemin;
  };

  // Un personnage sans prix d'ascension ni eidolons n'est pas encore jouable.
  const nouveaux = jeu.avatars.filter(
    (a) => a.Release && !persosRes[a.AvatarID] && a.AvatarID < 9000 && jeu.promos.get(a.AvatarID)?.length === 7 && a.RankIDList.length === 6,
  );
  const characters = nouveaux.map((a) => ({
    id: a.AvatarID,
    name: net(texte(a.AvatarName)),
    rarity: chiffre(a.Rarity),
    path: a.AvatarBaseType,
    element: a.DamageType,
    icon: image(`icon/character/${a.AvatarID}.png`, a.AvatarSideIconPath),
    portrait: image(`image/character_portrait/${a.AvatarID}.png`, a.AvatarCutinFrontImgPath),
  }));
  // Fribbels range les portraits ronds sous un autre nom.
  for (const c of characters) images[c.icon][0] = fribbels(`icon/avatar/${c.id}.png`);
  const fiches = nouveaux.map((a) => ({ ...fiche(a, jeu, images), source: JEU }));
  for (const f of fiches) image(f.preview);

  const nouveauxCones = jeu.cones.filter((c) => c.Release && !conesRes[c.EquipmentID] && jeu.effetsCones.get(c.SkillID)?.length === 5);
  const light_cones = nouveauxCones.map((c) => ({
    id: c.EquipmentID,
    name: net(texte(c.EquipmentName)),
    rarity: chiffre(c.Rarity),
    path: c.AvatarBaseType,
    icon: image(`icon/light_cone/${c.EquipmentID}.png`, c.ThumbnailPath),
  }));
  // Un ensemble annoncé avant l'heure n'a pas encore le texte de ses effets : il attendra.
  const aVenir = [];
  const relic_sets = jeu.ensembles.filter((s) => {
    if (!s.Release || setsRes[s.SetID]) return false;
    const complet = jeu.effetsEns.get(s.SetID)?.every((e) => texte(e.SkillDesc));
    if (!complet) aVenir.push(`${s.SetID} (${net(texte(s.SetName))})`);
    return complet;
  }).map((s) => ensemble(s, jeu, images));
  const relics = jeu.reliques
    .filter((r) => !reliquesRes[r.ID] && relic_sets.some((s) => s.id === r.SetID) && EMPLACEMENTS[r.Type])
    .map((r) => piece(r, jeu, images));
  const achievements = jeu.succes.filter((a) => !succesRes[a.AchievementID]).map(leSucces).filter((a) => a.title && a.desc && !a.desc.includes("{TEXTJOIN"));

  const cones = nouveauxCones.map((c) => ficheCone(c, jeu));
  const utiles = new Set(
    [...fiches, ...cones].flatMap((f) => [
      ...f.promotions.flatMap((p) => p.cost ?? []),
      ...(f.base?.points ?? []).flatMap((p) => p.levels.flatMap((l) => l.cost ?? [])),
    ]).map((c) => c[0]),
  );
  const items = [...utiles].sort((a, b) => a - b).map((id) => {
    const r = objetsRes[id];
    if (r) return compact({ id, name: net(r.name), rarity: r.rarity, icon: r.icon, from: r.come_from ?? [] });
    const o = jeu.objets.get(id);
    if (!o) throw new Error(`objet ${id} introuvable`);
    const icon = `icon/item/${id}.png`;
    images[icon] = [ENKA + o.ItemIconPath];
    return { id, name: net(texte(o.ItemName)), rarity: RARETES[o.Rarity], icon };
  });
  const ex = exEidolons(Object.values(await duJeu("AvatarExRankConfig")), jeu, images);
  await imagesEnnemis(images);
  await verifierImages(images);

  // Noms anglais, pour la lecture à l'écran : tout ce que noms-en.json n'a pas,
  // y compris quand StarRailRes a déjà repris la main sur le reste.
  const connus = JSON.parse(readFileSync(new URL("../../src-tauri/catalogue/noms-en.json", import.meta.url), "utf8"));
  const enFrancais = textes;
  textes = await duJeu("TextMapEN", "TextMap");
  const noms_en = {};
  const nommer = (genre, liste, id, nom, table, neufs) => {
    const sortis = new Set([...Object.keys(table).map(Number), ...neufs.map((x) => x.id)]);
    const absents = liste.filter((x) => sortis.has(x[id]) && !connus[genre][x[id]]);
    noms_en[genre] = Object.fromEntries(absents.map((x) => [x[id], net(texte(nom(x)))]).filter(([, n]) => n && !n.includes("{")));
  };
  nommer("characters", jeu.avatars, "AvatarID", (x) => x.AvatarName, persosRes, characters);
  nommer("light_cones", jeu.cones, "EquipmentID", (x) => x.EquipmentName, conesRes, light_cones);
  nommer("relic_sets", jeu.ensembles, "SetID", (x) => x.SetName, setsRes, relic_sets);
  // Les quatre raretés d'une même pièce ont le même nom : une seule suffit (identifiants en 3xxxx).
  nommer("relics", jeu.reliques.filter((r) => r.ID < 40000), "ID", (x) => jeu.objetsR.get(x.ID)?.ItemName, reliquesRes, relics);
  textes = enFrancais;

  // Contrôles : un texte manquant ou un repère resté vide trahit un changement de format.
  const erreurs = [];
  const exiger = (o, champs, ou) => champs.forEach((c) => (o[c] === undefined || o[c] === "" || Number.isNaN(o[c])) && erreurs.push(`${ou} : ${c} manquant`));
  characters.forEach((c) => exiger(c, ["name", "rarity", "path", "element"], `personnage ${c.id}`));
  for (const f of fiches) {
    exiger(f, ["speed", "crit_rate", "taunt"], `fiche ${f.id}`);
    if (f.base.skills.length < 4) erreurs.push(`fiche ${f.id} : seulement ${f.base.skills.length} compétences`);
    f.base.skills.forEach((s) => exiger(s, ["name", "kind_text", "icon"], `compétence ${s.id}`));
    f.base.eidolons.forEach((e) => exiger(e, ["name", "desc"], `eidolon ${f.id}/${e.rank}`));
    f.base.points.filter((p) => /10[1-3]$/.test(p.id)).forEach((p) => exiger(p, ["name", "desc"], `trace ${p.id}`));
  }
  light_cones.forEach((c) => exiger(c, ["name", "rarity", "path"], `cône ${c.id}`));
  cones.forEach((c) => exiger(c, ["skill", "desc"], `effet du cône ${c.id}`));
  relic_sets.forEach((s) => (exiger(s, ["name"], `ensemble ${s.id}`), s.desc.some((d) => !d) && erreurs.push(`ensemble ${s.id} : effet vide`)));
  relics.forEach((r) => exiger(r, ["name", "rarity"], `relique ${r.id}`));
  if (!Object.keys(ex).length) erreurs.push("Ex-eidolons : aucun trouvé");
  Object.entries(ex).forEach(([id, e]) => exiger(e, ["name", "desc"], `Ex-eidolon ${id}`));
  items.forEach((i) => exiger(i, ["name", "rarity"], `objet ${i.id}`));
  if (erreurs.length) throw new Error(`complément refusé :\n- ${erreurs.join("\n- ")}`);

  const contenu = {
    catalogue: { characters, light_cones, relic_sets, relics, achievements },
    sheets: { characters: fiches, cones, items, ex },
    names_en: noms_en,
    images: Object.fromEntries(Object.entries(images).sort(([a], [b]) => (a < b ? -1 : 1))),
  };
  const fingerprint = createHash("sha256").update(JSON.stringify(contenu)).digest("hex").slice(0, 16);
  if (existsSync(sortie) && JSON.parse(readFileSync(sortie, "utf8")).info.fingerprint === fingerprint) {
    console.log("Complément déjà à jour.");
    return;
  }
  const info = { format: FORMAT, lang: "fr", fingerprint, built_at: Math.floor(Date.now() / 1000), source: JEU };
  writeFileSync(sortie, JSON.stringify({ info, ...contenu }));
  if (aVenir.length) console.log(`Ensembles sans effet publié, laissés de côté : ${aVenir.join(", ")}`);
  const noms = (l) => l.map((x) => x.name).join(", ") || "aucun";
  console.log(`Complément écrit. Personnages : ${noms(characters)}. Cônes : ${noms(light_cones)}. Ensembles : ${noms(relic_sets)}. Succès : ${achievements.length}.`);
}

main().catch((e) => {
  console.error(`échec : ${e.message}`);
  process.exit(1);
});
