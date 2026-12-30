// Construit la base de référence des kits (src-tauri/catalogue/reference.json) depuis les
// scripts du jeu : pour chaque personnage, version renforcée, mnémesprit, cône et ensemble,
// la liste de ses effets, avec qui, quand, combien, combien de temps et dans quel facteur.
//
// Usage : node tools/reference/construire.mjs [sortie] [--local dossier] [--brut fichier]
//
// combat.txt reste ce que le moteur joue ; cette base dit ce que le jeu fait. comparer.mjs
// confronte les deux. Voir LISEZMOI.md.

import { readFileSync, writeFileSync } from "node:fs";
import { alleger } from "./alleger.mjs";
import { facteur, Lecteur, TYPES } from "./lire.mjs";
import { communs, net, publier, source, v } from "./source.mjs";

const args = process.argv.slice(2);
const option = (n) => { const i = args.indexOf(n); return i >= 0 ? args.splice(i, 2)[1] : null; };
const local = option("--local");
const brut = option("--brut");
const seul = option("--seul")?.split(",");
const sortie = args[0] ?? "src-tauri/catalogue/reference.json";

const { json, excel } = source(local);

const ici = (f) => JSON.parse(readFileSync(new URL(`../../src-tauri/catalogue/${f}`, import.meta.url), "utf8"));
const fiches = ici("fiches.json");
const complement = ici("complement.json");

const T = Object.fromEntries(await Promise.all([
  "AvatarConfig", "AvatarConfigLD", "AvatarConfigEnhanced", "AvatarSkillConfig", "AvatarSkillConfigLD", "AvatarSkillTreeConfig", "AvatarSkillTreeConfigLD",
  "AvatarRankConfig", "AvatarRankConfigLD", "AvatarServantConfig", "AvatarServantSkillConfig", "StatusConfig", "StatusConfigLD", "AvatarStatusConfig", "AvatarStatusConfigLD",
  "EquipmentSkillConfig", "RelicSetSkillConfig", "BattleEventConfig", "BattleEventData", "ElationSkill",
].map(async (n) => [n, await excel(n)])));

const global = await communs(json);
const statuts = new Map();
for (const t of ["StatusConfig", "StatusConfigLD", "AvatarStatusConfig", "AvatarStatusConfigLD"]) for (const s of T[t]) statuts.set(s.ModifierName, s);
const lecteur = new Lecteur({ global, statuts });

const scripts = (c) => c.replace("Config/ConfigCharacter/", "Config/ConfigAbility/").replace(/_Config\.json$/, "_Ability.json");

/** Tables d'un personnage : compétences, traces et eidolons d'une version. */
function sources(liste, version, id) {
  const comp = new Map();
  for (const s of [...T.AvatarSkillConfig, ...T.AvatarSkillConfigLD]) if (liste.SkillList.includes(s.SkillID) && s.SkillTriggerKey) comp.set(s.SkillTriggerKey, s.SkillID);
  for (const s of T.ElationSkill) if (s.AvatarID === id && s.SkillTriggerKey) comp.set(s.SkillTriggerKey, s.SkillID);
  const arbre = [...T.AvatarSkillTreeConfig, ...T.AvatarSkillTreeConfigLD].filter((x) => x.AvatarID === id && (x.EnhancedID ?? 0) === version && x.PointTriggerKey);
  const rangs = [...T.AvatarRankConfig, ...T.AvatarRankConfigLD].filter((x) => liste.RankIDList.includes(x.RankID));
  return { comp, arbre, rangs };
}

const ajouter = (l, x) => { if (x && !l.includes(x)) l.push(x); };

