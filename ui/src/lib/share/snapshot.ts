// Ce qui se partage : un « instantané » autonome, transporté dans un lien.
//
// Tout est dans la partie du lien située après « # », que les navigateurs
// n'envoient à aucun serveur. Rien n'identifie le compte : ni UID, ni pseudo,
// sauf si le joueur choisit de signer.
//
// Format : JSON en tableaux, compressé (deflate), puis en base64 pour adresses.
// Les listes ci-dessous sont numérotées par leur position : on ajoute à la fin,
// on ne réordonne jamais, sinon les anciens liens deviennent faux.

import type { BuildData, EndgameMode, OwnedRelic } from "../api";

type Relic = BuildData["relics"][number];

export interface SharedBuild {
  character: number;
  /** Absent : seul le personnage est connu (équipe sans détail). */
  data: BuildData | null;
}

interface Base {
  /** Date du partage, en secondes. */
  at: number;
  /** Signature choisie par le joueur ; vide = anonyme. */
  by: string;
}

export type SimMode = "moc" | "pf" | "as" | "aa";

export type Snapshot = Base &
  (
    | { kind: "build"; build: SharedBuild }
    | { kind: "team"; builds: SharedBuild[] }
    | {
        kind: "run";
        mode: EndgameMode;
        date: number;
        success: boolean;
        stage: number | null;
        cycles: number | null;
        score: number | null;
        stars: number | null;
        nodes: number[];
        teams: number[][];
      }
    | {
        kind: "sim";
        mode: SimMode;
        /** Numéro de la rotation, et place du combat dedans. */
        event: number;
        node: number;
        title: string;
        fight: string;
        boss: number[];
        bossName: string;
        team: number[];
        shares: number[];
        clear: number;
        goal: number;
        best: number;
        worst: number;
        /** Durée du premier cycle. */
        first: number;
        choice: string;
        /** Personnages simulés avec un build supposé. */
        assumed: number[];
      }
    | {
        kind: "roster";
        /** [personnage, niveau, eidolon, cône ou 0, superposition] */
        characters: [number, number, number, number, number][];
        /** Meilleur résultat connu par mode. */
        records: { mode: EndgameMode; stage: number | null; cycles: number | null; score: number | null; stars: number | null }[];
      }
  );

export type Kind = Snapshot["kind"];
type Of<K extends Kind> = Extract<Snapshot, { kind: K }>;

// Tables numérotées : ajouter à la fin seulement.
const kinds: Kind[] = ["build", "team", "run", "sim", "roster"];
const endgameModes: EndgameMode[] = ["memory_of_chaos", "pure_fiction", "apocalyptic_shadow", "anomaly_arbitration"];
const simModes: SimMode[] = ["moc", "pf", "as", "aa"];
const properties = [
  "HPDelta", "AttackDelta", "DefenceDelta", "SpeedDelta", "HPAddedRatio", "AttackAddedRatio", "DefenceAddedRatio", "SpeedAddedRatio",
  "CriticalChanceBase", "CriticalDamageBase", "BreakDamageAddedRatioBase", "HealRatioBase", "SPRatioBase", "StatusProbabilityBase", "StatusResistanceBase",
  "PhysicalAddedRatio", "FireAddedRatio", "IceAddedRatio", "ThunderAddedRatio", "WindAddedRatio", "QuantumAddedRatio", "ImaginaryAddedRatio",
  "ElationDamageAddedRatioBase", "CriticalChance", "CriticalDamage", "BreakDamageAddedRatio", "HealRatio", "SPRatio", "StatusProbability", "StatusResistance", "ElationDamageAddedRatio",
];
const finals = ["MaxHP", "Attack", "Defence", "Speed", "CriticalChance", "CriticalDamage", "BreakDamageAddedRatio", "HealRatio", "SPRatio", "StatusProbability", "StatusResistance"];
const slots = ["head", "hands", "body", "feet", "sphere", "rope"] as const;

const VERSION = 1;
/** Un instantané fait moins de 10 Ko ; au-delà, le lien n'est pas un des nôtres. */
const MAX_JSON = 64 * 1024;
const MAX_LINK = 32 * 1024;

export class BadLink extends Error {}
const bad = (why: string): never => {
  throw new BadLink(why);
};

