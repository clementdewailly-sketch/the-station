<script lang="ts">
  import { api, type EndgameMode, type EndgameRun, type SeenLineup } from "../lib/api";
  import { app } from "../lib/store.svelte";
  import { ago, dateTime, endgameNames, int, pageTitle, sourceName } from "../lib/format";
  import { ask } from "../lib/dialogs";
  import Modal from "../components/Modal.svelte";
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
  });

  const shown = $derived(runs.filter((r) => !mode || r.mode === mode));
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

  const outcome = (r: EndgameRun) => (r.score !== null ? `${int(r.score)} points` : r.cycles !== null ? `${r.cycles} cycle(s)` : "–");
</script>

<header class="head">
  <div class="grow">
    <h1>{pageTitle("endgame")}</h1>
    <p class="dim">Tes résultats, lus sur l'écran de fin de défi ou saisis à la main.</p>
  </div>
  {#if app.account}<button class="primary" onclick={() => (editing = blank())}>+ Ajouter un résultat</button>{/if}
</header>

{#if !app.account}
  <section class="panel stack">
    <p>Ajoute d'abord ton compte pour suivre tes résultats.</p>
    <div class="row"><button class="primary" onclick={() => (app.page = "roster")}>Ajouter mon compte</button></div>
  </section>
{:else}
  <section class="panel stack">
    <div class="row">
      <h2 class="grow">Résultats</h2>
      <select bind:value={mode} aria-label="Filtrer par mode">
        <option value="">Tous les modes</option>
        {#each Object.entries(endgameNames) as [id, name] (id)}<option value={id}>{name}</option>{/each}
      </select>
    </div>
    {#if toCheck}<p class="small dim">{toCheck} résultat(s) lu(s) à l'écran à vérifier : ouvre-les pour confirmer et noter les étoiles.</p>{/if}
    {#if shown.length === 0}
      <p class="dim">Aucun résultat pour l'instant. Active la lecture à l'écran dans « Compte et personnages », ou ajoute un résultat.</p>
    {:else}
      <table>
        <thead><tr><th>Date</th><th>Mode</th><th>Étage</th><th>Résultat</th><th>Par nœud</th><th>Équipes</th><th>Étoiles</th><th></th></tr></thead>
        <tbody>
          {#each shown as r (r.id)}
            <tr>
              <td class="num dim">{dateTime(r.at)}</td>
              <td><strong>{endgameNames[r.mode]}</strong>{#if !r.success} <span class="tag danger">Échec</span>{/if}</td>
              <td class="num">{r.stage ?? "–"}</td>
              <td class="num">{outcome(r)}</td>
              <td class="num dim">{r.nodes.length ? r.nodes.map(int).join(" + ") : "–"}</td>
              <td>
                {#if r.teams.length}<div class="stack" style="gap: 4px">{#each r.teams as t}<Team ids={t} size={30} />{/each}</div>{:else}<span class="dim">–</span>{/if}
              </td>
              <td class="num">{r.stars !== null ? `${r.stars} ★` : "–"}</td>
              <td class="actions">
                {#if !r.checked}<button class="primary" title={sourceName(r.source).long} onclick={() => (editing = { ...r, teams: [...r.teams] })}>À vérifier</button>
                {:else}<button onclick={() => (editing = { ...r, teams: [...r.teams] })}>Modifier</button>{/if}
                <button class="ghost" aria-label="Supprimer le résultat du {dateTime(r.at)}" onclick={() => remove(r)}>✕</button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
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
            <button class="ghost" aria-label="Oublier cette équipe" onclick={() => removeLineup(l)}>✕</button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
  <p class="small dim" style="margin-top: var(--s4)">Les rotations, les ennemis et les comptes à rebours arriveront ici à l'étape 2.</p>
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
              <button type="button" class="ghost" aria-label="Retirer l'équipe {i + 1}" onclick={() => editing!.teams.splice(i, 1)}>✕</button>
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
  .head { display: flex; gap: var(--s4); align-items: end; margin-bottom: var(--s5); }
  .lineups { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s3); }
  .actions { text-align: right; white-space: nowrap; }
</style>
