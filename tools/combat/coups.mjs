// Répartition des coups : quelle part d'une attaque porte chacun de ses coups.
//
// Dans le jeu, une attaque frappe en plusieurs fois. Chaque coup inflige sa part des
// dégâts et retire sa part de robustesse (`HitSplitRatio`) : la rupture peut donc venir
// au milieu de l'attaque, et la fin profite de l'ennemi rompu. On relève ces parts dans
// `Config/ConfigAbility`, en suivant les tables du jeu : compétence, puis
// `SkillTriggerKey`, puis `SkillAbilityList` du personnage.
//
// Résultat : { "100601": { "one": [[0.3, 0.7]], "adj": [[0.3, 0.7]] } }. Une liste par
// attaque différente de la compétence, dans l'ordre du script ; un coup unique est omis.

const CLASSES = {
  AbilityTargetEntity: "one",
  AbilityTargetAdjoinEntity: "adj",
  AllEnemy: "all",
  // Dans une boucle sur les cibles, l'unité en cours : aussi bien la cible que ses voisins.
  ParamEntity: "any",
};
const JUSTE = 0.02;

/**
 * Parts que le script calcule en jeu, relevées sur le wiki Fandom (page Damage, « Hit
 * Split »). Le reste vient du jeu ; comparé à cette page le 29 décembre 2026, 118 de ses
 * 121 répartitions sont identiques.
 */
const RELEVEES = {
  122304: { one: [[0.08, 0.08, 0.08, 0.08, 0.08, 0.6]] }, // Moze : la frappe forte vient en dernier.
  131508: { one: [Array(6).fill(0.1667)] }, // Boothill, ATQ normale renforcée.
};

const nombre = (x, defaut) => (!x ? defaut : x.IsDynamic ? null : (x.FixedValue?.Value ?? 0));

/**
 * Part d'un coup. Elle s'écrit de deux façons : `HitSplitRatio`, ou un facteur dans le
 * calcul des dégâts (« variable × 0,3 », « variable ÷ 7 »).
 */
function mesurer(a) {
  const d = a.DamagePercentage;
  const f = d?.PostfixExpr;
  const k = f?.FixedValues?.[0]?.Value;
  const facteur = f?.OpCodes === "AQAAAAQR" && k < 1 ? k : f?.OpCodes === "AQAAAAUR" && k > 1 ? 1 / k : null;
  if (facteur && !a.HitSplitRatio) return { part: facteur, cle: JSON.stringify(["AQAR", [], f.DynamicHashes]) };
  return { part: nombre(a.HitSplitRatio, 1), cle: JSON.stringify(f ? [f.OpCodes, f.FixedValues, f.DynamicHashes] : d) };
}

/** Parcourt un script dans l'ordre ; `fois` : nombre de passages des boucles autour. */
function coups(o, fois, sortie) {
  if (Array.isArray(o)) return o.forEach((x) => coups(x, fois, sortie));
  if (!o || typeof o !== "object") return;
  const type = (o.$type ?? "").split(".").pop();
  if (type === "DamageByAttackProperty") {
    const a = o.AttackProperty ?? {};
    const alias = o.TargetType?.Alias ?? "";
    const classe = CLASSES[alias] ?? (alias.startsWith("AllDarkTeam") ? "all" : "any");
    sortie.push({ classe, ...mesurer(a), fois });
    return;
  }
  if (type === "PredicateTaskList") {
    // Une condition ne joue qu'une de ses deux branches : le même coup n'y compte qu'une fois.
    const [oui, non] = [[], []];
    coups(o.SuccessTaskList, fois, oui);
    coups(o.FailedTaskList, fois, non);
    const forme = (c) => `${c.classe}/${c.cle}/${c.part}`;
    const deja = oui.map(forme);
    for (const c of non) {
      const i = deja.indexOf(forme(c));
      if (i >= 0) deja.splice(i, 1);
      else oui.push(c);
    }
    sortie.push(...oui);
    return;
  }
  const n = type.startsWith("LoopExecuteTaskList") ? nombre(o.MaxLoopCount, 1) || 1 : 1;
  for (const x of Object.values(o)) coups(x, fois * n, sortie);
}