// ---------------------------------------------------------------------------
// Vers des tableaux
// ---------------------------------------------------------------------------

type Json = number | string | null | Json[];

// Valeurs fixes au dixième, pourcentages au centième de pour cent : la
// précision affichée en jeu, en entiers courts.
const scaleOf = (flat: boolean) => (flat ? 10 : 10000);
const flatProperty = (p: string) => p.endsWith("Delta");
const flatFinal = (i: number) => i < 4;

/** Une propriété inconnue de la table voyage par son nom. */
const property = (p: string): Json => (properties.includes(p) ? properties.indexOf(p) : p);
const pack = (p: string, v: number) => Math.round(v * scaleOf(flatProperty(p)));

function packBuild({ character, data }: SharedBuild): Json[] {
  if (!data) return [character];
  const lc = data.light_cone;
  const stats = data.stats && finals.map((k, i) => (data.stats![k] === undefined ? null : Math.round(data.stats![k] * scaleOf(flatFinal(i)))));
  return [
    character,
    data.level,
    data.eidolon,
    lc ? [lc.id, lc.level, lc.superimposition] : 0,
    data.traces.flatMap(([id, level]) => [id - character * 1000, level]),
    data.relics.map((r) => [
      r.piece_id,
      r.level,
      property(r.main.property),
      pack(r.main.property, r.main.value),
      ...r.subs.flatMap((s) => [property(s.property), pack(s.property, s.value), s.rolls, s.steps]),
    ]),
    // L'Ex-eidolon voyage en dernier, seulement s'il est débloqué : les autres liens restent les mêmes.
    ...(data.ex_eidolon ? [stats, 1] : stats ? [stats] : []),
  ];
}

function toArrays(s: Snapshot): Json[] {
  const head: Json[] = [VERSION, kinds.indexOf(s.kind), Math.floor(s.at), s.by];
  switch (s.kind) {
    case "build":
      return [...head, packBuild(s.build)];
    case "team":
      return [...head, s.builds.map(packBuild)];
    case "run":
      return [...head, endgameModes.indexOf(s.mode), s.date, s.success ? 1 : 0, s.stage, s.cycles, s.score, s.stars, s.nodes, s.teams];
    case "sim":
      return [
        ...head, simModes.indexOf(s.mode), s.event, s.node, s.title, s.fight, s.boss, s.bossName, s.team,
        s.shares.map((x) => Math.round(x * 1000)), ...[s.clear, s.goal, s.best, s.worst, s.first].map((x) => Math.round(x * 10)), s.choice, s.assumed,
      ];
    case "roster":
      return [...head, s.characters.flat(), s.records.map((r) => [endgameModes.indexOf(r.mode), r.stage, r.cycles, r.score, r.stars])];
  }
}

// ---------------------------------------------------------------------------
// Depuis des tableaux : un lien vient de n'importe qui, tout est vérifié
// ---------------------------------------------------------------------------

const int = (v: unknown, min: number, max: number): number =>
  typeof v === "number" && Number.isInteger(v) && v >= min && v <= max ? v : bad("nombre hors limites");
const maybe = (v: unknown, min: number, max: number) => (v === null || v === undefined ? null : int(v, min, max));
const list = (v: unknown, max: number): unknown[] => (Array.isArray(v) && v.length <= max ? v : bad("liste invalide"));
const text = (v: unknown, max: number): string => {
  if (typeof v !== "string") return bad("texte invalide");
  // Sans caractères de contrôle ni marques de sens d'écriture, qui permettent de tromper l'œil.
  return v.replace(/[\u0000-\u001f\u007f\u200b-\u200f\u2028-\u202e\u2066-\u2069]/g, "").slice(0, max);
};
const pick = <T>(table: readonly T[], v: unknown): T => table[int(v, 0, table.length - 1)];
const id = (v: unknown) => int(v, 1, 9_999_999);

const readProperty = (v: unknown): string => (typeof v === "string" && /^[A-Za-z]{3,40}$/.test(v) ? v : pick(properties, v));
const value = (p: string, v: unknown) => int(v, 0, 10_000_000) / scaleOf(flatProperty(p));

export interface PieceInfo { rarity: number; set_id: number; slot: OwnedRelic["slot"] }
/** Ensemble et emplacement d'une pièce d'après le catalogue. */
export type PieceLookup = (piece: number) => PieceInfo | undefined;

