<script lang="ts">
  // Une relique : ensemble, emplacement, stats. Le conseil vient en dessous.
  import type { Snippet } from "svelte";
  import type { KnownRelic } from "../../lib/api";
  import { catalogue } from "../../lib/store.svelte";
  import { slotNames, statName, statValue } from "../../lib/format";
  import { setName } from "../../lib/kits";
  import { setEnglish } from "../../lib/relics.svelte";
  import GameImage from "../GameImage.svelte";
  import Stars from "../Stars.svelte";

  let { relic, watch = [], note, children }: {
    relic: KnownRelic;
    /** Sous-stats utiles au personnage concerné, mises en avant. */
    watch?: string[];
    note?: Snippet;
    children?: Snippet;
  } = $props();
</script>

<article class="fill card">
  <div class="top">
    <GameImage path={catalogue.relics.get(relic.piece_id)?.icon ?? ""} alt="" size={44} />
    <div class="grow">
      <strong title={setEnglish(relic.set_id)}>{setName(relic.set_id)}</strong>
      <div class="small dim">{slotNames[relic.slot]} · <Stars n={relic.rarity} /> <span class="num">+{relic.level}</span></div>
    </div>
    {@render note?.()}
  </div>
  <div class="line main"><span>{statName(relic.main.property)}</span><b class="num">{statValue(relic.main.property, relic.main.value)}</b></div>
  <ul>
    {#each relic.subs as s (s.property)}
      <li class="line" class:useful={watch.includes(s.property)}><span>{statName(s.property)}</span><span class="num">{statValue(s.property, s.value)}</span></li>
    {/each}
  </ul>
  {@render children?.()}
</article>

<style>
  .card { display: flex; flex-direction: column; gap: var(--s2); min-width: 0; }
  .top { display: flex; gap: var(--s3); align-items: center; }
  .top > .grow { min-width: 0; }
  strong { font-weight: 600; line-height: 1.25; display: block; }
  .line { display: flex; justify-content: space-between; gap: var(--s2); }
  .main { color: var(--accent); border-bottom: 1px solid var(--line); padding-bottom: var(--s1); }
  ul { list-style: none; margin: 0; padding: 0; font-size: 0.9rem; color: var(--text-dim); }
  .useful { color: var(--text); font-weight: 600; }
</style>
