// Faux cœur pour développer l'interface dans un navigateur, sans l'app.
// N'est jamais inclus dans l'app livrée (chargé seulement en développement).

import packRaw from "../../../src-tauri/catalogue/fr.json?raw";
import kitsRaw from "../../../src-tauri/catalogue/kits.json?raw";
import complementRaw from "../../../src-tauri/catalogue/complement.json?raw";
import suiviRaw from "../../../src-tauri/catalogue/suivi.json?raw";
import type { Account, BuildEntry, EndgameRun, HoyolabStatus, SavedTeam, LiveNote, ScreenStatus, OwnedCharacter, Pull, PoolStats, Pool, Banner } from "./api";
import type { CartePack } from "./carte";
import type { Board, LiveState, OwnedUnit, ShopCard } from "./live";
import type { ModeEntry } from "./modes";
import type { Comparison, KitPack, Pack, SuiviPack } from "./types";

const pack: Pack = JSON.parse(packRaw);
// Comme dans l'app : le complément n'ajoute que ce qui manque.
const complement = JSON.parse(complementRaw);
const addMissing = (list: { id: number }[], extra: { id: number }[]) => list.push(...extra.filter((x) => !list.some((y) => y.id === x.id)));
for (const k of ["characters", "light_cones", "relic_sets", "relics", "achievements"] as const) addMissing(pack[k], complement.catalogue[k]);
const kits: KitPack = JSON.parse(kitsRaw);
const now = () => Math.floor(Date.now() / 1000);
const team = (name: string, characters: number[], more: Partial<SavedTeam> = {}): SavedTeam => ({
  id: crypto.randomUUID(), name, game_slot: null, game_name: "", characters, note: "", favorite: false, created_at: now() - 86400, source: "manuel", updated_at: now() - 3600, ...more,
});
let teams: SavedTeam[] = [
  team("Rupture de Luciole", [1310, 1225, 1303, 1301], { favorite: true, note: "Lancer l'ultime de Ruan Mei avant celui de Luciole." }),
  team("", [1003, 1005, 1006, 1004], { game_slot: 1, game_name: "Team 1", source: "ecran" }),
  team("", [1005, 1006], { game_slot: 3, game_name: "Boss", source: "ecran" }),
];
const settings = new Map<string, string>();
const accounts: Account[] = [];
const characters = new Map<string, OwnedCharacter[]>();
const achievements = new Map<string, Map<number, number>>();
const pulls = new Map<string, Pull[]>();

function makeAccount(uid: string): Account {
  return {
    id: crypto.randomUUID(),
    uid,
    server: uid.startsWith("7") ? "Europe" : "Autre",
    nickname: "",
    level: 0,
    world_level: 0,
    signature: "",
    achievement_count: 0,
    character_count: 0,
    showcase_at: null,
    showcase_next_at: null,
    created_at: now(),
    updated_at: now(),
  };
}

