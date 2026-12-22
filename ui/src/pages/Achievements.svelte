<script lang="ts">
  import { api } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { date, gendered, int, pageTitle } from "../lib/format";
  import { ask } from "../lib/dialogs";

  let done = $state(new Map<number, number>());
  let series = $state(0);
  let search = $state("");
  let show = $state<"all" | "todo" | "done">("all");
  let reveal = $state(false);
  let limit = $state(100);

  async function load() {
    const acc = app.account;
    done = acc ? new Map(await api.achievements(acc.id)) : new Map();
  }
  $effect(() => {
    void app.revision;
    void app.account?.id;
    void load();
  });
  $effect(() => {
    void series;
    void search;
    void show;
    limit = 100;
  });

  const all = $derived(catalogue.pack?.achievements ?? []);
  const seriesList = $derived(catalogue.pack?.achievement_series ?? []);
  const doneBySeries = $derived.by(() => {
    const m = new Map<number, number>();
    for (const id of done.keys()) {
      const a = catalogue.achievements.get(id);
      if (a) m.set(a.series, (m.get(a.series) ?? 0) + 1);
    }
    return m;
  });

  const list = $derived.by(() => {
    const q = search.trim().toLowerCase();
    return all.filter((a) => {
      if (series && a.series !== series) return false;
      const d = done.has(a.id);
      if (show === "todo" && d) return false;
      if (show === "done" && !d) return false;
      if (q && !gendered(a.title).toLowerCase().includes(q) && !gendered(a.desc).toLowerCase().includes(q)) return false;
      return true;
    });
  });

  async function toggle(id: number, value: boolean) {
    const acc = app.account;
    if (!acc) return;
    const next = new Map(done);
    if (value) next.set(id, Math.floor(Date.now() / 1000));
    else next.delete(id);
    done = next;
    const ok = await app.run(() => api.achievementsSet(acc.id, [id], value));
    if (ok === undefined) await load();
  }

  async function markAllShown(value: boolean) {
    const acc = app.account;
    if (!acc) return;
    const ids = list.map((a) => a.id).filter((id) => done.has(id) !== value);
    if (!ids.length) return;
    const verb = value ? "Cocher" : "Décocher";
    if (!(await ask(`${verb} les ${ids.length} succès affichés ?`))) return;
    await app.run(() => api.achievementsSet(acc.id, ids, value), `${ids.length} succès mis à jour.`);
    await load();
  }
</script>

<header class="head">
  <h1>{pageTitle("achievements")}</h1>
  <p class="dim">
    <strong class="num">{int(done.size)}</strong> / {int(all.length)} succès cochés.
    Coche ceux que tu as obtenus en jeu : la liste se met à jour à chaque nouvelle version du jeu.
  </p>
</header>

{#if !app.account}
  <p class="panel">Ajoute d'abord un compte dans « {pageTitle("roster")} » pour suivre tes succès.</p>
{:else}
  <div class="layout">
    <aside class="panel series" aria-label="Séries de succès">
      <button class="serie" class:active={series === 0} onclick={() => (series = 0)}>
        <span class="grow">Toutes les séries</span><span class="num dim">{done.size}/{all.length}</span>
        <span class="bar" aria-hidden="true"><i style:width="{all.length ? (done.size / all.length) * 100 : 0}%"></i></span>
      </button>
      {#each seriesList as s (s.id)}
        {@const n = doneBySeries.get(s.id) ?? 0}
        <button class="serie" class:active={series === s.id} onclick={() => (series = s.id)}>
          <span class="grow">{s.name}</span><span class="num dim">{n}/{s.count}</span>
          <span class="bar" aria-hidden="true"><i style:width="{(n / s.count) * 100}%"></i></span>
        </button>
      {/each}
    </aside>

    <section class="stack">
      <div class="row">
        <input type="search" class="grow" placeholder="Rechercher un succès (titre ou description)" aria-label="Rechercher un succès" bind:value={search} />
        <select bind:value={show} aria-label="Afficher">
          <option value="all">Tous</option>
          <option value="todo">À obtenir</option>
          <option value="done">Obtenus</option>
        </select>
        <label class="small"><input type="checkbox" bind:checked={reveal} /> Dévoiler les succès cachés</label>
      </div>
      <div class="row small dim">
        <span class="grow">{int(list.length)} succès affichés</span>
        <button class="ghost" onclick={() => markAllShown(true)}>Tout cocher</button>
        <button class="ghost" onclick={() => markAllShown(false)}>Tout décocher</button>
      </div>

      <ul class="list">
        {#each list.slice(0, limit) as a (a.id)}
          {@const d = done.get(a.id)}
          {@const hidden = a.hidden && !d && !reveal}
          <li class="ach panel" class:done={d}>
            <label class="check">
              <input type="checkbox" checked={!!d} onchange={(e) => toggle(a.id, e.currentTarget.checked)} />
              <span class="sr-only">Obtenu</span>
            </label>
            <div class="grow">
              <div class="title">{gendered(a.title)} {#if a.hidden}<span class="tag" title="Succès caché en jeu">Caché</span>{/if}</div>
              <div class="small dim">
                {#if hidden}{a.hide_desc ? gendered(a.hide_desc) : "Description cachée : coche « Dévoiler » pour la lire."}{:else}{gendered(a.desc)}{/if}
              </div>
            </div>
            {#if d}<span class="tag ok" title="Coché le {date(d)}">✓ {date(d)}</span>{/if}
          </li>
        {/each}
      </ul>
      {#if list.length > limit}
        <button onclick={() => (limit += 200)}>Afficher plus ({int(list.length - limit)} restants)</button>
      {/if}
    </section>
  </div>
{/if}

<style>
  .head { margin-bottom: var(--s5); display: flex; flex-direction: column; gap: var(--s1); }
  .layout { display: grid; grid-template-columns: 280px 1fr; gap: var(--s4); align-items: start; }
  .series { position: sticky; top: 0; display: flex; flex-direction: column; gap: 2px; padding: var(--s2); }
  .serie {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 4px var(--s2);
    text-align: left;
    font-family: var(--font-body);
    letter-spacing: 0;
    border-color: transparent;
    clip-path: none;
    padding: var(--s2);
  }
  .serie .bar { grid-column: 1 / -1; height: 4px; }
  .serie.active { background: var(--accent-soft); border-left: 3px solid var(--accent); }
  .list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s2); }
  .ach { display: flex; gap: var(--s3); align-items: center; padding: var(--s3) var(--s4); }
  .ach.done { border-color: color-mix(in srgb, var(--ok) 40%, transparent); }
  .title { font-weight: 600; display: flex; gap: var(--s2); align-items: center; flex-wrap: wrap; }
  .check input { width: 1.3rem; height: 1.3rem; }
</style>