/** Coups d'une même attaque, jusqu'à ce que leurs parts fassent un tout ; sinon null. */
function tout(liste) {
  // Une boucle peut aussi passer sur les cibles : elle frappe alors chacune une fois.
  return assembler(liste) ?? (liste[0].classe === "any" ? assembler(liste.map((c) => ({ ...c, fois: 1 }))) : null);
}

function assembler(liste) {
  const parts = [];
  let somme = 0;
  for (const { part, fois } of liste) {
    if (part === null) return null;
    // Une boucle de coups entiers est une suite d'attaques, pas un partage.
    for (let i = 0; i < (part >= 1 ? 1 : fois); i++) {
      parts.push(part);
      somme += part;
      if (somme > 1 - JUSTE) return somme < 1 + JUSTE ? parts : null;
    }
  }
  // Boucle dont le nombre de passages est calculé : le dernier coup se répète.
  const reste = (1 - somme) / parts.at(-1);
  if (parts.length > 1 && reste < 20 && Math.abs(reste - Math.round(reste)) < JUSTE) {
    return [...parts, ...Array(Math.round(reste)).fill(parts.at(-1))];
  }
  return null;
}

const dire = (g) => `${g[0].classe} ${g.map((c) => `${c.part}×${c.fois}`).join(" ")}`;

/** Répartitions d'une compétence, et groupes de coups qui ne font pas un tout. */
function repartition(scripts) {
  const groupes = new Map();
  scripts.forEach((s, i) => {
    const vus = [];
    coups(s, 1, vus);
    for (const c of vus) {
      const cle = `${i}/${c.classe}/${c.cle}`;
      if (!groupes.has(cle)) groupes.set(cle, []);
      groupes.get(cle).push(c);
    }
  });
  const faits = [];
  const restes = new Map();
  for (const g of groupes.values()) {
    const parts = tout(g);
    faits.push({ classe: g[0].classe, parts, g });
    if (!parts) restes.set(g[0].cle, [...(restes.get(g[0].cle) ?? []), g]);
  }
  // Le premier coup touche tout le monde, les suivants chaque cible à son tour : un même
  // calcul partagé entre deux formes de ciblage.
  for (const [cle, gs] of restes) {
    const parts = gs.length > 1 ? tout(gs.flatMap((g) => g.map((c) => ({ ...c, cle })))) : null;
    if (parts) for (const f of faits) if (gs.includes(f.g)) f.parts = parts;
  }
  const r = {};
  for (const { classe, parts } of faits) (r[classe] ??= []).push((parts ?? [1]).map((x) => Number(x.toFixed(4))));
  const utile = Object.values(r).flat().some((p) => p.length > 1);
  return { r: utile ? r : null, flous: faits.filter((f) => !f.parts).map((f) => dire(f.g)) };
}

/**
 * `persos` : [{ chemin du ConfigCharacter, compétences : [{ id, cle }] }].
 * `fichier` rend le contenu d'un fichier du jeu, ou null s'il n'existe pas.
 */
export async function repartitions(persos, fichier) {
  const hits = {};
  const flous = [];
  await Promise.all(
    persos.map(async ({ chemin, competences }) => {
      const config = await fichier(chemin);
      const scripts = await fichier(
        chemin.replace("Config/ConfigCharacter/", "Config/ConfigAbility/").replace(/_Config\.json$/, "_Ability.json"),
      );
      if (!config || !scripts) return flous.push(`${chemin} : script introuvable`);
      const parNom = new Map((scripts.AbilityList ?? []).map((a) => [a.Name, a]));
      const listes = new Map((config.SkillAbilityList ?? []).map((s) => [s.Skill, s.AbilityList ?? []]));
      for (const { id, cle } of competences) {
        const { r, flous: f } = repartition((listes.get(cle) ?? []).map((n) => parNom.get(n)).filter(Boolean));
        if (r) hits[id] = r;
        flous.push(...f.map((x) => `${id} : ${x}`));
      }
    }),
  );
  for (const [id, r] of Object.entries(RELEVEES)) hits[id] = { ...hits[id], ...r };
  return { hits: Object.fromEntries(Object.entries(hits).sort((a, b) => a[0] - b[0])), flous: flous.sort() };
}