/** « 61111 » : rareté + 1, ensemble, emplacement. Sert quand le catalogue ne
    connaît pas la pièce ; quelques pièces offertes par le jeu font exception. */
export function pieceInfo(piece: number): PieceInfo {
  return { rarity: Math.floor(piece / 10000) - 1, set_id: Math.floor(piece / 10) % 1000, slot: slots[(piece % 10) - 1] };
}

function readRelic(v: unknown, lookup: PieceLookup): Relic {
  const [piece, level, main, mainValue, ...rest] = list(v, 4 + 4 * 4);
  const p = int(piece, 20000, 69999);
  const info = lookup(p) ?? pieceInfo(p);
  if (!info.slot || rest.length % 4) return bad("relique invalide");
  const name = readProperty(main);
  const subs = [];
  for (let i = 0; i < rest.length; i += 4) {
    const sub = readProperty(rest[i]);
    subs.push({ property: sub, value: value(sub, rest[i + 1]), rolls: int(rest[i + 2], 0, 6), steps: int(rest[i + 3], 0, 12) });
  }
  return { piece_id: p, ...info, level: int(level, 0, 15), main: { property: name, value: value(name, mainValue) }, subs };
}

function readBuild(v: unknown, lookup: PieceLookup): SharedBuild {
  const a = list(v, 8);
  const character = id(a[0]);
  if (a.length === 1) return { character, data: null };
  const lc = a[3] === 0 ? null : list(a[3], 3);
  const t = list(a[4], 120);
  if (t.length % 2) return bad("traces invalides");
  const traces: [number, number][] = [];
  for (let i = 0; i < t.length; i += 2) traces.push([int(t[i], -99_999_999, 99_999_999) + character * 1000, int(t[i + 1], 0, 20)]);
  const stats: Record<string, number> = {};
  const known = a[6] !== undefined && a[6] !== null;
  if (known) {
    list(a[6], finals.length).forEach((x, i) => {
      if (x !== null) stats[finals[i]] = int(x, 0, 10_000_000) / scaleOf(flatFinal(i));
    });
  }
  const level = int(lc?.[1] ?? 1, 1, 80);
  return {
    character,
    data: {
      level: int(a[1], 1, 80),
      eidolon: int(a[2], 0, 6),
      ...(a[7] === 1 ? { ex_eidolon: true } : {}),
      light_cone: lc && { id: id(lc[0]), level, promotion: Math.max(0, Math.min(6, Math.ceil(level / 10) - 2)), superimposition: int(lc[2], 1, 5) },
      traces,
      relics: list(a[5], 6).map((r) => readRelic(r, lookup)),
      stats: known ? stats : null,
    },
  };
}

const ids = (v: unknown, max: number) => list(v, max).map(id);