function sampleCharacters(): OwnedCharacter[] {
  const fives = pack.characters.filter((c) => c.rarity === 5);
  const picks = [...fives.slice(0, 5), fives.find((c) => c.id === 1308)!];
  return picks.map((c, i) => {
    const lc = pack.light_cones.find((l) => l.path === c.path && l.rarity === 5);
    const relics = pack.relics
      .filter((r) => r.rarity === 5 && r.set_id === pack.relic_sets[i % 10].id)
      .slice(0, 4)
      .concat(pack.relics.filter((r) => r.rarity === 5 && r.set_id === 301 + i).slice(0, 2));
    return {
      id: crypto.randomUUID(),
      character_id: c.id,
      level: 80,
      promotion: 6,
      eidolon: c.id === 1308 ? 1 : i % 3,
      ...(c.id === 1308 ? { ex_eidolon: true } : c.id === 1005 ? { novaflare: false } : {}),
      light_cone: lc ? { id: lc.id, level: 80, promotion: 6, superimposition: 1 + (i % 2) } : null,
      traces: i === 0 ? [[c.id * 1000 + 1, 6], [c.id * 1000 + 2, 10], [c.id * 1000 + 3, 10], [c.id * 1000 + 4, 8]] : [],
      relics: relics.map((r, j) => ({
        id: crypto.randomUUID(),
        piece_id: r.id,
        set_id: r.set_id,
        slot: r.slot,
        rarity: 5,
        level: 15,
        main: j === 0 ? { property: "HPDelta", value: 705.6 } : j === 1 ? { property: "AttackDelta", value: 352.8 } : { property: "CriticalDamageBase", value: 0.648 },
        subs: [
          { property: "CriticalChanceBase", value: 0.0907, rolls: 3, steps: 2, },
          { property: "SpeedDelta", value: 6.9, rolls: 3, steps: 1 },
          { property: "AttackAddedRatio", value: 0.0432, rolls: 1, steps: 2 },
          { property: "BreakDamageAddedRatioBase", value: 0.0648, rolls: 1, steps: 0 },
        ],
        source: "enka",
      })),
      source: i === 0 ? "ecran" : "enka",
      updated_at: now(),
      stats: i === 0 ? { MaxHP: 3025, Attack: 2968, Defence: 1101, Speed: 134, CriticalChance: 0.811, CriticalDamage: 1.802, SPRatio: 1.194 } : null,
      stats_at: i === 0 ? now() : null,
    };
  });
}

/** Exemple de comparaison, au format du cœur. Les chiffres sont fictifs. */
function sampleComparison(o: OwnedCharacter): [number, Comparison[]] | null {
  const k = kits.characters.find((c) => c.id === o.character_id);
  if (!k) return null;
  return [
    o.character_id,
    k.kits.map((kit, i) => ({
      tier: kit.tier,
      progress: 82 - i * 17,
      improvements: [
        { kind: "trace", index: 2, from: 5, to: kit.goals.skills, effort: "materials", points: 4 },
        { kind: "main_stat", slot: "body", from: "HPAddedRatio", to: kit.mains.body, effort: "farm", points: 6 },
        { kind: "set", planar: false, to: kit.sets[0], have: 2, need: 4, effort: "farm", points: 5 },
        { kind: "cone", from: o.light_cone?.id ?? null, to: kit.cones, effort: "cone", points: 4.2 },
        { kind: "relic_level", slot: "head", from: 9, to: kit.goals.relic_level, effort: "materials", points: 1.2 },
        { kind: "sub_stats", slot: "feet", rolls: 1.6, goal: kit.goals.rolls, effort: "farm", points: 0.9 },
      ],
      relics: [],
      relics_known: o.relics.length > 0,
      traces_known: true,
    })),
  ];
}

// `?hoyolab=expired-tools` : succès et vœux à rouvrir.
// `?hoyolab=1` : connecté ; `?hoyolab=check` : connecté, avec ce problème.
const asked = new URLSearchParams(location.search).get("hoyolab");
let hoyolab: HoyolabStatus = {
  supported: true, connected: !!asked, waiting: false, reading: asked === "reading", step: asked === "reading" ? "tools" : "", auto: true, tools: asked !== "expired-tools", renew: false, read_at: now() - 2 * 3600, next_at: 0,
  problem: asked && asked !== "1" && asked !== "expired-tools" && asked !== "reading" ? asked : null, report: { added: 6, updated: 31, runs: 8, skipped: 0, achievements: 14, warps: 3, chests: 27, missing: [] },
};
const liveNote = (): LiveNote => ({
  at: now() - 2 * 3600, energy: 143, energy_max: 300, full_at: now() - 2 * 3600 + 157 * 360, reserve: 420, daily: 300, daily_max: 500, echoes: 1, echoes_max: 3,
  universe: 0, universe_max: 0, expeditions: [now() - 600, now() + 7200, now() + 7200, now() + 9000], expeditions_max: 4,
});

