// Aide en direct des Guerres des monnaies : conseils tirés de la partie lue à
// l'écran. Fonctions pures, testées par tools/modes/direct.mjs.
//
// Ce sont des calculs sur les règles du mode (étoiles, paliers, intérêts,
// chances), pas un classement de force. Les emblèmes et l'équipement portés ne
// sont pas lus : une synergie qu'ils complètent peut paraître inachevée.

import { bondState, fits, interest, type Bond, type BondState, type CurrencyPack, type Unit } from "./modes.ts";

// ---------------------------------------------------------------------------
// Partie lue (station-core/src/screen/currency.rs)
// ---------------------------------------------------------------------------

export type ShopCard = { kind: "unit"; unit: number; price: number | null } | { kind: "other"; name: string; price: number | null } | { kind: "empty" };

export interface OwnedUnit {
  /** Absent : portrait pas reconnu avec assez de certitude. */
  unit: number | null;
  cost: number;
  stars: number;
  row: "front" | "back" | "bench";
}

export interface Board {
  phase: [plane: number, node: number] | null;
  level: number | null;
  /** Expérience acquise, et à atteindre. */
  exp: [number, number] | null;
  gold: number | null;
  interest: number | null;
  health: number | null;
  refresh: { free: boolean; count: number } | null;
  odds: number[] | null;
  /** Absent : boutique fermée. */
  shop: ShopCard[] | null;
  units: OwnedUnit[];
}

export interface LiveState {
  open: boolean;
  board: Board | null;
}

// ---------------------------------------------------------------------------
// Règles
// ---------------------------------------------------------------------------

/** Exemplaires de chaque personnage dans la réserve de la boutique, par coût (tables du jeu, 4.8). */
export const POOL = [30, 25, 18, 10, 9];
export const BENCH = 9;
export const MAX_LEVEL = 10;
const CARDS = 5;
const REFRESH = 2;
/** 4 pièces donnent 4 points d'expérience. */
const EXP_STEP = 4;
/** Au-delà, l'or gardé ne rapporte plus rien. */
export const KEEP = 50;
/** Sous cette vie, mieux vaut se renforcer que d'épargner. */
const DANGER = 35;

export interface Names {
  unit: (u: Unit) => string;
  bond: (b: Bond) => string;
}

export type Verdict = "buy" | "maybe" | "skip" | "poor" | "other" | "empty";
export interface CardAdvice {
  unit?: Unit;
  name: string;
  price: number | null;
  verdict: Verdict;
  reason: string;
}

export interface Aim {
  bond: Bond;
  /** Membres sur le terrain, et palier visé. */
  count: number;
  at: number;
  /** Déjà en réserve : il suffit de les poser. */
  ready: Unit[];
  /** Encore à trouver, les plus probables d'abord. */
  missing: Unit[];
  /** Combien en trouver parmi `missing`. */
  need: number;
}

export interface Economy {
  action: "level" | "refresh" | "save" | "unknown";
  title: string;
  detail: string;
}

export interface Advice {
  /** À faire tout de suite, avant de dépenser. */
  todo: string[];
  economy: Economy;
  cards: CardAdvice[];
  aims: Aim[];
  states: BondState[];
}

interface Holding {
  unit: Unit;
  /** Exemplaires réunis : 2 étoiles en valent 3, 3 étoiles 9. */
  copies: number;
  stars: number;
  fielded: boolean;
}

