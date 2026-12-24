// Le cœur de l'app (WebAssembly) dans un fil à part, pour ne jamais figer
// l'écran. Un fil tient la base et l'enregistre dans le navigateur ; un second,
// sans enregistrement, sert aux simulations longues.

/// <reference lib="webworker" />

interface Station {
  call(command: string, args: string): string;
  import_warps(bytes: Uint8Array): string;
  restore(base: Uint8Array): void;
  receive(sent: string): void;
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
  | { kind: "receive"; text: string }
  | { kind: "export" | "before" | "undo" };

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
const load = async (key = "joueur") => (await done((await store()).transaction(STORE).objectStore(STORE).get(key))) as Uint8Array | undefined;
/** Données d'avant le dernier envoi reçu du PC, et sa date. */
const BEFORE = "avant";
const BEFORE_AT = "avant-date";
async function keepBefore(base: Uint8Array) {
  const t = (await store()).transaction(STORE, "readwrite", { durability: "strict" });
  t.objectStore(STORE).put(base, BEFORE);
  t.objectStore(STORE).put(Date.now(), BEFORE_AT);
  await new Promise<void>((ok, no) => { t.oncomplete = () => ok(); t.onerror = t.onabort = () => no(t.error); });
}

let saving: Promise<void> | null = null;
let again = false;
let saved = 0;
/** Une écriture à la fois ; celles qui arrivent entre-temps sont regroupées. */
function save(): Promise<void> {
  again = true;
  return (saving ??= write());
}
async function write() {
  try {
    do {
      again = false;
      const t = (await store()).transaction(STORE, "readwrite", { durability: "strict" });
      t.objectStore(STORE).put(station.export(), "joueur");
      await new Promise<void>((ok, no) => { t.oncomplete = () => ok(); t.onerror = t.onabort = () => no(t.error); });
    } while (again as boolean);
  } catch (e) {
    postMessage({ lost: e instanceof Error ? e.message : String(e) });
  } finally {
    saving = null;
  }
}

function written(): Promise<void> {
  saved = station.changes();
  stamp++;
  return keep ? save() : Promise.resolve();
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
    keep ? alone().then(() => load()) : base,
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
      if (station.changes() !== saved) void written();
      return r;
    }
    case "warps": {
      const r = station.import_warps(m.bytes);
      void written();
      return r;
    }
    case "restore":
      // La page se recharge juste après : l'enregistrement doit être fini.
      station.restore(m.bytes);
      await written();
      return null;
    case "receive": {
      const before = station.export();
      const known = JSON.parse(station.call("accounts_list", "{}")).length > 0;
      station.receive(m.text);
      if (known) await keepBefore(before);
      await written();
      return null;
    }
    case "before":
      return (await load(BEFORE_AT)) ?? null;
    case "undo": {
      const before = await load(BEFORE);
      if (!before) throw "Il n'y a pas de données d'avant à reprendre.";
      const now = station.export();
      station.restore(before);
      await keepBefore(now);
      await written();
      return null;
    }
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
