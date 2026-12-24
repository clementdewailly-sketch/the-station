<script lang="ts">
  // Ce que l'on choisit pendant une partie : stratégies, environnements, Armures en scénarium, compagnons.
  import { matches, type Quality } from "../../lib/modes";
  import { modes, qualityNames, unitName } from "../../lib/modes.svelte";
  import { app } from "../../lib/store.svelte";
  import Empty from "../Empty.svelte";
  import Segmented from "../Segmented.svelte";
  import Name from "./Name.svelte";
  import SearchBox from "./SearchBox.svelte";
  import UnitFace from "./UnitFace.svelte";

  type Tab = "strategies" | "environments" | "armors" | "companions";
  const tabs: { id: Tab; label: string }[] = [
    { id: "strategies", label: "Stratégies" }, { id: "environments", label: "Environnements" },
    { id: "armors", label: "Armures en scénarium" }, { id: "companions", label: "Compagnons" },
  ];
  let tab = $state<Tab>("strategies");
  let search = $state("");
  let quality = $state<Quality | "">("");
  let plane = $state(0);
  let tag = $state("");
  let mine = $state(false);
  const pack = $derived(modes.pack!.currency);
  const teamIds = $derived([...modes.comp.front, ...modes.comp.back]);
  const teamBonds = $derived(new Set(teamIds.flatMap((id) => modes.units.get(id)?.bonds ?? [])));

  const strategies = $derived(
    pack.strategies.filter(
      (s) => matches(search, s.name, s.en, s.desc) && (!quality || s.quality === quality) && (!plane || !s.planes.length || s.planes.includes(plane)) && (!mine || s.bonds.some((b) => teamBonds.has(b))),
    ),
  );
  const armorTags = $derived([...new Set(pack.armors.flatMap((a) => a.tags))].sort((a, b) => a.localeCompare(b, "fr")));
  const armors = $derived(
    pack.armors.filter((a) => matches(search, a.name, a.en, a.desc) && (!tag || a.tags.includes(tag)) && (!mine || a.units.some((u) => teamIds.includes(u)))),
  );
  const environments = $derived(pack.environments.filter((e) => matches(search, e.name, e.en, e.desc)));
  const count = $derived({ strategies, environments, armors, companions: pack.companions }[tab].length);
</script>

<div class="stack all">
  <div class="row"><Segmented label="Type de choix" bind:value={tab} options={tabs} /></div>
  {#if tab !== "companions"}
    <div class="row">
      <SearchBox bind:value={search} label="Nom ou effet, en français ou en anglais" />
      {#if tab === "strategies"}
        <Segmented label="Qualité" bind:value={quality} options={[{ id: "", label: "Toutes" }, ...(Object.entries(qualityNames) as [Quality, string][]).map(([id, label]) => ({ id, label }))]} />
        <select aria-label="Plan" bind:value={plane}><option value={0}>Tous les plans</option>{#each [1, 2, 3] as n (n)}<option value={n}>Plan {n}</option>{/each}</select>
      {:else if tab === "armors"}
        <select aria-label="Type d'armure" bind:value={tag}><option value="">Tous les types</option>{#each armorTags as t (t)}<option>{t}</option>{/each}</select>
      {/if}
      {#if tab !== "environments" && teamIds.length}<label><input type="checkbox" bind:checked={mine} /> {tab === "armors" ? "Conseillées à mon équipe" : "Liées à mes synergies"}</label>{/if}
      <span class="small dim num">{count}</span>
    </div>
  {/if}

  <div class="grid" style:--min="330px">
    {#if tab === "strategies"}
      {#each strategies as s (s.id)}
        <article class="panel stack tight {s.quality}">
          <div class="row"><span class="grow"><Name name={s.name} en={s.en} /></span><span class="tag q">{qualityNames[s.quality]}</span></div>
          <p class="small pre">{s.desc}</p>
          {#if s.planes.length && s.planes.length < 3}<span class="small dim">Proposée au plan {s.planes.join(" et ")}</span>{/if}
        </article>
      {/each}
    {:else if tab === "environments"}
      {#each environments as e (e.id)}<article class="panel stack tight"><Name name={e.name} en={e.en} /><p class="small pre">{e.desc}</p></article>{/each}
    {:else if tab === "armors"}
      {#each armors as a (a.id)}
        <article class="panel stack tight">
          <Name name={a.name} en={a.en} />
          <p class="small pre">{a.desc}</p>
          <span class="row chips">{#each a.tags as t (t)}<span class="tag">{t}</span>{/each}</span>
          {#if a.units.length}
            <div class="users">{#each a.units as id (id)}{@const u = modes.units.get(id)}{#if u}<button class="ghost" title="{unitName(u)} : ses synergies" onclick={() => app.go("currency", { tab: "units", q: unitName(u) })}><UnitFace unit={u} size={30} cost={false} /></button>{/if}{/each}</div>
          {/if}
        </article>
      {/each}
    {:else}
      {#each pack.companions as c (c.id)}<article class="panel stack tight"><Name name={c.name} en={c.en} /><ul class="small">{#each c.effects as e, i (i)}<li>{e}</li>{/each}</ul></article>{/each}
    {/if}
  </div>
  {#if !count}<Empty icon="search" title="Rien trouvé" text="Change les filtres ou la recherche." />{/if}
</div>

<style>
  .all { gap: var(--s4); align-items: stretch; }
  .tight { gap: var(--s2); }
  .pre { white-space: pre-line; }
  .grid { align-items: stretch; }
  .silver { --q: var(--text-dim); }
  .gold { --q: var(--r5); }
  .prismatic { --q: var(--r4); }
  .q { color: var(--q); background: color-mix(in srgb, var(--q) 15%, transparent); }
  .chips { gap: var(--s1); }
  .users { display: flex; flex-wrap: wrap; gap: var(--s1); }
  .users button { padding: 0; min-height: 0; border-radius: 50%; }
  ul { margin: 0; padding-left: 1.1em; display: flex; flex-direction: column; gap: var(--s1); }
</style>
