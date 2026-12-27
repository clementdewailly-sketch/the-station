// Essai de la version web au format iPhone, dans un vrai navigateur : reprise
// d'une sauvegarde, toutes les pages, simulation, lien reçu, données gardées
// après fermeture, ouverture sans connexion.
//
//   node tools/web/construire.mjs && node tools/web/essai.mjs [dossier de captures]
//
// Le navigateur vient de CHROME, sinon de l'endroit habituel sous Linux.

import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, normalize, resolve } from "node:path";
import { encode } from "uqr";
import { inspect, roster } from "../essai-complet.mjs";
import { Sender, SIZES, squeeze } from "../../ui/src/lib/transfer/codes.ts";

const out = resolve(import.meta.dirname, "../../dist-web");
const shots = process.argv[2];
if (shots) mkdirSync(shots, { recursive: true });
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const js = JSON.stringify;

// --- Serveur, sous le même chemin que la vraie page ---------------------------
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".wasm": "application/wasm", ".svg": "image/svg+xml", ".png": "image/png", ".webmanifest": "application/manifest+json", ".woff2": "font/woff2", ".txt": "text/plain" };
const server = createServer((q, r) => {
  const path = new URL(q.url, "http://x").pathname.replace(/^\/the-station\//, "/");
  const file = join(out, normalize(path === "/" ? "/index.html" : path));
  if (!file.startsWith(out) || !existsSync(file)) return r.writeHead(404).end();
  r.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream" }).end(readFileSync(file));
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
const { port } = server.address();
const home = `http://127.0.0.1:${port}/the-station/`;

// --- Navigateur ---------------------------------------------------------------
const chrome = process.env.CHROME ?? ["/usr/bin/google-chrome", "/usr/bin/chromium", "/opt/pw-browsers/chromium"].find(existsSync);
const profile = mkdtempSync(join(tmpdir(), "essai-web-"));
/** Ce que « filme » l'appareil photo : écrit plus bas, une fois les codes connus. */
const camera = join(profile, "camera.y4m");
const proxy = process.env.HTTPS_PROXY ? [`--proxy-server=${process.env.HTTPS_PROXY}`, "--proxy-bypass-list=127.0.0.1", "--ignore-certificate-errors"] : [];
const browser = spawn(chrome, ["--headless=new", "--no-sandbox", "--remote-debugging-port=0", "--use-fake-ui-for-media-stream", "--use-fake-device-for-media-stream", `--use-file-for-fake-video-capture=${camera}`, `--user-data-dir=${profile}`, ...proxy, "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
const debug = await new Promise((ok, no) => {
  let seen = "";
  browser.stderr.on("data", (d) => { const m = (seen += d).match(/ws:\/\/[^/]+/); if (m) ok(m[0].replace("ws", "http")); });
  browser.on("exit", () => no(new Error(`le navigateur ne démarre pas : ${seen.slice(-400)}`)));
});

/** Sous-stats d'une relique +15 : deux jets chacune, aux valeurs du jeu. */
const subs = [["CriticalChanceBase", 0.058], ["CriticalDamageBase", 0.116], ["SpeedDelta", 4], ["AttackAddedRatio", 0.077], ["HPAddedRatio", 0.077]];

/** Personnage que seul le PC a, au moment de l'envoi. */
const NEW = [1310, 1309, 1112, 1220].find((id) => !roster.includes(id));

const defects = [];
/** Mise en page : signalé, sans bloquer le travail des autres pages. */
const layout = [];
const facts = [];
const errors = [];
/** Images que GitHub a refusé de donner sur le moment (trop de demandes, panne). */
const refused = new Set();
/** Images cassées à l'écran : [où, adresse]. Triées à la fin, une fois tous les refus connus. */
const broken = [];
const IMAGES = "https://raw.githubusercontent.com/";
/** Images de la carte, chez HoYoverse : une panne chez eux ne bloque pas la mise en ligne. */
const MAP = /^https:\/\/[\w-]+\.(hoyoverse|mihoyo)\.com\//;
const far = new Set();
const bare = (url) => url.replace(/\?.*$/, "");
/** Ouvre un onglet au format iPhone et renvoie de quoi le piloter. */
async function open(url) {
  const tab = await (await fetch(`${debug}/json/new?about:blank`, { method: "PUT" })).json();
  const ws = new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise((ok) => (ws.onopen = ok));
  let n = 0;
  const pending = new Map();
  ws.onmessage = ({ data }) => {
    const m = JSON.parse(data);
    if (m.id) pending.get(m.id)?.(m);
    else if (m.method === "Runtime.exceptionThrown") errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
    else if (m.method === "Log.entryAdded" && m.params.entry.level === "error") {
      const { text, url = "" } = m.params.entry;
      if (MAP.test(url) && !/Content Security/.test(text)) far.add(bare(url));
      else if (url.startsWith(IMAGES) && /status of (429|5\d\d)|net::ERR_/.test(text)) refused.add(bare(url));
      else errors.push(`${text} ${url}`);
    }
  };
  const send = (method, params = {}) => new Promise((ok) => (pending.set(++n, ok), ws.send(js({ id: n, method, params }))));
  const page = async (expression) => {
    const { result, error } = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true, userGesture: true });
    if (error) throw new Error(error.message);
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
    return result.result.value;
  };
  for (const d of ["Runtime", "Log", "Page", "DOM", "Network"]) await send(`${d}.enable`);
  await send("Emulation.setDeviceMetricsOverride", { width: 390, height: 844, deviceScaleFactor: 2, mobile: true });
  await send("Emulation.setTouchEmulationEnabled", { enabled: true });
  await send("Page.navigate", { url });
  return { send, page, close: () => fetch(`${debug}/json/close/${tab.id}`) };
}
async function until(what, fn, seconds = 20) {
  const end = Date.now() + seconds * 1000;
  let last;
  while (Date.now() < end) {
    try { const r = await fn(); if (r) return r; } catch (e) { last = e; }
    await wait(150);
  }
  throw new Error(`${what} : rien après ${seconds} s${last ? ` (${last.message})` : ""}`);
}

/** Vidéo des codes affichés par le PC, comme un téléphone tenu à la main : penchée,
 *  un peu floue, sur fond gris, avec des images prises entre deux codes. */
async function filmCodes(text) {
  const [w, h, tilt] = [1920, 1080, 0.07];
  const sender = new Sender(await squeeze(text), SIZES.fast);
  const total = Math.ceil(sender.blocks * 1.6) + 8;
  const views = [];
  for (let seq = 0; seq < total; seq++) {
    const { data: cells, size } = encode(Array.from(sender.frame(seq)), { ecc: "L", border: 4 });
    const px = (h * 0.86) / size;
    const luma = Buffer.alloc(w * h, 70);
    const at = (x, y) => {
      const u = (x - w / 2) * Math.cos(tilt) + (y - h / 2) * Math.sin(tilt);
      const v = (y - h / 2) * Math.cos(tilt) - (x - w / 2) * Math.sin(tilt);
      const line = cells[Math.floor(v / px + size / 2)];
      const on = line?.[Math.floor(u / px + size / 2)];
      return on === undefined ? 70 : on ? 45 : 205;
    };
    for (let y = 1; y < h - 1; y++) for (let x = (w - h) >> 1; x < (w + h) >> 1; x++) luma[y * w + x] = (at(x - 0.7, y - 0.7) + at(x + 0.7, y - 0.7) + at(x - 0.7, y + 0.7) + at(x + 0.7, y + 0.7)) >> 2;
    if (seq % 4 === 3) luma.set(views[seq - 1].subarray(0, (w * h) / 2));
    views.push(luma);
  }
  const colour = Buffer.alloc((w * h) / 2, 128);
  writeFileSync(camera, Buffer.concat([Buffer.from(`YUV4MPEG2 W${w} H${h} F12:1 Ip A1:1 C420jpeg\n`), ...views.flatMap((v) => [Buffer.from("FRAME\n"), v, colour])]));
  return sender.blocks;
}

let t; // onglet en cours
let shot = 0;
const look = async (where, settle = 500) => {
  await wait(settle);
  for (const u of await t.page("[...document.querySelectorAll('img')].filter((i) => i.src && i.complete && !i.naturalWidth).map((i) => i.src)")) broken.push([where, bare(u)]);
  for (const f of (await t.page(`(${inspect})()`)).filter((f) => !f.includes("image(s) absente(s)"))) (/^(déborde|texte coupé)/.test(f) ? layout : defects).push(`${where} : ${f}`);
  for (const f of await t.page(`(${small})()`)) layout.push(`${where} : ${f}`);
  if (!shots) return;
  const { result } = await t.send("Page.captureScreenshot", { format: "jpeg", quality: 70 });
  writeFileSync(join(shots, `${String(++shot).padStart(2, "0")}-${where.replace(/[^\p{L}\d]+/gu, "-")}.jpg`), Buffer.from(result.data, "base64"));
};
/** Propre au téléphone : ce qui sort de l'écran sans faire déborder la page, ou se touche mal. */
function small() {
  const found = [];
  const scrolls = (e) => { for (let p = e.parentElement; p; p = p.parentElement) if (/auto|scroll/.test(getComputedStyle(p).overflowX) && p.tagName !== "MAIN") return true; return false; };
  const box = document.querySelector("dialog[open]") ?? document.querySelector("main");
  for (const e of box.querySelectorAll("button, input, select, h1, h2, h3, p, li, td, a")) {
    const r = e.getBoundingClientRect();
    if (!r.width || !r.height || scrolls(e) || e.closest("[popover]") || getComputedStyle(e).visibility === "hidden") continue;
    const name = (e.getAttribute("aria-label") || e.innerText || e.className || e.tagName).toString().trim().replace(/\s+/g, " ").slice(0, 40);
    if (r.right > innerWidth + 1 || r.left < -1) found.push(`sort de l'écran : « ${name} » (${Math.round(r.left)} à ${Math.round(r.right)})`);
    else if (e.tagName === "BUTTON" && !e.closest("p") && r.height < 28) found.push(`bouton trop petit pour le doigt : « ${name} » (${Math.round(r.height)} px)`);
  }
  return [...new Set(found)].slice(0, 6);
}
const click = async (selector, text = "") => {
  if (!(await t.page(`(() => { const e = [...document.querySelectorAll(${js(selector)})].find((e) => !e.disabled && (e.innerText || "").includes(${js(text)})); e?.click(); return !!e; })()`))) throw new Error(`bouton introuvable : ${selector} ${text}`);
};
const go = async (label) => {
  if (!(await t.page(`!!document.querySelector('nav [aria-label=${js(label)}]')`))) {
    await click("nav .stop", "Plus");
    await until("menu Plus", () => t.page("!!document.querySelector('dialog .list')"));
    await click("dialog .list button", label);
  } else await click(`nav [aria-label=${js(label)}]`);
  await wait(400);
};
const step = async (name, fn) => {
  try { await fn(); } catch (e) { defects.push(`${name} : ${e.message}`); }
};
const started = () => until("ouverture de l'app", () => t.page("!!document.querySelector('nav') && !!document.querySelector('main h1')"), 30);

try {
  // --- Première visite ---------------------------------------------------------
  let from = Date.now();
  t = await open(home);
  await started();
  facts.push(`première ouverture en ${Date.now() - from} ms`);
  await look("Première visite", 900);
  if (await t.page("!!document.querySelector('dialog button.primary')")) await click("dialog button.primary");

  // Sauvegarde fictive, écrite par un second cœur comme le ferait l'app du PC.
  const worker = `assets/${readdirSync(join(out, "assets")).find((f) => /^worker-.*\.js$/.test(f))}`;
  const [saved, sent] = await t.page(`(async () => {
    const w = new Worker(${js(home + worker)}, { type: "module" });
    let n = 0; const waiting = new Map();
    w.onmessage = ({ data }) => { const p = waiting.get(data.id); data.error !== undefined ? p.no(new Error(data.error)) : p.ok(data.result); };
    const ask = (request) => new Promise((ok, no) => { waiting.set(++n, { ok, no }); w.postMessage({ id: n, request }); });
    const call = async (command, args) => JSON.parse(await ask({ kind: "call", command, args: JSON.stringify(args) }));
    await ask({ kind: "start", root: ${js(home)}, keep: false });
    const { id } = await call("account_add", { uid: "700000000" });
    for (const character_id of ${js(roster)}) await call("character_save", { accountId: id, input: { character_id, level: 80, eidolon: character_id % 3, light_cone: null } });
    const run = { at: ${Math.floor(Date.now() / 1000)}, source: "manual", checked: true, success: true, score: null, stars: 3 };
    await call("endgame_save", { accountId: id, run: { ...run, id: "essai-1", mode: "memory_of_chaos", stage: 12, cycles: 6, nodes: [1, 2], teams: [[1308, 1208, 1106, 1303], [1218, 1005, 1307, 1217]] } });
    // Un personnage équipé et quelques pièces dans le sac, pour la page Reliques.
    const relic = (set_id, slot, main) => call("relics_add", { accountId: id, input: { set_id, slot, rarity: 5, level: 15, main, subs: ${js(subs)}.filter(([p]) => p !== main).slice(0, 4) } });
    for (const [slot, main] of [["head", "HPDelta"], ["hands", "AttackDelta"], ["body", "CriticalChanceBase"], ["feet", "AttackAddedRatio"]]) await relic(117, slot, main);
    for (const [slot, main] of [["sphere", "ThunderAddedRatio"], ["rope", "AttackAddedRatio"]]) await relic(306, slot, main);
    const { relics } = await call("relics_report", { accountId: id });
    await call("relics_wear", { accountId: id, characterId: 1308, ids: relics.map((r) => r.id) });
    for (const [slot, main] of [["head", "HPDelta"], ["body", "CriticalDamageBase"]]) await relic(118, slot, main);
    await call("achievements_set", { accountId: id, ids: [4010101], done: true });
    const item = (i) => ({ uid: "700000000", id: String(1700000000000000000n + BigInt(i)), gacha_id: "2003", gacha_type: "11", item_id: i % 45 === 44 ? "1308" : "20000", name: i % 45 === 44 ? "Acheron" : "Flèches", item_type: i % 45 === 44 ? "Personnage" : "Cône de lumière", rank_type: i % 45 === 44 ? "5" : "3", count: "1", time: "2025-01-" + String(1 + (i % 28)).padStart(2, "0") + " 12:00:00" });
    await ask({ kind: "warps", bytes: new TextEncoder().encode(JSON.stringify({ info: { uid: "700000000", lang: "fr-fr", srgf_version: "v1.0", region_time_zone: 1 }, list: [...Array(100).keys()].map(item) })) });
    const bytes = await ask({ kind: "export" });
    // Le PC a ensuite un personnage de plus, que l'iPhone recevra par les codes.
    await call("character_save", { accountId: id, input: { character_id: ${NEW}, level: 80, eidolon: 0, light_cone: null } });
    const pack = await call("transfer_pack", {});
    w.terminate();
    let s = ""; for (const b of bytes) s += String.fromCharCode(b);
    return [btoa(s), pack];
  })()`);
  const copy = join(profile, "sauvegarde.sqlite");
  writeFileSync(copy, Buffer.from(saved, "base64"));

  // --- Reprise de la sauvegarde, par le vrai choix de fichier ------------------
  await step("Reprise de la sauvegarde", async () => {
    await go("Compte et import");
    await look("Compte, sans données");
    // Le champ de fichier n'est pas dans la page : on le retient à sa création.
    await t.page("(() => { const click = HTMLInputElement.prototype.click; HTMLInputElement.prototype.click = function () { if (this.type === 'file') window.essai = this; else click.call(this); }; })()");
    await t.page("document.querySelector('main details:has(button)').open = true");
    await click("main button", "Choisir la sauvegarde");
    await until("choix du fichier", () => t.page("!!window.essai"));
    const { result } = await t.send("Runtime.evaluate", { expression: "window.essai" });
    await t.send("DOM.setFileInputFiles", { files: [copy], objectId: result.result.objectId });
    await until("données reprises", () => t.page("!window.essai && document.querySelectorAll('nav .stop').length === 5"));
    await started();
    await go("Personnages");
    const count = await until("personnages repris", () => t.page("document.querySelectorAll('button.portrait').length"));
    if (count !== roster.length) defects.push(`Reprise : ${count} personnages au lieu de ${roster.length}`);
    facts.push(`sauvegarde reprise, ${count} personnages`);
  });

  // --- Mise à jour depuis le PC, par l'appareil photo, puis retour en arrière ------
  await step("Réception du PC", async () => {
    const blocks = await filmCodes(sent);
    const owned = async (what, wanted) => {
      await started();
      await go("Personnages");
      await until(what, () => t.page(`document.querySelectorAll('button.portrait').length === ${wanted}`));
    };
    await go("Accueil");
    await click("main button", "Recevoir du PC");
    const from = Date.now();
    await t.page("window.avant = true");
    await until("caméra ouverte", () => t.page("document.querySelector('dialog video')?.videoWidth > 0"));
    await look("Réception du PC", 100);
    await until("codes lus et page rechargée", () => t.page("!window.avant && !!document.querySelector('nav')"), 60).catch(async (e) => {
      throw new Error(`${e.message} ; à l'écran : ${await t.page("document.querySelector('dialog')?.innerText")}`);
    });
    facts.push(`données reçues du PC en ${Date.now() - from} ms (${blocks} blocs)`);
    await until("message de réussite", () => t.page("document.body.innerText.includes('Données du PC reçues')"), 10);
    await owned("personnage reçu du PC", roster.length + 1);
    await go("Compte et import");
    await t.page("window.avant = true");
    await click("main button", "Revenir aux données d'avant");
    await until("page rechargée", () => t.page("!window.avant && !!document.querySelector('nav')"), 30);
    await owned("données d'avant reprises", roster.length);
  });

  // --- Toutes les pages, avec leurs onglets -------------------------------------
  const all = ["Accueil", "Personnages", "Boss et simulation", "Fin de jeu", ...(await t.page("(async () => { [...document.querySelectorAll('nav .stop')].at(-1).click(); await new Promise((r) => setTimeout(r, 300)); const l = [...document.querySelectorAll('dialog .list button')].map((b) => b.innerText.trim()); document.querySelector('dialog button[aria-label=Fermer]').click(); return l; })()"))];
  for (const p of all)
    await step(p, async () => {
      await go(p);
      await look(p, 900);
      if (p === "Boss et simulation") return;
      const tabs = await t.page("document.querySelectorAll('main [role=tab]').length");
      for (let i = 1; i < tabs; i++) {
        const name = await t.page(`(() => { const e = document.querySelectorAll('main [role=tab]')[${i}]; e.click(); return e.innerText.trim(); })()`);
        await look(`${p}, ${name}`, 350);
      }
    });
  facts.push(`${all.length} pages vues`);

  await step("Fiche", async () => {
    await go("Personnages");
    await until("personnages", () => t.page("document.querySelectorAll('button.portrait').length"));
    await click("button.portrait");
    const tabs = await until("onglets", () => t.page("document.querySelectorAll('main [role=tab]').length"));
    for (let i = 0; i < tabs; i++) {
      const name = await t.page(`(() => { const e = document.querySelectorAll('main [role=tab]')[${i}]; e.click(); return e.innerText.trim(); })()`);
      await look(`Fiche, ${name}`, 400);
    }
    // Retour d'un balayage du doigt : la page précédente, pas la sortie de l'app.
    await t.page("history.back()");
    await until("retour à la liste", () => t.page("document.querySelector('main h1')?.innerText === 'Personnages'"), 5);
  });

  await step("Carte", async () => {
    await go("Carte");
    await until("points de la carte", () => t.page("document.querySelectorAll('main .point').length"));
    await t.page("document.querySelector('main .point.collect, main .point.visible, main .point.puzzle').click()");
    await click("main aside button", "Trouvé");
    await until("point coché", () => t.page("document.querySelectorAll('main .point.done').length === 1"), 5);
    await look("Carte, point ouvert", 900);
  });

  await step("Simulation", async () => {
    await go("Boss et simulation");
    from = Date.now();
    await until("meilleures équipes", () => t.page("!document.querySelector('main .wait') && document.querySelectorAll('.main li .pick').length"), 90);
    const search = Date.now() - from;
    await look("Simulation, équipes");
    await click(".main li .pick");
    from = Date.now();
    await until("combats rejoués", () => t.page("document.querySelectorAll('.below > .rise').length"), 60);
    const replay = Date.now() - from;
    for (const [i, name] of ["chances de victoire", "combat à regarder"].entries()) {
      await t.page(`document.querySelectorAll('.main .rise, .below > .rise')[${i}]?.scrollIntoView()`);
      await look(`Simulation, ${name}`);
    }
    await until("analyse", () => t.page("!!document.querySelector('.verdict .big-num')"), 180);
    facts.push(`équipes en ${search} ms, combats rejoués en ${replay} ms, analyse en ${Date.now() - from} ms`);
    await t.page("document.querySelector('.verdict').scrollIntoView()");
    await look("Simulation, analyse");
  });

  // --- Lien fait par l'app, ouvert dans la page -----------------------------------
  let link;
  await step("Partage", async () => {
    await go("Personnages");
    await until("personnages", () => t.page("document.querySelectorAll('button.portrait').length"));
    await click("button.portrait");
    await until("fiche", () => t.page("!!document.querySelector('.hero h1')"));
    await t.page("[...document.querySelectorAll('main button')].find((b) => /^Partager/.test(b.innerText.trim() || b.getAttribute('aria-label') || '')).click()");
    await until("image", () => t.page("!!document.querySelector('dialog .view img:not(.old)')?.naturalWidth && !document.querySelector('dialog button:disabled')"), 40);
    await look("Partage");
    link = await t.page(`(async () => { let got = ""; navigator.clipboard.writeText = async (x) => { got = x; }; [...document.querySelectorAll("dialog button")].find((b) => b.innerText.includes("lien")).click(); await new Promise((r) => setTimeout(r, 300)); return got; })()`);
    if (!link.includes("#p=")) throw new Error(`lien inattendu : ${link}`);
    await click("dialog button[aria-label=Fermer]");
    // Même onglet : le lien change seulement la fin de l'adresse.
    await t.page(`location.hash = ${js(link.slice(link.indexOf("#")))}`);
    await until("lien ouvert", () => t.page("/^Build/.test(document.querySelector('main h1')?.innerText ?? '')"), 10);
    await look("Lien reçu");
  });

  // --- Fermer, couper la connexion, rouvrir --------------------------------------
  await step("Hors connexion", async () => {
    await until("copie pour le hors connexion", () => t.page("navigator.serviceWorker.ready.then((r) => !!r.active && caches.keys().then((k) => k.some((n) => n.startsWith('app-'))))"), 40);
    await wait(500);
    await t.close();
    server.close();
    server.closeAllConnections();
    const before = errors.length;
    t = await open(home + (link ? link.slice(link.indexOf("#")) : ""));
    await started();
    if (link) await until("lien ouvert sans connexion", () => t.page("/^Build/.test(document.querySelector('main h1')?.innerText ?? '')"), 10);
    await go("Personnages");
    const kept = await until("personnages gardés", () => t.page("document.querySelectorAll('button.portrait').length"));
    if (kept !== roster.length) defects.push(`Après fermeture : ${kept} personnages au lieu de ${roster.length}`);
    // Sans serveur, seule la recherche d'une nouvelle version peut échouer.
    const others = errors.splice(before).filter((e) => !/sw\.js|ERR_CONNECTION_REFUSED/.test(e));
    errors.push(...others);
    facts.push("rouverte sans connexion, données gardées");
    await look("Hors connexion");
  });
} catch (e) {
  defects.push(e.message);
}

/** Fichiers d'une source à une révision, demandés à git : il ne compte pas dans la limite des images. */
function listing(repo, revision) {
  const dir = mkdtempSync(join(tmpdir(), "images-"));
  const git = (...args) => execFileSync("git", ["-C", dir, ...args], { encoding: "utf8", maxBuffer: 1 << 28, timeout: 90_000, stdio: ["ignore", "pipe", "ignore"] });
  try {
    git("init", "-q");
    git("fetch", "-q", "--depth=1", "--filter=blob:none", `https://github.com/${repo}`, revision);
    return new Set(git("-c", "core.quotePath=false", "ls-tree", "-r", "--name-only", "FETCH_HEAD").split("\n"));
  } catch {
    return null;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

// Une image cassée sans refus de GitHub est un défaut. Une image refusée aussi,
// si la source ne l'a pas : le refus ne doit pas cacher une image absente.
if (far.size) facts.push(`${far.size} image(s) de la carte non reçue(s) de HoYoverse`);
for (const [where, url] of broken) if (!refused.has(url) && !MAP.test(url)) defects.push(`${where} : image absente, ${decodeURIComponent(url)}`);
if (refused.size) {
  const known = new Map();
  let unsure = 0;
  for (const url of refused) {
    const [owner, name, revision, ...path] = decodeURIComponent(url.slice(IMAGES.length)).split("/");
    const from = `${owner}/${name} ${revision}`;
    if (!known.has(from)) known.set(from, listing(`${owner}/${name}`, revision));
    const files = known.get(from);
    if (!files) unsure++;
    else if (!files.has(path.join("/"))) defects.push(`image absente de la source : ${decodeURIComponent(url)}`);
  }
  facts.push(`${refused.size} image(s) refusée(s) un moment par GitHub, ${unsure ? `dont ${unsure} non vérifiée(s)` : "toutes présentes dans la source ou signalées"}`);
  if (unsure) layout.push(`${unsure} image(s) refusée(s) par GitHub, et liste de la source illisible : présence non vérifiée`);
}

defects.push(...new Set(errors.map((e) => `erreur dans la page : ${e}`)));
browser.kill();
server.close();
await wait(500);
rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
const github = !!process.env.GITHUB_ACTIONS;
const list = [...new Set(defects)];
const line = (l) => l.join(github ? "%0A" : "\n  ").replaceAll(github ? "\n" : "\0", " ");
console.log(`${github ? "::notice title=Essai web::" : "Essai web\n  "}${line(facts)}`);
if (layout.length) console.log(`${github ? "::warning title=Essai web, mise en page::" : "\n"}${layout.length} défaut(s) de mise en page${github ? "%0A" : "\n  "}${line([...new Set(layout)].slice(0, 60))}`);
if (list.length) console.log(`${github ? "::error title=Essai web::" : "\n"}${list.length} défaut(s)${github ? "%0A" : "\n  "}${line(list.slice(0, 60))}`);
process.exit(list.length ? 1 : 0);
