// Deuxième partie de l'essai Windows : parcourt toute l'app avec un compte
// fictif et relève les défauts visibles (page vide, débordement, image absente,
// message d'erreur, réglage sans effet). Appelé par essai-demarrage.mjs.

/** Équipes connues, saisies à la main dans l'app : sans reliques, comme un ajout manuel. */
export const roster = [1308, 1208, 1106, 1218, 1303, 1005, 1307, 1217, 1309, 1220, 1304, 1112];

/** Exécuté dans la page : ce qui cloche sur l'écran affiché. */
export function inspect() {
  const found = [];
  const main = document.querySelector("main");
  const name = (e) => (e.getAttribute("aria-label") || e.innerText || e.className || e.tagName).toString().trim().replace(/\s+/g, " ").slice(0, 40);
  if (!main || main.innerText.trim().length < 20) found.push("page vide");
  for (const e of [document.scrollingElement, main]) {
    if (e && e.scrollWidth > e.clientWidth + 1) found.push(`déborde en largeur (${e.scrollWidth} pour ${e.clientWidth})`);
  }
  const broken = [...document.querySelectorAll("img")].filter((i) => i.src && i.complete && !i.naturalWidth && !/carte(\/|%2F)/.test(i.src));
  if (broken.length) found.push(`${broken.length} image(s) absente(s), dont ${decodeURIComponent(broken[0].src)}`);
  // Les cartes illustrées sont exclues : leur image s'agrandit exprès sous la souris.
  for (const b of document.querySelectorAll("button:not(.portrait), .portrait strong, h1, h2, h3, .tag")) {
    const r = b.getBoundingClientRect();
    if (!r.width || getComputedStyle(b).textOverflow === "ellipsis") continue;
    if (b.scrollWidth > b.clientWidth + 2 && getComputedStyle(b).display !== "inline") found.push(`texte coupé : « ${name(b)} »`);
  }
  for (const t of document.querySelectorAll("[role=alert]")) found.push(`message d'erreur : ${t.innerText.trim()}`);
  if (/\b(undefined|NaN|null|\[object)/.test(main?.innerText ?? "")) found.push(`texte technique visible : ${main.innerText.match(/.{0,30}\b(undefined|NaN|null|\[object).{0,20}/)[0]}`);
  return [...new Set(found)];
}

export async function tour({ page, send, wait, until, port }) {
  const facts = [];
  const defects = [];
  const js = JSON.stringify;
  const look = async (where) => {
    await wait(700);
    for (const f of await page(`(${inspect})()`)) defects.push(`${where} : ${f}`);
  };
  const click = async (selector, text = "") => {
    const ok = await page(`(() => { const e = [...document.querySelectorAll(${js(selector)})].find((e) => !e.disabled && (e.innerText || "").includes(${js(text)})); e?.click(); return !!e; })()`);
    if (!ok) throw new Error(`bouton introuvable : ${selector} ${text}`);
  };
  const open = async (label) => {
    await click(`nav [aria-label=${js(label)}]`);
    await until(label, () => page(`document.querySelector('nav [aria-label=${js(label)}]').getAttribute('aria-current') === 'page'`), 15);
  };
  const step = async (name, fn) => {
    try {
      await fn();
    } catch (e) {
      defects.push(`${name} : ${e.message}`);
    }
  };

  // --- Compte fictif ---------------------------------------------------------
  const real = await page("'__TAURI_INTERNALS__' in window");
  if (real) {
    await page(`(async () => {
      const call = (command, args) => window.__TAURI_INTERNALS__.invoke("core_call", { command, args });
      const { id } = await call("account_add", { uid: "700000000" });
      for (const character_id of ${js(roster)}) await call("character_save", { accountId: id, input: { character_id, level: 80, eidolon: 0, light_cone: null } });
    })()`);
    await page("location.reload()");
    await wait(1500);
  } else {
    // Interface seule (npx vite) : le faux cœur fournit la vitrine.
    await open("Compte et import");
    await page("(() => { const i = document.querySelector('input[inputmode=numeric]'); i.value = '700000000'; i.dispatchEvent(new Event('input', { bubbles: true })); })()");
    await wait(300);
    await click("form button", "Ajouter");
    await wait(1500);
  }
  await until("Accueil avec un compte", () => page("!!document.querySelector('nav [aria-label=Accueil]')"));

  // --- Tous les écrans -------------------------------------------------------
  const pages = await page("[...document.querySelectorAll('nav .stop')].map((b) => b.getAttribute('aria-label'))");
  for (const p of pages) await step(p, async () => { await open(p); await look(p); });

  await step("Équipe enregistrée", async () => {
    const field = (selector, value) => page(`(() => { const i = document.querySelector(${js(selector)}); i.value = ${js(value)}; i.dispatchEvent(new Event("input", { bubbles: true })); })()`);
    await open("Équipes");
    await click("button", "Nouvelle équipe");
    await until("Fenêtre de composition", () => page("!!document.querySelector('dialog .grid .one')"));
    await field("dialog .field input", "Équipe d'essai");
    for (let i = 0; i < 4; i++) await click("dialog .grid .one[aria-pressed=false]");
    await look("Nouvelle équipe");
    await click("dialog button", "Enregistrer");
    await until("Équipe dans la page", () => page(`[...document.querySelectorAll("main .card h2")].some((h) => h.innerText === "Équipe d'essai")`));
    await look("Équipes, avec une équipe");
  });

  await step("Bulles d'aide", async () => {
    await open("Vœux");
    const out = await page(`(async () => {
      const out = [];
      for (const t of document.querySelectorAll("main .term")) {
        // Comme un joueur : on ne survole que ce qui est à l'écran.
        t.scrollIntoView({ block: "nearest", behavior: "instant" });
        await new Promise((r) => setTimeout(r, 60));
        t.dispatchEvent(new PointerEvent("pointerenter"));
        await new Promise((r) => setTimeout(r, 60));
        const r = t.querySelector("[popover]").getBoundingClientRect(), at = t.getBoundingClientRect();
        if (!r.width || r.left < 0 || r.right > innerWidth || r.bottom > innerHeight || r.top < 0 || Math.abs(r.top - at.bottom) > 20 && Math.abs(r.bottom - at.top) > 20) out.push(t.innerText.trim());
        t.dispatchEvent(new PointerEvent("pointerleave"));
      }
      return out;
    })()`);
    for (const t of out) defects.push(`Bulle d'aide mal placée : ${t}`);
  });

  await step("Actualités", async () => {
    await open("Accueil");
    await click("main [aria-label='Ouvrir : Actualités']");
    await until("Page Actualités", () => page("document.querySelector('main h1')?.innerText.match(/Actualités|Annonces/)"));
    const count = await until("liste", () => page("document.querySelectorAll('main ul li').length > 9 && document.querySelectorAll('main ul li').length"));
    await look("Actualités");
    facts.push(`Actualités : ${count} publications affichées`);
  });

  if (real) await step("Aide en direct", async () => {
    await open("Guerres des monnaies");
    await click("main [role=tab]", "En direct");
    await click("main button", "Ouvrir l'aide");
    const found = async () => (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === "page" && t.url.endsWith("#aide"));
    const target = await until("Petite fenêtre", found, 20);
    const ws = new WebSocket(target.webSocketDebuggerUrl);
    await new Promise((ok, ko) => ((ws.onopen = ok), (ws.onerror = () => ko(new Error("connexion à la petite fenêtre refusée")))));
    const inside = (expression) => new Promise((ok) => {
      ws.onmessage = ({ data }) => ok(JSON.parse(data).result?.result?.value);
      ws.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression, returnByValue: true } }));
    });
    // Sans jeu sur la machine, elle doit le dire : la lecture lui parle donc bien.
    const text = await until("Message de la petite fenêtre", async () => (await inside("document.querySelector('main')?.innerText"))?.match(/J'attends Star Rail.*/)?.[0], 20);
    await look("Aide en direct ouverte");
    await inside("document.querySelector('header button').click()");
    await until("Fermeture de la petite fenêtre", async () => !(await found()), 15);
    await until("Bouton « Ouvrir l'aide » revenu", () => page("document.querySelector('main').innerText.includes(\"Ouvrir l'aide\")"), 10);
    await page("window.__TAURI_INTERNALS__.invoke('core_call', { command: 'setting_set', args: { key: 'screen.enabled', value: '0' } })").catch(() => {});
    facts.push(`Aide en direct : la petite fenêtre s'ouvre (« ${text} ») et se ferme`);
  });

  await step("Recherche rapide", async () => {
    await open("Accueil");
    // Le nom anglais doit mener à la fiche française : le jeu peut être en anglais.
    await page("dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true }))");
    await until("Champ de recherche", () => page("!!document.querySelector('dialog[open] input')"));
    await page("(() => { const i = document.querySelector('dialog[open] input'); i.value = 'firefly'; i.dispatchEvent(new Event('input', { bubbles: true })); })()");
    await until("Résultat", () => page("document.querySelector('dialog[open] [role=option]')?.innerText.includes('Luciole')"));
    await look("Recherche rapide");
    await click("dialog[open] [role=option]");
    await until("Fiche de Luciole", () => page("document.querySelector('main h1')?.innerText.includes('Luciole')"));
    facts.push("Recherche rapide : « firefly » ouvre la fiche de Luciole");
  });

  await step("Fiche", async () => {
    await open("Personnages");
    await until("Mes personnages", () => page("document.querySelectorAll('button.portrait').length"));
    await click("button.portrait");
    await until("Onglets de la fiche", () => page("document.querySelectorAll('main [role=tab]').length > 5"));
    const tabs = await page("document.querySelectorAll('main [role=tab]').length");
    for (let i = 0; i < tabs; i++) {
      const name = await page(`(() => { const t = document.querySelectorAll('main [role=tab]')[${i}]; t.click(); return t.innerText.trim(); })()`);
      await look(`Fiche, ${name}`);
    }
    facts.push(`Fiche : ${tabs} onglets ouverts`);
  });

  // --- Univers parallèle et Guerres des monnaies -----------------------------
  for (const mode of ["Univers parallèle", "Guerres des monnaies"]) {
    await step(mode, async () => {
      await open(mode);
      const tabs = await until("Onglets", () => page("document.querySelectorAll('main [role=tab]').length"));
      for (let i = 0; i < tabs; i++) {
        const name = await page(`(() => { const t = document.querySelectorAll('main [role=tab]')[${i}]; t.click(); return t.innerText.trim(); })()`);
        await look(`${mode}, ${name}`);
      }
      facts.push(`${mode} : ${tabs} onglets ouverts`);
    });
  }
  await step("Composer une équipe", async () => {
    await open("Guerres des monnaies");
    // Par son nom : sur PC, le premier onglet est « En direct ».
    await click("main [role=tab]", "Composer");
    await until("onglet Composer", () => page("[...document.querySelectorAll('main button.primary')].some((b) => b.innerText.includes('Chercher'))"), 10);
    const start = Date.now();
    await click("main button.primary", "Chercher");
    await until("équipes proposées", () => page("document.querySelectorAll('main article').length"), 20);
    const time = Date.now() - start;
    await click("main article button", "Utiliser");
    await until("équipe placée", () => page("document.querySelectorAll('main .slot').length > 1"), 5);
    await click("main form button", "Garder");
    await until("composition gardée", () => page("document.querySelectorAll('main .plan').length === 1"), 5);
    await look("Équipe composée");
    facts.push(`Guerres des monnaies : équipe proposée en ${time} ms, placée et gardée`);
  });

  // --- Carte -----------------------------------------------------------------
  await step("Carte", async () => {
    await open("Carte");
    await until("points de la carte", () => page("document.querySelectorAll('main .point').length"));
    await page("document.querySelector('main .point.collect, main .point.visible, main .point.puzzle').click()");
    await click("main aside button", "Trouvé");
    await until("point coché", () => page("document.querySelectorAll('main .point.done').length === 1"), 5);
    await look("Carte, point ouvert");
    await open("Accueil");
    await open("Carte");
    await until("point gardé", () => page("document.querySelectorAll('main .point.done').length === 1"), 5);
    // Les plans viennent de HoYoverse : une panne chez eux est signalée, sans plus.
    const plan = await until("plan affiché", () => page("!!document.querySelector('main .sheet > img.ready')"), 20).catch(() => false);
    facts.push(plan ? "Carte : plan affiché, point coché et gardé" : "Carte : point coché et gardé, plan non reçu de HoYoverse");
  });

  // --- Simulation ------------------------------------------------------------
  await step("Simulation", async () => {
    await open("Boss et simulation");
    const modes = await until("Modes", () => page("document.querySelectorAll('main [role=tab]').length"));
    for (let i = 0; i < modes; i++) {
      const mode = await page(`(() => { const t = document.querySelectorAll('main [role=tab]')[${i}]; t.click(); return t.innerText.trim(); })()`);
      await step(mode, async () => {
        await wait(300);
        let start = Date.now();
        const teams = await until("meilleures équipes", () => page("!document.querySelector('main .wait') && document.querySelectorAll('.main li .pick').length"), 60);
        const search = Date.now() - start;
        await look(`${mode}, équipes`);
        await click(".main li .pick");
        start = Date.now();
        await until("analyse", () => page("!!document.querySelector('.verdict .big-num')"), 60);
        const analysis = Date.now() - start;
        const result = await page("document.querySelector('.verdict .big-num').innerText");
        const advice = await page("[...document.querySelectorAll('.advice')].map((a) => a.querySelector('strong').innerText + ' ' + a.querySelector('.gain b').innerText)");
        await look(`${mode}, analyse`);
        const explained = await page("document.querySelector('main').innerText.includes('Aucun changement essayé')");
        if (!advice.length && !explained) defects.push(`${mode} : aucun conseil`);
        facts.push(`${mode} : ${teams} équipes en ${search} ms, analyse en ${analysis} ms, ${result}, ${advice.length} conseils (${advice.slice(0, 3).join(" ; ")})`);
      });
    }
  });

  // --- Partage : image exportable, enregistrement, lien relu --------------------
  await step("Partage", async () => {
    await open("Personnages");
    const share = async (what, nth = 0) => {
      await page(`[...document.querySelectorAll("main button")].filter((b) => /^Partager/.test(b.innerText.trim() || b.getAttribute("aria-label") || ""))[${nth}].click()`);
      await until(`Image à partager, ${what}`, () => page("!!document.querySelector('dialog .view img:not(.old)')?.naturalWidth && !document.querySelector('dialog button:disabled')"), 40);
      await look(`Partage, ${what}`);
    };
    const link = () => page(`(async () => { let got = ""; navigator.clipboard.writeText = async (t) => { got = t; }; [...document.querySelectorAll("dialog button")].find((b) => b.innerText.includes("Copier le lien")).click(); await new Promise((r) => setTimeout(r, 200)); return got; })()`);
    const seen = [];
    await until("Mes personnages", () => page("document.querySelectorAll('button.portrait').length"));
    for (const what of ["personnages", "build"]) {
      if (what === "build") { await click("button.portrait"); await until("Fiche", () => page("!!document.querySelector('.hero h1')")); await wait(600); }
      await share(what);
      const url = await link();
      if (real && what === "build") {
        // L'image passe par le vrai enregistrement, dans le dossier de l'app.
        const size = await page(`(async () => {
          const call = window.__TAURI_INTERNALS__.invoke;
          const { data_dir } = await call("app_info");
          const img = document.querySelector("dialog .view img");
          const c = Object.assign(document.createElement("canvas"), { width: img.naturalWidth, height: img.naturalHeight });
          c.getContext("2d").drawImage(img, 0, 0);
          const bytes = new Uint8Array(await (await new Promise((ok) => c.toBlob(ok))).arrayBuffer());
          await call("image_write", bytes, { headers: { path: encodeURIComponent(data_dir + "/partage été.png") } });
          return bytes.length;
        })()`);
        facts.push(`Partage : image enregistrée (${size} octets)`);
      }
      await click("dialog button[aria-label=Fermer]");
      await wait(300);
      await page(`(() => { const d = new DataTransfer(); d.setData("text", ${js(url)}); document.body.dispatchEvent(new ClipboardEvent("paste", { clipboardData: d, bubbles: true })); })()`);
      await until(`Lien relu, ${what}`, () => page("document.querySelector('main h1')?.innerText.match(/^(Liste|Personnages|Build)/) && !document.querySelector('main').innerText.includes('Lecture du lien')"), 10);
      await look(`Lien reçu, ${what}`);
      seen.push(`${what} (${url.length} caractères)`);
      await open("Personnages");
      await wait(500);
    }
    facts.push(`Partage : liens relus, ${seen.join(", ")}`);
  });

  // --- Fenêtre HoYoLAB ------------------------------------------------------
  // Sans se connecter : la vraie page s'ouvre, n'a aucun droit dans l'app, et
  // se referme sans rien laisser.
  await step("HoYoLAB", async () => {
    await open("Compte et import");
    await click(".hoyolab button", "Se connecter");
    await until("avertissement", () => page("!!document.querySelector('dialog[open] input[type=checkbox]')"));
    await look("HoYoLAB, avertissement");
    if (!real) return click("dialog[open] button", "Annuler");
    // L'accès prolongé aux succès et aux vœux doit rester un choix du joueur.
    if (await page("[...document.querySelectorAll('dialog[open] input[type=checkbox]')].some((i) => i.checked)")) defects.push("HoYoLAB : une case est cochée d'avance");
    await click("dialog[open] label", "J'ai compris le risque");
    await wait(200);
    await click("dialog[open] button", "Ouvrir HoYoLAB");
    const target = await until("fenêtre HoYoLAB", async () =>
      (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === "page" && new URL(t.url).hostname.endsWith("hoyolab.com")), 40);
    await wait(4000);
    const ws = new WebSocket(target.webSocketDebuggerUrl);
    await new Promise((ok, ko) => ((ws.onopen = ok), (ws.onerror = () => ko(new Error("page HoYoLAB injoignable")))));
    const answer = new Promise((ok) => (ws.onmessage = ({ data }) => ok(JSON.parse(data).result?.result?.value)));
    ws.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { awaitPromise: true, returnByValue: true, expression:
      "(async () => { const i = window.__TAURI_INTERNALS__; if (!i) return 'refusé'; return Promise.race([i.invoke('core_call', { command: 'accounts_list', args: {} }).then(() => 'ouvert', () => 'refusé'), new Promise((r) => setTimeout(() => r('refusé'), 3000))]); })()" } }));
    const access = await answer;
    ws.close();
    if (access !== "refusé") defects.push(`HoYoLAB : la page extérieure atteint les commandes de l'app (${access})`);
    const during = await page("window.__TAURI_INTERNALS__.invoke('hoyolab_status')");
    if (!during.waiting || during.connected) defects.push(`HoYoLAB : état inattendu, fenêtre ouverte (${js(during)})`);
    await look("HoYoLAB, attente");
    await page("window.__TAURI_INTERNALS__.invoke('hoyolab_disconnect')");
    await until("fermeture", async () => { const s = await page("window.__TAURI_INTERNALS__.invoke('hoyolab_status')"); return !s.waiting && !s.connected && !s.problem; }, 10);
    facts.push("HoYoLAB : vraie page ouverte, sans aucun droit dans l'app, puis refermée");
  });

  // --- Vœux et succès --------------------------------------------------------
  await step("Vœux", async () => {
    await open("Vœux");
    await click("main [role=tab]", "Qui tirer");
    await until("bannières du moment", () => page("document.querySelectorAll('.banner').length"));
    await look("Vœux, bannières");
    const start = Date.now();
    await click("main button", "Lancer le classement");
    await until("premiers résultats", () => page("document.querySelectorAll('main table tbody tr').length"), 60);
    const first = Date.now() - start;
    const ranked = await until("classement", () => page("!document.querySelector('main').innerText.includes('Calcul en cours') && document.querySelectorAll('main table tbody tr').length"), 180);
    facts.push(`Qui tirer : ${ranked} personnages classés en ${Date.now() - start} ms, premiers résultats après ${first} ms`);
    await look("Vœux, classement");

    await click("main [role=tab]", "Mon plan");
    await click("main button", "Choisir un objectif");
    await until("choix", () => page("document.querySelectorAll('dialog .item').length"));
    await look("Vœux, choix d'un objectif");
    for (let i = 0; i < 3; i++) await page(`document.querySelectorAll('dialog .item')[${i}].click()`);
    await click("dialog button", "Terminé");
    await page("(() => { const i = document.querySelector('main aside input'); i.value = '14400'; i.dispatchEvent(new Event('input', { bubbles: true })); i.dispatchEvent(new Event('change', { bubbles: true })); })()");
    const odds = await until("chances", () => page("[...document.querySelectorAll('main .goal .big-num')].map((n) => n.innerText).join(' ; ')"), 30);
    await look("Vœux, plan");
    facts.push(`Plan de vœux : ${odds}`);
    await click("main [role=tab]", "Historique");
    await look("Vœux, historique");
  });

  await step("Planning de farm", async () => {
    await open("Planning de farm");
    await until("calcul", () => page("!!document.querySelector('main .panel h2, main .panel h3')"));
    if (await page("[...document.querySelectorAll('main button')].some((b) => b.innerText.includes('Partir de cette proposition'))")) await click("main button", "Partir de cette proposition");
    else {
      await click("main button", "Choisir un personnage");
      await until("choix", () => page("document.querySelectorAll('dialog .item').length"));
      await look("Planning, choix");
      for (let i = 0; i < 2; i++) await page(`document.querySelectorAll('dialog .item')[${i}].click()`);
      await click("dialog button", "Terminé");
    }
    const goals = await until("objectifs", () => page("document.querySelectorAll('main .goal').length"));
    await look("Planning");
    await page("document.querySelector('main [aria-label^=\"Fait :\"]').click()");
    await until("journée cochée", () => page("!!document.querySelector('main [aria-label^=\"Annuler :\"]')"));
    await page("document.querySelector('main [aria-label^=\"Annuler :\"]').click()");
    await page("document.querySelector('main [aria-label^=\"Régler\"]').click()");
    await wait(300);
    await look("Planning, objectif");
    await click("dialog button", "Terminé");
    await click("main [role=tab]", "Matériaux");
    await look("Planning, matériaux");
    facts.push(`Planning de farm : ${goals} personnages planifiés`);
  });

  await step("Succès", async () => {
    await open("Succès");
    const count = await until("liste", () => page("document.querySelectorAll('.ach').length"));
    await page("(() => { const i = document.querySelector('main input[type=search]'); i.value = 'my universities'; i.dispatchEvent(new Event('input', { bubbles: true })); })()");
    await until("recherche en anglais", () => page("document.querySelectorAll('.ach').length === 1"));
    await page("document.querySelector('.ach .how').click()");
    await until("guide du succès", () => page("document.querySelectorAll('.ach .guide li').length > 0 && !!document.querySelector('.ach .guide button')"));
    await look("Succès, guide");
    await page("document.querySelector('.ach input').click()");
    await look("Succès, recherche");
    await page("(() => { const i = document.querySelector('main input[type=search]'); i.value = ''; i.dispatchEvent(new Event('input', { bubbles: true })); })()");
    facts.push(`Succès : ${count} lignes affichées, recherche en anglais juste, guide ouvert`);
  });

  // --- Réglages : chaque choix doit s'appliquer ------------------------------
  await step("Réglages", async () => {
    await open("Réglages");
    const tabs = await page("[...document.querySelectorAll('main [role=tab]')].map((t) => t.innerText.trim())");
    for (const t of tabs) { await click("main [role=tab]", t); await look(`Réglages, ${t}`); }

    await click("main [role=tab]", tabs[0]);
    await wait(400);
    let tried = 0;
    for (const group of await page("[...document.querySelectorAll('main .page [role=group]')].map((g) => g.getAttribute('aria-label'))")) {
      const at = `main .page [role=group][aria-label=${js(group)}] button`;
      const count = await page(`document.querySelectorAll(${js(at)}).length`);
      const before = await page(`[...document.querySelectorAll(${js(at)})].findIndex((b) => b.getAttribute('aria-pressed') === 'true')`);
      for (const i of [...Array(count).keys(), Math.max(before, 0)]) {
        await page(`document.querySelectorAll(${js(at)})[${i}].click()`);
        await wait(120);
        const now = await page(`(() => { const b = document.querySelectorAll(${js(at)})[${i}]; return { on: b?.getAttribute('aria-pressed') === 'true', name: b?.innerText.trim() || b?.getAttribute('aria-label'), found: (${inspect})() }; })()`);
        if (!now.on) defects.push(`Réglage ${group}, ${now.name} : non retenu`);
        for (const f of now.found) defects.push(`Réglage ${group}, ${now.name} : ${f}`);
        tried++;
      }
    }
    facts.push(`Réglages : ${tried} choix essayés`);

    if (!real) return;
    // L'agrandissement passe par la fenêtre elle-même : on mesure son effet.
    const scale = async (name) => { await click('[role=group][aria-label="Taille de l\'interface"] button', name); await wait(500); return page("innerWidth"); };
    const [small, large] = [await scale("100"), await scale("150")];
    // L'agrandissement s'arrête quand il ne resterait plus 960 px de large.
    const expected = Math.max(small / 1.5, Math.min(small, 960));
    if (Math.abs(large / expected - 1) > 0.03) defects.push(`Taille de l'interface sans effet (${small} puis ${large} px)`);
    await look("Interface à 150 %");
    await scale("Auto");
    facts.push(`Taille de l'interface : ${small} px à 100 %, ${large} px à 150 %`);
  });

  // --- Petite et grande fenêtre ----------------------------------------------
  await step("Tailles de fenêtre", async () => {
    for (const [width, height] of [[960, 620], [1920, 1080]]) {
      await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 0, mobile: false });
      for (const p of pages) { await open(p); await look(`Fenêtre ${width} × ${height}, ${p}`); }
    }
    await send("Emulation.clearDeviceMetricsOverride");
    await open("Réglages");
    facts.push("Tous les écrans vus en 960 × 620 et 1920 × 1080");
  });

  // --- Styles tout prêts, sur les écrans les plus chargés ---------------------
  await step("Styles", async () => {
    const count = await page("document.querySelectorAll('.preset').length");
    for (let i = 0; i < count; i++) {
      const name = await page(`(() => { const p = document.querySelectorAll('.preset')[${i}]; p.click(); return p.querySelector('strong').innerText; })()`);
      for (const p of ["Accueil", "Personnages", "Boss et simulation", "Réglages"]) { await open(p); await look(`Style ${name}, ${p}`); }
    }
    facts.push(`${count} styles essayés sur 4 écrans`);
    if (!real) return;
    const theme = () => page("(() => { const s = getComputedStyle(document.documentElement); return [s.getPropertyValue('--bg'), s.getPropertyValue('--accent'), JSON.stringify(document.documentElement.dataset)].join(); })()");
    const before = await theme();
    await page("location.reload()");
    await wait(1500);
    await until("Relance", () => page("!!document.querySelector('main h1')"));
    if ((await theme()) !== before) defects.push("Le style choisi n'est pas gardé après relance");
    await open("Réglages");
    await click(".preset");
  });

  // --- Sauvegarde : enregistrer, changer, recharger --------------------------
  if (real) await step("Sauvegarde", async () => {
    const r = await page(`(async () => {
      const call = window.__TAURI_INTERNALS__.invoke;
      const uids = async () => (await call("core_call", { command: "accounts_list", args: {} })).map((a) => a.uid).join();
      const path = (await call("app_info")).data_dir + "/sauvegarde été.sqlite";
      const before = await uids();
      await call("backup_save", { path });
      await call("core_call", { command: "account_add", args: { uid: "700000009" } });
      const changed = await uids();
      const kept = await call("backup_restore", { path });
      const after = await uids();
      await call("backup_restore", { path: kept });
      const undone = await uids();
      await call("backup_restore", { path });
      return { before, changed, after, undone };
    })()`);
    if (r.after !== r.before || r.changed === r.before || r.undone !== r.changed) defects.push(`Sauvegarde mal rechargée : ${js(r)}`);
    else facts.push("Sauvegarde : rechargée, puis retour en arrière avec la copie gardée");
  });

  return { facts, defects: [...new Set(defects)] };
}
