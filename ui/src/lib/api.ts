// Accès au cœur Rust. Chaque fonction correspond à une commande Tauri.
// En développement dans un simple navigateur, un faux cœur prend le relais
// (voir mock.ts) pour pouvoir travailler l'interface sans l'app.

import type { LiveState } from "./live";
import type { ScreenStatus, TourChoice } from "./screen";
import type { ActusPack } from "./actus.svelte";
import type { CartePack, FoundEntry } from "./carte";
import type { EnemyPack, ReferencePack } from "./reference";
import type { ModeEntry, ModeId, ModesPack } from "./modes";
import type { Comparison, KitPack, Pack, PackInfo, SheetPack, SlotId, SuiviPack } from "./types";

export interface Account {
  id: string;
  uid: string;
  server: string;
  nickname: string;
  level: number;
  world_level: number;
  signature: string;
  achievement_count: number;
  character_count: number;
  showcase_at: number | null;
  showcase_next_at: number | null;
  created_at: number;
  updated_at: number;
}

export interface Stat {
  property: string;
  value: number;
}

export interface SubStat extends Stat {
  rolls: number;
  steps: number;
}

export interface OwnedRelic {
  id: string;
  piece_id: number;
  set_id: number;
  slot: string;
  rarity: number;
  level: number;
  main: Stat;
  subs: SubStat[];
  source: string;
}

export interface OwnedLightCone {
  id: number;
  level: number;
  promotion: number;
  superimposition: number;
}

/** Ce que le jeu a ajouté à certains personnages ; absent : pas encore lu. */
export interface Upgrades {
  /** Ex-eidolon débloqué. */
  ex_eidolon?: boolean;
  /** Novaflare activé en jeu. */
  novaflare?: boolean;
}

export interface OwnedCharacter extends Upgrades {
  id: string;
  character_id: number;
  level: number;
  promotion: number;
  eidolon: number;
  light_cone: OwnedLightCone | null;
  traces: [number, number][];
  relics: OwnedRelic[];
  source: string;
  updated_at: number;
  /** Stats finales affichées en jeu, connues seulement par la lecture à l'écran. */
  stats: Record<string, number> | null;
  stats_at: number | null;
}

/** État d'un build à une date donnée. */
export interface BuildData extends Upgrades {
  level: number;
  eidolon: number;
  light_cone: OwnedLightCone | null;
  traces: [number, number][];
  relics: Omit<OwnedRelic, "id" | "source">[];
  stats: Record<string, number> | null;
}

export interface BuildEntry {
  id: string;
  started_at: number;
  updated_at: number;
  source: string;
  data: BuildData;
}

export type EndgameMode = "memory_of_chaos" | "pure_fiction" | "apocalyptic_shadow" | "anomaly_arbitration";

export interface EndgameRun {
  id: string;
  at: number;
  source: string;
  /** Faux tant qu'un résultat lu à l'écran n'a pas été relu par le joueur. */
  checked: boolean;
  mode: EndgameMode;
  success: boolean;
  stage: number | null;
  cycles: number | null;
  score: number | null;
  nodes: number[];
  stars: number | null;
  /** Équipes jouées, dans l'ordre des nœuds. */
  teams: number[][];
  /** De quoi rejouer le défi dans le simulateur ; seulement par HoYoLAB. */
  detail?: RunDetail;
}

export interface RunDetail {
  /** Rotation et étage, avec les numéros du jeu (ceux de rotations.json). */
  season: number;
  maze: number;
  nodes: { at: number | null; team: { id: number; level: number; eidolon: number }[]; score?: number; buff?: number; defeated?: boolean }[];
}

/** Connexion au compte HoYoLAB (app Windows). Heures en secondes. */
export interface HoyolabStatus {
  supported: boolean;
  connected: boolean;
  /** Fenêtre de HoYoLAB ouverte. */
  waiting: boolean;
  reading: boolean;
  /** Pendant la lecture : succès et vœux, puis le reste, un second passage si besoin, et les coffres. */
  step: "" | "tools" | "account" | "retry" | "chests";
  auto: boolean;
  /** Succès et vœux lisibles sans se reconnecter, et si le joueur a demandé que ce soit toujours le cas. */
  tools: boolean;
  renew: boolean;
  read_at: number;
  next_at: number;
  problem: string | null;
  /** `missing` : pages refusées et raison. */
  report: { added: number; updated: number; runs: number; skipped: number; achievements: number; warps: number; chests: number; missing: [string, string][] } | null;
}

