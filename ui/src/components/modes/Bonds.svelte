<script lang="ts">
  // Toutes les synergies de la saison : effet, paliers et membres.
  import { matches, type Bond } from "../../lib/modes";
  import { bondKinds, modes, unitName } from "../../lib/modes.svelte";
  import { app } from "../../lib/store.svelte";
  import Empty from "../Empty.svelte";
  import Icon from "../Icon.svelte";
  import Name from "./Name.svelte";
  import SearchBox from "./SearchBox.svelte";
  import UnitFace from "./UnitFace.svelte";
  import UnitModal from "./UnitModal.svelte";
  import type { Unit } from "../../lib/modes";

  let { query = "" }: { query?: string } = $props();
  let search = $derived(query);
  let detail = $state.raw<Unit | null>(null);
  const pack = $derived(modes.pack!.currency);
  const members = $derived(new Map(pack.bonds.map((b) => [b.id, pack.units.filter((u) => u.bonds.includes(b.id)).sort((x, y) => x.cost - y.cost)])));
  const shown = $derived(pack.bonds.filter((b) => matches(search, b.name, b.en, ...members.get(b.id)!.map(unitName))));
  const build = (b: Bond) => app.go("currency", { tab: "compose", bond: String(b.id), at: String(b.tiers[Math.min(1, b.tiers.length - 1)].at) });
</script>

<div class="stack all">
  <SearchBox bind:value={search} label="Synergie ou personnage" />
  {#each ["class", "faction", "unique", "armor"] as const as kind (kind)}
    {@const list = shown.filter((b) => b.kind === kind)}
    {#if list.length}
      <section class="stack">
        <h2>{bondKinds[kind]}</h2>
        <div class="grid" style:--min="400px">
          {#each list as b (b.id)}
            <article class="panel stack">
              <div class="row"><div class="grow"><Name name={b.name} en={b.en} /></div>
                {#if kind === "class" || kind === "faction"}<button onclick={() => build(b)}><Icon name="suggest" size={16} />Composer</button>{/if}
              </div>
              <p class="pre">{b.desc}</p>
              {#if b.tiers.some((t) => t.desc)}
                <dl>{#each b.tiers as t (t.at)}<dt class="num">{t.at}</dt><dd>{t.desc ?? "–"}</dd>{/each}</dl>
              {:else if b.tiers.length > 1}<p class="small dim">Paliers : {b.tiers.map((t) => t.at).join(", ")}</p>{/if}
              {#if b.exact}<p class="notice small">S'active seulement avec exactement {b.tiers.map((t) => t.at).join(" ou ")} membres : un de plus et l'effet disparaît.</p>{/if}
              {#if members.get(b.id)!.length}
                <div class="faces">{#each members.get(b.id)! as u (u.id)}<button class="ghost" title={unitName(u)} onclick={() => (detail = u)}><UnitFace unit={u} size={42} /></button>{/each}</div>
              {/if}
              {#if b.notes.length}<details><summary>Précisions</summary><div class="stack notes">{#each b.notes as n, i (i)}<p class="small pre">{n}</p>{/each}</div></details>{/if}
            </article>
          {/each}
        </div>
      </section>
    {/if}
  {/each}
  {#if !shown.length}<Empty icon="search" title="Aucune synergie" text="Essaie un autre mot, en français ou en anglais." />{/if}
</div>

{#if detail}<UnitModal unit={detail} onclose={() => (detail = null)} />{/if}

<style>
  .all { gap: var(--s5); }
  .pre { white-space: pre-line; }
  .grid { align-items: start; }
  dl { display: grid; grid-template-columns: auto 1fr; gap: var(--s1) var(--s3); margin: 0; }
  dt { font-weight: 700; color: var(--accent); text-align: right; }
  dd { margin: 0; }
  .faces { display: flex; flex-wrap: wrap; gap: var(--s2); }
  .faces button { padding: 0; min-height: 0; border-radius: 50%; }
  .notes { margin-top: var(--s2); }
</style>
