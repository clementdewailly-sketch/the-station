// L'app dans un navigateur : mêmes commandes que l'app de bureau, servies par
// le cœur en WebAssembly (worker.ts).

import type { ScreenStatus } from "../api";
import { download, readFile } from "./files";
import type { Request } from "./worker";

const root = new URL(import.meta.env.BASE_URL, location.href).href;

class Engine {
  private worker = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
  private waiting = new Map<number, { ok: (v: unknown) => void; no: (e: Error) => void }>();
  private next = 1;
  stamp = 0;
  /** Arrêté net : il ne répondra plus correctement. */
  broken = false;

  constructor(private onlost?: (why: string) => void) {
    this.worker.onmessage = ({ data }) => {
      if ("lost" in data) return this.onlost?.(data.lost);
      const w = this.waiting.get(data.id);
      this.waiting.delete(data.id);
      this.stamp = data.stamp;
      if (data.broken) this.broken = true;
      if (data.error !== undefined) w?.no(new Error(data.error));
      else w?.ok(data.result);
    };
    this.worker.onerror = (e) => {
      this.broken = true;
      for (const w of this.waiting.values()) w.no(new Error(`Le moteur de l'app s'est arrêté (${e.message || "mémoire insuffisante"}). Recharge la page.`));
      this.waiting.clear();
    };
  }

  stop() {
    this.worker.terminate();
    for (const w of this.waiting.values()) w.no(new Error("Le calcul s'est arrêté. Relance-le."));
    this.waiting.clear();
  }

  ask<T>(request: Request): Promise<T> {
    const id = this.next++;
    return new Promise((ok, no) => {
      this.waiting.set(id, { ok: ok as (v: unknown) => void, no });
      this.worker.postMessage({ id, request });
    });
  }
}

const lost: ((why: string) => void)[] = [];
/** Prévenu si le navigateur refuse d'enregistrer (espace plein, navigation privée). */
export const onLost = (f: (why: string) => void) => lost.push(f);

const main = new Engine((why) => lost.forEach((f) => f(why)));
const ready = main.ask<void>({ kind: "start", root, keep: true });
ready.catch(() => {});

// Fils à part pour les simulations : l'app reste utilisable pendant le calcul,
// et une équipe n'attend pas la fin de la recherche lancée avant elle.
const LIMIT = Math.max(1, Math.min(3, (navigator.hardwareConcurrency || 2) - 1));
interface Calc { engine: Engine; ready: Promise<void>; stamp: number; busy: number }
const calcs: Calc[] = [];
async function calculate(command: string, args: string): Promise<string> {
  const base = await main.ask<Uint8Array>({ kind: "export" });
  let calc = calcs.reduce<Calc | undefined>((a, b) => (a && a.busy <= b.busy ? a : b), undefined);
  if (!calc || (calc.busy && calcs.length < LIMIT)) {
    const engine = new Engine();
    calc = { engine, ready: engine.ask<void>({ kind: "start", root, keep: false, base }), stamp: main.stamp, busy: 0 };
    calcs.push(calc);
  } else if (calc.stamp !== main.stamp) {
    calc.stamp = main.stamp;
    void calc.engine.ask({ kind: "restore", bytes: base });
  }
  calc.busy++;
  try {
    await calc.ready;
    return await calc.engine.ask({ kind: "call", command, args });
  } catch (e) {
    // Fil mal démarré ou arrêté : le prochain calcul en ouvre un neuf.
    const at = calcs.indexOf(calc);
    if (calc.engine.broken && at >= 0) {
      calcs.splice(at, 1);
      calc.engine.stop();
    }
    throw e;
  } finally {
    calc.busy--;
  }
}

// Ce que le joueur regarde passe d'abord : les combats rejoués, puis l'analyse,
// et en dernier les gains des vœux, qui continuent quand on a quitté leur page.
const urgent = ["combat_live", "combat_assign", "combat_analyse", "combat_gains"];
const running = new Map<Promise<string>, number>();
function inTurn(command: string, args: Record<string, unknown>): Promise<string> {
  const rank = urgent.indexOf(command);
  if (rank < 0) return share(command, args);
  const before = () => [...running].filter(([, r]) => r < rank).map(([p]) => p);
  const job = (async () => {
    // Laisse d'abord arriver les demandes faites au même moment.
    await new Promise((ok) => setTimeout(ok));
    for (let wait = before(); wait.length; wait = before()) await Promise.allSettled(wait);
    return share(command, args);
  })();
  running.set(job, rank);
  const over = () => running.delete(job);
  job.then(over, over);
  return job;
}

