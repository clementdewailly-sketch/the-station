// Lance l'app Windows construite et vérifie qu'elle fonctionne vraiment :
// l'interface s'affiche, les images locales se chargent, une fiche s'ouvre.
// node tools/essai-demarrage.mjs chemin/vers/the-station.exe
//
// Sur les machines de GitHub (ou avec ESSAI_COMPLET=1), l'essai crée ensuite un
// compte fictif, lance de vraies simulations, essaie chaque réglage et parcourt
// tous les écrans. À ne pas faire sur un ordinateur où l'app sert vraiment : le
// compte et les réglages d'essai y resteraient.

import { execFileSync, spawn } from "node:child_process";
import { basename } from "node:path";
import { tour } from "./essai-complet.mjs";

const PORT = 9333;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

async function until(what, fn, seconds = 60) {
  const end = Date.now() + seconds * 1000;
  let last;
  while (Date.now() < end) {
    try {
      const r = await fn();
      if (r) return r;
    } catch (e) {
      last = e;
    }
    await wait(500);
  }
  throw new Error(`${what} : rien après ${seconds} s${last ? ` (${last.message})` : ""}`);
}

// Les machines de GitHub lancent tout en administrateur : WebView2 y ignore la
// variable d'environnement et n'écoute que cette règle du registre. Elle n'est
// posée que là, jamais par l'app elle-même.
if (process.env.GITHUB_ACTIONS) {
  execFileSync("reg", ["add", "HKLM\\SOFTWARE\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments", "/v", basename(process.argv[2]), "/t", "REG_SZ", "/d", `--remote-debugging-port=${PORT}`, "/f"]);
}

const app = spawn(process.argv[2], {
  env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` },
  stdio: ["ignore", "pipe", "pipe"],
});
let output = "";
app.stdout.on("data", (d) => (output += d));
app.stderr.on("data", (d) => (output += d));

/** Ce que Windows sait de l'app, pour comprendre un échec sans y avoir accès. */
function diagnose() {
  const ask = (script) => {
    try {
      return execFileSync("powershell", ["-NoProfile", "-Command", script], { encoding: "utf8", timeout: 30000 }).trim().replaceAll(/\s*\n\s*/g, " ; ");
    } catch (e) {
      return `? (${e.message.split("\n")[0]})`;
    }
  };
  return [
    `sortie : ${app.exitCode ?? "app toujours ouverte"}`,
    `messages : ${output.slice(-800) || "aucun"}`,
    `fenêtre : ${ask(`Get-Process -Id ${app.pid} | ForEach-Object { "$($_.MainWindowTitle) répond=$($_.Responding)" }`)}`,
    `WebView2 : ${ask("Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | Select-Object -First 1 -ExpandProperty CommandLine")}`,
    `port : ${ask(`Get-NetTCPConnection -State Listen -LocalPort ${PORT} -ErrorAction SilentlyContinue | ForEach-Object { $_.LocalAddress }`)}`,
    `journal : ${ask("Get-WinEvent -FilterHashtable @{LogName='Application';Level=2;StartTime=(Get-Date).AddMinutes(-3)} -MaxEvents 2 -ErrorAction SilentlyContinue | ForEach-Object { $_.Message.Substring(0,[Math]::Min(400,$_.Message.Length)) }")}`,
  ].join("%0A");
}

let failed = false;
try {
  const target = await until("Ouverture de la fenêtre", async () =>
    (await (await fetch(`http://127.0.0.1:${PORT}/json`)).json()).find((t) => t.type === "page" && !t.url.startsWith("about:")),
  );
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((ok, ko) => ((ws.onopen = ok), (ws.onerror = () => ko(new Error("connexion à la fenêtre refusée")))));
  let n = 0;
  const pending = new Map();
  const errors = [];
  ws.onmessage = ({ data }) => {
    const m = JSON.parse(data);
    if (m.id) pending.get(m.id)?.(m);
    else if (m.method === "Runtime.exceptionThrown") errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
    else if (m.method === "Log.entryAdded" && m.params.entry.level === "error") errors.push(`${m.params.entry.text} ${m.params.entry.url ?? ""}`);
  };
  const send = (method, params = {}) => new Promise((ok) => (pending.set(++n, ok), ws.send(JSON.stringify({ id: n, method, params }))));
  const page = async (expression) => {
    const { result } = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
    if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
    return result.result.value;
  };
  await send("Runtime.enable");
  await send("Log.enable");

  const title = await until("Accueil", () => page("document.querySelector('main h1')?.innerText"));
  await page("document.querySelector('nav [aria-label=\"Personnages\"]').click()");
  const cards = await until("Liste des personnages", () => page("document.querySelector('main [type=search]') && document.querySelectorAll('button.portrait').length"));
  const images = "[...document.querySelectorAll('main img')].filter((i) => i.complete && i.naturalWidth > 0 && /station|StarRailRes/.test(i.src)).length";
  const shown = await until("Images locales", async () => { const c = await page(images); return c >= 10 && c; });
  await page("document.querySelector('button.portrait').click()");
  const name = await until("Fiche d'un personnage", () => page("document.querySelector('[role=tablist]') && document.querySelector('main h1')?.innerText"));
  await page("[...document.querySelectorAll('[role=tab]')].find((t) => t.innerText.startsWith('Compétences')).click()");
  await until("Compétences", () => page("document.querySelector('main').innerText.includes('Attaque normale')"));
  await page("document.querySelector('nav [aria-label=\"Boss et simulation\"]').click()");
  const boss = await until("Boss du moment", () => page("document.querySelector('main li.boss strong')?.innerText"));
  const engine = await page("navigator.userAgent.match(/Chrome.([0-9]+)/)?.[1]");
  console.log(`::notice title=Essai au démarrage::Accueil « ${title} », ${cards} personnages, ${shown} images locales affichées, fiche « ${name} » ouverte, boss « ${boss} », moteur ${engine}, ${errors.length} erreur(s) dans la page ${errors.slice(0, 5).join(" | ").replaceAll("\n", " ")}`);

  if (process.env.GITHUB_ACTIONS || process.env.ESSAI_COMPLET) {
    const { facts, defects } = await tour({ page, send, wait, until, port: PORT });
    defects.push(...new Set(errors.map((e) => `erreur dans la page : ${e}`)));
    const line = (list) => list.join("%0A").replaceAll("\n", " ");
    console.log(`::notice title=Essai complet::${line(facts)}`);
    if (defects.length) {
      failed = true;
      console.log(`::error title=Essai complet::${defects.length} défaut(s)%0A${line(defects.slice(0, 40))}`);
    }
  }
} catch (e) {
  failed = true;
  console.log(`::error title=Essai au démarrage::${e.message.replaceAll("\n", " ")}%0A${diagnose().replaceAll("\n", "%0A")}`);
}
app.kill();
process.exit(failed ? 1 : 0);
