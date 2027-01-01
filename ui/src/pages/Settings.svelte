<script lang="ts">
  import { api, inTauri, inWeb } from "../lib/api";
  import { phone } from "../lib/screen.svelte";
  import { app, catalogue } from "../lib/store.svelte";
  import { ago, characterName, date, pageTitle } from "../lib/format";
  import { defaultTheme, elementColors, fonts, palettes, sanitizeTheme, type BaseTheme, type Font, type ThemeSettings } from "../lib/theme";
  import { menu, route, type Page } from "../lib/routes";
  import { checkApp, checkData } from "../lib/updates";
  import { scales } from "../lib/scale";
  import { settingsTabs } from "../lib/settings";
  import { ask, openFile, saveFile } from "../lib/dialogs";
  import Icon from "../components/Icon.svelte";
  import PhoneLink from "../components/transfer/PhoneLink.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import Segmented from "../components/Segmented.svelte";
  import Switch from "../components/Switch.svelte";
  import Tabs from "../components/Tabs.svelte";

  const tab = $derived(settingsTabs.find((t) => t.id === app.params.tab)?.id ?? "look");
  const t = $derived(app.theme);

  // Toute modification est appliquée et enregistrée immédiatement.
  function set<K extends keyof ThemeSettings>(key: K, value: ThemeSettings[K]) {
    void app.saveTheme({ ...app.theme, [key]: value });
  }

  /** Ambiances toutes prêtes : une base et les réglages qui vont avec. */
  const presets: { name: string; hint: string; theme: Partial<ThemeSettings> }[] = [
    { name: "The Station", hint: "Le réglage de départ", theme: {} },
    { name: "Écran du jeu", hint: "Noir, vitré, coins coupés", theme: { base: "express", corners: "cut", surface: "glass", font: "condensed" } },
    { name: "Minimal", hint: "Contours fins, fond uni", theme: { base: "express", surface: "outline", background: "plain", corners: "round", nav: "compact" } },
    { name: "Rêve de Penacony", hint: "Rose et doux", theme: { base: "penacony", buttons: "accent", font: "sora" } },
    { name: "Plein jour", hint: "Clair, menu en haut", theme: { base: "clair", background: "gradient", nav: "top" } },
    { name: "Illustration", hint: "Un personnage en fond", theme: { base: "herta", background: "character", surface: "glass", imageOpacity: 45 } },
    { name: "Tableau de bord", hint: "Dense, toute la largeur", theme: { base: "jarilo", density: "compact", cards: "compact", wide: true, corners: "round", nav: "compact" } },
  ];
  const usePreset = (p: Partial<ThemeSettings>) => void app.saveTheme({ ...defaultTheme, textSize: t.textSize, motion: t.motion, image: t.image, ...p });

  let themeName = $state("");
  function keepTheme(e: Event) {
    e.preventDefault();
    const name = themeName.trim();
    if (!name) return;
    const others = app.prefs.savedThemes.filter((s) => s.name !== name);
    void app.savePrefs({ savedThemes: [...others, { name, theme: $state.snapshot(app.theme) }] });
    themeName = "";
    app.toast("ok", `Thème « ${name} » enregistré.`);
  }

  async function pickImage(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;
    if (file.size > 4 * 1024 * 1024) {
      app.toast("error", "Image trop lourde : 4 Mo maximum.");
      return;
    }
    const url = await new Promise<string>((resolve, reject) => {
      const r = new FileReader();
      r.onload = () => resolve(String(r.result));
      r.onerror = () => reject(r.error);
      r.readAsDataURL(file);
    });
    await app.saveTheme({ ...app.theme, image: url, background: "image" });
  }

  async function exportTheme() {
    const path = await saveFile("Exporter le thème", "theme-the-station.json", ["json"], "Thème The Station");
    if (!path) return;
    await app.run(() => api.textWrite(path, JSON.stringify(app.theme, null, 2)), "Thème exporté : tu peux l'envoyer à un ami.");
  }

  async function importTheme() {
    const path = await openFile("Importer un thème", ["json"], "Thème The Station");
    if (!path) return;
    const text = await app.run(() => api.textRead(path));
    if (text === undefined) return;
    try {
      await app.saveTheme(sanitizeTheme(JSON.parse(text)));
      app.toast("ok", "Thème importé.");
    } catch {
      app.toast("error", "Ce fichier n'est pas un thème valide.");
    }
  }

  async function backup() {
    const stamp = new Date().toISOString().slice(0, 10);
    const path = await saveFile("Sauvegarder mes données", `the-station-sauvegarde-${stamp}.sqlite`, ["sqlite"], "Sauvegarde The Station");
    if (!path) return;
    await app.run(() => api.backupSave(path), "Sauvegarde enregistrée.");
  }
  let restoring = $state(false);
  async function restore() {
    const path = await openFile("Recharger une sauvegarde", ["sqlite"], "Sauvegarde The Station");
    if (!path) return;
    if (!(await ask("Remplacer tout ce qui est enregistré dans l'app (comptes, personnages, résultats, réglages) par cette sauvegarde ? Une copie de tes données actuelles est d'abord gardée dans le dossier de l'app. The Station redémarre ensuite."))) return;
    restoring = true;
    const done = await app.run(async () => (await api.backupRestore(path), true));
    if (done && inTauri) await (await import("@tauri-apps/plugin-process")).relaunch();
    else if (done) location.reload();
    restoring = false;
  }

  const elementNames = $derived(new Map((catalogue.pack?.elements ?? []).map((e) => [e.id, e.name])));
  const artworks = $derived((catalogue.pack?.characters ?? []).filter((c) => c.id < 8000).sort((a, b) => characterName(a).localeCompare(characterName(b), "fr")));
  const info = $derived(app.info);
  const pagesInMenu = (["account", "endgame", "collection"] as const).flatMap((g) => menu(g));
  const togglePage = (p: Page, on: boolean) =>
    void app.savePrefs({ hiddenPages: on ? app.prefs.hiddenPages.filter((x) => x !== p) : [...app.prefs.hiddenPages, p] });
