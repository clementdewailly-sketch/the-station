// Programme de service de la version web : l'app s'ouvre sans connexion.
// FICHIERS et VERSION sont remplis par construire.mjs.
const VERSION = "__VERSION__";
const FICHIERS = __FICHIERS__;
const APP = `app-${VERSION}`;
const IMAGES = "images";
const MAX_IMAGES = 900;

self.addEventListener("install", (e) => {
  e.waitUntil(
    caches.open(APP).then(async (c) => {
      // Ce qui n'a pas changé depuis la version précédente n'est pas retéléchargé.
      await Promise.all(
        FICHIERS.map(async ([file, hash]) => {
          const key = `${file}?v=${hash}`;
          const known = await caches.match(key);
          const r = known ?? (await fetch(file, { cache: "no-cache" }));
          if (!r.ok) throw new Error(`${file} : ${r.status}`);
          await c.put(key, r.clone());
        }),
      );
    }),
  );
});

self.addEventListener("activate", (e) => {
  e.waitUntil(
    (async () => {
      for (const k of await caches.keys()) if (k.startsWith("app-") && k !== APP) await caches.delete(k);
      await self.clients.claim();
    })(),
  );
});

self.addEventListener("message", (e) => {
  if (e.data === "remplacer") self.skipWaiting();
});

const known = new Map(FICHIERS.map(([file, hash]) => [new URL(file, self.registration.scope).href, `${file}?v=${hash}`]));

// La source limite le nombre de demandes. On en fait donc peu à la fois, et un
// refus passager (429, 5xx) met toutes les images en pause avant de redemander.
const MAX_DOWNLOADS = 6;
const PAUSES = [2000, 6000];
let running = 0;
let resumeAt = 0;
const queue = [];

async function download(url) {
  if (running >= MAX_DOWNLOADS) await new Promise((ok) => queue.push(ok));
  else running++;
  try {
    for (let i = 0; ; i++) {
      while (Date.now() < resumeAt) await new Promise((ok) => setTimeout(ok, resumeAt - Date.now()));
      const r = await fetch(url, { mode: "cors", credentials: "omit" });
      if ((r.status !== 429 && r.status < 500) || i >= PAUSES.length) return r;
      resumeAt = Math.max(resumeAt, Date.now() + PAUSES[i]);
    }
  } finally {
    // La place passe directement à la demande suivante.
    if (queue.length) queue.shift()();
    else running--;
  }
}

async function image(request) {
  const cache = await caches.open(IMAGES);
  const url = request.url.replace(/\?.*$/, "");
  const hit = await cache.match(url);
  if (hit) return hit;
  // Demandée avec l'accord de la source, pour pouvoir la garder et la dessiner.
  const r = await download(url);
  if (r.ok) {
    await cache.put(url, r.clone());
    const keys = await cache.keys();
    if (keys.length > MAX_IMAGES) await Promise.all(keys.slice(0, keys.length - MAX_IMAGES).map((k) => cache.delete(k)));
  }
  return r;
}

self.addEventListener("fetch", (e) => {
  if (e.request.method !== "GET") return;
  const url = new URL(e.request.url);
  if (url.hostname === "raw.githubusercontent.com" && url.pathname.endsWith(".png")) return e.respondWith(image(e.request));
  if (url.origin !== location.origin) return;
  const page = e.request.mode === "navigate" ? new URL("index.html", self.registration.scope).href : url.origin + url.pathname;
  const key = known.get(page);
  if (key) e.respondWith(caches.open(APP).then((c) => c.match(key)).then((r) => r ?? fetch(e.request)));
});
