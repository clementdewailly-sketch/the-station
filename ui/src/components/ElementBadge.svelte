<script lang="ts">
  // Élément ou voie : icône + nom (jamais la couleur seule).
  import { catalogue } from "../lib/store.svelte";
  import GameImage from "./GameImage.svelte";

  let { element = "", path = "" }: { element?: string; path?: string } = $props();
  const el = $derived(element ? catalogue.elements.get(element) : undefined);
  const pa = $derived(path ? catalogue.paths.get(path) : undefined);
</script>

{#if el}
  <span class="badge" style:color="var(--el-{element.toLowerCase()})">
    <GameImage path={el.icon} alt="" size={18} round />{el.name}
  </span>
{/if}
{#if pa}
  <span class="badge dim">
    <GameImage path={pa.icon} alt="" size={18} round />{pa.text}
  </span>
{/if}

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 0.85rem;
    font-weight: 500;
    white-space: nowrap;
  }
  .badge :global(img), .badge :global(.fallback) { background: transparent; }
</style>
