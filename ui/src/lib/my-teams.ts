// Équipes du joueur, d'où qu'elles viennent : enregistrées dans l'app, vues en
// exploration, ou jouées dans un défi de fin de jeu.

import { api, type EndgameMode, type SavedTeam } from "./api";
import { sameAs } from "./teams";

export interface SeenTeam {
  /** Mêmes personnages, quel que soit l'ordre. */
  key: string;
  characters: number[];
  at: number;
  /** Mode du dernier défi joué avec elle ; nul si elle n'a été vue qu'en exploration. */
  mode: EndgameMode | null;
  /** Équipe vue en exploration : elle peut être oubliée. */
  lineup: string | null;
}

export interface MyTeams {
  saved: SavedTeam[];
  /** Équipes jouées qui ne sont pas enregistrées, de la plus récente à la plus ancienne. */
  seen: SeenTeam[];
}

export const teamKey = (ids: number[]) => ids.map(sameAs).sort((a, b) => a - b).join();

export const teamName = (t: SavedTeam) => t.name || t.game_name || (t.game_slot ? `Équipe ${t.game_slot} du jeu` : "Équipe sans nom");

export async function myTeams(account: string): Promise<MyTeams> {
  const [saved, lineups, runs] = await Promise.all([api.teams(account), api.lineups(account), api.endgame(account)]);
  const known = new Set(saved.map((t) => teamKey(t.characters)));
  const seen = new Map<string, SeenTeam>();
  const add = (t: SeenTeam) => {
    const before = seen.get(t.key);
    if (known.has(t.key) || !t.characters.length) return;
    if (!before) seen.set(t.key, t);
    else seen.set(t.key, { ...before, at: Math.max(before.at, t.at), mode: before.mode ?? t.mode, lineup: before.lineup ?? t.lineup });
  };
  for (const r of [...runs].sort((a, b) => b.at - a.at)) for (const c of r.teams) add({ key: teamKey(c), characters: c, at: r.at, mode: r.mode, lineup: null });
  for (const l of lineups) add({ key: teamKey(l.characters), characters: l.characters, at: l.last_at, mode: null, lineup: l.id });
  return { saved, seen: [...seen.values()].sort((a, b) => b.at - a.at) };
}

/** Toutes les équipes sans doublon, les enregistrées d'abord. */
export function allTeams({ saved, seen }: MyTeams): { key: string; name: string; characters: number[] }[] {
  const out = new Map<string, { key: string; name: string; characters: number[] }>();
  for (const t of saved) if (!out.has(teamKey(t.characters))) out.set(teamKey(t.characters), { key: teamKey(t.characters), name: teamName(t), characters: t.characters });
  for (const t of seen) out.set(t.key, { key: t.key, name: "", characters: t.characters });
  return [...out.values()];
}