/** Partie inventée : « ?partie=vide » l'éteint, « ?partie=fermee » cache la boutique. */
let live = location.hash === "#aide";
function liveState(): LiveState {
  const asked = new URLSearchParams(location.search).get("partie");
  const own = (unit: number, cost: number, stars: number, row: OwnedUnit["row"]): OwnedUnit => ({ unit, cost, stars, row });
  const card = (unit: number, price: number): ShopCard => ({ kind: "unit", unit, price });
  const open = asked !== "fermee";
  const board: Board = {
    phase: [2, 4], level: 7, exp: [20, 52], gold: 63, interest: 5, health: 74,
    refresh: open ? { free: false, count: 2 } : null,
    odds: open ? [19, 30, 40, 10, 1] : null,
    shop: open ? [card(131002, 2), card(140702, 3), card(132102, 3), { kind: "other", name: "Surprise Midnight Magic", price: 3 }, { kind: "empty" }] : null,
    units: [
      own(131002, 2, 1, "front"), own(131502, 1, 2, "front"), own(122502, 1, 2, "front"), own(130802, 4, 1, "front"),
      own(131702, 3, 1, "back"), own(130702, 1, 2, "back"),
      own(131002, 2, 1, "bench"), own(140902, 4, 1, "bench"), own(122402, 1, 1, "bench"),
    ],
  };
  return { open: live, board: live && asked !== "vide" ? board : null };
}

const screenStatus = (): ScreenStatus => ({
  supported: true, elevated: false, phase: settings.get("screen.enabled") === "1" ? "watching" : "off", message: null,
  character_id: pack.characters[0].id, last_character: pack.characters.find((c) => c.rarity === 5)!.id,
  parts: ["summary", "light_cone", "relic:head", "relic:hands"], needs_summary: false,
  account_id: accounts[0]?.id ?? null, unknown_uid: null, unknown_name: null, samples_left: 0, achievements: 12, bag: 4, image: [3840, 2160],
  tour: {
    running: false, started: true, characters: 14, skipped: 3, complete: 9, teams: 6, teams_missed: [], page: "characters", end: "user", at: [pack.characters[2].id, "relics"],
    missed: [{ character_id: pack.characters[1].id, parts: ["traces", "relic:rope"] }],
  },
});

function sampleBuilds(o: OwnedCharacter): BuildEntry[] {
  const data = { level: o.level, eidolon: o.eidolon, light_cone: o.light_cone, traces: o.traces, relics: o.relics, stats: o.stats };
  const older = { ...data, level: 70, relics: o.relics.map((r, i) => (i === 0 ? { ...r, level: 9 } : r)), stats: o.stats && { ...o.stats, Speed: 121, CriticalChance: 0.702 } };
  const first = { ...older, light_cone: null, relics: older.relics.slice(0, 4), stats: null };
  return [
    { id: "3", started_at: now() - 600, updated_at: now() - 60, source: "ecran", data },
    { id: "2", started_at: now() - 5 * 86400, updated_at: now() - 5 * 86400, source: "ecran", data: older },
    { id: "1", started_at: now() - 20 * 86400, updated_at: now() - 20 * 86400, source: "enka", data: first },
  ];
}

let modeEntries: { account: string; entry: ModeEntry }[] = [];

let runs: EndgameRun[] = [
  { id: "a", at: now() - 3600, source: "ecran", checked: false, mode: "pure_fiction", success: true, stage: 4, cycles: null, score: 38452, nodes: [20000, 18452], stars: null, teams: [[1310, 1225, 1303, 1301], [1006, 1213, 1203, 1208]] },
  { id: "b", at: now() - 9 * 86400, source: "manuel", checked: true, mode: "memory_of_chaos", success: true, stage: 12, cycles: 7, score: null, nodes: [3, 4], stars: 3, teams: [] },
  { id: "c", at: now() - 40 * 86400, source: "manuel", checked: true, mode: "memory_of_chaos", success: true, stage: 12, cycles: 9, score: null, nodes: [5, 4], stars: 3, teams: [] },
];