const s = (n: number, one: string, many = `${one}s`) => `${n} ${n > 1 ? many : one}`;
const list = (names: string[]) => (names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} et ${names.at(-1)}`);

export function holdings(pack: CurrencyPack, units: readonly OwnedUnit[]): Map<number, Holding> {
  const byId = new Map(pack.units.map((u) => [u.id, u]));
  const out = new Map<number, Holding>();
  for (const o of units) {
    const unit = o.unit === null ? undefined : byId.get(o.unit);
    if (!unit) continue;
    const h = out.get(unit.id) ?? { unit, copies: 0, stars: 0, fielded: false };
    h.copies += 3 ** (o.stars - 1);
    h.stars = Math.max(h.stars, o.stars);
    h.fielded ||= o.row !== "bench";
    out.set(unit.id, h);
  }
  return out;
}

/** Chance qu'une carte de la boutique soit l'un de ces personnages. */
export function chancePerCard(pack: CurrencyPack, odds: readonly number[], held: Map<number, Holding>, wanted: readonly Unit[]): number {
  const left = (u: Unit) => Math.max(0, POOL[u.cost - 1] - (held.get(u.id)?.copies ?? 0));
  const total = [0, 0, 0, 0, 0];
  for (const u of pack.units) total[u.cost - 1] += left(u);
  return wanted.reduce((p, u) => p + (total[u.cost - 1] ? ((odds[u.cost - 1] / 100) * left(u)) / total[u.cost - 1] : 0), 0);
}

/** Même chance, sur plusieurs boutiques entières. */
export const chanceIn = (perCard: number, refreshes: number) => 1 - (1 - perCard) ** (CARDS * refreshes);

/** Les intérêts sont coupés dans certaines parties : 0 affiché malgré l'or. */
const interestOff = (b: Board) => b.interest === 0 && (b.gold ?? 0) >= 10;

/** Dernier combat de la partie : garder de l'or n'a plus de sens. */
function isLast(b: Board): boolean {
  if (!b.phase || b.phase[0] !== 3) return false;
  return b.phase[1] >= 7 || (b.phase[1] >= 5 && interestOff(b));
}

/**
 * Synergies à viser : la plus avancée d'abord, en comptant ce qui est déjà
 * investi (coût et étoiles) face à ce qu'il reste à trouver.
 */
export function aims(pack: CurrencyPack, held: Map<number, Holding>, odds: readonly number[], size: number): Aim[] {
  const all = [...held.values()];
  const out: (Aim & { score: number })[] = [];
  for (const bond of pack.bonds) {
    if (bond.exact || (bond.kind !== "class" && bond.kind !== "faction")) continue;
    const mine = all.filter((h) => h.unit.bonds.includes(bond.id));
    if (!mine.length) continue;
    const on = mine.filter((h) => h.fielded);
    const next = bondState(bond, on.length).next;
    if (!next || next.at > size) continue;
    const ready = mine.filter((h) => !h.fielded).map((h) => h.unit);
    const need = Math.max(0, next.at - mine.length);
    const missing = pack.units
      .filter((u) => u.bonds.includes(bond.id) && !held.has(u.id) && odds[u.cost - 1] > 0)
      .sort((a, b) => chancePerCard(pack, odds, held, [b]) - chancePerCard(pack, odds, held, [a]));
    // Sans emblème, ce palier est hors d'atteinte pour l'instant.
    if (missing.length < need) continue;
    const invested = mine.reduce((n, h) => n + h.unit.cost + 2 * (h.stars - 1) + (h.fielded ? 1 : 0), 0);
    out.push({ bond, count: on.length, at: next.at, ready: ready.slice(0, next.at - on.length), missing, need, score: invested / (1 + 1.5 * need) });
  }
  return out.sort((a, b) => b.score - a.score || a.bond.id - b.bond.id).map(({ score: _, ...a }) => a);
}

function judge(pack: CurrencyPack, board: Board, held: Map<number, Holding>, aim: Aim | undefined, names: Names): { cards: CardAdvice[]; spent: number; wanted: Unit[] } {
  const byId = new Map(pack.units.map((u) => [u.id, u]));
  const bonds = new Map(pack.bonds.map((b) => [b.id, b]));
  const shop = board.shop ?? [];
  const field = [...held.values()].filter((h) => h.fielded).map((h) => h.unit);
  const onField = board.units.filter((o) => o.row !== "bench").length;
  const free = Math.max(0, (board.level ?? 0) - onField);
  const early = (board.level ?? 0) <= 4;

  /** Intérêt de prendre les `k` cartes de ce personnage, et pourquoi. */
  const worth = (u: Unit, k: number): [number, string] => {
    const h = held.get(u.id);
    const c = h?.copies ?? 0;
    if (c >= 9) return [0, "déjà à 3 étoiles"];
    if (c + k >= 9) return [100, "complète les 3 étoiles"];
    const kind = k > 1 ? `les ${k} cartes ensemble : ` : "";
    if (c < 3 && c + k >= 3) return [h?.fielded || aim?.missing.includes(u) || aim?.ready.includes(u) ? 90 : 60, `${kind}passe à 2 étoiles`];
    if (!h) {
      for (const id of u.bonds) {
        const bond = bonds.get(id)!;
        const n = field.filter((f) => f.bonds.includes(id)).length;
        const was = bondState(bond, n).tier;
        const now = bondState(bond, n + 1).tier;
        if (now && now.at !== was?.at && fits([...field, u], BENCH)) {
          return free > 0 ? [75, `active ${names.bond(bond)} (${now.at})`] : [40, `activerait ${names.bond(bond)} (${now.at}) à la place d'un autre`];
        }
      }
      if (aim && aim.missing.includes(u)) return [aim.need > 0 ? 55 : 30, `avance ${names.bond(aim.bond)}`];
      return early ? [28, "peut servir en début de partie"] : [0, "hors de tes synergies"];
    }
    if (h.fielded) return [c >= 3 ? 50 : 52, c >= 3 ? `${c + k} exemplaires sur 9 pour 3 étoiles` : `${c + k} exemplaires sur 3 pour 2 étoiles`];
    if (aim?.ready.includes(u)) return [46, `double un membre de ${names.bond(aim.bond)}`];
    return [26, `${c + k} exemplaires, mais pas sur le terrain`];
  };

  const judged = shop.map((card, i) => {
    if (card.kind !== "unit") return { i, card, unit: undefined, weight: 0, reason: "" };
    const unit = byId.get(card.unit);
    const k = shop.filter((x) => x.kind === "unit" && x.unit === card.unit).length;
    const [weight, reason] = unit ? worth(unit, k) : [0, ""];
    return { i, card, unit, weight, reason };
  });

  const cards = new Array<CardAdvice>(shop.length);
  const last = isLast(board);
  const saves = !interestOff(board) && !last;
  let gold = board.gold ?? 0;
  let bench = board.units.filter((o) => o.row === "bench").length;
  let spent = 0;
  const wanted: Unit[] = [];
  for (const { i, card, unit, weight, reason } of [...judged].sort((a, b) => b.weight - a.weight)) {
    if (card.kind === "empty") {
      cards[i] = { name: "", price: null, verdict: "empty", reason: "" };
      continue;
    }
    if (card.kind === "other" || !unit) {
      cards[i] = { name: card.kind === "other" ? card.name : "?", price: card.price, verdict: "other", reason: "à toi de juger : l'aide ne connaît pas cette carte" };
      continue;
    }
    const price = card.price ?? unit.cost;
    const base = { unit, name: names.unit(unit), price };
    if (weight < 25) {
      cards[i] = { ...base, verdict: "skip", reason };
      continue;
    }
    if (weight >= 45) wanted.push(unit);
    const merges = weight >= 60 && weight !== 75;
    if (board.gold !== null && price > gold) {
      cards[i] = { ...base, verdict: "poor", reason: `${reason}, mais il manque ${s(price - gold, "pièce")}` };
    } else if (bench >= BENCH && !merges) {
      cards[i] = { ...base, verdict: "maybe", reason: `${reason}, mais ta réserve est pleine` };
    } else if (weight < 45) {
      cards[i] = { ...base, verdict: "maybe", reason };
    } else if (saves && weight < 60 && interest(gold - price) < interest(gold)) {
      cards[i] = { ...base, verdict: "maybe", reason: `${reason}, mais coûte 1 pièce d'intérêt` };
    } else {
      cards[i] = { ...base, verdict: "buy", reason };
      gold -= price;
      spent += price;
      if (!merges) bench++;
    }
  }
  return { cards, spent, wanted };
}

