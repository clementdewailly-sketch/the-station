<script lang="ts">
  // Traces, stats finales et historique d'un build (bas de la fiche).
  import { api, type BuildEntry, type OwnedCharacter, type SeenLineup } from "../lib/api";
  import { app } from "../lib/store.svelte";
  import { dateTime, finalStat, finalStats, sourceName, traceNames } from "../lib/format";
  import { changes } from "../lib/history";
  import { ask } from "../lib/dialogs";
  import Team from "./Team.svelte";
  import Term from "./Term.svelte";

  let { owned }: { owned: OwnedCharacter } = $props();
  let history = $state.raw<BuildEntry[]>([]);

  let lineups = $state.raw<SeenLineup[]>([]);

  const traces = $derived(owned.traces.filter(([id]) => traceNames[id % 1000]).sort((a, b) => a[0] - b[0]));
  const stats = $derived(finalStats.filter(([key]) => owned.stats?.[key] !== undefined));
  const steps = $derived(history.map((h, i) => ({ h, diff: history[i + 1] ? changes(history[i + 1].data, h.data) : null })));

  async function load() {
    const acc = app.account;
    const id = owned.character_id;
    if (!acc) return;
    const [builds, teams] = await Promise.all([api.builds(acc.id, id), api.lineups(acc.id)]);
    history = builds;
    lineups = teams.filter((t) => t.characters.includes(id)).slice(0, 5);
  }
  $effect(() => {
    void app.revision;
    void owned.character_id;
    void load();
  });

  async function remove(h: BuildEntry) {
    const acc = app.account;
    if (!acc || !(await ask(`Supprimer l'étape du ${dateTime(h.started_at)} de l'historique ? Le build actuel n'est pas touché.`))) return;
    await app.run(() => api.buildDelete(acc.id, h.id));
    await load();
  }
</script>

<section class="stack">
  <h3><Term word="Traces" /></h3>
  {#if traces.length}
    <dl class="facts">
      {#each traces as [id, level] (id)}
        <div><dt>{traceNames[id % 1000]}</dt><dd class="num">{level}</dd></div>
      {/each}
    </dl>
  {:else}
    <p class="dim">Aucune trace connue.</p>
  {/if}
</section>

{#if stats.length}
  <section class="stack">
    <h3>Stats finales</h3>
    <dl class="facts">
      {#each stats as [key, label, percent] (key)}
        <div><dt>{label}</dt><dd class="num">{finalStat(owned.stats![key], percent)}</dd></div>
      {/each}
    </dl>
    {#if owned.stats_at}<p class="small dim">Telles qu'affichées en jeu le {dateTime(owned.stats_at)}.</p>{/if}
  </section>
{/if}

{#if lineups.length}
  <section class="stack">
    <h3>Tes équipes avec ce personnage</h3>
    {#each lineups as l (l.id)}<Team ids={l.characters} size={40} names />{/each}
  </section>
{/if}

{#if steps.length}
  <section class="stack">
    <h3>Historique du build</h3>
    <ol class="history">
      {#each steps as { h, diff } (h.id)}
        <li>
          <div class="row">
            <strong class="num">{dateTime(h.started_at)}</strong>
            <span class="tag">{sourceName(h.source).short}</span>
            <span class="grow"></span>
            <button class="ghost small" aria-label="Supprimer l'étape du {dateTime(h.started_at)}" onclick={() => remove(h)}>✕</button>
          </div>
          {#if diff === null}
            <p class="small dim">Premier état connu : niveau {h.data.level}, {h.data.relics.length} relique(s).</p>
          {:else if diff.length === 0}
            <p class="small dim">Informations complétées, aucun changement d'équipement.</p>
          {:else}
            <ul>
              {#each diff as d}
                <li><span class="dim">{d.label}</span> <span class="num">{d.from}</span> <span class="dim" aria-label="devient">→</span> <strong class="num">{d.to}</strong></li>
              {/each}
            </ul>
          {/if}
        </li>
      {/each}
    </ol>
  </section>
{/if}

<style>
  .facts { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: var(--s2) var(--s4); margin: 0; }
  .facts > div { display: flex; justify-content: space-between; gap: var(--s2); border-bottom: 1px solid var(--line); }
  .facts dt { color: var(--text-dim); }
  .facts dd { margin: 0; font-weight: 600; }
  .history { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s3); }
  .history > li { border-left: 2px solid var(--accent); padding-left: var(--s3); }
  .history ul { list-style: none; margin: var(--s1) 0 0; padding: 0; font-size: 0.92rem; display: flex; flex-direction: column; gap: 2px; }
</style>
