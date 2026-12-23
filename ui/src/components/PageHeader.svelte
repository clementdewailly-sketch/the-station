<script lang="ts">
  // En-tête d'une page : titre, phrase d'aide, actions à droite.
  import type { Snippet } from "svelte";
  import { app } from "../lib/store.svelte";
  import Icon from "./Icon.svelte";

  let { title, back = false, children, actions }: { title: string; back?: boolean; children?: Snippet; actions?: Snippet } = $props();
</script>

<header>
  {#if back}
    <button class="ghost icon-only" aria-label="Retour" title="Retour" onclick={() => app.back()}><Icon name="back" size={20} /></button>
  {/if}
  <div class="text">
    <h1>{title}</h1>
    {#if children}<p class="dim">{@render children()}</p>{/if}
  </div>
  {#if actions}<div class="row actions">{@render actions()}</div>{/if}
</header>

<style>
  header { display: flex; flex-wrap: wrap; gap: var(--s3) var(--s4); align-items: center; margin-bottom: var(--s5); min-height: 3rem; }
  .text { flex: 1; min-width: 240px; display: flex; flex-direction: column; gap: var(--s1); }
  p { max-width: 70ch; }
  .actions { gap: var(--s2); }
</style>
