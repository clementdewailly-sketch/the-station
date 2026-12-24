<script lang="ts">
  import type { HomeData } from "../../lib/home";
  import { app } from "../../lib/store.svelte";
  import { remaining } from "../../lib/simulation.svelte";
  import { itemInfo, now, warps } from "../../lib/warps.svelte";
  import AnimatedNumber from "../AnimatedNumber.svelte";
  import Empty from "../Empty.svelte";
  import Meter from "../Meter.svelte";
  import Term from "../Term.svelte";

  let { data }: { data: HomeData; size: number } = $props();
  $effect(() => {
    void app.revision;
    void app.account?.id;
    void warps.load().catch(() => {});
  });
  const live = $derived(warps.banners.filter((b) => b.kind === "character" && b.begin <= now()));
  const names = $derived([["character", "Personnage"], ["light_cone", "Cône de lumière"]] as const);
  const kinds = $derived(names.map(([id, name]) => ({ id, name, c: warps.counters[id], max: id === "character" ? 90 : 80 })));
  const known = $derived(data.pools.length > 0 || warps.plan.stockAt > 0 || kinds.some((k) => k.c.pity || k.c.guaranteed));
</script>

{#if known}
  <div class="list">
    {#each kinds as k (k.id)}
      <div class="one">
        <div class="row head"><span class="caps grow">{k.name}</span>
          {#if k.c.guaranteed}<span class="tag accent"><Term word="Garantie">Garanti</Term></span>{:else}<span class="tag"><Term word="50/50" /></span>{/if}
        </div>
        <div><span class="big-num"><AnimatedNumber value={k.c.pity} /></span> <span class="dim num">/ {k.max}</span></div>
        <Meter value={(k.c.pity / k.max) * 100} label="Pitié {k.name}" />
      </div>
    {/each}
  </div>
{:else}
  <Empty icon="warps" title="Prépare tes tirages"><button onclick={() => app.go("warps")}>Faire mon plan</button></Empty>
{/if}
{#if live.length}
  <button class="ghost now small" onclick={() => app.go("warps", { tab: "who" })}>
    <span><span class="dim">En ce moment :</span> {#each live as b, i (b.id)}{i ? ", " : ""}{itemInfo(b.item).name} <span class="dim">({remaining(b.end)})</span>{/each}</span>
  </button>
{/if}

<style>
  .list { display: flex; flex-direction: column; justify-content: space-evenly; gap: var(--s5); flex: 1; }
  .one { display: flex; flex-direction: column; gap: var(--s2); }
  .now { margin: var(--s4) calc(var(--s2) * -1) 0; padding: var(--s2); justify-content: flex-start; text-align: left; border-radius: var(--radius-s); font-weight: 400; }
  .head { min-height: 1.6rem; }
</style>
