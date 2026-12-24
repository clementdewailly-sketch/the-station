<script lang="ts">
  import { onMount } from "svelte";
  import { app } from "./lib/store.svelte";
  import { api } from "./lib/api";
  import { newSince, type Release } from "./lib/changelog";
  import { findCode } from "./lib/share/snapshot";
  import { checkApp, scheduleCatalogueChecks } from "./lib/updates";
  import Nav from "./components/Nav.svelte";
  import Toasts from "./components/Toasts.svelte";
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

  onMount(async () => {
    await app.init();
    if (!app.ready || !app.info) return;
    // Après une mise à jour (ou à la première ouverture), on montre les nouveautés.
    const seen = await api.settingGet("seen_version");
    if (seen !== app.info.version) {
      news = newSince(seen, app.info.version);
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
    <img src="/logo.svg" alt="" width="96" height="96" class="pulse" />
    <p class="dim">Arrivée en gare…</p>
  </main>
{:else}
  {@const Current = app.component}
  <div class="layout" class:top={app.theme.nav === "top"}>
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
  .center { height: 100vh; display: grid; place-content: center; justify-items: center; gap: var(--s4); padding: var(--s5); }
  .pulse { animation: pulse 1.6s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.5; transform: scale(0.96); } }
  .notes { margin: 0; padding-left: 1.2rem; display: flex; flex-direction: column; gap: var(--s2); }
</style>
