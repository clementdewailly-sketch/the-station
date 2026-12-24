<script lang="ts">
  // Choix d'une équipe de quatre personnages, par leur nom ou parmi celles du joueur.
  import { allTeams, myTeams } from "../../lib/my-teams";
  import { matches } from "../../lib/modes";
  import { modes } from "../../lib/modes.svelte";
  import { app, catalogue } from "../../lib/store.svelte";
  import { characterName } from "../../lib/format";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import Team from "../Team.svelte";

  let { ids = $bindable() }: { ids: number[] } = $props();
  let search = $state("");
  let lineups = $state.raw<ReturnType<typeof allTeams>>([]);
  $effect(() => {
    void app.revision;
    const acc = app.account;
    let stale = false;
    if (acc) void app.run(() => myTeams(acc.id)).then((r) => !stale && r && (lineups = allTeams(r).slice(0, 4)));
    return () => (stale = true);
  });
  const found = $derived(
    search.trim()
      ? (catalogue.pack?.characters ?? []).filter((c) => !ids.includes(c.id) && matches(search, characterName(c), english(c.id))).slice(0, 6)
      : [],
  );
  function english(id: number) {
    return modes.pack?.currency.units.find((u) => u.character === id)?.en;
  }
  function add(id: number) {
    if (ids.length < 4) ids = [...ids, id];
    search = "";
  }
</script>

<div class="stack pick">
  <div class="row">
    {#each ids as id (id)}
      <button type="button" class="ghost one" title="Retirer {characterName(catalogue.characters.get(id))}" onclick={() => (ids = ids.filter((x) => x !== id))}>
        <GameImage path={catalogue.characters.get(id)?.icon ?? ""} alt={characterName(catalogue.characters.get(id))} size={48} round /><span class="x"><Icon name="close" size={12} /></span>
      </button>
    {/each}
    {#if ids.length < 4}
      <span class="search">
        <Icon name="search" size={16} />
        <input type="search" placeholder="Ajouter un personnage" aria-label="Ajouter un personnage" bind:value={search}
          onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); if (found[0]) add(found[0].id); } }} />
      </span>
    {/if}
  </div>
  {#if found.length}
    <div class="row found">{#each found as c (c.id)}<button type="button" onclick={() => add(c.id)}><GameImage path={c.icon} alt="" size={26} round bare />{characterName(c)}</button>{/each}</div>
  {:else if !ids.length && lineups.length}
    <div class="row"><span class="small dim">Tes équipes :</span>{#each lineups as l (l.key)}<button type="button" class="ghost" title={l.name || undefined} onclick={() => (ids = l.characters.slice(0, 4))}><Team ids={l.characters} size={28} /></button>{/each}</div>
  {/if}
</div>

<style>
  .pick { gap: var(--s2); }
  .one { position: relative; padding: 0; min-height: 0; border-radius: 50%; }
  .x { position: absolute; top: -2px; right: -2px; display: grid; place-items: center; width: 18px; height: 18px; border-radius: 50%; background: var(--panel-strong); border: 1px solid var(--line); }
  .found button { padding: 2px var(--s3) 2px 4px; }
  .search { display: inline-flex; align-items: center; }
</style>
