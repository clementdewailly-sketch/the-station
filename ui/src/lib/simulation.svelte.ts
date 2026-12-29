// Boss du moment, équipes simulées et textes de l'analyse.

import { api, type Advice, type CombatView, type Finding, type Live, type ModeView, type NodePlan, type Report, type Rescue } from "./api";
import { app, catalogue } from "./store.svelte";
import { characterName, endgameNames, gendered, slotNames, statName, statValue } from "./format";
import { setName } from "./kits";
import type { IconName } from "./icons";

export type Mode = ModeView["mode"];

export const modeNames: Record<Mode, string> = {
  moc: endgameNames.memory_of_chaos,
  pf: endgameNames.pure_fiction,
  as: endgameNames.apocalyptic_shadow,
  aa: endgameNames.anomaly_arbitration,
};

/** Éléments dans l'ordre du cœur. */
export const elementIds = ["Physical", "Fire", "Ice", "Thunder", "Wind", "Quantum", "Imaginary"];

const nf0 = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 0 });
const nf1 = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 1 });

/** Millions lisibles : « 19,8 M ». */
export const big = (n: number) => (n >= 1e6 ? `${nf1.format(n / 1e6)} M` : nf0.format(n));
export const percent = (x: number) => `${nf0.format(x * 100)}\u00a0%`;

// ---------------------------------------------------------------------------
// Données, gardées tant que l'app est ouverte
// ---------------------------------------------------------------------------

class Simulation {
  now = $state.raw<CombatView | null>(null);
  error = $state("");
  private plans = new Map<string, Promise<NodePlan[]>>();
  private reports = new Map<string, Promise<Report>>();
  private lives = new Map<string, Promise<Live>>();
  private stamp = "";

  /** Oublie les résultats quand les personnages ou les données ont changé. */
  private fresh() {
    const stamp = `${app.account?.id}/${app.revision}`;
    if (stamp !== this.stamp) {
      this.stamp = stamp;
      this.plans.clear();
      this.reports.clear();
      this.lives.clear();
    }
  }