/** Énergie et activités au moment `at`. */
export interface LiveNote {
  at: number;
  energy: number;
  energy_max: number;
  full_at: number;
  reserve: number;
  daily: number;
  daily_max: number;
  echoes: number;
  echoes_max: number;
  universe: number;
  universe_max: number;
  expeditions: number[];
  expeditions_max: number;
}

/** Équipe vue en jeu. */
export interface SeenLineup {
  id: string;
  characters: number[];
  first_at: number;
  last_at: number;
}

/** Équipe enregistrée, composée dans l'app ou relevée dans un emplacement du jeu. */
export interface SavedTeam {
  /** Vide pour une nouvelle équipe. */
  id: string;
  /** Nom choisi dans l'app ; vide s'il n'y en a pas. */
  name: string;
  /** Emplacement dans le jeu, à partir de 1 : les membres suivent alors le jeu. */
  game_slot: number | null;
  game_name: string;
  characters: number[];
  note: string;
  favorite: boolean;
  created_at: number;
  source: string;
  updated_at: number;
}
export type { ScreenStatus, TourChoice };

export interface CharacterInput extends Upgrades {
  character_id: number;
  level: number;
  eidolon: number;
  light_cone: OwnedLightCone | null;
}

export interface ShowcaseReport {
  added: number;
  updated: number;
  relics: number;
  skipped: number;
}

export interface Pull {
  id: string;
  gacha_type: number;
  gacha_id: string;
  item_id: number;
  name: string;
  item_type: string;
  rank: number;
  time: string;
}

export type Pool = "character" | "light_cone" | "collab_character" | "collab_light_cone" | "standard" | "departure" | "other";

export interface FiveStar {
  item_id: number;
  name: string;
  time: string;
  pity: number;
  lost_fifty_fifty: boolean;
  /** Obtenu grâce à la garantie. */
  was_guaranteed: boolean;
}

export interface PoolStats {
  pool: Pool;
  total: number;
  pity5: number;
  pity4: number;
  hard_pity: number;
  guaranteed: boolean;
  five_stars: FiveStar[];
  four_star_count: number;
  /** Faux : compteurs de HoYoLAB, qui ne donne que les 5★. */
  four_stars_known: boolean;
  average_pity: number;
  /** 50/50 joués, hors garantie, et gagnés. */
  fifty_played: number;
  fifty_won: number;
  /** Part des joueurs moins chanceux, de 0 à 1. */
  luck: number | null;
  first_time: string | null;
  last_time: string | null;
}

export interface AppInfo {
  version: string;
  data_dir: string;
  schema_version: number;
  catalogue: PackInfo;
  catalogue_from_disk: boolean;
}

export interface CatalogueUpdate {
  status: "updated" | "up_to_date" | "skipped";
  info: PackInfo;
}

export interface WarpImport {
  uid: string;
  format: string;
  account: Account;
  report: { added: number; already_known: number };
}

/** Ennemi d'un combat de fin de jeu. */
export interface Foe {
  id: number;
  name: string;
  /** Nom de fichier de ses images, vide s'il n'en a pas. */
  icon: string;
  /** 0 : ordinaire, 1 : élite, 2 : boss. */
  rank: number;
  /** PV de la première phase. */
  hp: number;
  /** PV de toutes ses phases. */
  life: number;
  phases: number;
  speed: number;
  /** 0 : barre spéciale, que la simulation ne sait pas vider. */
  toughness: number;
  weak: number[];
  res: number[];
  abilities: { name: string; desc: string }[];
  /** Règles de l'ennemi pas encore reproduites ; absent si son comportement est inconnu. */
  gaps: number | null;
}

export interface CombatEffect {
  id: number;
  name: string;
  desc: string;
  params: number[];
  /** Compté dans la simulation. */
  simulated: boolean;
  /** Ce qui est approché ou laissé de côté. */
  note: string | null;
}

export interface CombatNode {
  name: string;
  level: number;
  advised: number[];
  /** Valeur d'action à ne pas dépasser pour la meilleure note. */
  goal: number;
  /** Durée du premier cycle. */
  first: number;
  effects: CombatEffect[];
  choices: CombatEffect[];
  waves: Foe[][];
  hp: number;
}