function economy(board: Board, spent: number, perCard: number): Economy {
  if (board.gold === null || board.level === null) {
    return { action: "unknown", title: "Or pas encore lu", detail: "Ferme la bulle ou le menu qui cache ton or." };
  }
  const gold = board.gold - spent;
  const after = spent ? " après ces achats" : "";
  const max = board.level >= MAX_LEVEL;
  const toLevel = board.exp && !max ? Math.ceil((board.exp[1] - board.exp[0]) / EXP_STEP) * EXP_STEP : null;
  const pct = (n: number) => {
    const p = Math.round(chanceIn(perCard, n) * 100);
    return perCard > 0 ? ` Environ ${Math.max(1, Math.min(99, p))} % de chances d'y voir une carte utile.` : "";
  };
  const level = (left: number, why: string): Economy => ({
    action: "level",
    title: `Monte au niveau ${board.level! + 1}`,
    detail: `${s(toLevel!, "pièce")}, il t'en restera ${left}. ${why}`,
  });
  const refresh = (n: number, why: string): Economy => ({ action: "refresh", title: `Actualise la boutique, ${n} fois au plus`, detail: `${why}${pct(n)}` });
  const free = board.refresh?.free ? board.refresh.count : 0;
  if (free > 0) {
    const then = economy({ ...board, refresh: null }, spent, perCard).title;
    return {
      action: "refresh",
      title: `Utilise ${free > 1 ? `tes ${free} actualisations gratuites` : "ton actualisation gratuite"}`,
      detail: `${spent ? "Prends d'abord les cartes conseillées." : "Ça ne coûte rien."}${pct(free)} Ensuite : ${then[0].toLowerCase()}${then.slice(1)}.`,
    };
  }

  if (isLast(board)) {
    if (toLevel && toLevel <= gold) return level(gold - toLevel, "Dernier combat : une place de plus, et l'or ne servira plus après.");
    const n = Math.floor(gold / REFRESH);
    return n > 0 ? refresh(n, "Dernier combat : dépense tout.") : { action: "save", title: "Plus rien à dépenser", detail: "Dernier combat : place tes meilleurs personnages et lance-toi." };
  }

  const off = interestOff(board);
  const danger = board.health !== null && board.health <= DANGER;
  const keep = off ? 0 : danger ? 10 : KEEP;
  const surplus = gold - keep;
  const why = off ? "Pas d'intérêts dans cette partie : garder de l'or ne rapporte rien." : danger ? `Il ne te reste que ${board.health} de vie : renforce-toi maintenant.` : `Au-delà de ${KEEP} pièces, l'or ne rapporte plus d'intérêts.`;
  if (danger && surplus >= REFRESH && perCard > 0) return refresh(Math.floor(surplus / REFRESH), why);
  if (toLevel && toLevel <= surplus) return level(gold - toLevel, why);
  if (!max && surplus >= EXP_STEP) {
    const n = Math.floor(surplus / EXP_STEP);
    return { action: "level", title: `Achète de l'expérience, ${n} fois`, detail: `${s(n * EXP_STEP, "pièce")}. ${why}` };
  }
  if (max && surplus >= REFRESH) return refresh(Math.floor(surplus / REFRESH), why);
  if (toLevel && toLevel <= gold && interest(gold - toLevel) === interest(gold)) return level(gold - toLevel, "Tu ne perds aucun intérêt.");
  if (off) return { action: "save", title: "Garde le reste", detail: `Il te reste ${s(gold, "pièce")}${after}.` };
  if (gold >= KEEP) return { action: "save", title: "Garde ton or", detail: `Tu es au maximum des intérêts : 5 pièces au prochain nœud${after}.` };
  const step = 10 - (gold % 10);
  return { action: "save", title: "Garde ton or", detail: `Encore ${s(step, "pièce")} pour gagner 1 d'intérêt de plus${after}. Vise ${KEEP}.` };
}

