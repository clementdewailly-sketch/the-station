// Le cœur de l'app (WebAssembly) dans un fil à part, pour ne jamais figer
// l'écran. Un fil tient la base et l'enregistre dans le navigateur ; un second,
// sans enregistrement, sert aux simulations longues.

/// <reference lib="webworker" />

interface Station {
  call(command: string, args: string): string;
  import_warps(bytes: Uint8Array): string;
  restore(base: Uint8Array): void;
  export(): Uint8Array<ArrayBuffer>;
  changes(): number;
}
interface Module {
  default(options: { module_or_path: string }): Promise<unknown>;
  Station: new (base: Uint8Array, catalogue: Uint8Array, kits: Uint8Array, sheets: Uint8Array, rotations: Uint8Array, scripts: Uint8Array, library: string, complement: Uint8Array, suivi: Uint8Array) => Station;
}

export type Request =
  | { kind: "start"; root: string; keep: boolean; base?: Uint8Array }
  | { kind: "call"; command: string; args: string }
  | { kind: "warps" | "restore"; bytes: Uint8Array }
  | { kind: "export" };

let station: Station;
let keep = false;
/** Change à chaque écriture : dit à la page si une copie de la base est périmée. */
let stamp = 0;

// ---------------------------------------------------------------------------
// Enregistrement dans le navigateur (IndexedDB)
// ---------------------------------------------------------------------------

const STORE = "base";
const done = <T>(r: IDBRequest<T>) => new Promise<T>((ok, no) => { r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error); });

let opened: Promise<IDBDatabase> | null = null;
function store(): Promise<IDBDatabase> {
  if (!opened) {
    const r = indexedDB.open("the-station", 1);
    r.onupgradeneeded = () => r.result.createObjectStore(STORE);
    opened = done(r);
  }
  return opened;
}
const load = async () => (await done((await store()).transaction(STORE).objectStore(STORE).get("joueur"))) as Uint8Array | undefined;

let saving = false;
let again = false;
let saved = 0;
/** Une écriture à la fois ; celles qui arrivent entre-temps sont regroupées. */
async function save() {
  if (saving) return void (again = true);
  saving = true;
  try {
    do {
      again = false;
      const t = (await store()).transaction(STORE, "readwrite", { durability: "strict" });
      t.objectStore(STORE).put(station.export(), "joueur");
      await new Promise<void>((ok, no) => { t.oncomplete = () => ok(); t.onerror = t.onabort = () => no(t.error); });
    } while (again);
  } catch (e) {
    postMessage({ lost: e instanceof Error ? e.message : String(e) });
  } finally {
    saving = false;
  }
}

function written() {
  saved = station.changes();
  stamp++;
  if (keep) void save();
}

/** Deux onglets ouverts écraseraient chacun le travail de l'autre. */
async function alone() {
  if (!navigator.locks) return;
  await new Promise<void>((ok, no) => {
    const wait = new AbortController();
    const late = setTimeout(() => wait.abort(), 4000);
    navigator.locks
      .request("the-station", { signal: wait.signal }, () => {
        clearTimeout(late);
        ok();
        return new Promise(() => {}); // gardé tant que la page est ouverte
      })
      .catch(() => no(new Error("The Station est déjà ouverte dans un autre onglet. Ferme-le, puis recharge cette page.")));
  });
}

// ---------------------------------------------------------------------------

async function start(root: string, base?: Uint8Array) {
  const bytes = async (file: string) => {
    const r = await fetch(root + file);
    if (!r.ok) throw new Error(`Téléchargement incomplet (${file}). Vérifie ta connexion, puis recharge la page.`);
    return new Uint8Array(await r.arrayBuffer());
  };
  const [module, catalogue, kits, sheets, rotations, scripts, library, complement, suivi, known] = await Promise.all([
    import(/* @vite-ignore */ `${root}coeur/station_web.js`) as Promise<Module>,
    bytes("donnees/fr.json"), bytes("donnees/kits.json"), bytes("donnees/fiches.json"), bytes("donnees/rotations.json"), bytes("donnees/comportements.json"), bytes("donnees/combat.txt"), bytes("donnees/complement.json"), bytes("donnees/suivi.json"),
    keep ? alone().then(load) : base,
  ]);
  await module.default({ module_or_path: `${root}coeur/station_web_bg.wasm` });
  station = new module.Station(known ?? new Uint8Array(), catalogue, kits, sheets, rotations, scripts, new TextDecoder().decode(library), complement, suivi);
  saved = station.changes();
}

async function answer(m: Request): Promise<unknown> {
  switch (m.kind) {
    case "start":
      keep = m.keep;
      return start(m.root, m.base);
    case "call": {
      const r = station.call(m.command, m.args);
      if (station.changes() !== saved) written();
      return r;
    }
    case "warps": {
      const r = station.import_warps(m.bytes);
      written();
      return r;
    }
    case "restore":
      station.restore(m.bytes);
      written();
      return null;
    case "export":
      return station.export();
  }
}

// Une demande après l'autre, dans l'ordre d'arrivée.
let queue: Promise<unknown> = Promise.resolve();
self.onmessage = (e: MessageEvent<{ id: number; request: Request }>) => {
  const { id, request } = e.data;
  queue = queue.then(async () => {
    try {
      postMessage({ id, result: await answer(request), stamp });
    } catch (x) {
      // Le cœur répond ses refus en texte ; une vraie erreur vient d'un arrêt.
      postMessage({ id, error: x instanceof Error ? x.message : String(x), broken: x instanceof Error, stamp });
    }
  });
};