export interface ModeView {
  mode: "moc" | "pf" | "as" | "aa";
  id: number;
  name: string;
  /** En secondes ; absents si la source ne donne pas les dates. */
  begin: number | null;
  end: number | null;
  nodes: CombatNode[];
  /** Nombre de combats, depuis le premier, qui se partagent les personnages. */
  distinct: number;
}

export interface CombatView {
  info: { source: string; revision: string; built_at: number };
  modes: ModeView[];
  /** Personnages que la simulation sait jouer. */
  covered: number[];
}

export type Change =
  | { kind: "level" | "cone_level"; from: number; to: number }
  | { kind: "trace"; skill: string; from: number; to: number }
  | { kind: "major"; index: number; point: number }
  | { kind: "cone"; from: number | null; to: number; owner: number | null }
  | { kind: "relic_level"; slot: string; from: number; to: number }
  | { kind: "main_stat"; slot: string; from: string; to: string }
  | { kind: "set"; to: number[]; planar: boolean }
  | { kind: "relic"; slot: string; set_id: number; owner: number; main: string }
  | { kind: "rolls"; property: string; rolls: number; amount: number }
  | { kind: "speed"; from: number; to: number }
  | { kind: "swap"; out: number; in: number };

/** Changement essayé en simulation, avec le temps obtenu. */
export type Advice = Change & {
  character: number;
  effort: "now" | "materials" | "farm" | "cone";
  clear: number;
  /** Part du temps gagné, de 0 à 1. */
  gain: number;
  /** Part des variantes du combat qui confirment. */
  agree: number;
};

/** Conseil pour gagner plus souvent, mesuré avec de vrais tirages. */
export type Rescue = Change & { character: number; effort: Advice["effort"]; /** Part de victoires après le changement. */ wins: number };

export type Finding =
  | { kind: "element"; character: number; resisted: number }
  | { kind: "starved"; character: number; turns: number; of: number }
  | { kind: "wasted"; points: number }
  | { kind: "unprotected" }
  | { kind: "broken"; share: number; breaks: number }
  | { kind: "hold_ultimates"; character: number; gain: number }
  | { kind: "save_points"; character: number; points: number; gain: number };

export interface AllyReport {
  id: number;
  damage: number;
  /** Dégâts pour 100 de valeur d'action. */
  rate: number;
  share: number;
  /** Dégâts par type, voir kindNames. */
  kinds: number[];
  turns: number;
  ults: number;
  healing: number;
  shielding: number;
  lowest_hp: number;
  /** Équipement inconnu, remplacé par le build recommandé. */
  assumed: boolean;
  /** Sous-stats les plus rentables : (stat, gain pour quatre jets). */
  wants: [string, number][];
  gaps: string[];
}

export interface Report {
  clear: number;
  goal: number;
  best: number;
  worst: number;
  carry: number;
  choice: number | null;
  choices: { id: number; clear: number }[];
  damage: number;
  hp: number;
  allies: AllyReport[];
  findings: Finding[];
  advices: Advice[];
  /** Chances de victoire, part moyenne des PV ennemis retirés, et ce qui fait gagner plus souvent. */
  odds: { wins: number; done: number; rescues: Rescue[] };
  /** Résultat en suivant plusieurs conseils à la fois. */
  plan: { steps: number[]; clear: number } | null;
  /** Combats joués pour cette analyse. */
  tests: number;
  covered: boolean;
}

/** Un coup : qui, sur qui, combien, et les facteurs du calcul. */
export interface Blow {
  from: number;
  to: number;
  dmg: number;
  el: number;
  /** Absent pour des dégâts qui ne font jamais de critique. */
  crit: boolean | null;
  scale: string;
  /** Base, multiplicateur, bonus, critique, défense, résistance, vulnérabilité, robustesse, autres. */
  parts: number[];
}

/** État d'une unité à une étape du combat. */
export interface Shot {
  unit: number;
  /** Place du personnage dont elle dépend, -1 sinon. */
  owner: number;
  /** Numéro de l'ennemi, 0 pour un allié. */
  foe: number;
  hp: number;
  max_hp: number;
  shield: number;
  energy: number;
  cap: number;
  tough: number;
  max_tough: number;
  broken: boolean;
  speed: number;
  /** Valeur d'action avant son prochain tour. */
  wait: number;
  paused: boolean;
  /** Nom, cumuls, tours restants (négatif : permanent), malus. */
  effects: [string, number, number, boolean][];
  /** ATQ, taux critique, dégâts critiques, effet de Rupture, allégresse. */
  stats: number[];
}

