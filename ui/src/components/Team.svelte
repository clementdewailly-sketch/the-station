<script lang="ts">
  // Une équipe : quatre portraits, avec les noms si la place le permet.
  import { catalogue } from "../lib/store.svelte";
  import { characterName } from "../lib/format";
  import GameImage from "./GameImage.svelte";

  let { ids, size = 40, names = false }: { ids: number[]; size?: number; names?: boolean } = $props();
  const team = $derived(ids.map((id) => ({ id, c: catalogue.characters.get(id) })));
</script>

<span class="team" class:names>
  {#each team as { id, c } (id)}
    <span class="member" title={characterName(c)}>
      <GameImage path={c?.icon ?? ""} alt={characterName(c)} {size} />
      {#if names}<span class="small">{characterName(c)}</span>{/if}
    </span>
  {/each}
</span>

<style>
  .team { display: inline-flex; flex-wrap: wrap; gap: var(--s2) var(--s3); align-items: center; }
  .member { display: inline-flex; align-items: center; gap: var(--s2); }
  @media (max-width: 700px) { .team:not(.names) { flex-wrap: nowrap; gap: var(--s1); } }
</style>
