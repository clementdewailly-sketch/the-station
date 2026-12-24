<script lang="ts">
  // Masques et niveaux de protocole.
  import { matches } from "../../lib/modes";
  import { modes } from "../../lib/modes.svelte";
  import Empty from "../Empty.svelte";
  import Name from "./Name.svelte";
  import SearchBox from "./SearchBox.svelte";

  let { query = "" }: { query?: string } = $props();
  let search = $derived(query);
  const pack = $derived(modes.pack!.universe);
  const masks = $derived(pack.masks.filter((m) => matches(search, m.name, m.en, ...m.effects)));
</script>

<div class="stack all">
  <SearchBox bind:value={search} label="Masque ou effet" />
  <div class="grid" style:--min="380px">
    {#each masks as m (m.id)}
      <article class="panel stack"><Name name={m.name} en={m.en} /><ul>{#each m.effects as e, i (i)}<li>{e}</li>{/each}</ul><p class="small dim">{m.story}</p></article>
    {/each}
  </div>
  {#if !masks.length}<Empty icon="search" title="Aucun masque" text="Change la recherche." />{/if}
  <section class="panel stack">
    <h2>Niveaux de protocole</h2>
    <ol>{#each pack.protocols as p (p.level)}<li value={p.level}>{p.desc.replace(/^Protocole \d+\s*:\s*/, "").replace(/^\p{L}/u, (c) => c.toUpperCase())}</li>{/each}</ol>
  </section>
</div>

<style>
  .all { gap: var(--s4); }
  .grid { align-items: start; }
  ul, ol { margin: 0; padding-left: 1.3em; display: flex; flex-direction: column; gap: var(--s2); }
  li::marker { color: var(--accent); font-weight: 700; }
</style>
