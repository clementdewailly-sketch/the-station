<script lang="ts">
  import { api } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { date, gendered, int, pageTitle } from "../lib/format";
  import { ask } from "../lib/dialogs";
  import Empty from "../components/Empty.svelte";
  import Icon from "../components/Icon.svelte";
  import Meter from "../components/Meter.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import Segmented from "../components/Segmented.svelte";
  import Switch from "../components/Switch.svelte";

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

<PageHeader title={pageTitle("achievements")}>
  <strong class="num">{int(done.size)}</strong> sur {int(all.length)} succès cochés. Coche ceux que tu as obtenus en jeu.
</PageHeader>

{#if !app.account}
  <Empty icon="achievements" title="Ajoute d'abord ton compte" text="Tes succès cochés lui seront rattachés.">
    <button class="primary" onclick={() => app.go("account")}>Ajouter mon compte</button>
  </Empty>
{:else}
  <div class="layout">
    <aside class="panel series" aria-label="Séries de succès">
      <button class="serie" class:active={series === 0} onclick={() => (series = 0)}>
        <span class="grow">Toutes les séries</span><span class="num dim">{done.size}/{all.length}</span>
        <span class="bar-line"><Meter value={all.length ? (done.size / all.length) * 100 : 0} label="Toutes les séries" thin /></span>
      </button>
      {#each seriesList as s (s.id)}
        {@const n = doneBySeries.get(s.id) ?? 0}
        <button class="serie" class:active={series === s.id} onclick={() => (series = s.id)}>
          <span class="grow">{s.name}</span><span class="num dim">{n}/{s.count}</span>
          <span class="bar-line"><Meter value={(n / s.count) * 100} label={s.name} thin /></span>
        </button>
      {/each}
    </aside>

    <section class="stack">
      <div class="row">
        <label class="search"><Icon name="search" /><input type="search" placeholder="Titre ou description" aria-label="Rechercher un succès" bind:value={search} /></label>
        <Segmented label="Afficher" bind:value={show} options={[{ id: "all", label: "Tous" }, { id: "todo", label: "À obtenir" }, { id: "done", label: "Obtenus" }]} />
        <span class="grow"></span>
        <Switch bind:checked={reveal} label="Dévoiler les cachés" />
      </div>
      <div class="row small dim">
        <span class="grow">{int(list.length)} succès affichés</span>
        <button class="ghost" onclick={() => markAllShown(true)}>Tout cocher</button>
        <button class="ghost" onclick={() => markAllShown(false)}>Tout décocher</button>
      </div>

      <ul class="list panel">
        {#each list.slice(0, limit) as a (a.id)}
          {@const d = done.get(a.id)}
          {@const hidden = a.hidden && !d && !reveal}
          <li class="ach" class:done={d}>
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
            {#if d}<span class="tag ok" title="Coché le {date(d)}"><Icon name="check" size={13} />{date(d)}</span>{/if}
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
  .layout { display: grid; grid-template-columns: 270px minmax(0, 1fr); gap: var(--s5); align-items: start; }
  .series { position: sticky; top: 0; display: flex; flex-direction: column; gap: 2px; padding: var(--s2); }
  .serie { display: grid; grid-template-columns: 1fr auto; gap: 5px var(--s2); text-align: left; background: none; border-radius: var(--radius-s); padding: var(--s2) var(--s3); font-weight: 400; }
  .serie:hover:not(:disabled) { background: var(--fill); }
  .serie.active { background: var(--fill-strong); font-weight: 600; }
  .bar-line { grid-column: 1 / -1; }
  .list { list-style: none; margin: 0; padding: var(--s1) var(--s4); }
  .ach { display: flex; gap: var(--s3); align-items: center; padding: var(--s3) 0; border-bottom: 1px solid var(--edge); content-visibility: auto; contain-intrinsic-height: auto 62px; }
  .ach:last-child { border-bottom: none; }
  .ach.done .title { color: var(--text-dim); }
  .title { font-weight: 600; display: flex; gap: var(--s2); align-items: center; flex-wrap: wrap; }
  .check input { width: 1.3rem; height: 1.3rem; }
  /* Téléphone : les séries défilent sur une ligne, au-dessus de la liste. */
  @media (max-width: 700px) {
    .layout { grid-template-columns: minmax(0, 1fr); gap: var(--s4); }
    .series { position: static; flex-direction: row; overflow-x: auto; scrollbar-width: none; }
    .serie { flex: 0 0 11.5rem; align-content: space-between; }
  }
</style>
