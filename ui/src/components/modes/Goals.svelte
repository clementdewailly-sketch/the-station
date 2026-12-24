<script lang="ts">
  // Objectifs de la saison, à cocher ; les jades restants sont comptés.
  import { matches, type Goal, type ModeId } from "../../lib/modes";
  import { modes } from "../../lib/modes.svelte";
  import { app } from "../../lib/store.svelte";
  import { int } from "../../lib/format";
  import Empty from "../Empty.svelte";
  import Icon from "../Icon.svelte";
  import Meter from "../Meter.svelte";
  import SearchBox from "./SearchBox.svelte";

  let { mode }: { mode: ModeId } = $props();
  let search = $state("");
  let hideDone = $state(false);
  const log = $derived(modes.logs[mode]);
  const groups = $derived(modes.pack![mode].goals);
  const done = $derived(new Map(log.of<{ goal: number }>("goal").map((e) => [e.data.goal, e.id])));
  const all = $derived(groups.flatMap((g) => g.goals));
  const reached = $derived(all.filter((g) => done.has(g.id)).length);
  const jades = $derived(all.filter((g) => !done.has(g.id)).reduce((n, g) => n + (g.jades ?? 0), 0));

  let busy = new Set<number>();
  async function toggle(g: Goal) {
    if (busy.has(g.id)) return;
    busy.add(g.id);
    const id = done.get(g.id);
    if (id) await log.remove(id);
    else await log.save("goal", { goal: g.id });
    busy.delete(g.id);
  }
</script>

{#if !app.account}
  <Empty icon="account" title="Ajoute d'abord ton compte" text="Tes objectifs cochés lui seront rattachés."><button class="primary" onclick={() => app.go("account")}>Ajouter mon compte</button></Empty>
{:else}
  <div class="stack all">
    <section class="panel stack">
      <div class="row"><h2 class="grow">{reached} objectif{reached > 1 ? "s" : ""} sur {all.length}</h2>{#if jades}<span class="num">{int(jades)} jades stellaires à récupérer</span>{/if}</div>
      <Meter value={(reached / all.length) * 100} label="Objectifs atteints" />
      <div class="row"><SearchBox bind:value={search} label="Chercher un objectif" /><label><input type="checkbox" bind:checked={hideDone} /> Cacher ceux atteints</label></div>
      <p class="small dim">Le jeu ne donne pas ta progression à l'app : coche les objectifs à la main.</p>
    </section>
    <div class="grid" style:--min="420px">
      {#each groups as group (group.name)}
        {@const list = group.goals.filter((g) => (!hideDone || !done.has(g.id)) && matches(search, g.text, g.en))}
        {#if list.length}
          <section class="panel stack">
            <h3>{group.name}{#if group.en}<span class="small dim" lang="en"> {group.en}</span>{/if}</h3>
            <ul>
              {#each list as g (g.id)}
                <li>
                  <label title={g.en}><input type="checkbox" checked={done.has(g.id)} onchange={() => toggle(g)} /><span class:dim={done.has(g.id)}>{g.text}</span></label>
                  {#if g.bond && g.tier && modes.bonds.has(g.bond)}<button onclick={() => app.go("currency", { tab: "compose", bond: String(g.bond), at: String(g.tier) })}><Icon name="suggest" size={15} />Composer</button>{/if}
                  {#if g.jades}<span class="small dim num" title="Jades stellaires">{g.jades} jades</span>{/if}
                </li>
              {/each}
            </ul>
          </section>
        {/if}
      {/each}
    </div>
  </div>
{/if}

<style>
  .all { gap: var(--s4); }
  .grid { align-items: start; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s2); }
  li { display: flex; align-items: center; gap: var(--s3); }
  li label { flex: 1; align-items: flex-start; cursor: pointer; }
  li input { margin-top: 0.25em; flex: none; }
  li button { min-height: 1.9rem; padding: 2px var(--s3); font-size: 0.88rem; }
  li .num { white-space: nowrap; }
</style>
