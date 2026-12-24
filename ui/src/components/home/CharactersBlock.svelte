<script lang="ts">
  import type { HomeData } from "../../lib/home";
  import { app, catalogue } from "../../lib/store.svelte";
  import CharacterCard from "../CharacterCard.svelte";
  import Empty from "../Empty.svelte";

  let { data }: { data: HomeData; size: number } = $props();
  const portraits = $derived(app.theme.cards === "portrait");
  let width = $state(0);
  // Une rangée d'illustrations, ou trois rangées de lignes, selon la place.
  const columns = $derived(Math.max(1, Math.floor((width + 12) / (portraits ? 146 : 252))));
  const progress = $derived(new Map(data.compared.map(([id, c]) => [id, c.find((x) => x.tier === "recommended")?.progress])));
  const sorted = $derived(
    [...data.characters].sort(
      (a, b) => (progress.get(b.character_id) ?? 0) - (progress.get(a.character_id) ?? 0) || b.level - a.level || (catalogue.characters.get(b.character_id)?.rarity ?? 0) - (catalogue.characters.get(a.character_id)?.rarity ?? 0),
    ),
  );
  const best = $derived(width ? sorted.slice(0, portraits ? columns : columns * 3) : []);
</script>

{#if sorted.length}
  <div class="cards" class:portraits bind:clientWidth={width} style:--columns={portraits ? Math.min(columns, Math.max(best.length, 4)) : columns}>
    {#each best as o (o.id)}<CharacterCard id={o.character_id} owned={o} progress={progress.get(o.character_id)} />{/each}
  </div>
{:else}
  <Empty icon="characters" title="Aucun personnage"><button class="primary" onclick={() => app.go("account")}>Importer mes personnages</button></Empty>
{/if}

<style>
  .cards { display: grid; grid-template-columns: repeat(var(--columns), minmax(0, 1fr)); gap: var(--s3); }
  .portraits > :global(*) { max-width: 210px; }
</style>