/** Tous les conseils pour une partie. `pinned` : synergie choisie par le joueur. */
export function advise(pack: CurrencyPack, board: Board, names: Names, pinned: number | null = null): Advice {
  const held = holdings(pack, board.units);
  const level = board.level ?? 1;
  const odds = board.odds ?? pack.levels[Math.min(level, pack.levels.length) - 1].odds;
  const field = board.units.filter((o) => o.row !== "bench");
  const bench = board.units.filter((o) => o.row === "bench");
  const size = Math.max(level, field.length);

  // Une place de plus arrive vite : elle compte dans ce qui est atteignable.
  const found = aims(pack, held, odds, size + 1);
  const chosen = found.findIndex((a) => a.bond.id === pinned);
  if (chosen > 0) found.unshift(...found.splice(chosen, 1));

  const { cards, spent, wanted } = judge(pack, board, held, found[0], names);
  // Cartes utiles qu'une nouvelle boutique pourrait montrer.
  const useful = new Map(wanted.map((u) => [u.id, u]));
  for (const h of held.values()) if (h.fielded && h.copies < 9) useful.set(h.unit.id, h.unit);
  if (found[0]?.need) for (const u of found[0].missing) useful.set(u.id, u);

  const todo: string[] = [];
  const free = level - field.length;
  if (board.level !== null && free > 0) {
    // Un double d'un personnage déjà posé reste en réserve pour ses étoiles.
    const idle = [...held.values()].filter((h) => !h.fielded).sort((a, b) => b.unit.cost * b.stars - a.unit.cost * a.stars);
    const aimed = idle.filter((h) => found[0]?.ready.includes(h.unit));
    const best = [...aimed, ...idle.filter((h) => !aimed.includes(h))].slice(0, free).map((h) => names.unit(h.unit));
    todo.push(`Il te reste ${s(free, "place")} sur le terrain${best.length ? ` : pose ${list(best)}` : ""}.`);
  }
  if (bench.length >= BENCH - 1) {
    // Seuls, sans étoile et sans lien avec le plan : les moins utiles.
    const spare = [...held.values()]
      .filter((h) => !h.fielded && h.copies === 1 && !found[0]?.ready.includes(h.unit) && !wanted.includes(h.unit))
      .sort((a, b) => a.unit.cost - b.unit.cost)
      .slice(0, 2);
    if (spare.length) todo.push(`Ta réserve est presque pleine : tu peux vendre ${list(spare.map((h) => names.unit(h.unit)))}.`);
  }

  const counts = new Map<number, number>();
  for (const h of held.values()) if (h.fielded) for (const b of h.unit.bonds) counts.set(b, (counts.get(b) ?? 0) + 1);
  const states = pack.bonds
    .filter((b) => counts.has(b.id))
    .map((b) => bondState(b, counts.get(b.id)!))
    .filter((x) => x.tier)
    .sort((a, b) => b.tier!.at - a.tier!.at);
  return { todo, economy: economy(board, spent, chancePerCard(pack, odds, held, [...useful.values()])), cards, aims: found.slice(0, 4), states };
}