export interface Frame {
  at: number;
  kind: string;
  who: number;
  label: string;
  attack: number;
  blows: Blow[];
  /** Ce qui arrive : (quoi, unité, montant). */
  marks: [string, number, number][];
  sp: number;
  sp_max: number;
  punch: number;
  state: Shot[];
}

export interface Face {
  name: string;
  icon: string;
  rank: number;
  weak: number[];
  gaps: string[] | null;
}

/** Le même combat rejoué des centaines de fois, et un combat typique à regarder. */
export interface Live {
  fights: number;
  wins: number;
  /** Temps des victoires : un sur dix, médian, neuf sur dix. */
  times: [number, number, number] | null;
  /** Début de la première colonne, largeur, nombre de victoires par colonne. */
  bars: [number, number, number[]] | null;
  clean: number;
  /** Part des PV ennemis retirés dans une défaite typique. */
  done: number | null;
  /** Fiction pure : score médian, sur 40 000. */
  score: number | null;
  /** Fantômes de l'apocalypse : score médian de l'équipe, sur 4 000. */
  shadow: number | null;
  limit: number;
  first: number;
  carry: number;
  reserve: number;
  hold: boolean;
  choice: number | null;
  team: { id: number; falls: number; killers: { foe: number; attack: string; share: number }[] }[];
  foes: Record<string, Face>;
  won: boolean;
  seed: number;
  film: Frame[];
}

export interface NodePlan {
  ranked: { team: number[]; clear: number; choice: number | null; /** Part de combats gagnés, si elle a été mesurée. */ wins: number | null }[];
  /** Équipe retenue, sans personnage en double entre les combats. */
  pick: number | null;
}

/** Version web (iPhone) : construite à part, par tools/web/construire.mjs. */
export const inWeb = import.meta.env.MODE === "web";
export interface Banner {
  id: number;
  kind: "character" | "light_cone";
  item: number;
  /** En secondes. */
  begin: number;
  end: number;
  rerun: boolean;
  fours: number[];
}

export interface Counter { pity: number; guaranteed: boolean }
export interface Counters { character: Counter; light_cone: Counter; collab_character?: Counter; collab_light_cone?: Counter }

export interface GoalOdds {
  /** Chance en suivant le plan, puis en ne visant que cet objectif. */
  chance: number;
  alone: number;
  /** Sauts qui suffisent une fois sur deux, neuf fois sur dix, et toujours. */
  half: number;
  most: number;
  worst: number;
}
export interface PlanOdds { goals: GoalOdds[]; all: number; left: number }

/** Ce qu'un personnage à obtenir ferait gagner sur un mode. */
export interface CandidateGain { character: number; cone: number | null; gain: Gain | null }

export interface Gain {
  character: number;
  cone: number | null;
  nodes: { before: number | null; after: number | null; team: number[] }[];
  /** Part du temps gagnée, de 0 à 1. */
  gain: number;
  /** Combats jouables en plus. */
  opened: number;
  used: boolean;
}

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

type Args = Record<string, unknown>;
type Invoke = <T>(cmd: string, args?: Args) => Promise<T>;

let invokeImpl: Invoke | null = null;

async function getInvoke(): Promise<Invoke> {
  if (invokeImpl) return invokeImpl;
  if (inTauri) {
    const core = await import("@tauri-apps/api/core");
    invokeImpl = core.invoke as Invoke;
  } else if (import.meta.env.MODE === "web") {
    invokeImpl = (await import("./web/core")).invoke;
  } else if (import.meta.env.DEV) {
    const mock = await import("./mock");
    invokeImpl = mock.invoke as Invoke;
  } else {
    throw new Error("The Station doit être lancée comme application.");
  }
  return invokeImpl;
}

/** Appelle une commande ; les erreurs du cœur arrivent sous forme de message. */
async function call<T>(cmd: string, args?: Args): Promise<T> {
  const invoke = await getInvoke();
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : e instanceof Error ? e.message : String(e));
  }
}

