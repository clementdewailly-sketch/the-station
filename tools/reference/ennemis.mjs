// Construit la base des ennemis (src-tauri/catalogue/ennemis.json) depuis les tables et les
// scripts du jeu : statistiques, robustesse, faiblesses, résistances, phases, attaques.
//
// Usage : node tools/reference/ennemis.mjs [sortie] [--local dossier] [--brut fichier]
//
// Une fiche par ennemi du bestiaire, plus les ennemis des rotations en cours qui n'y sont pas.
// comportements.json reste ce que le moteur joue : ici, rien de l'IA. Voir LISEZMOI.md.

import { readFileSync, writeFileSync } from "node:fs";
import { developper } from "./alleger.mjs";
import { candidats } from "../combat/scripts.mjs";
import { Lecteur } from "./lire.mjs";
import { communs, dire, net, publier, source, v } from "./source.mjs";

const args = process.argv.slice(2);
const option = (n) => { const i = args.indexOf(n); return i >= 0 ? args.splice(i, 2)[1] : null; };
const local = option("--local");
const brut = option("--brut");
const sortie = args[0] ?? "src-tauri/catalogue/ennemis.json";
const { json, excel, textes } = source(local);

const TABLES = ["MonsterConfig", "MonsterTemplateConfig", "MonsterSkillConfig", "MonsterSkillUniqueConfig", "MonsterStatusConfig", "StatusConfig", "MonsterCamp",
  "MonsterAtlasExtraPhase", "MonsterAtlasExtraPhases", "HardLevelGroup", "EliteGroup",
  "MonsterGuideConfig", "MonsterGuideTag", "MonsterGuidePhase", "MonsterGuideSkill", "MonsterGuideSkillText"];
const T = Object.fromEntries(await Promise.all(TABLES.map(async (n) => [n, await excel(n)])));
const [FR, EN] = await Promise.all([textes("FR"), textes("EN")]);
const rotations = JSON.parse(readFileSync(new URL("../../src-tauri/catalogue/rotations.json", import.meta.url), "utf8"));

const ELEMENTS = ["Physical", "Fire", "Ice", "Thunder", "Wind", "Quantum", "Imaginary"];
const RANGS = { MinionLv2: 0, Minion: 0, Elite: 1, LittleBoss: 2, BigBoss: 3 };
const par = (t, cle) => new Map(T[t].map((x) => [x[cle], x]));
const modeles = par("MonsterTemplateConfig", "MonsterTemplateID");
const monstres = par("MonsterConfig", "MonsterID");
const competences = new Map([...T.MonsterSkillUniqueConfig, ...T.MonsterSkillConfig].map((s) => [s.SkillID, s]));
const camps = par("MonsterCamp", "ID");
const elites = par("EliteGroup", "EliteGroup");

const statuts = new Map();
for (const s of [...T.StatusConfig, ...T.MonsterStatusConfig]) statuts.set(s.ModifierName, s);
const global = await communs(json, ["", "_Monster", "_Monster2", "_Common_Gluttony", "_Common_Property", "_Common_Specific", "_Level", "_Avatar", "_Reference", "_System"]);
const lecteur = new Lecteur({ global, statuts });

const chiffre = (l) => ELEMENTS.map((e) => net(v((l ?? []).find((d) => d.DamageType === e)?.Value)));
const debuffs = (l) => Object.fromEntries((l ?? []).map((d) => [d.Key.replace(/^STAT_/, ""), net(v(d.Value))]));
const faibles = (l) => (l ?? []).map((e) => ELEMENTS.indexOf(e)).filter((i) => i >= 0).sort();

/** Nom affiché d'un état, avec celui de l'état commun quand le script passe par lui. */
function nomEtat(n) {
  const s = statuts.get(n) ?? statuts.get(n.replace(/^M(?=Common_)/, ""));
  return s && { fr: dire(FR, s.StatusName), malus: s.StatusType === "Debuff" };
}
/** Qui reçoit : « cible », « voisins », « tous » (l'équipe du joueur), « soi », « allies » (les autres
 *  ennemis), « porteur » (dégâts ou effet que l'état déjà posé déclenche plus tard). */
