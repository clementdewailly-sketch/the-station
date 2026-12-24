<script lang="ts">
  import { api, type EndgameMode, type EndgameRun, type SeenLineup } from "../lib/api";
  import { app } from "../lib/store.svelte";
  import { ago, dateTime, endgameNames, int, pageTitle, runOutcome, sourceName } from "../lib/format";
  import { summary } from "../lib/endgame";
  import { remaining, simulation } from "../lib/simulation.svelte";
  import { ask } from "../lib/dialogs";
  import Empty from "../components/Empty.svelte";
  import Icon from "../components/Icon.svelte";
  import Modal from "../components/Modal.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import ShareButton from "../components/share/ShareButton.svelte";
  import { fromRun, fromTeam } from "../lib/share/make";
  import Segmented from "../components/Segmented.svelte";
  import Team from "../components/Team.svelte";
  import Term from "../components/Term.svelte";

  let runs = $state<EndgameRun[]>([]);
  let lineups = $state<SeenLineup[]>([]);
  let mode = $state<EndgameMode | "">("");
  let editing = $state<EndgameRun | null>(null);

  async function load() {
    const acc = app.account;
    [runs, lineups] = acc ? await Promise.all([api.endgame(acc.id), api.lineups(acc.id)]) : [[], []];
  }
  $effect(() => {
    void app.revision;
    void app.account?.id;
    void load();
    void simulation.load();
  });

  const shown = $derived(runs.filter((r) => !mode || r.mode === mode));
  const modes = $derived(summary(runs));
  const toCheck = $derived(runs.filter((r) => !r.checked).length);

  const blank = (): EndgameRun => ({
    id: "", at: 0, source: "manuel", checked: true, mode: mode || "memory_of_chaos", success: true,
    stage: null, cycles: null, score: null, nodes: [], stars: null, teams: [],
  });

  async function save(e: Event) {
    e.preventDefault();
    const acc = app.account;
    if (!acc || !editing) return;
    // Un champ vidé vaut « inconnu ».
    const n = (v: number | null | undefined) => (typeof v === "number" && Number.isFinite(v) ? v : null);
    const byCycles = editing.mode === "memory_of_chaos" || editing.mode === "anomaly_arbitration";
    const run = {
      ...$state.snapshot(editing),
      stage: n(editing.stage),
      stars: n(editing.stars),
      cycles: byCycles ? n(editing.cycles) : null,
      score: byCycles ? null : n(editing.score),
    };
    if ((await app.run(() => api.endgameSave(acc.id, run), "Résultat enregistré.")) === undefined) return;
    editing = null;
    await load();
  }

  async function remove(r: EndgameRun) {
    const acc = app.account;
    if (!acc || !(await ask(`Supprimer ce résultat du ${dateTime(r.at)} ?`))) return;
    await app.run(() => api.endgameDelete(acc.id, r.id));
    await load();
  }

  async function removeLineup(l: SeenLineup) {
    const acc = app.account;
    if (!acc || !(await ask("Oublier cette équipe ? Elle reviendra si tu la rejoues."))) return;
    await app.run(() => api.lineupDelete(acc.id, l.id));
    await load();
  }

</script>

