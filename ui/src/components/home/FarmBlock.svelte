<script lang="ts">
  // Le programme du jour, tiré du planning de farm.
  import { app } from "../../lib/store.svelte";
  import { farm } from "../../lib/farm.svelte";
  import type { HomeData } from "../../lib/home";
  import Meter from "../Meter.svelte";
  import LiveNote from "../LiveNote.svelte";
  import Today from "../farm/Today.svelte";

  let {}: { data: HomeData; size: number } = $props();
  $effect(() => {
    void app.revision;
    void app.account;
    void farm.load();
  });
  const spent = $derived(Math.min(farm.done.energy, farm.saved.energy));
</script>

{#if farm.error}
  <p class="dim">Planning indisponible : {farm.error}</p>
{:else if !farm.ready}
  <p class="dim">Calcul du planning…</p>
{:else if !farm.saved.goals.length}
  <div class="stack start">
    <p class="dim">Choisis les personnages à monter : l'app te dit chaque jour où dépenser ton énergie, et quand ils seront prêts.</p>
    <button onclick={() => app.go("farm")}>Créer mon planning</button>
  </div>
{:else}
  <div class="energy"><Meter value={farm.saved.energy ? (spent / farm.saved.energy) * 100 : 0} label="Énergie du jour dépensée" thin /><span class="small dim num">{spent} / {farm.saved.energy}</span></div>
  <LiveNote />
  <Today compact />
{/if}

<style>
  .start { align-items: flex-start; }
  .energy { display: flex; align-items: center; gap: var(--s3); }
  .energy .num { white-space: nowrap; }
</style>