function vise(x) {
  if (["cible", "voisins", "porteur"].includes(x)) return x;
  if (x === "lanceur") return "soi";
  if (/^(ennemis|camp allié(\.RemoveServant|\.RemoveBattleEvent)?|LeftToRightLightTeamTarget|RightToLeftLightTeamTarget|AllLightTeamIgnoreServant|équipe)$/.test(x)) return "tous";
  if (/^(coéquipiers|camp ennemi$|CasterSummonedMinions|LastSummonMonsters|lanceur \+)/.test(x)) return "allies";
  if (/^(AbilityTarget(Left|Right)Entity|Caster(Left|Right|Adjoin)Entity)$/.test(x)) return "voisins";
  if (/^(ProjectileHitEntity|Taunt|camp allié >|camp allié\.Sort|cible\+|ParamEntityList)/.test(x)) return "cible";
  return undefined;
}

/** Remplace les renvois aux paramètres par leur valeur, si l'expression ne contient qu'eux. */
function valeur(x, params) {
  if (Array.isArray(x)) {
    const l = [...new Set(x.map((y) => valeur(y, params)))].filter((y) => typeof y === "number");
    return l.length > 1 ? l : (l[0] ?? null);
  }
  if (typeof x !== "string") return typeof x === "number" ? net(x) : x;
  const s = x.replace(/\$(\w+)\.(\d+)/g, (t, c, i) => { const y = params.get(c)?.[i - 1]; return y === undefined ? t : `(${y})`; });
  if (!/^[\d\s+\-*/().e]+$/.test(s)) return null;
  const n = Function(`"use strict";return (${s})`)();
  return Number.isFinite(n) ? net(n) : null;
}

const plusieurs = (n) => (n === null || n === undefined || n === 1 ? undefined : n);

async function script(m, t) {
  let config = await json(t.JsonConfig, true);
  if (!config) return null;
  // Une variante ne redonne que ce qu'elle change de son modèle.
  for (let p = config.ParentConfigPath, k = 0; p && k < 4; k++) {
    const mere = (await json(p, true)) ?? {};
    config = { ...mere, ...config, CustomValues: { ...mere.CustomValues, ...config.CustomValues }, DynamicValues: { Floats: { ...mere.DynamicValues?.Floats, ...config.DynamicValues?.Floats } } };
    p = mere.ParentConfigPath;
  }
  // Certains ennemis empruntent les capacités d'un autre : le nom de la capacité dit lequel.
  const capacites = [...(config.AbilityList ?? []), ...(config.SkillList ?? []).map((s) => s.EntryAbility), ...(config.SkillAbilityList ?? []).flatMap((s) => s.AbilityList ?? [])];
  const souches = new Set(capacites.map((a) => /^M?(Monster_\w+?_\d\d)(_|$)/.exec(a ?? "")?.[1]).filter(Boolean));
  const noms = new Set([...candidats(t.JsonConfig.split("/").pop()), ...[...souches].flatMap((x) => candidats(`${x}_Config`))]);
  const fichiers = (await Promise.all([...noms].map((n) => json(`Config/ConfigAbility/Monster/${n}.json`, true)))).filter(Boolean);
  if (!fichiers.length) return null;
  const cle = new Map(m.SkillList.map((id) => competences.get(id)).filter(Boolean).map((s) => [s.SkillTriggerKey, s.SkillID]));
  const racines = new Map();
  for (const s of config.SkillList ?? []) if (cle.has(s.Name)) racines.set(s.EntryAbility, String(cle.get(s.Name)));
  for (const s of config.SkillAbilityList ?? []) for (const a of s.AbilityList ?? []) if (cle.has(s.Skill)) racines.set(a, String(cle.get(s.Skill)));
  for (const a of config.AbilityList ?? []) if (!racines.has(a)) racines.set(a, "inné");
  const param = (r) => {
    const c = typeof r.TriggerKey === "object" ? r.TriggerKey?.Value : r.TriggerKey;
    return r.Type === "SkillParam" ? `$${c}.${(r.Index ?? 0) + 1}` : `$${r.Type}:${c}.${r.Index ?? 0}`;
  };
  return lecteur.lire({ fichiers, configs: [config], racines, param });
}