// Actions communes au PC et à l'iPhone, écrites une seule fois dans
// station-core/src/commands. Sur PC, deux portes d'entrée suffisent.

/** Action courte : les demandes sont traitées dans l'ordre. */
const core = <T>(command: string, args: Args = {}) =>
  inTauri ? call<T>("core_call", { command, args }) : call<T>(command, args);
/** Long calcul, à part pour laisser l'app utilisable. */
const work = <T>(command: string, args: Args = {}) =>
  inTauri ? call<T>("core_work", { command, args }) : call<T>(command, args);

/** Paquet envoyé en JSON brut par le cœur (déjà un objet avec le faux cœur). */
async function callPack<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const raw = await call<ArrayBuffer | T>(cmd, args);
  return raw instanceof ArrayBuffer ? (JSON.parse(new TextDecoder().decode(raw)) as T) : raw;
}

// Optimisation des reliques (miroir de station-core/src/relics).

/** Relique connue ; sans porteur, elle est dans le sac. */
export interface KnownRelic extends OwnedRelic { owner: number | null }

export type RelicVerdict = "give" | "keep" | "level" | "replace" | "reserve" | "salvage";
export type RelicRank = "first" | "normal" | "locked" | "donor";

/** Une relique vue par un personnage : notes sur 100. */
export interface RelicFit {
  id: number;
  note: number;
  /** Moyenne attendue une fois montée. */
  full: number;
  main_ok: boolean;
  set_ok: boolean;
  /** Chances qu'une fois montée elle batte ce qu'il porte. */
  chance: number;
}

export interface JudgedRelic {
  id: string;
  owner: number | null;
  verdict: RelicVerdict;
  /** Personnage concerné par le conseil. */
  to: number | null;
  unfinished: boolean;
  /** Personnage pas encore obtenu. */
  later: boolean;
  worn: RelicFit | null;
  best: RelicFit[];
  watch: string[];
}

export interface RelicChange { slot: SlotId; relic: string; from: number | null; old: string | null }

export interface RelicPlan {
  id: number;
  rank: RelicRank;
  now: number;
  after: number;
  changes: RelicChange[];
  sets: number[];
  ornament: number | null;
}

export interface FarmPlace {
  id: number;
  planar: boolean;
  sets: [number, number];
  /** Vide pour les ornements, extraits dans l'Univers parallèle. */
  name: string;
  name_en: string;
  worth: number;
  chance: number;
  days: number;
  who: { id: number; share: number; days: number; slot: SlotId }[];
}

export interface RelicCraft { id: number; set: number; slot: SlotId; main: string; chance: number; days: number }

export interface RelicOverview {
  relics: KnownRelic[];
  report: { characters: RelicPlan[]; unknown: number[]; relics: JudgedRelic[]; places: FarmPlace[]; crafts: RelicCraft[] };
}

export interface RelicInput { set_id: number; slot: SlotId; rarity: number; level: number; main: string; subs: [string, number][] }