  async load() {
    try {
      this.now = await api.combatNow(app.account?.id ?? null);
      this.error = "";
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  private keep<T>(map: Map<string, Promise<T>>, key: string, make: () => Promise<T>): Promise<T> {
    this.fresh();
    let p = map.get(key);
    if (!p) {
      p = make();
      map.set(key, p);
      p.catch(() => map.delete(key));
    }
    return p;
  }

  plan(account: string, mode: Mode) {
    return this.keep(this.plans, mode, () => api.combatAssign(account, mode));
  }

  analyse(account: string, mode: Mode, node: number, team: number[]) {
    return this.keep(this.reports, `${mode}/${node}/${team}`, () => api.combatAnalyse(account, mode, node, team));
  }

  live(account: string, mode: Mode, node: number, team: number[]) {
    return this.keep(this.lives, `${mode}/${node}/${team}`, () => api.combatLive(account, mode, node, team));
  }
}

export const simulation = new Simulation();

/** Temps restant : « 4 jours », « 7 h ». */
export function remaining(end: number): string {
  const s = Math.max(0, end - Date.now() / 1000);
  const days = Math.floor(s / 86400);
  if (days >= 2) return `${days} jours`;
  const h = Math.floor(s / 3600);
  return h >= 1 ? `${h} h` : `${Math.max(1, Math.floor(s / 60))} min`;
}

// ---------------------------------------------------------------------------
// Résultat
// ---------------------------------------------------------------------------

/** Nombre de cycles entamés pour une valeur d'action donnée. L'Arbitrage (premier cycle de 300) compte à partir de 0, comme dans le jeu. */
export const cyclesFor = (av: number, first: number) => (first > 150 ? 0 : 1) + Math.max(0, Math.ceil((av - first) / 100));

/** Les modes notés en points n'ont pas de limite en cycles. */
export const inCycles = (mode: Mode) => mode === "moc" || mode === "aa";

/** Fiction pure : quatre cycles pour marquer 40 000 points au plus. Le moteur rend le temps qu'il faudrait pour les marquer tous. */
const FICTION = { av: 450, points: 40_000 };
export const points = (av: number) => Math.min(1, FICTION.av / av) * FICTION.points;

/** Durée du combat, dans l'unité du mode ; score en Fiction pure. */
export function duration(mode: Mode, av: number, first: number): string {
  if (mode === "pf") return `${nf0.format(points(av))} points`;
  if (!inCycles(mode)) return `${nf0.format(Math.min(av, 9999))} VA`;
  const n = cyclesFor(av, first);
  return n > 30 ? "plus de 30 cycles" : `${n} cycle${n > 1 ? "s" : ""}`;
}

export interface Verdict { title: string; tone: "ok" | "accent" | "danger"; text: string }

/** Lecture du résultat, avec une marge : un vrai combat est rarement parfait. */
export function verdict(clear: number, goal: number, mode: Mode): Verdict {
  const x = clear / goal;
  if (mode === "pf") {
    const text = "Ce mode se joue au score : 60 000 points à deux équipes, donc 30 000 chacune, donnent trois étoiles.";
    if (x <= 0.75) return { title: "Score maximal", tone: "ok", text };
    if (x <= 1) return { title: "Bon score", tone: "ok", text };
    if (x <= 1.35) return { title: "Tout juste", tone: "accent", text };
    return { title: "Trop faible", tone: "danger", text };
  }
  const target = mode === "moc" || mode === "aa" ? "la note maximale" : "un très bon score";
  if (x <= 0.75) return { title: "Prête", tone: "ok", text: `Assez rapide pour ${target}, avec de la marge pour quelques erreurs.` };
  if (x <= 1) return { title: "Possible", tone: "accent", text: `Assez rapide pour ${target} si le combat est bien joué.` };
  if (x <= 1.35) return { title: "Tout juste", tone: "accent", text: `Il manque un peu de vitesse pour ${target} : un ou deux conseils peuvent suffire.` };
  return { title: "Trop lente", tone: "danger", text: `Loin du rythme demandé pour ${target}. Commence par les premiers conseils, ou essaie une autre équipe.` };
}

export const kindNames = ["attaque normale", "compétence", "ultime", "attaque de suivi", "dégâts continus", "Rupture", "dégâts additionnels", "mnémesprit", "comidégâts", "dégâts bruts"];

/** « surtout compétence, puis ultime » */
export function mainKinds(kinds: number[]): string {
  const total = kinds.reduce((a, b) => a + b, 0);
  if (total <= 0) return "";
  const top = kinds.map((v, i) => [v / total, kindNames[i]] as const).sort((a, b) => b[0] - a[0]).filter(([v]) => v >= 0.15).slice(0, 2);
  return top.map(([v, n]) => `${n} ${percent(v)}`).join(", ");
}

// ---------------------------------------------------------------------------
// Conseils
// ---------------------------------------------------------------------------

export const effortNames: Record<Advice["effort"], string> = {
  now: "Déjà à toi",
  materials: "Matériaux",
  farm: "Reliques",
  cone: "Cône à obtenir",
};

const skillNames: Record<string, string> = {
  basic: "l'attaque normale", skill: "la compétence", ult: "l'ultime", talent: "le talent",
  elation: "la comicompétence", memo: "les compétences du mnémesprit",
};

export const who = (id: number) => characterName(catalogue.characters.get(id));
const cone = (id: number | null) => `« ${gendered(catalogue.lightCones.get(id ?? 0)?.name ?? "Cône")} »`;

/** Nom d'une trace majeure, si la fiche du personnage est déjà lue. */
function majorName(character: number, point: number): string {
  const s = catalogue.sheets.get(character);
  const p = [s?.base, s?.enhanced].flatMap((v) => v?.points ?? []).find((x) => x.id === point);
  return p?.name ? `« ${gendered(p.name)} »` : "";
}

/** Quoi faire, et pourquoi si ce n'est pas évident. */
export function adviceText(a: Advice | Rescue): { title: string; detail: string } {
  switch (a.kind) {
    case "level":
      return { title: `Monter au niveau ${a.to}`, detail: `Actuellement niveau ${a.from}` };
    case "trace":
      return { title: `Monter ${skillNames[a.skill]} au niveau ${a.to}`, detail: `Actuellement niveau ${a.from}` };
    case "major":
      return { title: `Débloquer la trace majeure ${majorName(a.character, a.point) || `n° ${a.index}`}`, detail: "Trace pas encore activée" };
    case "cone_level":
      return { title: `Monter son cône au niveau ${a.to}`, detail: `Actuellement niveau ${a.from}` };
    case "cone": {
      const from = a.from ? `À la place de ${cone(a.from)}` : "Aucun cône équipé";
      return a.owner
        ? { title: `Équiper ${cone(a.to)}`, detail: `${from}. Porté par ${who(a.owner)}` }
        : { title: `Viser ${cone(a.to)}`, detail: from };
    }
    case "relic_level":
      return { title: `${slotNames[a.slot]} : monter la relique à +${a.to}`, detail: `Actuellement +${a.from}` };
    case "main_stat":
      return { title: `${slotNames[a.slot]} : ${statName(a.to)} en stat principale`, detail: `À la place de ${statName(a.from)}` };
    case "set": {
      const names = a.to.map((id) => `« ${setName(id)} »`);
      if (a.planar) return { title: `Porter l'ornement ${names[0]}`, detail: "Les deux pièces planaires" };
      return names.length > 1
        ? { title: `Porter ${names.join(" et ")}`, detail: "Deux pièces de chaque" }
        : { title: `Porter ${names[0]}`, detail: "Les quatre pièces" };
    }
    case "relic":
      return { title: `${slotNames[a.slot]} : prendre la relique de ${who(a.owner)}`, detail: `« ${setName(a.set_id)} », ${statName(a.main)}` };
    case "rolls":
      return { title: `Gagner ${statValue(a.property, a.amount)} de ${statName(a.property)}`, detail: "Environ quatre bonnes sous-stats de plus" };
    case "speed":
      return { title: `Atteindre ${nf0.format(Math.ceil(a.to))} de VIT`, detail: `Actuellement ${nf0.format(a.from)} hors combat : un palier qui fait jouer plus souvent` };
    case "swap":
      return { title: `Jouer ${who(a.in)} à la place de ${who(a.out)}`, detail: "Avec son équipement actuel" };
  }
}

export interface FindingText { icon: IconName; title: string; text: string; tone: "ok" | "accent" | "danger" }

export function findingText(f: Finding): FindingText {
  switch (f.kind) {
    case "element":
      return { icon: "weakness", tone: "accent", title: `${who(f.character)} tape dans la résistance`, text: `Son élément n'est pas une faiblesse pour ${percent(f.resisted)} des PV adverses. Une équipe du bon élément partirait avec un net avantage.` };
    case "starved":
      return { icon: "gauge", tone: "accent", title: "Points de compétence trop justes", text: `${who(f.character)} doit se contenter d'une attaque normale ${f.turns} fois sur ${f.of} tours. Laisse les autres utiliser leur attaque normale, ou prends un équipier qui rend des points.` };
    case "wasted":
      return { icon: "gauge", tone: "accent", title: "Des points de compétence perdus", text: `Environ ${nf0.format(f.points)} points sont gagnés alors que la jauge est pleine : les soutiens peuvent utiliser leur compétence plus souvent.` };
    case "unprotected":
      return { icon: "shield", tone: "danger", title: "Aucun soin ni bouclier", text: "Personne ne protège l'équipe. Regarde les chances de victoire avant de te fier au temps moyen, qui suppose que personne ne tombe." };
    case "broken":
      return { icon: "boss", tone: f.share >= 0.25 ? "ok" : "accent", title: `${f.breaks} Rupture${f.breaks > 1 ? "s" : ""} de faiblesse`, text: `Les grands ennemis passent ${percent(f.share)} du combat à terre, où ils subissent plus de dégâts.` };
    case "hold_ultimates":
      return { icon: "turns", tone: "ok", title: "Garde les ultimes de soutien", text: `Les lancer juste avant le tour de ${who(f.character)} fait gagner ${percent(f.gain)} du temps.` };
    case "save_points":
      return { icon: "gauge", tone: "ok", title: "Garde des points de compétence", text: `En laisser ${f.points} à ${who(f.character)} avant son tour fait gagner ${percent(f.gain)} du temps.` };
  }
}
