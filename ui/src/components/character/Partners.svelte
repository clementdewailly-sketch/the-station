<script lang="ts">
  // Visages des personnages cités dans un texte, pour ouvrir leur page.
  import { app } from "../../lib/store.svelte";
  import { characterName } from "../../lib/format";
  import { partners } from "../../lib/partners";
  import GameImage from "../GameImage.svelte";

  let { text, self }: { text: string; self: number } = $props();
  const friends = $derived(partners(text, self));
</script>

{#if friends.length}
  <div class="friends">
    {#each friends as f (f.id)}
      <button class="ghost" onclick={() => app.go("character", { id: String(f.id) })}>
        <GameImage path={f.icon} alt="" size={56} round /><span class="small">{characterName(f)}</span>
      </button>
    {/each}
  </div>
{/if}

<style>
  .friends { display: grid; grid-template-columns: repeat(auto-fill, minmax(104px, 1fr)); gap: var(--s1); }
  button { flex-direction: column; justify-content: flex-start; gap: var(--s1); padding: var(--s2); border-radius: var(--radius-s); font-weight: 400; line-height: 1.2; }
</style>
