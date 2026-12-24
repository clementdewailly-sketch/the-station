<script lang="ts">
  // Partenaires recommandés, avec la raison de chaque association.
  import { app, catalogue } from "../../lib/store.svelte";
  import { either, nameOf } from "../../lib/kits";
  import { sameAs, shownAs } from "../../lib/teams";
  import type { Review } from "../../lib/types";
  import GameImage from "../GameImage.svelte";

  let { list, owned }: { list: NonNullable<Review["synergies"]>; owned: Set<number> } = $props();
</script>

<ul>
  {#each list as s}
    {@const ids = s.ids.map(shownAs)}
    <li>
      <span class="faces">
        {#each ids as id (id)}
          <button class="ghost" class:absent={owned.size > 0 && !owned.has(sameAs(id))} aria-label="Ouvrir la page de {nameOf(id)}" title={nameOf(id)} onclick={() => app.go("character", { id: String(id) })}>
            <GameImage path={catalogue.characters.get(id)?.icon ?? ""} alt="" size={48} round />
          </button>
        {/each}
      </span>
      <span class="what">
        <strong>{either(ids.map(nameOf))}</strong>{#if owned.size && s.ids.some((id) => owned.has(sameAs(id)))}{" "}<span class="tag ok">Sur ton compte</span>{/if}
        <span class="why">{s.why}</span>
      </span>
    </li>
  {/each}
</ul>

<style>
  ul { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 380px), 1fr)); gap: var(--s3) var(--s5); }
  li { display: flex; gap: var(--s3); align-items: flex-start; }
  .faces { display: flex; flex: none; }
  button { padding: 2px; min-height: 0; border-radius: 50%; line-height: 0; }
  button + button { margin-left: -20px; }
  button:hover, button:focus-visible { z-index: 1; }
  .absent { opacity: 0.45; }
  .absent:hover, .absent:focus-visible { opacity: 1; }
  .what { min-width: 0; }
  .why { display: block; color: var(--text-dim); text-wrap: pretty; }
</style>