<PageHeader title={pageTitle("endgame")}>
  Tes résultats, lus sur HoYoLAB ou sur l'écran de fin de défi, ou saisis à la main.
  {#snippet actions()}{#if app.account}<button class="primary" onclick={() => (editing = blank())}><Icon name="plus" />Ajouter un résultat</button>{/if}{/snippet}
</PageHeader>

{#if !app.account}
  <Empty icon="endgame" title="Ajoute d'abord ton compte" text="Tes résultats de fin de jeu lui seront rattachés.">
    <button class="primary" onclick={() => app.go("account")}>Ajouter mon compte</button>
  </Empty>
{:else}
  <div class="modes stagger">
    {#each modes as m (m.mode)}
      <section class="panel mode">
        <div class="row head"><h2 class="grow">{endgameNames[m.mode]}</h2>{#if m.end}<span class="tag" class:ok={m.done} title={m.done ? "Déjà noté pendant cette rotation" : "Aucun résultat noté pendant cette rotation"}>{m.done ? "Fait" : "À faire"}, encore {remaining(m.end)}</span>{/if}</div>
        {#if m.last}
          <div><span class="big-num">{runOutcome(m.last).split(" ")[0]}</span> <span class="dim">{runOutcome(m.last).split(" ").slice(1).join(" ")}</span></div>
          <p class="small dim">{m.last.stage ? `Étage ${m.last.stage}, ` : ""}{ago(m.last.at)}{#if m.trend}<br /><span class={m.trend.better ? "better" : ""}>{m.trend.text}</span>{/if}</p>
          {#if m.best && m.best !== m.last}<p class="small dim">Record : {runOutcome(m.best)}{m.best.stage ? `, étage ${m.best.stage}` : ""}</p>{/if}
        {:else}
          <p class="small dim">Aucun résultat noté pour ce mode.</p>
        {/if}
        <span class="grow"></span>
        <button onclick={() => app.go("simulation", { mode: m.simulated })}><Icon name="simulation" size={16} />Préparer mes équipes</button>
      </section>
    {/each}
  </div>
  <section class="panel stack">
    <div class="row">
      <h2 class="grow">Résultats</h2>
      <Segmented label="Filtrer par mode" bind:value={mode} options={[{ id: "", label: "Tous" }, ...Object.entries(endgameNames).map(([id, label]) => ({ id: id as EndgameMode, label }))]} />
    </div>
    {#if toCheck}<p class="notice small">{toCheck > 1 ? `${toCheck} résultats lus à l'écran sont à vérifier` : "Un résultat lu à l'écran est à vérifier"} : ouvre pour confirmer et noter les étoiles.</p>{/if}
    {#if shown.length === 0}
      <Empty icon="endgame" title="Aucun résultat" text="Connecte HoYoLAB ou active la lecture à l'écran dans « {pageTitle('account')} », ou ajoute un résultat à la main." />
    {:else}
      <div class="scroll"><table>
        <thead><tr><th>Date</th><th>Mode</th><th>Étage</th><th>Résultat</th><th>Par nœud</th><th>Équipes</th><th>Étoiles</th><th></th></tr></thead>
        <tbody>
          {#each shown as r (r.id)}
            <tr>
              <td class="num dim">{dateTime(r.at)}</td>
              <td><strong>{endgameNames[r.mode]}</strong>{#if !r.success} <span class="tag danger">Échec</span>{/if}</td>
              <td class="num">{r.stage ?? "–"}</td>
              <td class="num">{runOutcome(r)}</td>
              <td class="num dim">{r.nodes.length ? r.nodes.map(int).join(" + ") : "–"}</td>
              <td>
                {#if r.teams.length}<div class="stack" style="gap: 4px">{#each r.teams as t}<Team ids={t} size={30} />{/each}</div>{:else}<span class="dim">–</span>{/if}
              </td>
              <td class="num">{r.stars !== null ? `${r.stars} ★` : "–"}</td>
              <td class="actions">
                {#if !r.checked}<button class="check" title={sourceName(r.source).long} onclick={() => (editing = { ...r, teams: [...r.teams] })}>À vérifier</button>
                {:else}<button onclick={() => (editing = { ...r, teams: [...r.teams] })}>Modifier</button>{/if}
                <ShareButton iconOnly ghost label="Partager ce résultat" make={() => fromRun(r)} />
                <button class="ghost icon-only" title="Supprimer" aria-label="Supprimer le résultat du {dateTime(r.at)}" onclick={() => remove(r)}><Icon name="delete" size={16} /></button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table></div>
    {/if}
  </section>
  <section class="panel stack" style="margin-top: var(--s4)">
    <h2>Mes équipes vues en jeu</h2>
    {#if lineups.length === 0}
      <p class="dim">Aucune équipe pour l'instant. Avec la lecture à l'écran, l'app lit les quatre noms affichés à droite pendant que tu explores.</p>
    {:else}
      <ul class="lineups">
        {#each lineups as l (l.id)}
          <li class="row">
            <Team ids={l.characters} size={44} names />
            <span class="grow"></span>
            <span class="small dim">vue {ago(l.last_at)}</span>
            <ShareButton iconOnly ghost label="Partager cette équipe" make={() => fromTeam(l.characters)} />
            <button class="ghost icon-only" title="Oublier" aria-label="Oublier cette équipe" onclick={() => removeLineup(l)}><Icon name="delete" size={16} /></button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

{#if editing}
  <Modal title={editing.id ? "Vérifier le résultat" : "Ajouter un résultat"} onclose={() => (editing = null)}>
    <form class="stack" onsubmit={save}>
      <label class="field"><span>Mode</span>
        <select bind:value={editing.mode}>{#each Object.entries(endgameNames) as [id, name] (id)}<option value={id}>{name}</option>{/each}</select>
      </label>
      <div class="row">
        <label class="field"><span>Étage ou niveau</span><input type="number" min="1" max="99" bind:value={editing.stage} /></label>
        {#if editing.mode === "memory_of_chaos" || editing.mode === "anomaly_arbitration"}
          <label class="field"><span><Term word="Cycles">Cycles</Term></span><input type="number" min="0" max="99" bind:value={editing.cycles} /></label>
        {:else}
          <label class="field"><span>Score total</span><input type="number" min="0" max="999999" bind:value={editing.score} /></label>
        {/if}
        <label class="field"><span>Étoiles</span><input type="number" min="0" max="9" bind:value={editing.stars} /></label>
      </div>
      {#if editing.teams.length}
        <div class="stack" style="gap: var(--s2)">
          {#each editing.teams as t, i}
            <div class="row">
              <span class="dim small">Équipe {i + 1}</span><Team ids={t} size={36} names />
              <button type="button" class="ghost icon-only" aria-label="Retirer l'équipe {i + 1}" onclick={() => editing!.teams.splice(i, 1)}><Icon name="close" size={16} /></button>
            </div>
          {/each}
        </div>
      {/if}
      <label><input type="checkbox" bind:checked={editing.success} /> Défi réussi</label>
      <div class="row"><span class="grow"></span><button type="button" onclick={() => (editing = null)}>Annuler</button><button type="submit" class="primary">Enregistrer</button></div>
    </form>
  </Modal>
{/if}

<style>
  .modes { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: var(--s4); margin-bottom: var(--s4); }
  /* Quatre ou deux de front, jamais trois et une. */
  @media (max-width: 1500px) { .modes { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  @media (max-width: 700px) { .modes { grid-template-columns: 1fr; } }
  .mode { display: flex; flex-direction: column; gap: var(--s2); }
  .mode h2 { font-size: 1.1rem; }
  .mode button { align-self: flex-start; margin-top: var(--s2); }
  .head { flex-wrap: nowrap; align-items: flex-start; }
  .better { color: var(--ok); }
  .scroll { overflow-x: auto; }
  .check { color: var(--accent); }
  .lineups { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s3); }
  .actions { text-align: right; white-space: nowrap; }
  .actions button { vertical-align: middle; }
</style>
