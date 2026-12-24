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

  constructor(private onlost?: (why: string) => void) {
    this.worker.onmessage = ({ data }) => {
      if ("lost" in data) return this.onlost?.(data.lost);
      const w = this.waiting.get(data.id);
      this.waiting.delete(data.id);
      this.stamp = data.stamp;
      if (data.error !== undefined) w?.no(new Error(data.error));
      else w?.ok(data.result);
    };
    this.worker.onerror = (e) => {
      for (const w of this.waiting.values()) w.no(new Error(`Le moteur de l'app s'est arrêté (${e.message || "mémoire insuffisante"}). Recharge la page.`));
      this.waiting.clear();
    };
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

// Second fil pour les simulations : l'app reste utilisable pendant le calcul.
let calc: { engine: Engine; ready: Promise<void>; stamp: number } | null = null;
async function calculate(command: string, args: string): Promise<string> {
  const base = await main.ask<Uint8Array>({ kind: "export" });
  if (!calc) {
    const engine = new Engine();
    calc = { engine, ready: engine.ask<void>({ kind: "start", root, keep: false, base }), stamp: main.stamp };
  } else if (calc.stamp !== main.stamp) {
    calc.stamp = main.stamp;
    void calc.engine.ask({ kind: "restore", bytes: base });
  }
  await calc.ready;
  return calc.engine.ask({ kind: "call", command, args });
}

const pack = async (file: string) => (await fetch(`${root}donnees/${file}`)).arrayBuffer();

const noScreen: ScreenStatus = {
  supported: false, elevated: false, phase: "off", image: null, message: null, character_id: null, last_character: null, parts: [], needs_summary: false,
  account_id: null, unknown_uid: null, unknown_name: null, samples_left: 0, tour: null,
};

/** Ce que la page fait elle-même, sans passer par le cœur. */
const here: Record<string, (a: Record<string, string>) => Promise<unknown>> = {
  catalogue_pack: () => pack("fr.json"),
  sheets_pack: () => pack("fiches.json"),
  kits_pack: () => pack("kits.json"),
  // Les données arrivent avec la page, mise à jour d'un bloc (voir update.ts).
  catalogue_update: async () => ({ status: "up_to_date" }),
  kits_update: async () => ({ status: "up_to_date" }),
  combat_update: async () => ({ status: "up_to_date" }),
  screen_status: async () => noScreen,
  account_import_showcase: async () => {
    throw new Error("La vitrine ne se lit que depuis l'app pour Windows. Ici, importe la sauvegarde faite sur ton PC, ou ajoute tes personnages à la main.");
  },
  warps_import: async ({ path }) => JSON.parse(await main.ask({ kind: "warps", bytes: await readFile(path) })),
  text_file_read: async ({ path }) => new TextDecoder().decode(await readFile(path)),
  text_file_write: async ({ path, contents }) => download(new Blob([contents], { type: "application/json" }), path),
  backup_save: async ({ path }) => download(new Blob([await main.ask<Uint8Array<ArrayBuffer>>({ kind: "export" })], { type: "application/octet-stream" }), path),
};

export async function invoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  await ready;
  if (command in here) return (await here[command](args as Record<string, string>)) as T;
  const text = JSON.stringify(args);
  const long = command === "combat_assign" || command === "combat_analyse";
  return JSON.parse(await (long ? calculate(command, text) : main.ask<string>({ kind: "call", command, args: text })));
}

/** Remplace tout par une sauvegarde faite sur le PC. */
export async function restore(token: string) {
  await main.ask({ kind: "restore", bytes: await readFile(token) });
}
