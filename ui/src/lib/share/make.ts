// Fabrique les instantanés à partager à partir des données du joueur, et
// relit ceux qu'on reçoit.

import type { BuildData, CombatNode, EndgameRun, ModeView, OwnedCharacter, Report } from "../api";
import { api } from "../api";
import { characterName, endgameNames, runOutcome } from "../format";
import { duration, modeNames } from "../simulation.svelte";
import { app, catalogue } from "../store.svelte";
import { decode, type SharedBuild, type Snapshot } from "./snapshot";

const base = () => ({ at: Math.floor(Date.now() / 1000), by: "" });
const nameOf = (id: number) => characterName(catalogue.characters.get(id));

export const buildData = (o: OwnedCharacter): BuildData => ({
  level: o.level, eidolon: o.eidolon, ex_eidolon: o.ex_eidolon, novaflare: o.novaflare, light_cone: o.light_cone, traces: o.traces,
  relics: o.relics.map(({ piece_id, set_id, slot, rarity, level, main, subs }) => ({ piece_id, set_id, slot, rarity, level, main, subs })),
  stats: o.stats,
});

export const fromBuild = (o: OwnedCharacter): Snapshot => ({ ...base(), kind: "build", build: { character: o.character_id, data: buildData(o) } });

/** Équipe, avec le build de chaque personnage que le joueur possède dans l'app. */
export async function fromTeam(ids: number[]): Promise<Snapshot> {
  const acc = app.account;
  const owned = acc ? await api.characters(acc.id) : [];
  const builds: SharedBuild[] = ids.map((character) => {
    const o = owned.find((x) => x.character_id === character);
    return { character, data: o ? buildData(o) : null };
  });
  return { ...base(), kind: "team", builds };
}

export const fromRun = (r: EndgameRun): Snapshot => ({
  ...base(), kind: "run", mode: r.mode, date: r.at, success: r.success, stage: r.stage, cycles: r.cycles, score: r.score, stars: r.stars,
  nodes: [...r.nodes], teams: r.teams.map((t) => [...t]),
});

export function fromSimulation(view: ModeView, index: number, node: CombatNode, report: Report): Snapshot {
  const bosses = node.waves.flat().filter((f) => f.rank === 2);
  const names = [...new Set((bosses.length ? bosses : node.waves.flat().filter((f) => f.rank === 1)).map((f) => f.name))];
  const tenth = (x: number) => Math.round(Math.min(x, 99999) * 10) / 10;
  return {
    ...base(), kind: "sim", mode: view.mode, event: view.id, node: index, title: view.name, fight: node.name,
    boss: bosses.slice(0, 4).map((f) => f.id), bossName: new Intl.ListFormat("fr-FR").format(names.slice(0, 2)).slice(0, 80),
    team: report.allies.map((a) => a.id), shares: report.allies.map((a) => Math.round(Math.max(0, Math.min(1, a.share)) * 1000) / 1000),
    clear: tenth(report.clear), goal: tenth(report.goal), best: tenth(report.best), worst: tenth(report.worst), first: tenth(node.first),
    choice: (node.choices.find((c) => c.id === report.choice)?.name ?? "").slice(0, 80),
    assumed: report.allies.filter((a) => a.assumed).map((a) => a.id),
  };
}

/** Un meilleur résultat : l'étage, puis le score ou le nombre de cycles, puis les étoiles. */
const better = (a: EndgameRun, b: EndgameRun) =>
  (a.stage ?? 0) - (b.stage ?? 0) || (a.stars ?? 0) - (b.stars ?? 0) || (a.score ?? 0) - (b.score ?? 0) || (b.cycles ?? 999) - (a.cycles ?? 999);

export function fromRoster(owned: OwnedCharacter[], runs: EndgameRun[]): Snapshot {
  const rarity = (id: number) => catalogue.characters.get(id)?.rarity ?? 0;
  const best = new Map<string, EndgameRun>();
  for (const r of runs) {
    if (!r.success || !r.checked) continue;
    const old = best.get(r.mode);
    if (!old || better(r, old) > 0) best.set(r.mode, r);
  }
  return {
    ...base(), kind: "roster",
    characters: [...owned]
      .sort((a, b) => b.level - a.level || rarity(b.character_id) - rarity(a.character_id) || b.eidolon - a.eidolon || a.character_id - b.character_id)
      .slice(0, 300)
      .map((o) => [o.character_id, o.level, o.eidolon, o.light_cone?.id ?? 0, o.light_cone?.superimposition ?? 0]),
    records: Object.keys(endgameNames).flatMap((m) => {
      const r = best.get(m);
      return r ? [{ mode: r.mode, stage: r.stage, cycles: r.cycles, score: r.score, stars: r.stars }] : [];
    }),
  };
}

/** Lit un lien avec le catalogue de l'app. */
export const open = (code: string) => decode(code, (piece) => catalogue.relics.get(piece) as ReturnType<NonNullable<Parameters<typeof decode>[1]>>);

/** « de Kafka », « d'Archer » */
const of = (name: string) => (/^[aeiouàâéèêëîïôöûü]/i.test(name) ? `d'${name}` : `de ${name}`);

/** Titre court d'un partage : fenêtre, liste, nom de fichier. */
export function titleOf(s: Snapshot): string {
  switch (s.kind) {
    case "build": return `Build ${of(nameOf(s.build.character))}`;
    case "team": return `Équipe ${of(nameOf(s.builds[0].character))}`;
    case "run": return `${endgameNames[s.mode]}, ${runOutcome(s) === "–" ? (s.success ? "réussi" : "échec") : runOutcome(s)}`;
    case "sim": return `Simulation, ${modeNames[s.mode]}, ${duration(s.mode, s.clear, s.first)}`;
    case "roster": return s.by ? `Personnages ${of(s.by)}` : "Liste de personnages";
  }
}

/** Le même personnage, au format des écrans de l'app. */
export function asOwned({ character, data }: SharedBuild, at: number): OwnedCharacter | null {
  if (!data) return null;
  return {
    id: `partage-${character}`, character_id: character, level: data.level, promotion: 0, eidolon: data.eidolon, ex_eidolon: data.ex_eidolon, light_cone: data.light_cone,
    traces: data.traces, relics: data.relics.map((r, i) => ({ ...r, id: `partage-${i}`, source: "partage" })), source: "partage",
    updated_at: at, stats: data.stats, stats_at: null,
  };
}

// ---------------------------------------------------------------------------
// Liens reçus, gardés pour les retrouver
// ---------------------------------------------------------------------------

export interface Received { code: string; title: string; by: string; at: number }
const KEY = "shares.received";
const KEEP = 30;

export async function received(): Promise<Received[]> {
  try {
    const v = JSON.parse((await api.settingGet(KEY)) ?? "[]");
    return Array.isArray(v) ? v : [];
  } catch {
    return [];
  }
}

export async function remember(code: string, s: Snapshot) {
  const all = (await received()).filter((r) => r.code !== code);
  await api.settingSet(KEY, JSON.stringify([{ code, title: titleOf(s), by: s.by, at: s.at }, ...all].slice(0, KEEP)));
}

export async function forget(code: string) {
  await api.settingSet(KEY, JSON.stringify((await received()).filter((r) => r.code !== code)));
}
