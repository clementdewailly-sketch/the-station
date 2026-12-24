<script lang="ts">
  // Équipement : recettes, effets, et ce que l'on peut fabriquer avec ses pièces.
  import { matches, type Item } from "../../lib/modes";
  import { itemKinds, modes, unitName } from "../../lib/modes.svelte";
  import Empty from "../Empty.svelte";
  import Icon from "../Icon.svelte";
  import Name from "./Name.svelte";
  import SearchBox from "./SearchBox.svelte";
  import UnitFace from "./UnitFace.svelte";

  let search = $state("");
  let have = $state<Record<number, number>>({});
  const pack = $derived(modes.pack!.currency);
  const parts = $derived(pack.items.filter((i) => !i.parts));
  const owned = $derived(Object.values(have).reduce((a, b) => a + b, 0));
  const can = (i: Item) => !!i.parts && i.parts.every((p) => (have[p] ?? 0) >= i.parts!.filter((x) => x === p).length);
  /** Il manque une seule pièce. */
  const almost = (i: Item) => !!i.parts && !can(i) && i.parts.some((p) => (have[p] ?? 0) > 0);
  const shown = $derived(
    pack.items
      .filter((i) => i.parts && matches(search, i.name, i.en, i.desc, ...i.parts.map((p) => modes.items.get(p)?.name)))
      .filter((i) => !owned || can(i) || almost(i))
      .sort((a, b) => Number(can(b)) - Number(can(a))),
  );
  const users = (id: number) => pack.units.filter((u) => u.equips.includes(id));
</script>

<div class="stack all">
  <section class="panel stack">
    <div class="row"><h2 class="grow">Tes pièces</h2>{#if owned}<button class="ghost" onclick={() => (have = {})}><Icon name="undo" size={16} />Remettre à zéro</button>{/if}</div>
    <p class="dim">Indique ce que tu as en main : seules les recettes possibles, ou à une pièce près, restent affichées.</p>
    <div class="parts">
      {#each parts as p (p.id)}
        <div class="fill row part" title={p.desc}>
          <span class="grow"><Name name={p.name} en={p.en} /></span>
          <button class="ghost icon-only" aria-label="Un {p.name} de moins" disabled={!have[p.id]} onclick={() => (have[p.id] = (have[p.id] ?? 0) - 1)}>−</button>
          <strong class="num" class:dim={!have[p.id]}>{have[p.id] ?? 0}</strong>
          <button class="ghost icon-only" aria-label="Un {p.name} de plus" onclick={() => (have[p.id] = (have[p.id] ?? 0) + 1)}>+</button>
        </div>
      {/each}
    </div>
  </section>
  <SearchBox bind:value={search} label="Équipement, effet ou pièce" />
  {#each ["Craftable", "Emblem", "Crown"] as const as kind (kind)}
    {@const list = shown.filter((i) => i.kind === kind)}
    {#if list.length}
      <section class="stack">
        <h2>{itemKinds[kind]}</h2>
        <div class="grid" style:--min="330px">
          {#each list as i (i.id)}
            <article class="panel stack tight">
              <div class="row"><span class="grow"><Name name={i.name} en={i.en} /></span>{#if owned}{#if can(i)}<span class="tag ok">Fabricable</span>{:else}<span class="tag">Une pièce manque</span>{/if}{/if}</div>
              <p class="small recipe">{#each i.parts! as p, n (n)}{#if n}<span class="dim">{" + "}</span>{/if}<span class:have={(have[p] ?? 0) > (i.parts![0] === i.parts![1] ? n : 0)}>{modes.items.get(p)?.name}</span>{/each}</p>
              <p class="small pre">{i.desc}</p>
              {#if users(i.id).length}<div class="users"><span class="small dim">Conseillé à</span>{#each users(i.id) as u (u.id)}<span title={unitName(u)}><UnitFace unit={u} size={28} cost={false} /></span>{/each}</div>{/if}
            </article>
          {/each}
        </div>
      </section>
    {/if}
  {/each}
  {#if !shown.length}<Empty icon="search" title="Aucune recette" text="Change la recherche ou tes pièces." />{/if}
</div>

<style>
  .all { gap: var(--s4); }
  .tight { gap: var(--s2); }
  .parts { display: grid; gap: var(--s2); grid-template-columns: repeat(auto-fill, minmax(250px, 1fr)); }
  .part { flex-wrap: nowrap; padding: var(--s1) var(--s2) var(--s1) var(--s3); gap: var(--s1); }
  .recipe { color: var(--accent); }
  .have { font-weight: 700; text-decoration: underline; text-underline-offset: 3px; }
  .pre { white-space: pre-line; }
  .users { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s1); margin-top: auto; }
</style>