/** Paramètres d'une version de l'ennemi : les siens d'abord, puis ceux du modèle. */
function parametres(m, liste) {
  const change = new Map();
  for (const o of m.OverrideSkillParams ?? []) {
    const l = Object.values(o);
    change.set(l.find((y) => typeof y === "number"), l.find(Array.isArray) ?? []);
  }
  return new Map(liste.map((s) => [s.SkillTriggerKey, (change.get(s.SkillID) ?? s.ParamList).map(v)]));
}

/** Montants que le script passe par une variable illisible : le paramètre qui les porte, vérifié ailleurs (LISEZMOI.md). */
const repris = JSON.parse(readFileSync(new URL("./ennemis-montants.json", import.meta.url), "utf8"));

const manques = new Map();
let variables = 0;
async function attaquesDe(m, t) {
  const liste = m.SkillList.map((id) => competences.get(id)).filter(Boolean);
  const params = parametres(m, liste);
  const lu = await script(m, t);
  if (!lu) manques.set(t.MonsterTemplateID, "script");
  if (brut && lu) bruts[m.MonsterID] = lu;
  return liste.map((s) => {
    const p = params.get(s.SkillTriggerKey);
    const a = {
      id: s.SkillID,
      fr: dire(FR, s.SkillName),
      en: dire(EN, s.SkillName),
      genre: dire(FR, s.SkillTag) || undefined,
      el: ELEMENTS.indexOf(s.DamageType) >= 0 ? ELEMENTS.indexOf(s.DamageType) : undefined,
      texte: dire(FR, s.SkillDesc, p) || undefined,
      energie: v(s.SPHitBase) || undefined,
      delai: v(s.DelayRatio) !== 1 ? net(v(s.DelayRatio)) : undefined,
      phases: s.PhaseList?.length ? s.PhaseList : undefined,
      menace: s.IsThreat || undefined,
    };
    const cle = String(s.SkillID);
    /** Montant d'un coup. Une attaque découpée (« 0.3 * $Skill01.1 » puis « 0.7 * … ») vaut son paramètre entier. */
    const montant = (x) => {
      const l = developper(x, lu.variables).map((y) => (typeof y === "string" ? (/^\(?0?\.\d+ \* (\$\w+\.\d+)\)?$/.exec(y)?.[1] ?? /^(\$\w+\.\d+) \* 0?\.\d+$/.exec(y)?.[1] ?? y) : y));
      const n = l.map((y) => valeur(y, params));
      return n.includes(null) ? null : valeur(l, params);
    };
    for (const c of lu?.actions ?? []) {
      if (c.a !== "dégâts" || !c.de?.includes(cle)) continue;
      const sur = vise(c.sur);
      if (!sur) continue;
      const x = { sur, pct: montant(c.pct), si: c.si?.length ? 1 : undefined, base: c.base !== "atk" ? c.base : undefined, n: c.parts?.length > 1 ? c.parts.length : undefined };
      if (x.pct === null) { x.pct = undefined; x.variable = 1; variables++; }
      if (!(a.coups ??= []).some((y) => JSON.stringify(y) === JSON.stringify(x))) a.coups.push(x);
    }
    if (repris[cle] && !a.coups?.some((x) => x.pct !== undefined)) a.coups = repris[cle].map(([sur, i]) => ({ sur, pct: net(p[i - 1]) }));
    for (const [n, etat] of Object.entries(lu?.etats ?? {})) {
      const nom = nomEtat(n);
      if (!nom?.fr) continue;
      for (const c of etat.poses ?? []) {
        const sur = vise(c.sur);
        if (!c.de?.includes(cle) || !sur) continue;
        const effets = (etat.effets ?? []).filter((y) => y.sur === "porteur" && !y.si?.length).map((y) => ({ f: y.f, el: y.el, v: valeur(y.v, params) })).filter((y) => y.v !== null && y.v !== undefined);
        const x = { fr: nom.fr, malus: nom.malus || undefined, sur, chance: valeur(c.chance, params) ?? undefined, duree: valeur(c.duree ?? etat.duree, params) || undefined, max: plusieurs(valeur(c.max ?? etat.max, params)), si: c.si?.length ? 1 : undefined, v: effets.length ? effets : undefined };
        if (!(a.etats ??= []).some((y) => JSON.stringify(y) === JSON.stringify(x))) a.etats.push(x);
      }
    }
    return a;
  }).filter((a) => a.fr || a.texte);
}

