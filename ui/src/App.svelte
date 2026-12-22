<script lang="ts">
  import { onMount } from "svelte";
  import { app } from "./lib/store.svelte";
  import { api } from "./lib/api";
  import { releases } from "./lib/changelog";
  import { checkApp, scheduleCatalogueChecks } from "./lib/updates";
  import Nav from "./components/Nav.svelte";
  import Toasts from "./components/Toasts.svelte";
  import Backdrop from "./components/Backdrop.svelte";
  import Modal from "./components/Modal.svelte";
  import Home from "./pages/Home.svelte";
  import Roster from "./pages/Roster.svelte";
  import Builds from "./pages/Builds.svelte";
  import Endgame from "./pages/Endgame.svelte";
  import Warps from "./pages/Warps.svelte";
  import Achievements from "./pages/Achievements.svelte";
  import Settings from "./pages/Settings.svelte";

  let changelog = $state<(typeof releases)[number] | null>(null);

  onMount(async () => {
    await app.init();
    if (!app.ready || !app.info) return;
    // Après une mise à jour (ou à la première ouverture), on montre les nouveautés.
    const seen = await api.settingGet("seen_version");
    if (seen !== app.info.version) {
      changelog = releases.find((r) => app.info!.version.startsWith(r.version)) ?? releases[0];
      await api.settingSet("seen_version", app.info.version);
    }
    scheduleCatalogueChecks();
    void checkApp();
  });
</script>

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
    <p class="caps dim">Arrivée en gare…</p>
  </main>
{:else}
  <div class="layout">
    <Nav />
    <main class="content">
      {#key app.page}
        <div class="rise">
          {#if app.page === "home"}<Home />
          {:else if app.page === "roster"}<Roster />
          {:else if app.page === "builds"}<Builds />
          {:else if app.page === "endgame"}<Endgame />
          {:else if app.page === "warps"}<Warps />
          {:else if app.page === "achievements"}<Achievements />
          {:else}<Settings />{/if}
        </div>
      {/key}
    </main>
  </div>
{/if}

{#if changelog}
  <Modal title="Nouveautés de la version {changelog.version}" onclose={() => (changelog = null)}>
    <p class="dim">{changelog.date}</p>
    <ul class="notes">
      {#each changelog.notes as n}<li>{n}</li>{/each}
    </ul>
    <div class="row"><span class="grow"></span><button class="primary" onclick={() => (changelog = null)}>En voiture !</button></div>
  </Modal>
{/if}

<Toasts />

<style>
  .layout { display: flex; height: 100vh; }
  .content { flex: 1; overflow-y: auto; padding: var(--s5) var(--s6); }
  .content > div { max-width: 1280px; margin: 0 auto; }
  .center { height: 100vh; display: grid; place-content: center; justify-items: center; gap: var(--s4); padding: var(--s5); }
  .pulse { animation: pulse 1.6s ease-in-out infinite; }
  @keyframes pulse { 50% { opacity: 0.5; transform: scale(0.96); } }
  .notes { margin: 0; padding-left: 1.2rem; display: flex; flex-direction: column; gap: var(--s2); }
</style>
