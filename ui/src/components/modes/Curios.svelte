<script lang="ts">
  // Bizarreries et miracles prodigieux.
  import { matches } from "../../lib/modes";
  import { curioIcon, curioKinds, modes } from "../../lib/modes.svelte";
  import { catalogue } from "../../lib/store.svelte";
  import ElementBadge from "../ElementBadge.svelte";
  import Empty from "../Empty.svelte";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import Segmented from "../Segmented.svelte";
  import Name from "./Name.svelte";
  import SearchBox from "./SearchBox.svelte";

  type Kind = keyof typeof curioKinds | "" | "wonders";
  let search = $state("");
  let kind = $state<Kind>("");
  const pack = $derived(modes.pack!.universe);
  const curios = $derived(kind === "wonders" ? [] : pack.curios.filter((c) => (!kind || c.kind === kind) && matches(search, c.name, c.en, c.desc)));
  const wonders = $derived(kind && kind !== "wonders" ? [] : pack.wonders.filter((w) => matches(search, w.name, w.en, w.desc)));
  const options: { id: Kind; label: string }[] = [
    { id: "", label: "Toutes" }, ...(Object.entries(curioKinds) as [Kind, string][]).map(([id, label]) => ({ id, label })), { id: "wonders", label: "Miracles prodigieux" },
  ];
</script>

<div class="stack all">
  <div class="row"><SearchBox bind:value={search} label="Nom ou effet, en français ou en anglais" /><Segmented label="Type" bind:value={kind} {options} /><span class="small dim num">{curios.length + wonders.length}</span></div>
  {#if curios.length}
    <div class="grid" style:--min="330px">
      {#each curios as c (c.id)}
        <article class="panel curio">
          <span class="picture {c.kind}">{#if c.icon}<GameImage path="icon/curio/{c.icon}.png" alt="" size={52} bare />{:else}<Icon name={curioIcon[c.kind]} size={24} />{/if}</span>
          <div class="stack tight">
            <Name name={c.name} en={c.en} />
            <p class="small pre">{c.desc}</p>
            {#if c.kind !== "common"}<span class="small {c.kind}">{{ rare: "Rare", legendary: "Légendaire", negative: "Négative" }[c.kind]}</span>{/if}
          </div>
        </article>
      {/each}
    </div>
  {/if}
  {#if wonders.length}
    <h2>Miracles prodigieux</h2>
    <div class="grid" style:--min="330px">
      {#each wonders as w (w.id)}
        <article class="panel stack tight">
          <Name name={w.name} en={w.en} />
          <span class="row">{#each w.paths.filter((p) => catalogue.paths.has(p)) as p (p)}<ElementBadge path={p} />{/each}{#each w.elements as e (e)}<ElementBadge element={e} />{/each}</span>
          <p class="small pre">{w.desc}</p>
        </article>
      {/each}
    </div>
  {/if}
  {#if !curios.length && !wonders.length}<Empty icon="search" title="Rien trouvé" text="Change le type ou la recherche." />{/if}
</div>

<style>
  .all { gap: var(--s4); }
  .tight { gap: var(--s2); }
  .pre { white-space: pre-line; }
  .curio { display: grid; grid-template-columns: 56px minmax(0, 1fr); gap: var(--s3); align-items: start; padding: var(--s3); }
  .picture { display: grid; place-items: center; width: 56px; height: 56px; border-radius: var(--radius-s); background: var(--fill); }
  .rare { color: var(--r4); }
  .legendary { color: var(--r5); }
  .negative { color: var(--danger); }
</style>
