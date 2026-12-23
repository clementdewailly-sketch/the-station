<script lang="ts">
  import type { HomeData } from "../../lib/home";
  import { app } from "../../lib/store.svelte";
  import AnimatedNumber from "../AnimatedNumber.svelte";
  import Empty from "../Empty.svelte";
  import Meter from "../Meter.svelte";
  import Term from "../Term.svelte";

  let { data }: { data: HomeData; size: number } = $props();
  const banners = [["character", "Personnage"], ["light_cone", "Cône de lumière"]] as const;
  const shown = $derived(banners.flatMap(([id, name]) => data.pools.filter((p) => p.pool === id).map((p) => ({ name, p }))));
</script>

{#if shown.length}
  <div class="list">
    {#each shown as { name, p } (p.pool)}
      <div class="one">
        <div class="row head"><span class="caps grow">{name}</span>
          {#if p.guaranteed}<span class="tag accent"><Term word="Garantie">Garanti</Term></span>{:else}<span class="tag"><Term word="50/50" /></span>{/if}
        </div>
        <div><span class="big-num"><AnimatedNumber value={p.pity5} /></span> <span class="dim num">/ {p.hard_pity}</span></div>
        <Meter value={(p.pity5 / p.hard_pity) * 100} label="Pitié {name}" />
      </div>
    {/each}
  </div>
{:else}
  <Empty icon="warps" title="Aucun vœu importé"><button onclick={() => app.go("warps")}>Importer mes vœux</button></Empty>
{/if}

<style>
  .list { display: flex; flex-direction: column; justify-content: space-evenly; gap: var(--s5); flex: 1; }
  .one { display: flex; flex-direction: column; gap: var(--s2); }
  .head { min-height: 1.6rem; }
</style>
