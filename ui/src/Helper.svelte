<script lang="ts">
  // Petite fenêtre d'aide, au-dessus du jeu.
  import { onMount } from "svelte";
  import Icon from "./components/Icon.svelte";
  import LiveAdvice from "./components/modes/LiveAdvice.svelte";
  import { live } from "./lib/live.svelte";
  import { app } from "./lib/store.svelte";

  // Agrandir la fenêtre agrandit le texte : utile sur un écran 4K.
  let width = $state(372);
  $effect(() => {
    document.documentElement.style.zoom = String(Math.min(1.7, Math.max(1, width / 372)));
  });

  onMount(async () => {
    await app.initSmall();
    await live.follow();
  });
</script>

<svelte:window bind:innerWidth={width} />
<div class="frame">
  <header data-tauri-drag-region>
    <strong data-tauri-drag-region>Guerres des monnaies</strong>
    <button aria-label="Fermer l'aide" title="Fermer l'aide" onclick={() => live.close()}><Icon name="close" size={16} /></button>
  </header>
  <main>
    {#if app.fatal}<p class="notice">{app.fatal}</p>
    {:else if app.ready}<LiveAdvice />{/if}
  </main>
</div>

<style>
  .frame { position: fixed; inset: 0; display: flex; flex-direction: column; background: var(--bg); border: 1px solid var(--line); font-size: 0.93rem; }
  header { display: flex; align-items: center; padding: var(--s1) var(--s1) var(--s1) var(--s3); background: var(--fill); cursor: move; user-select: none; }
  header strong { flex: 1; }
  header button { min-height: 0; padding: 6px; border: none; background: none; }
  main { flex: 1; overflow-y: auto; padding: var(--s3); }
</style>
