<script lang="ts">
  import { onMount } from "svelte";
  import { app, catalogue } from "./lib/store.svelte";
  import { api, inWeb } from "./lib/api";
  import { phone } from "./lib/screen.svelte";
  import { newSince, type Release } from "./lib/changelog";
  import { findCode } from "./lib/share/snapshot";
  import { checkApp, scheduleCatalogueChecks } from "./lib/updates";
  import Nav from "./components/Nav.svelte";
  import Toasts from "./components/Toasts.svelte";
  import { looks } from "./lib/art/looks.svelte";
  import Backdrop from "./components/Backdrop.svelte";
  import QuickSearch from "./components/QuickSearch.svelte";
  import Modal from "./components/Modal.svelte";

  let news = $state.raw<Release[]>([]);

  // Alt + flèche gauche, ou le bouton « précédent » de la souris : page d'avant.
  function onkeydown(e: KeyboardEvent) {
    if (e.altKey && e.key === "ArrowLeft") {
      e.preventDefault();
      void app.back();
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k" && app.ready) {
      e.preventDefault();
      app.searching = !app.searching;
    }
  }
  function onmouseup(e: MouseEvent) {
    if (e.button === 3) {
      e.preventDefault();
      void app.back();
    }
  }

  // Un lien de partage collé n'importe où (hors d'un champ) s'ouvre aussitôt.
  function onpaste(e: ClipboardEvent) {
    if (!app.ready || (e.target instanceof Element && e.target.closest("input, textarea"))) return;
    const code = findCode(e.clipboardData?.getData("text") ?? "");
    if (code) void app.go("shared", { code });
  }

  /** Page web ouverte par un lien de partage. */
  async function openLink(): Promise<boolean> {
    const code = findCode(location.hash);
    if (!code) return false;
    history.replaceState(null, "", location.pathname);
    await app.go("shared", { code });
    return true;
  }

  onMount(async () => {
    // Avant la première page, pour ne pas demander des images que la source n'a pas.
    if (inWeb) catalogue.images = await import("./lib/web/core").then((m) => m.newImages()).catch(() => new Map());
    void looks.need();
    await app.init();
    if (!app.ready || !app.info) return;
    const linked = inWeb && (await openLink());
    if (inWeb) {
      addEventListener("hashchange", () => void openLink());
      if (sessionStorage.getItem("recu")) app.toast("ok", "Données du PC reçues : ton iPhone est à jour.");
      sessionStorage.removeItem("recu");
      void import("./lib/web/update").then((m) => m.keepUpToDate());
    }
    // Après une mise à jour (ou à la première ouverture), on montre les nouveautés.
    const seen = await api.settingGet("seen_version");
    if (seen !== app.info.version) {
      // Qui arrive par un lien de partage vient le lire, pas découvrir l'app.
      // Page web : pas de nouveautés à la première visite, tout y est nouveau.
      if (!linked && (seen || !inWeb)) news = newSince(seen, app.info.version);
      await api.settingSet("seen_version", app.info.version);
    }
    scheduleCatalogueChecks();
    void checkApp();
  });
</script>

<svelte:window {onkeydown} {onmouseup} {onpaste} onblur={() => (document.documentElement.dataset.idle = "")} onfocus={() => delete document.documentElement.dataset.idle} />
<Backdrop />

{#if app.fatal}
  <main class="center">
    <div class="panel stack" style="max-width: 560px">
      <h1>The Station n'a pas pu démarrer</h1>
      <p>{app.fatal}</p>
      <p class="dim">Tes données ne sont pas perdues. Relance l'app ; si le problème continue, envoie ce message.</p>
    </div>
  </main>
{:else if !app.ready}
  <main class="center" aria-busy="true">
    <img src="{import.meta.env.BASE_URL}logo.svg" alt="" width="96" height="96" class="pulse" />
    <p class="dim">Arrivée en gare…</p>
  </main>
{:else}
  {@const Current = app.component}
  <div class="layout" class:phone={phone.current} class:top={app.theme.nav === "top"}>
    <Nav />
    <main class="content" bind:this={app.scroller}>
      <div class="vt-page">{#if Current}<Current />{/if}</div>
    </main>
  </div>
{/if}

{#if news.length}
  <Modal title={news.length === 1 ? `Nouveautés de la version ${news[0].version}` : "Nouveautés depuis ta dernière visite"} onclose={() => (news = [])}>
    {#each news as r (r.version)}
      <section class="stack">
        {#if news.length > 1}<h3>Version {r.version}</h3>{/if}
        <p class="dim">{r.date}</p>
        <ul class="notes">
          {#each r.notes as n}<li>{n}</li>{/each}
        </ul>
      </section>
    {/each}
    <div class="row"><span class="grow"></span><button class="primary" onclick={() => (news = [])}>En voiture !</button></div>
  </Modal>
{/if}

{#if app.searching}<QuickSearch onclose={() => (app.searching = false)} />{/if}

<Toasts />

<style>
  .layout { display: flex; height: 100vh; }
  .layout.top { flex-direction: column; }
  .content { flex: 1; min-width: 0; min-height: 0; overflow-y: auto; padding: var(--s5) var(--s6) var(--s6); scrollbar-gutter: stable; }
  .content > div { max-width: clamp(1240px, 84%, 1760px); margin: 0 auto; }
  :global([data-wide="true"]) .content > div { max-width: none; }
  @media (max-width: 1100px) { .content { padding-inline: var(--s5); } }
  .layout.phone { flex-direction: column-reverse; height: 100dvh; }
  .phone .content { padding: calc(var(--s4) + env(safe-area-inset-top)) var(--s4) var(--s5); scrollbar-gutter: auto; overscroll-behavior: contain; }
  .center { height: 100vh; display: grid; place-content: center; justify-items: center; gap: var(--s4); padding: var(--s5); }
  .pulse { animation: pulse 1.6s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.5; transform: scale(0.96); } }
  .notes { margin: 0; padding-left: 1.2rem; display: flex; flex-direction: column; gap: var(--s2); }
</style>
