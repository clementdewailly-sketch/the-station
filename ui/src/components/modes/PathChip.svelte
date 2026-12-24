<script lang="ts">
  // Une Voie de l'Univers parallèle, avec un effectif de bénédictions.
  import { modes, pathIcon, shortPath } from "../../lib/modes.svelte";
  import GameImage from "../GameImage.svelte";

  let { path, have, need, name = false }: { path: number; have?: number; need?: number; name?: boolean } = $props();
  const p = $derived(modes.pack!.universe.paths.find((x) => x.id === path));
  const icon = $derived(p ? pathIcon(p.key) : "");
  const label = $derived(shortPath(p?.name ?? "?"));
</script>

<span class="path" class:full={need !== undefined && have !== undefined && have >= need} title={p?.en}>
  {#if icon}<span class="path-icon"><GameImage path={icon} alt={name ? "" : label} size={20} bare /></span>{/if}
  {#if name || !icon}<span>{label}</span>{/if}
  {#if need !== undefined}<strong class="num">{#if have}{Math.min(have, need)}/{/if}{need}</strong>{/if}
</span>

<style>
  .path { display: inline-flex; align-items: center; gap: 4px; white-space: nowrap; }
  .path-icon { display: contents; }
  .full { color: var(--ok); }
</style>