function samplePulls(): Pull[] {
  const out: Pull[] = [];
  let id = 1700000000000000000n;
  const fours = pack.characters.filter((c) => c.rarity === 4);
  const fives = pack.characters.filter((c) => c.rarity === 5);
  for (const [type, n] of [[11, 143], [12, 61], [1, 52]] as const) {
    for (let i = 1; i <= n; i++) {
      id += 1n;
      const rank = i % 74 === 0 ? 5 : i % 9 === 0 ? 4 : 3;
      const item = rank === 5 ? (i === 74 && type === 11 ? { id: 1107, name: "Clara" } : fives[i % fives.length]) : rank === 4 ? fours[i % fours.length] : { id: 20000, name: "Flèches" };
      out.push({ id: id.toString(), gacha_type: type, gacha_id: "1", item_id: item.id, name: item.name, item_type: "Personnage", rank, time: `2026-0${1 + (i % 9)}-1${i % 9} 12:00:00` });
    }
  }
  return out;
}

function poolOf(t: number): Pool {
  if (t === 11 || t === 21) return "character";
  if (t === 12 || t === 22) return "light_cone";
  if (t === 1) return "standard";
  if (t === 2) return "departure";
  return "other";
}

const poolWithFeatured = (p: Pool) => p !== "standard" && p !== "departure" && p !== "other";
const suivi: SuiviPack = JSON.parse(suiviRaw);

/** Dates du calendrier, ramenées autour d'aujourd'hui pour que l'exemple reste vivant. */
function sampleBanners(): Banner[] {
  const raw = (JSON.parse(suiviRaw) as { banners: (Omit<Banner, "begin" | "end"> & { begin: [number, boolean]; end: [number, boolean] })[] }).banners;
  const shift = now() - Math.min(...raw.map((b) => b.begin[0])) - 86400;
  return raw.map((b) => ({ ...b, begin: b.begin[0] + shift, end: b.end[0] + shift }));
}

function stats(list: Pull[]): PoolStats[] {
  const map = new Map<Pool, PoolStats>();
  for (const p of list) {
    const pool = poolOf(p.gacha_type);
    let s = map.get(pool);
    if (!s) {
      s = { pool, total: 0, pity5: 0, pity4: 0, hard_pity: pool === "light_cone" ? 80 : pool === "departure" ? 50 : 90, guaranteed: false, five_stars: [], four_star_count: 0, four_stars_known: true, average_pity: 0, fifty_played: 0, fifty_won: 0, luck: null, first_time: p.time, last_time: p.time };
      map.set(pool, s);
    }
    s.total++; s.pity5++; s.pity4++; s.last_time = p.time;
    if (p.rank === 5) {
      const lost = (pool === "character" || pool === "light_cone") && [1003, 1004, 1101, 1104, 1107, 1209, 1211].includes(p.item_id);
      s.five_stars.push({ item_id: p.item_id, name: p.name, time: p.time, pity: s.pity5, lost_fifty_fifty: lost, was_guaranteed: s.guaranteed && !lost });
      if (!s.guaranteed && poolWithFeatured(pool)) { s.fifty_played++; if (!lost) s.fifty_won++; }
      s.guaranteed = lost; s.pity5 = 0; s.pity4 = 0;
    } else if (p.rank === 4) { s.four_star_count++; s.pity4 = 0; }
  }
  for (const s of map.values()) if (s.five_stars.length) {
    s.average_pity = s.five_stars.reduce((a, f) => a + f.pity, 0) / s.five_stars.length;
    s.luck = s.pool === "departure" ? null : 0.38;
  }
  return [...map.values()];
}