function fromArrays(raw: unknown, lookup: PieceLookup): Snapshot {
  const a = list(raw, 32);
  if (typeof a[0] === "number" && a[0] > VERSION) return bad("Ce lien vient d'une version plus récente de The Station : mets l'app à jour pour l'ouvrir.");
  if (a[0] !== VERSION) return bad("version inconnue");
  if (typeof a[1] === "number" && a[1] >= kinds.length) return bad("Ce lien vient d'une version plus récente de The Station : mets l'app à jour pour l'ouvrir.");
  const kind = pick(kinds, a[1]);
  const base = { at: int(a[2], 0, 9_999_999_999), by: text(a[3], 24) };
  const b = a.slice(4);
  const big = 99_999_999;
  switch (kind) {
    case "build":
      return { ...base, kind, build: readBuild(b[0], lookup) };
    case "team": {
      const builds = list(b[0], 4).map((x) => readBuild(x, lookup));
      return builds.length ? { ...base, kind, builds } : bad("équipe vide");
    }
    case "run":
      return {
        ...base, kind, mode: pick(endgameModes, b[0]), date: int(b[1], 0, 9_999_999_999), success: b[2] === 1,
        stage: maybe(b[3], 0, 999), cycles: maybe(b[4], 0, 9999), score: maybe(b[5], 0, big), stars: maybe(b[6], 0, 99),
        nodes: list(b[7], 8).map((x) => int(x, 0, big)), teams: list(b[8], 8).map((t) => ids(t, 4)),
      };
    case "sim": {
      const tenth = (x: unknown) => int(x, 0, 999_999_999) / 10;
      const team = ids(b[7], 4);
      return {
        ...base, kind, mode: pick(simModes, b[0]), event: int(b[1], 0, big), node: int(b[2], 0, 20), title: text(b[3], 80), fight: text(b[4], 80),
        boss: list(b[5], 8).map((x) => int(x, 0, 999_999_999_999)), bossName: text(b[6], 80), team,
        shares: list(b[8], 4).map((x) => int(x, 0, 1000) / 1000),
        clear: tenth(b[9]), goal: tenth(b[10]), best: tenth(b[11]), worst: tenth(b[12]), first: tenth(b[13]),
        choice: text(b[14], 80), assumed: ids(b[15], 4),
      };
    }
    case "roster": {
      const flat = list(b[0], 5 * 300);
      if (flat.length % 5) return bad("personnages invalides");
      const characters: Of<"roster">["characters"] = [];
      for (let i = 0; i < flat.length; i += 5) characters.push([id(flat[i]), int(flat[i + 1], 1, 80), int(flat[i + 2], 0, 6), int(flat[i + 3], 0, 9_999_999), int(flat[i + 4], 0, 5)]);
      const records = list(b[1], 4).map((r) => {
        const [m, stage, cycles, score, stars] = list(r, 5);
        return { mode: pick(endgameModes, m), stage: maybe(stage, 0, 999), cycles: maybe(cycles, 0, 9999), score: maybe(score, 0, big), stars: maybe(stars, 0, 99) };
      });
      return { ...base, kind, characters, records };
    }
  }
}

// ---------------------------------------------------------------------------
// Lien
// ---------------------------------------------------------------------------

async function through(bytes: Uint8Array<ArrayBuffer>, stream: GenericTransformStream, max: number): Promise<Uint8Array<ArrayBuffer>> {
  const reader = (new Blob([bytes]).stream().pipeThrough(stream) as ReadableStream<Uint8Array>).getReader();
  const parts: Uint8Array[] = [];
  let size = 0;
  for (;;) {
    const { done, value: part } = await reader.read();
    if (done) break;
    size += part.length;
    if (size > max) {
      void reader.cancel();
      return bad("lien trop long");
    }
    parts.push(part);
  }
  const out = new Uint8Array(size);
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}

/** Contenu du lien : la partie placée après « #p= ». */
export async function encode(s: Snapshot): Promise<string> {
  const bytes = new TextEncoder().encode(JSON.stringify(toArrays(s)));
  const small = await through(bytes, new CompressionStream("deflate-raw"), MAX_JSON);
  let bin = "";
  for (const b of small) bin += String.fromCharCode(b);
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

export async function decode(code: string, lookup: PieceLookup = pieceInfo): Promise<Snapshot> {
  if (!/^[\w-]{8,}$/.test(code) || code.length > MAX_LINK) return bad("Ce texte n'est pas un lien de The Station.");
  let json: unknown;
  try {
    const bin = atob(code.replace(/-/g, "+").replace(/_/g, "/"));
    const bytes = await through(Uint8Array.from(bin, (c) => c.charCodeAt(0)), new DecompressionStream("deflate-raw"), MAX_JSON);
    json = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
  } catch {
    return bad("Ce lien est incomplet ou abîmé. Demande à le recevoir à nouveau.");
  }
  try {
    return fromArrays(json, lookup);
  } catch (e) {
    // Les phrases s'affichent telles quelles ; les motifs techniques, non.
    if (e instanceof BadLink && e.message.endsWith(".")) throw e;
    return bad("Ce lien ne contient rien de lisible.");
  }
}

/** Retrouve le contenu d'un lien dans un texte collé (message entier, lien seul ou code seul). */
export function findCode(pasted: string): string | null {
  const m = pasted.match(/#p=([\w-]{8,})/);
  if (m) return m[1];
  const alone = pasted.trim();
  return /^[\w-]{40,}$/.test(alone) ? alone : null;
}

/** Page web de The Station (GitHub Pages) : ouvre les liens sans l'app. */
export const WEB = "https://clementdewailly-sketch.github.io/the-station/";
export const linkFor = (code: string) => `${WEB}#p=${code}`;
