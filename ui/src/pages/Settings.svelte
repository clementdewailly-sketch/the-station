<script lang="ts">
  import { api } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { date, pageTitle } from "../lib/format";
  import { defaultTheme, elementColors, palettes, sanitizeTheme, type BaseTheme, type ThemeSettings } from "../lib/theme";
  import { checkApp, checkCatalogue, checkKits } from "../lib/updates";
  import { openFile, saveFile } from "../lib/dialogs";

  // Toute modification est appliquée et enregistrée immédiatement.
  function set<K extends keyof ThemeSettings>(key: K, value: ThemeSettings[K]) {
    void app.saveTheme({ ...app.theme, [key]: value });
  }

  let checking = $state(false);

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

  async function forceCatalogue() {
    checking = true;
    await checkCatalogue(true);
    await checkKits(true);
    checking = false;
  }

  const elementNames = $derived(new Map((catalogue.pack?.elements ?? []).map((e) => [e.id, e.name])));
  const info = $derived(app.info);
</script>

<header class="head">
  <h1>{pageTitle("settings")}</h1>
  <p class="dim">Tout est enregistré dès que tu changes une option.</p>
</header>

<div class="cols">
  <section class="panel stack">
    <h2>Apparence</h2>

    <fieldset>
      <legend>Ambiance</legend>
      <div class="themes">
        {#each Object.entries(palettes) as [id, p] (id)}
          <button class="swatch" class:selected={app.theme.base === id} aria-pressed={app.theme.base === id} onclick={() => set("base", id as BaseTheme)}>
            <span class="chip" style:background={p.bg} style:border-color={p.accent}><i style:background={p.accent}></i></span>
            {p.label}
          </button>
        {/each}
      </div>
    </fieldset>

    <fieldset>
      <legend>Couleur d'accent</legend>
      <div class="row">
        <button class:selected={!app.theme.accent} onclick={() => set("accent", "")}>Celle de l'ambiance</button>
        <label>Libre <input type="color" value={app.theme.accent || palettes[app.theme.base].accent} onchange={(e) => set("accent", e.currentTarget.value)} /></label>
      </div>
      <div class="row elements" aria-label="Accent tiré d'un élément">
        {#each Object.entries(elementColors) as [el, color] (el)}
          <button class="el" onclick={() => set("accent", color)} title="Accent {elementNames.get(el) ?? el}">
            <i style:background={color}></i>{elementNames.get(el) ?? el}
          </button>
        {/each}
      </div>
      {#if app.accentAdjusted}
        <p class="small dim">Couleur légèrement ajustée pour rester lisible (contraste minimum 4,5:1).</p>
      {/if}
    </fieldset>

    <fieldset>
      <legend>Taille du texte</legend>
      <div class="row">
        {#each [1, 2, 3, 4, 5] as n}
          <button class="size" class:selected={app.theme.textSize === n} aria-pressed={app.theme.textSize === n} onclick={() => set("textSize", n as ThemeSettings["textSize"])} style:font-size="{0.75 + n * 0.1}rem">Aa</button>
        {/each}
      </div>
    </fieldset>

    <div class="row">
      <label class="field">
        <span>Densité</span>
        <select value={app.theme.density} onchange={(e) => set("density", e.currentTarget.value as ThemeSettings["density"])}>
          <option value="compact">Compacte</option>
          <option value="normal">Normale</option>
          <option value="airy">Aérée</option>
        </select>
      </label>
      <label class="field">
        <span>Coins</span>
        <select value={app.theme.corners} onchange={(e) => set("corners", e.currentTarget.value as ThemeSettings["corners"])}>
          <option value="cut">Coupés en biais</option>
          <option value="round">Arrondis</option>
          <option value="square">Droits</option>
        </select>
      </label>
      <label class="field">
        <span>Animations</span>
        <select value={app.theme.motion} onchange={(e) => set("motion", e.currentTarget.value as ThemeSettings["motion"])}>
          <option value="full">Complètes</option>
          <option value="reduced">Réduites</option>
          <option value="none">Aucune</option>
        </select>
      </label>
    </div>

    <fieldset>
      <legend>Fond</legend>
      <div class="row">
        <select value={app.theme.background} aria-label="Type de fond" onchange={(e) => set("background", e.currentTarget.value as ThemeSettings["background"])}>
          <option value="plain">Uni</option>
          <option value="gradient">Dégradé</option>
          <option value="stars">Ciel étoilé</option>
          <option value="image" disabled={!app.theme.image}>Image</option>
        </select>
        <label class="btn">Choisir une image… <input type="file" accept="image/*" class="sr-only" onchange={pickImage} /></label>
      </div>
      {#if app.theme.background === "image"}
        <div class="row">
          <label class="field grow"><span>Flou : {app.theme.imageBlur} px</span>
            <input type="range" min="0" max="30" value={app.theme.imageBlur} onchange={(e) => set("imageBlur", +e.currentTarget.value)} /></label>
          <label class="field grow"><span>Opacité : {app.theme.imageOpacity} %</span>
            <input type="range" min="5" max="100" value={app.theme.imageOpacity} onchange={(e) => set("imageOpacity", +e.currentTarget.value)} /></label>
        </div>
      {/if}
    </fieldset>

    <div class="row">
      <button onclick={exportTheme}>Exporter le thème</button>
      <button onclick={importTheme}>Importer un thème</button>
      <span class="grow"></span>
      <button class="ghost" onclick={() => app.saveTheme({ ...defaultTheme })}>Thème par défaut</button>
    </div>
  </section>

  <div class="stack">
    <section class="panel stack">
      <h2>Lecture</h2>
      <label><input type="checkbox" checked={app.prefs.plainNames} onchange={(e) => app.savePrefs({ plainNames: e.currentTarget.checked })} /> Noms simples dans le menu (« Vœux » au lieu de « Registre des vœux »)</label>
      <label class="field">
        <span>Personnage principal (textes du jeu)</span>
        <select value={app.prefs.trailblazer} onchange={(e) => app.savePrefs({ trailblazer: e.currentTarget.value as "M" | "F" })}>
          <option value="M">Pionnier</option>
          <option value="F">Pionnière</option>
        </select>
      </label>
    </section>

    <section class="panel stack">
      <h2>Mises à jour</h2>
      <label class="field">
        <span>Nouvelles versions de l'app</span>
        <select value={app.prefs.appUpdates} onchange={(e) => app.savePrefs({ appUpdates: e.currentTarget.value as "auto" | "ask" | "off" })}>
          <option value="auto">Installer automatiquement (recommandé)</option>
          <option value="ask">Me demander avant d'installer</option>
          <option value="off">Ne pas vérifier</option>
        </select>
      </label>
      <div class="row"><button onclick={() => checkApp(true)}>Vérifier l'app maintenant</button></div>
      <p class="small dim">
        Catalogue du jeu : données du {info ? date(info.catalogue.built_at) : "?"}
        (révision <span class="num">{info?.catalogue.revision.slice(0, 7)}</span>{info?.catalogue_from_disk ? ", téléchargée" : ", intégrée à l'app"}).
        Kits recommandés : version du {catalogue.kitPack ? date(catalogue.kitPack.info.built_at) : "?"}.
        Vérifié automatiquement toutes les 24 h ; tes données ne sont jamais touchées.
      </p>
      <div class="row"><button disabled={checking} onclick={forceCatalogue}>{checking ? "Vérification…" : "Vérifier le catalogue et les kits maintenant"}</button></div>
    </section>

    <section class="panel stack">
      <h2>Mes données</h2>
      <p class="small dim">Tout est stocké sur cet ordinateur, dans : <span class="path">{info?.data_dir}</span></p>
      <div class="row"><button onclick={backup}>Sauvegarder mes données…</button></div>
    </section>

    <section class="panel stack">
      <h2>À propos</h2>
      <p>The Station {info?.version} · base de données v{info?.schema_version}</p>
      <p class="small dim">
        Projet de fan non officiel, sans lien avec HoYoverse. Honkai: Star Rail et ses images appartiennent à HoYoverse.
        Données du jeu : StarRailRes (Mar-7th, licence AGPL-3.0). Vitrine des joueurs : Enka.Network.
        Lecture du texte à l'écran : PaddleOCR (licence Apache 2.0), exécuté sur cet ordinateur.
        The Station ne lit jamais la mémoire du jeu et n'intercepte rien. Elle ne clique dans le jeu que si tu lances l'import automatique.
      </p>
    </section>
  </div>
</div>

<style>
  .head { margin-bottom: var(--s5); }
  .cols { display: grid; grid-template-columns: minmax(0, 1.3fr) minmax(0, 1fr); gap: var(--s4); align-items: start; }
  fieldset { border: none; padding: 0; margin: 0; display: flex; flex-direction: column; gap: var(--s2); }
  legend { font-size: 0.85rem; color: var(--text-dim); margin-bottom: var(--s2); }
  .themes { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: var(--s2); }
  .swatch { display: flex; gap: var(--s2); align-items: center; text-align: left; font-family: var(--font-body); letter-spacing: 0; }
  .chip { width: 28px; height: 28px; border: 2px solid; border-radius: 50%; display: grid; place-items: center; flex: none; }
  .chip i { width: 10px; height: 10px; border-radius: 50%; }
  .selected { border-color: var(--accent) !important; background: var(--accent-soft); }
  .elements { gap: var(--s2); }
  .el { display: inline-flex; gap: 6px; align-items: center; font-family: var(--font-body); letter-spacing: 0; padding: var(--s1) var(--s2); font-size: 0.85rem; }
  .el i { width: 12px; height: 12px; border-radius: 50%; }
  .size { width: 3.2rem; }
  .btn { display: inline-flex; cursor: pointer; }
  .path { font-family: ui-monospace, monospace; word-break: break-all; }
  @media (max-width: 1100px) { .cols { grid-template-columns: 1fr; } }
</style>