export const api = {
  modesPack: () => callPack<ModesPack>("modes_pack"),
  modesUpdate: (force: boolean) => call<{ status: CatalogueUpdate["status"] }>("modes_update", { force }),
  cartePack: () => callPack<CartePack>("carte_pack"),
  carteUpdate: (force: boolean) => call<{ status: CatalogueUpdate["status"] }>("carte_update", { force }),
  referencePack: () => callPack<ReferencePack>("reference_pack"),
  referenceUpdate: (force: boolean) => call<{ status: CatalogueUpdate["status"] }>("reference_update", { force }),
  ennemisPack: () => callPack<EnemyPack>("ennemis_pack"),
  ennemisUpdate: (force: boolean) => call<{ status: CatalogueUpdate["status"] }>("ennemis_update", { force }),
  /** Points trouvés sur la carte, une entrée par zone. */
  mapFound: (accountId: string) => core<FoundEntry[]>("mode_entries", { accountId, mode: "map" }),
  mapFoundSave: (accountId: string, entry: FoundEntry) => core<string>("mode_entry_save", { accountId, entry }),
  actusPack: (force: boolean) => callPack<ActusPack>("actus_pack", { force }),
  /** Parties, compositions et objectifs notés pour un mode. */
  modeEntries: <T>(accountId: string, mode: ModeId) => core<ModeEntry<T>[]>("mode_entries", { accountId, mode }),
  modeEntrySave: (accountId: string, entry: ModeEntry<object>) => core<string>("mode_entry_save", { accountId, entry }),
  modeEntryDelete: (accountId: string, id: string) => core<void>("mode_entry_delete", { accountId, id }),
  relicsReport: (accountId: string) => work<RelicOverview>("relics_report", { accountId }),
  relicNotes: (accountId: string, characterId: number) => work<[string, RelicFit][]>("relics_notes", { accountId, characterId }),
  relicJudge: (accountId: string, input: RelicInput) => work<JudgedRelic>("relics_judge", { accountId, input }),
  relicAdd: (accountId: string, input: RelicInput) => core<"added" | "updated" | "known">("relics_add", { accountId, input }),
  relicsForget: (accountId: string, ids: string[]) => core<void>("relics_forget", { accountId, ids }),
  relicsWear: (accountId: string, characterId: number, ids: string[]) => core<void>("relics_wear", { accountId, characterId, ids }),

  /** Boss et effets des modes de fin de jeu en cours. */
  combatNow: (accountId: string | null) => core<CombatView>("combat_now", { accountId }),
  combatUpdate: (force: boolean) => call<{ status: "updated" | "up_to_date" | "skipped" }>("combat_update", { force }),
  combatAnalyse: (accountId: string, mode: string, index: number, members: number[]) =>
    work<Report>("combat_analyse", { accountId, mode, index, members }),
  combatLive: (accountId: string, mode: string, index: number, members: number[]) =>
    work<Live>("combat_live", { accountId, mode, index, members }),
  combatAssign: (accountId: string, mode: string) => work<NodePlan[]>("combat_assign", { accountId, mode }),

  appInfo: () => call<AppInfo>("app_info"),
  cataloguePack: () => callPack<Pack>("catalogue_pack"),
  catalogueUpdate: (force: boolean) => call<CatalogueUpdate>("catalogue_update", { force }),

  sheetsPack: () => callPack<SheetPack>("sheets_pack"),
  kitsPack: () => callPack<KitPack>("kits_pack"),
  kitsUpdate: (force: boolean) => call<{ status: CatalogueUpdate["status"] }>("kits_update", { force }),
  /** Ouvre un lien dans le navigateur par défaut. */
  openLink: async (url: string) => {
    if (inTauri) await (await import("@tauri-apps/plugin-opener")).openUrl(url);
    else window.open(url, "_blank", "noopener");
  },
  kitsCompare: (accountId: string) => core<[number, Comparison[]][]>("kits_compare", { accountId }),

  settingGet: (key: string) => core<string | null>("setting_get", { key }),
  settingSet: (key: string, value: string) => core<void>("setting_set", { key, value }),

  accounts: () => core<Account[]>("accounts_list"),
  accountAdd: (uid: string) => core<Account>("account_add", { uid }),
  accountRename: (id: string, nickname: string) => core<void>("account_rename", { id, nickname }),
  accountDelete: (id: string) => core<void>("account_delete", { id }),
  importShowcase: (accountId: string) =>
    call<{ account: Account; report: ShowcaseReport }>("account_import_showcase", { accountId }),

  characters: (accountId: string) => core<OwnedCharacter[]>("characters_list", { accountId }),
  characterSave: (accountId: string, input: CharacterInput) =>
    core<string>("character_save", { accountId, input }),
  characterDelete: (accountId: string, characterId: number) =>
    core<void>("character_delete", { accountId, characterId }),

  screenStatus: () => call<ScreenStatus>("screen_status"),
  liveState: () => call<LiveState>("live_state"),
  liveOpen: () => call<void>("live_open"),
  liveClose: () => call<void>("live_close"),
  screenSamples: () => call<void>("screen_samples"),
  screenTourStart: (what: TourChoice) => call<void>("screen_tour_start", { ...what }),
  screenTourStop: () => call<void>("screen_tour_stop"),
  screenSamplesDir: () => call<string>("screen_samples_dir"),
  screenDiagnostic: () => call<string>("screen_diagnostic"),
  hoyolabStatus: () => call<HoyolabStatus>("hoyolab_status"),
  hoyolabNote: (accountId: string) => call<LiveNote | null>("hoyolab_note", { accountId }),
  hoyolabOpen: (check: boolean, renew = false) => call<void>("hoyolab_open", { check, renew }),
  hoyolabRead: (auto: boolean) => call<void>("hoyolab_read", { auto }),
  hoyolabAuto: (on: boolean) => call<void>("hoyolab_auto", { on }),
  hoyolabDisconnect: () => call<void>("hoyolab_disconnect"),
  hoyolabDiagnostic: () => call<string>("hoyolab_diagnostic"),
  restartAsAdmin: () => call<void>("restart_as_admin"),
  builds: (accountId: string, characterId: number) => core<BuildEntry[]>("builds_list", { accountId, characterId }),
  buildDelete: (accountId: string, id: string) => core<void>("build_delete", { accountId, id }),
  lineups: (accountId: string) => core<SeenLineup[]>("lineups_list", { accountId }),
  lineupDelete: (accountId: string, id: string) => core<void>("lineup_delete", { accountId, id }),
  teams: (accountId: string) => core<SavedTeam[]>("teams_list", { accountId }),
  teamSave: (accountId: string, team: SavedTeam) => core<string>("team_save", { accountId, team }),
  teamDelete: (accountId: string, id: string) => core<void>("team_delete", { accountId, id }),
  endgame: (accountId: string) => core<EndgameRun[]>("endgame_list", { accountId }),
  endgameSave: (accountId: string, run: EndgameRun) => core<string>("endgame_save", { accountId, run }),
  endgameDelete: (accountId: string, id: string) => core<void>("endgame_delete", { accountId, id }),

  warpsImport: (path: string) => call<WarpImport[]>("warps_import", { path }),
  warps: (accountId: string) => core<{ stats: PoolStats[]; pulls: Pull[] }>("warps_get", { accountId }),

  warpsBanners: (accountId: string | null) => core<Banner[]>("warps_banners", { accountId }),
  warpsPlan: (start: Counters, goals: { pool: Pool; copies: number; budget: number }[]) => work<PlanOdds>("warps_plan", { start, goals }),
  warpsExport: (accountId: string, path: string) => call<number>("warps_export", { accountId, path }),
  /** `found` reçoit chaque résultat dès qu'il est prêt ; sans gain, le personnage n'est pas simulé. */
  combatGains: async (accountId: string, mode: string, candidates: { character: number; cone: number | null }[], found: (g: CandidateGain) => void) => {
    const args = { accountId, mode, candidates };
    if (inTauri) {
      const { Channel } = await import("@tauri-apps/api/core");
      return call<void>("combat_gains", { ...args, found: new Channel<CandidateGain>(found) });
    }
    // Version web et faux cœur : tout arrive à la fin du mode.
    (await work<CandidateGain[]>("combat_gains", args)).forEach(found);
  },
  suiviPack: () => callPack<SuiviPack>("suivi_pack"),
  suiviUpdate: (force: boolean) => call<{ status: CatalogueUpdate["status"] }>("suivi_update", { force }),

  achievements: (accountId: string) => core<[number, number][]>("achievements_get", { accountId }),
  achievementsSet: (accountId: string, ids: number[], done: boolean) =>
    core<void>("achievements_set", { accountId, ids, done }),

  /** Écrit une image PNG créée par l'app. Les octets passent bruts, sans détour par du texte. */
  imageWrite: async (path: string, png: Uint8Array) => {
    const { invoke } = await import("@tauri-apps/api/core");
    try {
      await invoke("image_write", png, { headers: { path: encodeURIComponent(path) } });
    } catch (e) {
      throw new Error(typeof e === "string" ? e : String(e));
    }
  },
  /** Du PC à l'iPhone : tout ce qu'il faut envoyer, en texte. */
  transferPack: () => core<string>("transfer_pack"),
  /** Quelque chose a été noté ici depuis le dernier envoi reçu. */
  transferTouched: () => core<boolean>("transfer_touched"),
  backupSave: (path: string) => call<void>("backup_save", { path }),
  /** Remplace toutes les données ; renvoie la copie gardée de celles d'avant. */
  backupRestore: (path: string) => call<string>("backup_restore", { path }),
  textWrite: (path: string, contents: string) => call<void>("text_file_write", { path, contents }),
  textRead: (path: string) => call<string>("text_file_read", { path }),
};