async function fiche(t, horsBestiaire) {
  const m = monstres.get(t.MonsterTemplateID);
  if (!m) return null;
  const e = elites.get(m.EliteGroup);
  const stat = (n, r) => net(v(t[`${n}Base`]) * v(m[`${n}ModifyRatio`]) * v(e[`${r ?? n}Ratio`]), 6);
  const o = {
    id: t.MonsterTemplateID,
    fr: dire(FR, m.MonsterName) || dire(FR, t.MonsterName),
    en: dire(EN, m.MonsterName) || dire(EN, t.MonsterName),
    camp: t.MonsterCampID || undefined,
    rang: RANGS[t.Rank] ?? 0,
    icone: (t.IconPath || "").replace(/^.*\//, "").replace(".png", ""),
    // PV, ATQ, DÉF, VIT à multiplier par la ligne de `niveaux`.
    base: [stat("HP"), stat("Attack"), stat("Defence"), stat("Speed")],
    robustesse: net((v(t.StanceBase) * v(m.StanceModifyRatio) * v(e.StanceRatio)) / 3),
    barres: t.StanceCount > 1 ? t.StanceCount : undefined,
    res_effets: net(v(t.StatusResistanceBase)) || undefined,
    crit: net(v(t.CriticalDamageBase)) || undefined,
    faible: faibles(m.StanceWeakList),
    res: chiffre(m.DamageTypeResistance),
    res_malus: m.DebuffResist?.length ? debuffs(m.DebuffResist) : undefined,
    hors: horsBestiaire || undefined,
  };
  const autres = T.MonsterTemplateConfig.filter((x) => x.TemplateGroupID && x.TemplateGroupID === t.TemplateGroupID && x !== t && !x.AtlasSortID).map((x) => x.MonsterTemplateID);
  if (autres.length) o.autres = autres;
  const phases = [...T.MonsterAtlasExtraPhase, ...T.MonsterAtlasExtraPhases].filter((p) => p.TemplateGroupID === t.TemplateGroupID);
  const vues = new Set([JSON.stringify([o.faible, o.res, o.res_malus])]);
  for (const p of phases.sort((a, b) => a.PhaseID - b.PhaseID)) {
    const x = { n: p.PhaseID, faible: faibles(p.StanceWeakList), res: chiffre(p.DamageTypeResistance), res_malus: p.DebuffResist?.length ? debuffs(p.DebuffResist) : undefined };
    const s = JSON.stringify([x.faible, x.res, x.res_malus]);
    if (!vues.has(s)) (o.phases ??= []).push(x), vues.add(s);
  }
  o.attaques = await attaquesDe(m, t);
  return o;
}

const bruts = {};
const bestiaire = T.MonsterTemplateConfig.filter((t) => t.AtlasSortID);
const groupes = new Set(bestiaire.map((t) => t.TemplateGroupID));
const plus = new Map();
for (const id of Object.keys(rotations.monsters)) {
  const t = modeles.get(monstres.get(Number(id))?.MonsterTemplateID);
  if (t && !t.AtlasSortID && !groupes.has(t.TemplateGroupID) && monstres.has(t.MonsterTemplateID)) plus.set(t.TemplateGroupID || t.MonsterTemplateID, t);
}
const ennemis = [];
for (const t of bestiaire) ennemis.push(await fiche(t, false));
for (const t of plus.values()) ennemis.push(await fiche(t, true));

// Les ennemis des rotations en cours frappent parfois plus ou moins fort que leur fiche du bestiaire.
for (const id of Object.keys(rotations.monsters).map(Number)) {
  const m = monstres.get(id), t = m && modeles.get(m.MonsterTemplateID);
  const e = t && ennemis.find((x) => x && (x.id === t.MonsterTemplateID || x.autres?.includes(t.MonsterTemplateID)));
  if (!e || id === e.id) continue;
  // Une version peut avoir ses propres numéros d'attaques : le déclencheur les rapproche.
  const cleDe = (n) => competences.get(n)?.SkillTriggerKey;
  const ici = new Map(e.attaques.map((a) => [cleDe(a.id), a]));
  const change = {};
  for (const a of await attaquesDe(m, t)) {
    const x = ici.get(cleDe(a.id));
    const chiffre = (y) => y.coups?.some((c) => c.pct !== undefined);
    if (x && x.fr === a.fr && chiffre(a) && JSON.stringify(x.coups) !== JSON.stringify(a.coups)) change[x.id] = a.coups;
  }
  if (Object.keys(change).length) (e.versions ??= {})[id] = change;
}

const guides = {};
const tags = par("MonsterGuideTag", "TagID"), phasesG = par("MonsterGuidePhase", "PhaseID");
for (const g of T.MonsterGuideConfig) {
  const t = modeles.get(monstres.get(g.MonsterID)?.MonsterTemplateID);
  const e = t && ennemis.find((x) => x && (x.id === t.MonsterTemplateID || x.autres?.includes(t.MonsterTemplateID)));
  if (!e) { manques.set(`guide ${g.MonsterID}`, "ennemi absent"); continue; }
  const x = {
    mecanismes: g.TagList.map((i) => tags.get(i)).filter(Boolean).map((y) => ({ fr: dire(FR, y.TagName), texte: dire(FR, y.TagBriefDescription, y.ParameterList.map(v)) })),
    phases: g.PhaseList.map((i) => phasesG.get(i)).filter(Boolean).map((y) => ({ fr: dire(FR, y.PhaseName), texte: dire(FR, y.PhaseDescription), reponse: dire(FR, y.PhaseAnswer) })),
  };
  (guides[e.id] ??= {})[g.MonsterID] = x;
}
for (const e of ennemis) {
  const l = guides[e?.id];
  if (!l) continue;
  // Un boss a un guide par mode ; le plus récent (le plus grand identifiant) sert de fiche.
  const de = Object.keys(l).sort((a, b) => b - a)[0];
  e.guide = { de: Number(de), ...l[de] };
}

const niveaux = T.HardLevelGroup.filter((x) => x.HardLevelGroup === 1 && x.Level <= 100).sort((a, b) => a.Level - b.Level)
  .map((x) => [v(x.HPRatio), v(x.AttackRatio), v(x.DefenceRatio), v(x.SpeedRatio), v(x.StatusProbability), v(x.StatusResistance)].map((y) => net(y, 6)));
const utiles = new Set(ennemis.map((e) => e.camp));
const base = {
  camps: Object.fromEntries([...camps].filter(([i]) => utiles.has(i)).map(([i, c]) => [i, { fr: dire(FR, c.Name), en: dire(EN, c.Name) }])),
  niveaux,
  ennemis: ennemis.filter(Boolean),
};
// Certains ennemis récents n'ont pas encore d'image dans la source de l'app, ni au wiki Fandom (images-ennemis.json) : elle ne doit pas les demander.
const WIKI = JSON.parse(readFileSync(new URL("../complement/images-ennemis.json", import.meta.url), "utf8"));
const IMAGES = "https://raw.githubusercontent.com/umaichanuwu/StarRailTextures/main/assets/asbres/spriteoutput/monsterroundicon";
await Promise.all(base.ennemis.map(async (e) => {
  const code = await fetch(`${IMAGES}/${e.icone}.png`, { method: "HEAD" }).then((r) => r.status, () => 0);
  if (code === 404 && !WIKI[e.icone]) e.sans_image = true;
}));
publier(sortie, base);
if (brut) writeFileSync(brut, JSON.stringify(bruts, null, 1));
console.log(`${bestiaire.length} ennemis du bestiaire, ${plus.size} hors bestiaire, ${base.ennemis.filter((e) => e.guide).length} guides`);
console.log(`${variables} coups dont le montant dépend du combat`);
if (manques.size) console.log("à vérifier :", [...manques].map(([k, x]) => `${k} : ${x}`).join(" ; "));
