<script lang="ts">
  // Une synergie et son effectif : « Rupture 3/4 ». Le palier actif est coloré.
  import type { BondState } from "../../lib/modes";

  let { state, onclick }: { state: BondState; onclick?: () => void } = $props();
  const goal = $derived(state.next?.at ?? state.bond.tiers.at(-1)!.at);
  const title = $derived(
    [state.bond.en, state.tier ? `palier ${state.tier.at} actif` : "inactive", state.next && `prochain palier : ${state.next.at}`].filter(Boolean).join(" · "),
  );
</script>

{#snippet inside()}{state.bond.name} <span class="num">{state.count}/{goal}</span>{/snippet}
{#if onclick}
  <button class="tag" class:accent={state.tier} {title} {onclick}>{@render inside()}</button>
{:else}
  <span class="tag" class:accent={state.tier} {title}>{@render inside()}</span>
{/if}

<style>
  button { min-height: 0; border: none; font-weight: 500; }
</style>