async function kit(id, version) {
  const base = [...T.AvatarConfig, ...T.AvatarConfigLD].find((x) => x.AvatarID === id);
  if (!base) return null;
  const variante = version ? T.AvatarConfigEnhanced.find((x) => x.AvatarID === id && x.EnhancedID === version) : base;
  const { comp, arbre, rangs } = sources(variante, version, id);
  const chemins = [variante.JsonPath];
  const esprit = T.AvatarServantConfig.filter((s) => s.ServantID === id + 10000 || s.ServantID === id + 100000);
  const fichiers = [], configs = [];
  const racines = new Map();
  const parCle = new Map(comp);
  for (const s of esprit) {
    chemins.push(s.Config);
    for (const k of T.AvatarServantSkillConfig) if (s.SkillIDList.includes(k.SkillID) && k.SkillTriggerKey) parCle.set(`esprit/${k.SkillTriggerKey}`, k.SkillID);
  }
  for (const [i, c] of chemins.entries()) {
    const config = await json(c, true);
    const script = await json(scripts(c), true);
    if (!config || !script) { if (!i) return null; continue; }
    configs.push(config);
    fichiers.push(script);
    for (const s of config.SkillAbilityList ?? []) {
      const o = parCle.get(i ? `esprit/${s.Skill}` : s.Skill) ?? (i ? undefined : comp.get(s.Skill));
      for (const a of s.AbilityList ?? []) if (o && !racines.has(a)) racines.set(a, String(o));
    }
  }
  for (const p of arbre) if (p.AbilityName) racines.set(p.AbilityName, /^PointB\d$/.test(p.PointTriggerKey) ? `t${p.PointTriggerKey.slice(-1)}` : `trace ${p.PointTriggerKey}`);
  for (const r of rangs) for (const a of r.RankAbility ?? []) racines.set(a, r.Rank > 6 ? "ex" : `e${r.Rank}`);
  const param = (r) => {
    const n = (r.Index ?? 0) + 1;
    const cle = typeof r.TriggerKey === "object" ? (r.TriggerKey?.Value ?? "") : r.TriggerKey;
    if (r.Type === "SkillParam") return `$${parCle.get(cle) ?? parCle.get(`esprit/${cle}`) ?? cle}.${n}`;
    if (r.Type === "ServantSkillParam" || r.Type === "SkillServantParam") return `$${parCle.get(`esprit/${cle}`) ?? cle}.${n}`;
    if (r.Type === "SkillTreeParam") return /^PointB\d$/.test(cle) ? `$t${cle.slice(-1)}.${n}` : `$${cle}.${n}`;
    if (r.Type === "SkillRank") return /^ExRank/.test(cle) ? `$ex.${n}` : `$e${Number(String(cle).replace(/\D/g, ""))}.${n}`;
    return `$${r.Type}:${cle ?? ""}.${n}`;
  };
  // Une capacité commune à tous n'apprend rien sur ce personnage.
  const fiche = lecteur.lire({ fichiers, configs, param, racines });
  const p = {};
  for (const x of arbre) if (/^PointB\d$/.test(x.PointTriggerKey) && x.Level === 1) p[`t${x.PointTriggerKey.slice(-1)}`] = x.ParamList.map((y) => net(v(y)));
  for (const r of rangs) p[r.Rank > 6 ? "ex" : `e${r.Rank}`] = (r.Param ?? []).map((y) => net(v(y)));
  if (!version && complement.sheets?.ex?.[id]) p.ex = complement.sheets.ex[id].params;
  fiche.parametres = p;
  fiche.scripts = chemins.map(scripts);
  return fiche;
}

const persos = [...new Set([...fiches.characters, ...(complement.sheets?.characters ?? complement.characters ?? [])].map((c) => Number(c.id)))].sort((a, b) => a - b);
const sortieBase = { persos: {}, cones: {}, ensembles: {} };
for (const id of persos) {
  if (id > 10000 && id < 20000) continue;
  if (seul && !seul.includes(String(id))) continue;
  const k = await kit(id, 0);
  if (!k) { console.warn(`${id} : script introuvable`); continue; }
  sortieBase.persos[id] = k;
  for (const e of T.AvatarConfigEnhanced.filter((x) => x.AvatarID === id)) sortieBase.persos[`${e.EnhancedID}${id}`] = await kit(id, e.EnhancedID);
}

