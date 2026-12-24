<script module lang="ts">
  const view = $state({ search: "", path: 0, rarity: 0, tag: "", plus: false });
</script>

<script lang="ts">
  // Bénédictions, par Voie et par rareté.
  import { matches } from "../../lib/modes";
  import { modes, shortPath, tagNames } from "../../lib/modes.svelte";
  import Empty from "../Empty.svelte";
  import Segmented from "../Segmented.svelte";
  import Name from "./Name.svelte";
  import PathChip from "./PathChip.svelte";
  import SearchBox from "./SearchBox.svelte";

  const pack = $derived(modes.pack!.universe);
  const tags = $derived([...new Set(pack.blessings.flatMap((b) => b.tags))].sort((a, b) => (tagNames[a] ?? a).localeCompare(tagNames[b] ?? b, "fr")));
  const shown = $derived(
    pack.blessings.filter((b) => (!view.path || b.path === view.path) && (!view.rarity || b.rarity === view.rarity) && (!view.tag || b.tags.includes(view.tag)) && matches(view.search, b.name, b.en, b.desc)),
  );
</script>

<div class="stack all">
  <div class="row">
    <SearchBox bind:value={view.search} label="Nom ou effet, en français ou en anglais" />
    <Segmented label="Rareté" bind:value={view.rarity} options={[{ id: 0, label: "Toutes" }, ...[3, 2, 1].map((n) => ({ id: n, label: "★".repeat(n) }))]} />
    <select aria-label="Voie" bind:value={view.path}><option value={0}>Toutes les Voies</option>{#each pack.paths as p (p.id)}<option value={p.id}>{shortPath(p.name)}</option>{/each}</select>
    <select aria-label="Thème" bind:value={view.tag}><option value="">Tous les thèmes</option>{#each tags as t (t)}<option value={t}>{tagNames[t] ?? t}</option>{/each}</select>
    <label><input type="checkbox" bind:checked={view.plus} /> Améliorées</label>
  </div>
  <div class="grid" style:--min="320px">
    {#each shown as b (b.id)}
      <article class="panel stack tight">
        <div class="row top"><span class="grow"><Name name={b.name} en={b.en} /></span><span class="small r{b.rarity + 2}">{"★".repeat(b.rarity)}</span></div>
        <span class="small dim"><PathChip path={b.path} name /></span>
        <p class="small pre">{view.plus ? (b.plus ?? b.desc) : b.desc}</p>
      </article>
    {/each}
  </div>
  {#if !shown.length}<Empty icon="search" title="Aucune bénédiction" text="Change les filtres ou la recherche." />{/if}
</div>

<style>
  .all { gap: var(--s4); }
  .tight { gap: var(--s2); }
  .top { flex-wrap: nowrap; align-items: flex-start; }
  .pre { white-space: pre-line; }
</style>
