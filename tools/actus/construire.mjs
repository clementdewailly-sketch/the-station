// Construit src-tauri/catalogue/actus.json : actualités officielles du jeu et
// équipes de joueurs pour les Guerres des monnaies, lues sur HoYoLAB.
//
// Usage : node tools/actus/construire.mjs [sortie]
//
// Pages publiques, sans compte. Des actualités, on garde le titre, la date et le
// lien. Des équipes, les faits (personnages, équipement, stratégies choisies),
// le titre, l'auteur et le lien : jamais le texte d'explication de l'auteur, à
// lire chez lui. Les numéros sont ceux de modes.json.
//
// Si une des deux sources échoue, son contenu précédent est gardé.

import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { randomUUID } from "node:crypto";
import { fileURLToPath } from "node:url";

const FORMAT = 1;
const LANGUE = { "x-rpc-language": "fr-fr", "x-rpc-lang": "fr-fr" };
/** Rubriques d'actualités de HoYoLAB. */
const RUBRIQUES = { 1: "notice", 2: "event", 3: "info" };
const PAR_RUBRIQUE = 12;
const PAGES_EQUIPES = 3;

async function demander(url, options = {}) {
  for (let essai = 1; ; essai++) {
    try {
      const r = await fetch(url, { ...options, signal: AbortSignal.timeout(20_000) });
      if (!r.ok) throw new Error(`code ${r.status}`);
      const { retcode, message, data } = await r.json();
      if (retcode !== 0) throw new Error(`refus ${retcode} ${message}`);
      return data;
    } catch (e) {
      if (essai === 3) throw new Error(`${url} : ${e.message}`);
      await new Promise((f) => setTimeout(f, essai * 2000));
    }
  }
}

const propre = (s) => String(s ?? "").replace(/<[^>]+>/g, "").replace(/\s+/g, " ").trim();

export async function actualites() {
  const listes = await Promise.all(
    Object.entries(RUBRIQUES).map(async ([type, kind]) => {
      const { list } = await demander(`https://bbs-api-os.hoyolab.com/community/post/wapi/getNewsList?gids=6&page_size=${PAR_RUBRIQUE}&type=${type}`, { headers: LANGUE });
      return list.map(({ post }) => ({ id: String(post.post_id), kind, title: propre(post.subject), at: post.created_at }));
    }),
  );
  const vues = new Map(listes.flat().filter((n) => /^\d+$/.test(n.id) && n.title && n.at > 0).map((n) => [n.id, n]));
  if (vues.size < 10) throw new Error(`seulement ${vues.size} actualités`);
  return [...vues.values()].sort((a, b) => b.at - a.at || a.id.localeCompare(b.id));
}

const PHASES = { Early: "early", Middle: "middle", Final: "final" };

export async function equipes(modes) {
  const connus = (l) => new Set(l.map((x) => x.id));
  const [units, items, strategies, environments] = [modes.units, modes.items, modes.strategies, modes.environments].map(connus);
  const appareil = randomUUID();
  const lues = [];
  let suite;
  for (let page = 1; page <= PAGES_EQUIPES; page++) {
    const { list, next_page_token } = await demander("https://sg-act-public-api.hoyolab.com/event/rpgcurrencywar/game/lineup/index", {
      method: "POST",
      headers: {
        ...LANGUE, "content-type": "application/json", origin: "https://act.hoyolab.com", referer: "https://act.hoyolab.com/",
        "x-rpc-currencywar-tourn": "tourn", "x-rpc-platform": "pc", "x-rpc-device_id": appareil,
      },
      body: JSON.stringify({ game: "hkrpg", next_page_token: suite, limit: "10", lineup_type: "Tourn", role_ids: [], trait_ids: [], match_change_job: false, match_hard: false, order: "Hot" }),
    });
    lues.push(...list);
    suite = next_page_token;
    if (list.length < 10 || !suite) break;
  }
  const numeros = (l, garde) => [...new Set((l ?? []).map((x) => Number(x.id)).filter((id) => garde.has(id)))];
  const sorties = new Map();
  for (const l of lues) {
    const t = l.tourn_detail;
    if (!t || t.is_expired || t.is_sub_expired || Number(t.season_id) !== modes.season || !/^[0-9a-f]{24}$/.test(l.id)) continue;
    const stages = [];
    for (const s of t.role_stages ?? []) {
      const phase = PHASES[s.stage];
      const roles = [...(s.front_roles ?? []), ...(s.back_roles ?? [])];
      if (!phase || !roles.length) continue;
      const ligne = (r) => (r ?? []).map((x) => Number(x.id)).filter((id) => units.has(id));
      stages.push({
        phase,
        front: ligne(s.front_roles),
        back: ligne(s.back_roles),
        carry: roles.filter((r) => r.is_carry).map((r) => Number(r.id)).filter((id) => units.has(id)),
        /** Personnage → équipement conseillé, dans l'ordre. */
        items: Object.fromEntries(roles.flatMap((r) => {
          const e = (r.first_equipments ?? []).map((x) => Number(x.id)).filter((id) => items.has(id));
          return e.length && units.has(Number(r.id)) ? [[r.id, e]] : [];
        })),
        /** Invités que les tables du jeu n'ont pas (encore). */
        others: [...new Set(roles.filter((r) => !units.has(Number(r.id))).map((r) => propre(r.name)))],
      });
    }
    if (!stages.some((s) => s.phase === "final" && s.front.length + s.back.length >= 4)) continue;
    sorties.set(l.id, {
      id: l.id, title: propre(l.title), author: propre(l.nickname) || "Auteur inconnu", version: propre(t.rpg_game_big_version),
      edited_at: Number(l.last_edit) || Number(l.created_at) || 0, labels: (t.labels ?? []).map((x) => propre(x.text)).filter(Boolean), hard: !!t.support_hard,
      stages,
      strategies: numeros([...(t.first_fight_augments ?? []), ...(t.second_fight_augments ?? [])], strategies),
      environments: numeros(t.portals, environments),
    });
  }
  if (sorties.size < 3) throw new Error(`seulement ${sorties.size} équipes lisibles`);
  return [...sorties.values()];
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const dossier = new URL("../../src-tauri/catalogue/", import.meta.url);
  const sortie = process.argv[2] ?? fileURLToPath(new URL("actus.json", dossier));
  const avant = existsSync(sortie) ? JSON.parse(readFileSync(sortie, "utf8")) : null;
  const modes = JSON.parse(readFileSync(new URL("modes.json", dossier), "utf8")).currency;
  const [news, lineups] = await Promise.allSettled([actualites(), equipes(modes)]);
  for (const [quoi, r] of [["Actualités", news], ["Équipes", lineups]]) if (r.status === "rejected") console.log(`::warning::${quoi} : ${r.reason.message}`);
  if (news.status === "rejected" && lineups.status === "rejected") process.exit(1);
  // Une équipe d'une saison finie ne doit pas survivre à une panne de la source.
  const gardees = avant?.season === modes.season ? avant.lineups : [];
  const contenu = { format: FORMAT, season: modes.season, news: news.value ?? avant?.news ?? [], lineups: lineups.value ?? gardees };
  const { built_at: _, ...ancien } = avant ?? {};
  if (JSON.stringify(ancien) === JSON.stringify(contenu)) console.log("Rien de nouveau.");
  else {
    writeFileSync(sortie, `${JSON.stringify({ ...contenu, built_at: Math.floor(Date.now() / 1000) }, null, 1)}\n`);
    console.log(`${contenu.news.length} actualités, ${contenu.lineups.length} équipes.`);
  }
}