// Cônes et ensembles : un effet, un paramètre, jamais de niveaux.
const equip = [];
// Les fichiers du même nom à la racine de ConfigAbility sont d'anciennes copies, périmées.
for (const n of ["Equip/EquipmemtAbility", ...Array.from({ length: 30 }, (_, i) => `Equip/Equip${i + 30}`)]) {
  const f = await json(`Config/ConfigAbility/${n}.json`, true);
  if (f) equip.push(f);
}
const parNom = new Map();
for (const f of [...equip, await json("Config/ConfigAbility/Equip/RelicAbility.json")]) for (const a of f.AbilityList ?? []) parNom.set(a.Name, { f, a });
function objet(nom, lettre) {
  const x = parNom.get(nom);
  if (!x) return null;
  const f = { AbilityList: [x.a], GlobalModifiers: x.f.GlobalModifiers, GlobalTemplates: x.f.GlobalTemplates, GlobalTargetAlias: x.f.GlobalTargetAlias };
  const l = lecteur.lire({ fichiers: [f], configs: [], racines: new Map([[nom, lettre]]), param: (r) => `$${lettre}.${(r.Index ?? 0) + 1}` });
  l.script = nom;
  return l;
}
if (!seul || seul.includes("cones")) {
  const fixes = (l) => (l ?? []).map((p) => { const [f, , ] = [Object.values(p).find((y) => typeof y === "string")]; return { stat: f, v: net(v(Object.values(p).find((y) => typeof y === "object"))) }; });
  for (const c of fiches.cones) {
    const lignes = T.EquipmentSkillConfig.filter((s) => s.SkillID === Number(c.id)).sort((a, b) => a.Level - b.Level);
    if (!lignes.length) continue;
    const l = objet(lignes[0].AbilityName, "c") ?? { etats: {}, actions: [], variables: {}, manques: {} };
    l.parametres = lignes.map((s) => s.ParamList.map((y) => net(v(y))));
    l.stats = lignes.map((s) => fixes(s.AbilityProperty));
    sortieBase.cones[c.id] = l;
  }
  for (const s of T.RelicSetSkillConfig) {
    const l = (s.AbilityName && objet(s.AbilityName, `s${s.RequireNum}`)) || { etats: {}, actions: [], variables: {}, manques: {} };
    l.parametres = (s.AbilityParamList ?? []).map((y) => net(v(y)));
    l.stats = fixes(s.PropertyList);
    (sortieBase.ensembles[s.SetID] ??= {})[s.RequireNum] = l;
  }
}
if (brut) writeFileSync(brut, JSON.stringify(sortieBase, null, 1));
/** Type d'attaque d'une compétence : celui des dégâts dont le script ne dit rien. */
const genres = new Map();
for (const t of ["AvatarSkillConfig", "AvatarSkillConfigLD", "AvatarServantSkillConfig", "ElationSkill"]) for (const s of T[t]) if (s.AttackType) genres.set(String(s.SkillID), TYPES[s.AttackType] ?? s.AttackType);
const tailles = new Map();
for (const t of ["AvatarSkillConfig", "AvatarSkillConfigLD", "AvatarServantSkillConfig", "ElationSkill"]) for (const s of T[t]) tailles.set(String(s.SkillID), s.ParamList?.length ?? 0);
/** Le script lit parfois un paramètre que le jeu ne donne plus : sa valeur est inconnue. */
const connus = (l) => l.map((x) => {
  for (const c of ["v", "plus", "duree", "chance", "max"]) {
    if (x[c] === undefined || ![...JSON.stringify(x[c]).matchAll(/\$(\d+)\.(\d+)/g)].some(([, s, i]) => Number(i) > (tailles.get(s) ?? 0))) continue;
    delete x[c];
    if (c === "v") x.var = 1;
  }
  return x;
});
/** Formules écrites à la main, par personnage, cône ou ensemble (« 303.2 »). */
const formules = JSON.parse(readFileSync(new URL("./kits-formules.json", import.meta.url)));
const leger = { persos: {}, cones: {}, ensembles: {} };
for (const [id, k] of Object.entries(sortieBase.persos)) leger.persos[id] = connus(alleger(k, undefined, genres, { id, formules: formules[id], connus }));
// La Pionnière du Souvenir partage le script et le mnémesprit du Pionnier : seuls les numéros de ses compétences changent.
if (leger.persos["8007"]) leger.persos["8008"] = JSON.parse(JSON.stringify(leger.persos["8007"]).replace(/(?<!\d)8007(?=\d\d(?!\d))/g, "8008"));
/** Deux paramètres du cône ont le même montant : numéro que donne le texte. */
const NUMEROS = { "23005 ehr": 4, "23009 pv%": 2, "23066 regen": 5 };
/** Bonus fixes d'un cône ou d'un ensemble, que le jeu range hors des scripts. */
const permanents = (stats, de, montant) => (stats ?? []).map(({ stat, v }, i) => {
  const [f, el] = facteur(stat);
  return { de: [de], f, ...(el ? { el } : {}), v: montant(v, i), sur: "soi" };
});
for (const [id, k] of Object.entries(sortieBase.cones)) {
  // Le même montant que l'un des paramètres, à tous les rangs : on cite le paramètre.
  const citer = (v, i) => {
    const dit = NUMEROS[`${id} ${facteur(k.stats[0][i].stat)[0]}`];
    if (dit) return `$c.${dit}`;
    const n = (k.parametres[0] ?? []).findIndex((_, j) => k.parametres.every((p, r) => Math.abs(p[j] - k.stats[r][i].v) < 1e-6));
    return n < 0 ? v : `$c.${n + 1}`;
  };
  leger.cones[id] = [...permanents(k.stats?.[0], "c", citer), ...alleger(k, {}, undefined, { nom: id, formules: formules[id] })];
}
for (const [id, l] of Object.entries(sortieBase.ensembles)) leger.ensembles[id] = Object.fromEntries(Object.entries(l).map(([n, k]) => [n, [...permanents(k.stats, `s${n}`, (v) => v), ...alleger(k, { [`s${n}`]: k.parametres }, undefined, { nom: `${id}.${n}`, formules: formules[`${id}.${n}`] })]]));
if (!seul) publier(sortie, leger);
const m = new Map();
for (const g of ["persos", "cones"]) for (const [id, k] of Object.entries(sortieBase[g])) for (const [n, c] of Object.entries(k.manques)) m.set(n, [...(m.get(n) ?? []), id]);
console.log(Object.keys(sortieBase.persos).length, "kits,", Object.keys(sortieBase.cones).length, "cônes,", Object.keys(sortieBase.ensembles).length, "ensembles");
console.log("états introuvables :", [...m].slice(0, 60).map(([n, i]) => `${n} (${i.slice(0, 3)})`).join(", "));