export async function invoke(cmd: string, a: Record<string, any> = {}): Promise<unknown> {
  await new Promise((r) => setTimeout(r, 60));
  switch (cmd) {
    case "app_info":
      return { version: "0.2.0-dev", data_dir: "(navigateur)", schema_version: 1, catalogue: pack.info, catalogue_from_disk: false };
    case "catalogue_pack":
      return pack;
    case "catalogue_update":
      return { status: "up_to_date", info: pack.info };
    case "sheets_pack": {
      const sheets = JSON.parse((await import("../../../src-tauri/catalogue/fiches.json?raw")).default);
      for (const k of ["characters", "cones", "items"]) addMissing(sheets[k], complement.sheets[k]);
      for (const c of sheets.characters) if (complement.sheets.ex[c.id]) c.ex = complement.sheets.ex[c.id];
      return sheets;
    }
    case "kits_pack":
      return kits;
    case "kits_update":
      return { status: "up_to_date", info: kits.info };
    case "kits_compare":
      return (characters.get(a.accountId) ?? []).map(sampleComparison).filter(Boolean);
    case "combat_now":
    case "combat_assign":
    case "combat_analyse": {
      // Vrais résultats du cœur, enregistrés par le test « exemple_interface ».
      const all = (await import("./mock-combat.json")).default as any;
      if (cmd === "combat_assign") return new Promise((r) => setTimeout(() => r(all.plans[a.mode]), 900));
      if (cmd === "combat_analyse") return new Promise((r) => setTimeout(() => r(all.report), 900));
      const later = now() - all.at;
      return { ...all.now, modes: all.now.modes.map((m: any) => ({ ...m, end: m.end && m.end + later })) };
    }
    case "combat_live":
      return new Promise((r) => setTimeout(() => void import("./mock-live.json").then((m) => r(m.default)), 400));
    case "relics_report":
    case "relics_judge": {
      // Vrais résultats du cœur, enregistrés par le test « exemple_reliques ».
      const all = (await import("./mock-relics.json")).default as any;
      await new Promise((r) => setTimeout(r, 500));
      if (cmd === "relics_judge") return all.judged;
      if (characters.get(a.accountId)?.length) return all.overview;
      return { relics: [], report: { characters: [], unknown: [], relics: [], places: [], crafts: [] } };
    }
    case "relics_notes": {
      const o = (characters.get(a.accountId) ?? []).find((c) => c.character_id === a.characterId);
      return (o?.relics ?? []).map((r, i) => [r.id, { id: a.characterId, note: 34 + i * 11, full: 34 + i * 11, main_ok: i !== 2, set_ok: i !== 3, chance: 1 }]);
    }
    case "relics_add":
      return "added";
    case "combat_update":
      return { status: "up_to_date" };
    case "modes_pack":
      return JSON.parse((await import("../../../src-tauri/catalogue/modes.json?raw")).default);
    case "actus_pack":
      return JSON.parse((await import("../../../src-tauri/catalogue/actus.json?raw")).default);
    case "carte_pack":
      return JSON.parse((await import("../../../src-tauri/catalogue/carte.json?raw")).default);
    case "reference_pack":
      return JSON.parse((await import("../../../src-tauri/catalogue/reference.json?raw")).default);
    case "ennemis_pack":
      return JSON.parse((await import("../../../src-tauri/catalogue/ennemis.json?raw")).default);
    case "reference_update":
    case "ennemis_update":
    case "carte_update":
    case "modes_update":
      return { status: "up_to_date" };
    case "mode_entries":
      return modeEntries.filter((e) => e.account === a.accountId && e.entry.mode === a.mode).map((e) => structuredClone(e.entry)).sort((x, y) => y.at - x.at);
    case "mode_entry_save": {
      const entry = { ...a.entry, id: a.entry.id || crypto.randomUUID(), at: a.entry.at || now() };
      modeEntries = [...modeEntries.filter((e) => e.entry.id !== entry.id), { account: a.accountId, entry }];
      return entry.id;
    }
    case "mode_entry_delete":
      modeEntries = modeEntries.filter((e) => e.entry.id !== a.id);
      return null;
    case "setting_get":
      // `?hoyolab=1` : des coffres lus dans toutes les zones, une sur trois pas finie.
      if (asked && a.key.startsWith("map.chests.")) {
        const { worlds }: CartePack = JSON.parse((await import("../../../src-tauri/catalogue/carte.json?raw")).default);
        const zones = worlds.flatMap((w) => w.zones).filter((z) => z.chests);
        return JSON.stringify({ at: now() - 2 * 3600, zones: Object.fromEntries(zones.map((z, i) => [z.id, [z.chests - (i % 3 ? 0 : 1 + (i % 4)), z.chests]])) });
      }
      return settings.get(a.key) ?? null;
    case "setting_set":
      settings.set(a.key, a.value);
      return null;
    case "transfer_pack":
      return crypto.getRandomValues(new Uint8Array(30_000)).join("");
    case "transfer_touched":
      return false;
    case "accounts_list":
      return accounts;
    case "account_add": {
      if (!/^\d{9,10}$/.test(a.uid)) throw "un UID se compose de 9 ou 10 chiffres";
      let acc = accounts.find((x) => x.uid === a.uid);
      if (!acc) { acc = makeAccount(a.uid); accounts.push(acc); }
      return acc;
    }
    case "account_rename": {
      const acc = accounts.find((x) => x.id === a.id)!; acc.nickname = a.nickname; return null;
    }
    case "account_delete":
      accounts.splice(accounts.findIndex((x) => x.id === a.id), 1); return null;
    case "account_import_showcase": {
      const acc = accounts.find((x) => x.id === a.accountId)!;
      Object.assign(acc, { nickname: "Voyageur", level: 70, world_level: 6, signature: "En route !", achievement_count: 812, character_count: 64, showcase_at: now(), showcase_next_at: now() + 60 });
      const list = sampleCharacters();
      characters.set(acc.id, list);
      return { account: acc, report: { added: list.length, updated: 0, relics: list.length * 6, skipped: 0 } };
    }
    case "characters_list":
      return characters.get(a.accountId) ?? [];
    case "character_save": {
      const list = characters.get(a.accountId) ?? [];
      const i = list.findIndex((c) => c.character_id === a.input.character_id);
      const c: OwnedCharacter = { id: crypto.randomUUID(), character_id: a.input.character_id, level: a.input.level, promotion: 0, eidolon: a.input.eidolon, ex_eidolon: a.input.ex_eidolon, novaflare: a.input.novaflare, light_cone: a.input.light_cone, traces: [], relics: i >= 0 ? list[i].relics : [], source: "manuel", updated_at: now(), stats: null, stats_at: null };
      if (i >= 0) list[i] = c; else list.push(c);
      characters.set(a.accountId, list);
      return c.id;
    }
    case "character_delete": {
      const list = characters.get(a.accountId) ?? [];
      characters.set(a.accountId, list.filter((c) => c.character_id !== a.characterId));
      return null;
    }
    case "hoyolab_status":
      return hoyolab;
    case "hoyolab_note":
      return liveNote();
    case "hoyolab_disconnect":
      hoyolab = { ...hoyolab, connected: false, problem: null, report: null };
      return null;
    case "hoyolab_diagnostic":
      return "The Station (démonstration), HoYoLAB";
    case "screen_diagnostic":
      return "The Station (démonstration)\nOnglet Relics\n  panneau : …";
    case "live_state":
      return liveState();
    case "live_open":
    case "live_close":
      live = cmd === "live_open";
      return null;
    case "screen_status":
      return screenStatus();
    case "builds_list": {
      const o = (characters.get(a.accountId) ?? []).find((c) => c.character_id === a.characterId);
      return o ? sampleBuilds(o) : [];
    }
    case "lineups_list":
      return [
        { id: "x", characters: [1006, 1213, 1203, 1208], first_at: now() - 86400, last_at: now() - 1800 },
        { id: "y", characters: [1310, 1225, 1303, 1301], first_at: now() - 9 * 86400, last_at: now() - 7200 },
        { id: "z", characters: [1003, 1005, 1006, 1004], first_at: now() - 9 * 86400, last_at: now() - 5 * 86400 },
      ];
    case "teams_list":
      return [...teams].sort((x, y) => Number(y.favorite) - Number(x.favorite) || (x.game_slot ?? 100) - (y.game_slot ?? 100) || y.created_at - x.created_at);
    case "team_save": {
      const team = { ...a.team, id: a.team.id || crypto.randomUUID(), created_at: a.team.created_at || now(), updated_at: now() };
      teams = [...teams.filter((t) => t.id !== team.id), team];
      return team.id;
    }
    case "team_delete":
      teams = teams.filter((t) => t.id !== a.id);
      return null;
    case "endgame_list":
      return [...runs].sort((x, y) => y.at - x.at);
    case "endgame_save": {
      const run = { ...a.run, id: a.run.id || crypto.randomUUID(), at: a.run.at || now(), checked: true };
      runs = [...runs.filter((r) => r.id !== run.id), run];
      return run.id;
    }
    case "endgame_delete":
      runs = runs.filter((r) => r.id !== a.id);
      return null;
    case "warps_import": {
      let acc = accounts[0] ?? makeAccount("700000001");
      if (!accounts.length) accounts.push(acc);
      const list = samplePulls();
      pulls.set(acc.id, list);
      return [{ uid: acc.uid, format: "SRGF", account: acc, report: { added: list.length, already_known: 0 } }];
    }
    case "warps_get": {
      const list = pulls.get(a.accountId) ?? [];
      return { stats: stats(list), pulls: list };
    }
    case "suivi_pack":
      return suivi;
    case "suivi_update":
      return { status: "up_to_date" };
    case "warps_banners":
      return sampleBanners();
    case "warps_export":
      return (pulls.get(a.accountId) ?? []).length;
    case "warps_plan": {
      // Chiffres fictifs, seulement pour voir l'écran : le vrai calcul est dans odds.rs.
      let before = 0;
      const goals = a.goals.map((g: any) => {
        const mean = (g.pool === "light_cone" ? 65 : 90) * g.copies;
        const odds = (n: number) => Math.min(1, Math.max(0, n / (2 * mean)));
        const r = { chance: odds(g.budget - before), alone: odds(g.budget), half: mean, most: Math.round(mean * 1.7), worst: (g.pool === "light_cone" ? 160 : 180) * g.copies };
        before += mean;
        return r;
      });
      return { goals, all: Math.min(1, ...goals.map((g: any) => g.chance)), left: Math.max(0, Math.max(...a.goals.map((g: any) => g.budget)) - before) };
    }
    case "combat_gains":
      // Gains fictifs, comme ci-dessus.
      await new Promise((r) => setTimeout(r, 500));
      return a.candidates.map((c: any) => {
        const x = ((c.character * 37 + a.mode.charCodeAt(0) * 11) % 40) / 100;
        const gain = { ...c, gain: x + (c.cone ? 0.06 : 0), opened: c.character % 9 === 0 ? 1 : 0, used: x > 0, nodes: [{ before: 900, after: 900 * (1 - x), team: [c.character, 1303, 1217, 1208] }] };
        return { ...c, gain: c.character < 1514 ? gain : null };
      });
    case "achievements_get":
      return [...(achievements.get(a.accountId) ?? new Map()).entries()];
    case "achievements_set": {
      const m = achievements.get(a.accountId) ?? new Map<number, number>();
      for (const id of a.ids) a.done ? m.set(id, now()) : m.delete(id);
      achievements.set(a.accountId, m);
      return null;
    }
    default:
      return null;
  }
}