</script>

{#snippet option(label: string, hint: string, control: import("svelte").Snippet)}
  <div class="option">
    <div><span>{label}</span>{#if hint}<span class="small dim">{hint}</span>{/if}</div>
    {@render control()}
  </div>
{/snippet}

<PageHeader title={pageTitle("settings")}>Chaque changement s'applique et s'enregistre tout de suite.</PageHeader>
<Tabs label="Réglages" tabs={settingsTabs} value={tab} onchange={(id) => app.setParams({ tab: id })} />

{#key tab}
<div class="page rise">
{#if tab === "look"}
  <section class="panel stack">
    <h2>Styles tout prêts</h2>
    <div class="presets">
      {#each presets as p (p.name)}
        {@const c = palettes[p.theme.base ?? defaultTheme.base]}
        {@const top = p.theme.nav === "top"}
        <button class="preset" onclick={() => usePreset(p.theme)}>
          <span class="mini" class:top style:background="radial-gradient(circle at 90% 0, {c.bg2}, {c.bg} 70%)" style:--c={c.text} style:--a={c.accent} style:--p={c.panel}>
            <i class="menu"></i><i class="title"></i><i class="box"></i><i class="box"></i>
          </span>
          <strong>{p.name}</strong><span class="small dim">{p.hint}</span>
        </button>
      {/each}
    </div>
    {#if app.prefs.savedThemes.length}
      <h3>Mes thèmes</h3>
      <div class="row">
        {#each app.prefs.savedThemes as s (s.name)}
          <span class="saved">
            <button onclick={() => app.saveTheme(sanitizeTheme(s.theme))}><i class="dot" style:background={s.theme.accent || palettes[s.theme.base]?.accent}></i>{s.name}</button>
            <button class="ghost icon-only" aria-label="Supprimer le thème {s.name}" title="Supprimer" onclick={() => app.savePrefs({ savedThemes: app.prefs.savedThemes.filter((x) => x.name !== s.name) })}><Icon name="close" size={15} /></button>
          </span>
        {/each}
      </div>
    {/if}
    <form class="row" onsubmit={keepTheme}>
      <input aria-label="Nom du thème" placeholder="Nom de mon thème" maxlength="30" bind:value={themeName} />
      <button type="submit" disabled={!themeName.trim()}><Icon name="save" size={16} />Enregistrer l'apparence actuelle</button>
      <span class="grow"></span>
      <button type="button" class="ghost" onclick={importTheme}><Icon name="upload" size={16} />Importer</button>
      <button type="button" class="ghost" onclick={exportTheme}><Icon name="download" size={16} />Exporter</button>
    </form>
  </section>

  <div class="cols">
    <section class="panel stack">
      <h2>Couleurs</h2>
      <div class="swatches" role="group" aria-label="Ambiance">
        {#each Object.entries(palettes) as [id, p] (id)}
          <button class="swatch" aria-pressed={t.base === id} onclick={() => set("base", id as BaseTheme)}>
            <i class="disc" style:background="linear-gradient(135deg, {p.bg2}, {p.bg})"><b style:background={p.accent}></b></i>{p.label}
          </button>
        {/each}
      </div>
      <h3>Accent</h3>
      <div class="row accents" role="group" aria-label="Couleur d'accent">
        <button aria-pressed={!t.accent} onclick={() => set("accent", "")}>Celui de l'ambiance</button>
        {#each Object.entries(elementColors) as [el, color] (el)}
          <button class="icon-only" aria-pressed={t.accent === color} aria-label="Accent {elementNames.get(el) ?? el}" title={elementNames.get(el) ?? el} onclick={() => set("accent", color)}><i class="dot" style:background={color}></i></button>
        {/each}
        <input type="color" aria-label="Accent libre" title="Couleur libre" value={t.accent || palettes[t.base].accent} onchange={(e) => set("accent", e.currentTarget.value)} />
      </div>
      {#if app.accentAdjusted}<p class="small dim">Couleur légèrement ajustée pour rester lisible.</p>{/if}
      {#snippet buttons()}<Segmented label="Boutons principaux" value={t.buttons} options={[{ id: "pale", label: "Neutres" }, { id: "accent", label: "Accent" }]} onchange={(v) => set("buttons", v)} />{/snippet}
      {@render option("Boutons principaux", "", buttons)}
      <Switch label="Teinte d'élément" hint="Les fiches prennent la couleur de l'élément du personnage" checked={t.elementTint} onchange={(v) => set("elementTint", v)} />
    </section>

    <section class="panel stack">
      <h2>Formes</h2>
      {#snippet corners()}<Segmented label="Coins" value={t.corners} options={[{ id: "soft", label: "Doux" }, { id: "round", label: "Arrondis" }, { id: "cut", label: "Coupés" }, { id: "square", label: "Droits" }]} onchange={(v) => set("corners", v)} />{/snippet}
      {@render option("Coins", "", corners)}
      {#snippet surface()}<Segmented label="Blocs" value={t.surface} options={[{ id: "soft", label: "Doux" }, { id: "glass", label: "Vitrés" }, { id: "outline", label: "Contours" }]} onchange={(v) => set("surface", v)} />{/snippet}
      {@render option("Blocs", "", surface)}
      {#snippet density()}<Segmented label="Espacement" value={t.density} options={[{ id: "compact", label: "Serré" }, { id: "normal", label: "Normal" }, { id: "airy", label: "Aéré" }]} onchange={(v) => set("density", v)} />{/snippet}
      {@render option("Espacement", "", density)}
      {#snippet cards()}<Segmented label="Personnages" value={t.cards} options={[{ id: "portrait", label: "Illustrations", icon: "grid" }, { id: "compact", label: "Liste", icon: "list" }]} onchange={(v) => set("cards", v)} />{/snippet}
      {@render option("Personnages", "", cards)}
      <Switch label="Toute la largeur" hint="Le contenu occupe toute la fenêtre" checked={t.wide} onchange={(v) => set("wide", v)} />
    </section>

    <section class="panel stack">
      <h2>Texte</h2>
      {#snippet size()}<Segmented label="Taille du texte" value={t.textSize} options={([1, 2, 3, 4, 5] as const).map((n) => ({ id: n, label: ["Très petite", "Petite", "Normale", "Grande", "Très grande"][n - 1] }))} onchange={(v) => set("textSize", v)} />{/snippet}
      {@render option("Taille du texte", "", size)}
      {#snippet scale()}<Segmented label="Taille de l'interface" value={app.prefs.scale} options={scales.map((n) => ({ id: n, label: n === "auto" ? "Auto" : `${n} %` }))} onchange={(v) => app.setScale(v)} />{/snippet}
      {@render option("Taille de l'interface", "Auto : grandit avec la fenêtre", scale)}
      <div class="fonts" role="group" aria-label="Police">
        {#each Object.entries(fonts) as [id, f] (id)}
          <button aria-pressed={t.font === id} onclick={() => set("font", id as Font)}><span class="sample" style:font-family={f.display}>Express 47</span><span class="small dim">{f.label}</span></button>
        {/each}
      </div>
    </section>

    <section class="panel stack">
      <h2>Fond et mouvement</h2>
      {#snippet back()}<Segmented label="Fond" value={t.background} options={[{ id: "stars", label: "Étoiles" }, { id: "gradient", label: "Dégradé" }, { id: "plain", label: "Uni" }, { id: "character", label: "Personnage" }, ...(t.image ? [{ id: "image" as const, label: "Image" }] : [])]} onchange={(v) => set("background", v)} />{/snippet}
      {@render option("Fond", "", back)}
      {#if t.background === "stars"}
        <label class="field"><span>Quantité d'étoiles</span><input type="range" min="10" max="100" value={t.stars} onchange={(e) => set("stars", +e.currentTarget.value)} /></label>
        <Switch label="Ciel en mouvement" checked={t.starsMove} onchange={(v) => set("starsMove", v)} />
      {:else if t.background === "character"}
        <label class="option"><span>Personnage du fond</span>
          <select value={t.artwork} onchange={(e) => set("artwork", +e.currentTarget.value)}>
            {#each artworks as c (c.id)}<option value={c.id}>{characterName(c)}</option>{/each}
          </select>
        </label>
        <label class="field"><span>Opacité : {t.imageOpacity} %</span><input type="range" min="5" max="100" value={t.imageOpacity} oninput={(e) => set("imageOpacity", +e.currentTarget.value)} /></label>
      {:else if t.background === "image"}
        <label class="field"><span>Flou : {t.imageBlur} px</span><input type="range" min="0" max="30" value={t.imageBlur} oninput={(e) => set("imageBlur", +e.currentTarget.value)} /></label>
        <label class="field"><span>Opacité : {t.imageOpacity} %</span><input type="range" min="5" max="100" value={t.imageOpacity} oninput={(e) => set("imageOpacity", +e.currentTarget.value)} /></label>
      {/if}
      <div><label class="btn"><Icon name="image" size={16} />{t.image ? "Changer d'image" : "Utiliser une image"}<input type="file" accept="image/*" class="sr-only" onchange={pickImage} /></label></div>
      {#snippet motion()}<Segmented label="Animations" value={t.motion} options={[{ id: "full", label: "Complètes" }, { id: "reduced", label: "Brèves" }, { id: "none", label: "Aucune" }]} onchange={(v) => set("motion", v)} />{/snippet}
      {@render option("Animations", "", motion)}
    </section>
  </div>
{:else if tab === "layout"}
  <div class="cols">
    <section class="panel stack">
      <h2>Menu</h2>
      {#snippet nav()}<Segmented label="Position du menu" value={t.nav} options={[{ id: "full", label: "À gauche" }, { id: "compact", label: "Icônes" }, { id: "top", label: "En haut" }]} onchange={(v) => set("nav", v)} />{/snippet}
      {#if !phone.current}{@render option("Position", "", nav)}{/if}
      <Switch label="Noms de gare" hint="« Registre des vœux » au lieu de « Vœux »" checked={!app.prefs.plainNames} onchange={(v) => app.savePrefs({ plainNames: !v })} />
      <label class="option"><span>Page au démarrage</span>
        <select value={app.prefs.startPage} onchange={(e) => app.savePrefs({ startPage: e.currentTarget.value as Page })}>
          {#each pagesInMenu as p (p)}<option value={p}>{pageTitle(p)}</option>{/each}
        </select>
      </label>
      <h3>Pages affichées</h3>
      {#each pagesInMenu.filter((p) => p !== "home") as p (p)}
        <Switch label={pageTitle(p)} checked={!app.prefs.hiddenPages.includes(p)} onchange={(v) => togglePage(p, v)} />
      {/each}
    </section>
    <div class="stack side">
      <section class="panel stack">
        <h2>Accueil</h2>
        <p class="dim">Les blocs se déplacent, s'élargissent et se masquent directement sur l'accueil, avec le bouton « Personnaliser ».</p>
        <div><button onclick={() => app.go("home")}>Ouvrir l'accueil</button></div>
      </section>
      <section class="panel stack">
        <h2>Textes du jeu</h2>
        {#snippet hero()}<Segmented label="Personnage principal" value={app.prefs.trailblazer} options={[{ id: "M", label: "Pionnier" }, { id: "F", label: "Pionnière" }]} onchange={(v) => app.savePrefs({ trailblazer: v })} />{/snippet}
        {@render option("Personnage principal", "", hero)}
        {#snippet names()}<Segmented label="Noms du jeu" value={app.prefs.names} options={[{ id: "fr", label: "Français" }, { id: "en", label: "Anglais" }]} onchange={(v) => app.setNames(v)} />{/snippet}
        {@render option("Noms du jeu", "Personnages, cônes et reliques ; les textes restent en français", names)}
      </section>
      <section class="panel stack">
        <h2>Raccourcis</h2>
        <dl class="keys">
          <dt><kbd>Ctrl</kbd> <kbd>K</kbd></dt><dd>Recherche rapide : un personnage, une page, un réglage</dd>
          <dt><kbd>Alt</kbd> <kbd>←</kbd></dt><dd>Page précédente, comme le bouton de côté de la souris</dd>
        </dl>
      </section>
    </div>
  </div>
{:else if tab === "updates"}
  <section class="panel stack">
    <h2>Mises à jour</h2>
    {#if inWeb}<p>L'app et les données du jeu se mettent à jour ensemble, à l'ouverture, dès que tu as une connexion.</p>{:else}
    <label class="field">
      <span>Nouvelles versions de l'app</span>
      <select value={app.prefs.appUpdates} onchange={(e) => app.savePrefs({ appUpdates: e.currentTarget.value as "auto" | "ask" | "off" })}>
        <option value="auto">Installer automatiquement (recommandé)</option>
        <option value="ask">Me demander avant d'installer</option>
        <option value="off">Ne pas vérifier</option>
      </select>
    </label>
    <div class="row"><button onclick={() => checkApp(true)}>Vérifier l'app maintenant</button></div>
    {/if}
    <p class="small dim">
      Catalogue du jeu : données du {info ? date(info.catalogue.built_at) : "?"}
      (révision <span class="num">{info?.catalogue.revision.slice(0, 7)}</span>{info?.catalogue_from_disk ? ", téléchargée" : ", intégrée à l'app"}).
      Kits recommandés : version du {catalogue.kitPack ? date(catalogue.kitPack.info.built_at) : "?"}.
      {#if !inWeb}Vérifié à chaque lancement, puis toutes les 3 h{app.data.checkedAt ? ` (dernière fois ${ago(app.data.checkedAt)})` : ""}.{/if} Ton compte n'est jamais modifié par ces mises à jour.
    </p>
    {#if app.data.error}<p class="notice small" role="status">{app.data.error}. Les données déjà présentes restent utilisables.</p>{/if}
    {#if !inWeb}<div class="row"><button disabled={app.data.checking} onclick={() => checkData(true)}><Icon name="refresh" size={16} />{app.data.checking ? "Vérification…" : "Vérifier les données maintenant"}</button></div>{/if}
  </section>
{:else}
  <div class="stack side">
    <section class="panel stack">
      <h2>Mes données</h2>
      <p class="small dim">{#if inWeb}Tout est stocké dans ce navigateur, sur cet appareil. Garde une sauvegarde de temps en temps.{:else}Tout est stocké sur cet ordinateur, dans : <span class="path">{info?.data_dir}</span>{/if}</p>
      <div class="row"><PhoneLink /><button onclick={backup}>Sauvegarder mes données…</button>{#if !inWeb}<button disabled={restoring} onclick={restore}>{restoring ? "Rechargement…" : "Recharger une sauvegarde…"}</button>{/if}</div>
    </section>
    <section class="panel stack">
      <h2>À propos</h2>
      <p>The Station {info?.version} · base de données v{info?.schema_version}</p>
      <p class="small dim">
        Projet de fan non officiel, sans lien avec HoYoverse. Honkai: Star Rail et ses images appartiennent à HoYoverse.
        Données du jeu : StarRailRes (Mar-7th, licence AGPL-3.0), TurnBasedGameData (DimbreathBot) pour les nouveautés, wiki Fandom pour les images les plus récentes. Vitrine des joueurs : Enka.Network.
        Lecture du texte à l'écran : PaddleOCR (licence Apache 2.0), exécuté sur cet ordinateur.
        The Station ne lit jamais la mémoire du jeu et n'intercepte rien. Elle ne clique dans le jeu que si tu lances l'import automatique.
      </p>
    </section>
  </div>
{/if}
</div>
{/key}

<style>
  .page { margin-top: var(--s4); display: flex; flex-direction: column; gap: var(--s4); }
  .cols { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--s4); align-items: start; }
  .cols > .panel { height: 100%; }
  .keys { display: grid; grid-template-columns: auto 1fr; gap: var(--s2) var(--s4); margin: 0; }
  .keys dd { margin: 0; }
  .side { gap: var(--s4); }
  .panel { gap: var(--s4); }
  h3 { margin-top: var(--s1); }
  .option { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: var(--s2) var(--s4); }
  .option > div:first-child { display: flex; flex-direction: column; }

  .presets { display: grid; grid-template-columns: repeat(auto-fill, minmax(142px, 1fr)); gap: var(--s4) var(--s3); }
  .preset { flex-direction: column; align-items: flex-start; gap: 0; padding: 0; background: none; border: none !important; text-align: left; border-radius: var(--radius-s); font-weight: 400; }
  .preset:hover:not(:disabled) { background: none; }
  .preset strong { font-weight: 600; margin-top: var(--s2); }
  .mini { position: relative; display: grid; grid-template: 12px 1fr / 18px 1fr 1fr; gap: 6px; width: 100%; aspect-ratio: 16 / 9; padding: 10px; border-radius: var(--radius-s); border: 1px solid var(--line); transition: transform var(--speed) var(--ease), border-color var(--speed); }
  .preset:hover .mini { transform: translateY(-3px); border-color: var(--accent); }
  .mini i { border-radius: 4px; }
  .mini .menu { grid-row: 1 / 3; border-left: 2px solid var(--a); background: linear-gradient(var(--c), var(--c)) 6px 2px / 8px 2px no-repeat, linear-gradient(var(--c), var(--c)) 6px 9px / 8px 2px no-repeat, linear-gradient(var(--c), var(--c)) 6px 16px / 8px 2px no-repeat; opacity: 0.75; }
  .mini .title { grid-column: 2 / 4; background: var(--c); width: 45%; height: 6px; align-self: center; }
  .mini .box { background: var(--p); border: 1px solid color-mix(in srgb, var(--c) 16%, transparent); }
  .mini.top { grid-template: 8px 12px 1fr / 1fr 1fr; }
  .mini.top .menu { grid-area: 1 / 1 / 2 / 3; border-left: none; border-bottom: 2px solid var(--a); width: 60%; background: none; }
  .mini.top .title { grid-column: 1 / 3; }

  .saved { display: inline-flex; gap: 2px; }
  .dot { width: 16px; height: 16px; border-radius: 50%; }
  .swatches, .fonts { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: var(--s2); }
  .swatch { justify-content: flex-start; text-align: left; padding: var(--s2); border-radius: var(--radius-s); font-weight: 400; }
  .disc { display: grid; place-items: center; flex: none; width: 34px; height: 34px; border-radius: 50%; border: 1px solid var(--line); }
  .disc b { width: 12px; height: 12px; border-radius: 50%; }
  .accents { gap: var(--s2); }
  button[aria-pressed="true"]:is(.swatch, .fonts > *, .accents > *) { box-shadow: inset 0 0 0 1.5px var(--accent); background: var(--fill-strong); }
  .fonts button { flex-direction: column; align-items: flex-start; gap: 2px; border-radius: var(--radius-s); padding: var(--s3); font-weight: 400; }
  .sample { font-size: 1.25rem; font-weight: 600; }
  .path { font-family: ui-monospace, monospace; word-break: break-all; }
  @media (max-width: 1080px) { .cols { grid-template-columns: minmax(0, 1fr); } }
</style>
