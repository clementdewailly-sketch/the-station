<script lang="ts">
  import type { HomeData } from "../../lib/home";
  import { app, catalogue } from "../../lib/store.svelte";
  import CharacterCard from "../CharacterCard.svelte";
  import Empty from "../Empty.svelte";

  let { data, size }: { data: HomeData; size: number } = $props();
  const progress = $derived(new Map(data.compared.map(([id, c]) => [id, c.find((x) => x.tier === "recommended")?.progress])));
  const best = $derived(
    [...data.characters]
      .sort((a, b) => (progress.get(b.character_id) ?? 0) - (progress.get(a.character_id) ?? 0) || b.level - a.level || (catalogue.characters.get(b.character_id)?.rarity ?? 0) - (catalogue.characters.get(a.character_id)?.rarity ?? 0))
      .slice(0, size * (app.theme.cards === "portrait" ? 2 : 3)),
  );
</script>

{#if best.length}
  <div class="cards" class:portraits={app.theme.cards === "portrait"}>
    {#each best as o (o.id)}<CharacterCard id={o.character_id} owned={o} progress={progress.get(o.character_id)} />{/each}
  </div>
{:else}
  <Empty icon="characters" title="Aucun personnage"><button class="primary" onclick={() => app.go("account")}>Importer mes personnages</button></Empty>
{/if}

<style>
  .cards { display: flex; flex-wrap: wrap; gap: var(--s3); }
  .cards > :global(*) { flex: 1 1 240px; }
  .portraits > :global(*) { flex-basis: 120px; max-width: 200px; }
</style>