/** Les plus longs calculs, partagés entre les fils : le résultat est le même. */
async function share(command: string, args: Record<string, unknown>): Promise<string> {
  const ask = async (c: string, a: Record<string, unknown>) => JSON.parse(await calculate(c, JSON.stringify({ ...args, ...a })));
  if (LIMIT > 1 && command === "combat_assign") {
    const now = JSON.parse(await main.ask<string>({ kind: "call", command: "combat_now", args: JSON.stringify(args) }));
    const nodes: unknown[] = now.modes.find((m: { mode: string }) => m.mode === args.mode)?.nodes ?? [];
    const ranked = await Promise.all(nodes.map(async (_, index) => (await ask("combat_rank", { index }))[0]));
    return calculate(command, JSON.stringify({ ...args, ranked }));
  }
  if (LIMIT > 1 && command === "combat_analyse") {
    const shares = await Promise.all(Array.from({ length: LIMIT }, (_, part) => ask("combat_share", { part, of: LIMIT })));
    return calculate(command, JSON.stringify({ ...args, shares }));
  }
  return calculate(command, JSON.stringify(args));
}

const pack = async (file: string) => (await fetch(`${root}donnees/${file}`)).arrayBuffer();

const noScreen: ScreenStatus = {
  supported: false, elevated: false, phase: "off", image: null, message: null, character_id: null, last_character: null, parts: [], needs_summary: false,
  account_id: null, unknown_uid: null, unknown_name: null, samples_left: 0, achievements: 0, bag: 0, tour: null,
};

/** Ce que la page fait elle-même, sans passer par le cœur. */
const here: Record<string, (a: Record<string, string>) => Promise<unknown>> = {
  kits_pack: () => pack("kits.json"),
  suivi_pack: () => pack("suivi.json"),
  modes_pack: () => pack("modes.json"),
  carte_pack: () => pack("carte.json"),
  reference_pack: () => pack("reference.json"),
  ennemis_pack: () => pack("ennemis.json"),
  actus_pack: () => pack("actus.json"),
  // Les données arrivent avec la page, mise à jour d'un bloc (voir update.ts).
  catalogue_update: async () => ({ status: "up_to_date" }),
  kits_update: async () => ({ status: "up_to_date" }),
  combat_update: async () => ({ status: "up_to_date" }),
  modes_update: async () => ({ status: "up_to_date" }),
  carte_update: async () => ({ status: "up_to_date" }),
  reference_update: async () => ({ status: "up_to_date" }),
  ennemis_update: async () => ({ status: "up_to_date" }),
  suivi_update: async () => ({ status: "up_to_date" }),
  screen_status: async () => noScreen,
  account_import_showcase: async () => {
    throw new Error("La vitrine ne se lit que depuis l'app pour Windows. Ici, importe la sauvegarde faite sur ton PC, ou ajoute tes personnages à la main.");
  },
  warps_import: async ({ path }) => JSON.parse(await main.ask({ kind: "warps", bytes: await readFile(path) })),
  warps_export: async ({ accountId, path }) => {
    const r = JSON.parse(await main.ask<string>({ kind: "call", command: "warps_export", args: JSON.stringify({ accountId }) }));
    download(new Blob([JSON.stringify(r.file, null, 1)], { type: "application/json" }), path);
    return r.count;
  },
  text_file_read: async ({ path }) => new TextDecoder().decode(await readFile(path)),
  text_file_write: async ({ path, contents }) => download(new Blob([contents], { type: "application/json" }), path),
  backup_save: async ({ path }) => download(new Blob([await main.ask<Uint8Array<ArrayBuffer>>({ kind: "export" })], { type: "application/octet-stream" }), path),
};

/** Images des nouveautés du jeu, que la source habituelle n'a pas encore. */
export async function newImages(): Promise<Map<string, string>> {
  const { images } = await (await fetch(`${root}donnees/complement.json`)).json();
  const found = Object.entries(images as Record<string, string[]>).map(([path, urls]) => [path, urls.find((u) => u.startsWith("https://raw.githubusercontent.com/")) ?? urls[0]]);
  return new Map(found.filter((x): x is [string, string] => !!x[1]));
}

export async function invoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  await ready;
  if (command in here) return (await here[command](args as Record<string, string>)) as T;
  const text = JSON.stringify(args);
  const long = ["combat_assign", "combat_analyse", "combat_live", "combat_gains", "relics_report", "relics_judge"].includes(command);
  return JSON.parse(await (long ? inTurn(command, args) : main.ask<string>({ kind: "call", command, args: text })));
}

/** Met à jour les données d'ici avec un envoi du PC, lu par l'appareil photo. */
export const receive = (text: string) => main.ask<void>({ kind: "receive", text });
/** Date du dernier envoi reçu, si on peut encore l'annuler. */
export const receivedAt = () => main.ask<number | null>({ kind: "before" });
/** Échange les données actuelles avec celles d'avant le dernier envoi. */
export const undoReceive = () => main.ask<void>({ kind: "undo" });

/** Remplace tout par une sauvegarde faite sur le PC. */
export async function restore(token: string) {
  await main.ask({ kind: "restore", bytes: await readFile(token) });
}
