// Accès au cœur Rust. Chaque fonction correspond à une commande Tauri.
// En développement dans un simple navigateur, un faux cœur prend le relais
// (voir mock.ts) pour pouvoir travailler l'interface sans l'app.

import type { Comparison, KitPack, Pack, PackInfo, SheetPack } from "./types";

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

export interface OwnedCharacter {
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
export interface BuildData {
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
}

/** Équipe vue en jeu. */
export interface SeenLineup {
  id: string;
  characters: number[];
  first_at: number;
  last_at: number;
}

export interface ScreenStatus {
  supported: boolean;
  phase: "off" | "loading" | "no_game" | "hidden" | "black" | "watching" | "error";
  message: string | null;
  character_id: number | null;
  last_character: number | null;
  parts: string[];
  needs_summary: boolean;
  account_id: string | null;
  unknown_uid: string | null;
  unknown_name: { name: string; path: string } | null;
  samples_left: number;
  tour: {
    running: boolean;
    started: boolean;
    characters: number;
    end: "finished" | "no_sheet" | "no_response" | "lost" | "user" | "not_in_front" | "failed" | null;
  } | null;
}

export interface CharacterInput {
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

export type Pool = "character" | "light_cone" | "standard" | "departure" | "other";

export interface FiveStar {
  item_id: number;
  name: string;
  time: string;
  pity: number;
  lost_fifty_fifty: boolean;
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
  average_pity: number;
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

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

type Invoke = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;

let invokeImpl: Invoke | null = null;

async function getInvoke(): Promise<Invoke> {
  if (invokeImpl) return invokeImpl;
  if (inTauri) {
    const core = await import("@tauri-apps/api/core");
    invokeImpl = core.invoke as Invoke;
  } else if (import.meta.env.DEV) {
    const mock = await import("./mock");
    invokeImpl = mock.invoke as Invoke;
  } else {
    throw new Error("The Station doit être lancée comme application.");
  }
  return invokeImpl;
}

/** Appelle une commande ; les erreurs du cœur arrivent sous forme de message. */
async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const invoke = await getInvoke();
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === "string" ? e : e instanceof Error ? e.message : String(e));
  }
}

/** Paquet envoyé en JSON brut par le cœur (déjà un objet avec le faux cœur). */
async function callPack<T>(cmd: string): Promise<T> {
  const raw = await call<ArrayBuffer | T>(cmd);
  return raw instanceof ArrayBuffer ? (JSON.parse(new TextDecoder().decode(raw)) as T) : raw;
}

export const api = {
  appInfo: () => call<AppInfo>("app_info"),
  cataloguePack: () => callPack<Pack>("catalogue_pack"),
  catalogueUpdate: (force: boolean) => call<CatalogueUpdate>("catalogue_update", { force }),

  sheetsPack: () => callPack<SheetPack>("sheets_pack"),
  kitsPack: () => callPack<KitPack>("kits_pack"),
  kitsUpdate: (force: boolean) => call<{ status: CatalogueUpdate["status"]; info: KitPack["info"] }>("kits_update", { force }),
  /** Ouvre un lien dans le navigateur par défaut. */
  openLink: async (url: string) => {
    if (inTauri) await (await import("@tauri-apps/plugin-opener")).openUrl(url);
    else window.open(url, "_blank", "noopener");
  },
  kitsCompare: (accountId: string) => call<[number, Comparison[]][]>("kits_compare", { accountId }),

  settingGet: (key: string) => call<string | null>("setting_get", { key }),
  settingSet: (key: string, value: string) => call<void>("setting_set", { key, value }),

  accounts: () => call<Account[]>("accounts_list"),
  accountAdd: (uid: string) => call<Account>("account_add", { uid }),
  accountRename: (id: string, nickname: string) => call<void>("account_rename", { id, nickname }),
  accountDelete: (id: string) => call<void>("account_delete", { id }),
  importShowcase: (accountId: string) =>
    call<{ account: Account; report: ShowcaseReport }>("account_import_showcase", { accountId }),

  characters: (accountId: string) => call<OwnedCharacter[]>("characters_list", { accountId }),
  characterSave: (accountId: string, input: CharacterInput) =>
    call<string>("character_save", { accountId, input }),
  characterDelete: (accountId: string, characterId: number) =>
    call<void>("character_delete", { accountId, characterId }),

  screenStatus: () => call<ScreenStatus>("screen_status"),
  screenSamples: () => call<void>("screen_samples"),
  screenTourStart: (minLevel: number) => call<void>("screen_tour_start", { minLevel }),
  screenTourStop: () => call<void>("screen_tour_stop"),
  screenSamplesDir: () => call<string>("screen_samples_dir"),
  builds: (accountId: string, characterId: number) => call<BuildEntry[]>("builds_list", { accountId, characterId }),
  buildDelete: (accountId: string, id: string) => call<void>("build_delete", { accountId, id }),
  lineups: (accountId: string) => call<SeenLineup[]>("lineups_list", { accountId }),
  lineupDelete: (accountId: string, id: string) => call<void>("lineup_delete", { accountId, id }),
  endgame: (accountId: string) => call<EndgameRun[]>("endgame_list", { accountId }),
  endgameSave: (accountId: string, run: EndgameRun) => call<string>("endgame_save", { accountId, run }),
  endgameDelete: (accountId: string, id: string) => call<void>("endgame_delete", { accountId, id }),

  warpsImport: (path: string) => call<WarpImport[]>("warps_import", { path }),
  warps: (accountId: string) => call<{ stats: PoolStats[]; pulls: Pull[] }>("warps_get", { accountId }),

  achievements: (accountId: string) => call<[number, number][]>("achievements_get", { accountId }),
  achievementsSet: (accountId: string, ids: number[], done: boolean) =>
    call<void>("achievements_set", { accountId, ids, done }),

  backupSave: (path: string) => call<void>("backup_save", { path }),
  textWrite: (path: string, contents: string) => call<void>("text_file_write", { path, contents }),
  textRead: (path: string) => call<string>("text_file_read", { path }),
};
