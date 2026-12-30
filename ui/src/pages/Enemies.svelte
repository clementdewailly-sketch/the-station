<script module lang="ts">
  // Gardés d'une visite à l'autre, comme pour les personnages.
  const view = $state({ search: "", rank: "" as "" | "now" | "boss" | "elite" | "normal", weak: -1, camp: 0 });
</script>

<script lang="ts">
  // Tous les ennemis du jeu : app.go("enemies"), ou une fiche avec { foe } ou { icon }.
  import { app, catalogue } from "../lib/store.svelte";
  import { date, pageTitle } from "../lib/format";
  import { enemyName, rankNames } from "../lib/effects";
  import { flat } from "../lib/names";
  import { reference } from "../lib/reference.svelte";
  import { elementIds, simulation } from "../lib/simulation.svelte";
  import Empty from "../components/Empty.svelte";
  import EnemySheet from "../components/enemies/EnemySheet.svelte";
  import FoeArt from "../components/simulation/FoeArt.svelte";
  import GameImage from "../components/GameImage.svelte";
  import Icon from "../components/Icon.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import Segmented from "../components/Segmented.svelte";

  $effect(() => {
    void reference.loadEnemies();
    if (!simulation.now) void simulation.load();
  });

  const pack = $derived(reference.enemies);
  const open = $derived(app.params.foe || app.params.icon ? pack && reference.enemy(app.params.icon ?? "", Number(app.params.foe ?? 0)) : undefined);
  const element = (i: number) => catalogue.elements.get(elementIds[i]);

  /** Où chaque ennemi se trouve en ce moment, dans les modes de fin de jeu. */
  const places = $derived.by(() => {
    const out = new Map<number, Set<string>>();
    if (!pack) return out;
    for (const m of simulation.now?.modes ?? []) {
      if (m.begin && m.begin > Date.now() / 1000) continue;
      for (const f of m.nodes.flatMap((n) => n.waves.flat())) {
        const e = reference.enemy(f.icon, f.id);
        if (e) out.set(e.id, (out.get(e.id) ?? new Set()).add(m.mode));
      }
    }
    return out;
  });

  const shown = $derived.by(() => {
    const q = flat(view.search);
    return (pack?.ennemis ?? [])
      .filter((e) => !q || flat(`${enemyName(e)} ${e.en}`).includes(q))
      .filter((e) => (view.rank === "now" ? places.has(e.id) : view.rank === "boss" ? e.rang >= 2 : view.rank === "elite" ? e.rang === 1 : view.rank === "normal" ? e.rang === 0 : true))
      .filter((e) => (view.weak < 0 || e.faible.includes(view.weak)) && (!view.camp || e.camp === view.camp))
      .sort((a, b) => b.rang - a.rang || enemyName(a).localeCompare(enemyName(b), "fr"));
  });
  const camps = $derived(Object.entries(pack?.camps ?? {}).sort((a, b) => a[1].fr.localeCompare(b[1].fr, "fr")));
  const filtered = $derived(!!view.search || !!view.rank || view.weak >= 0 || !!view.camp);
</script>

{#if open && pack}
  {#key open.id}<EnemySheet enemy={open} {pack} version={app.params.foe} places={[...(places.get(open.id) ?? [])]} />{/key}
{:else}
  <PageHeader title={pageTitle("enemies")}>Faiblesses, statistiques et attaques de tous les ennemis du jeu.</PageHeader>

  {#if pack}
    {#if app.params.foe || app.params.icon}<p class="notice">Cet ennemi n'a pas encore de fiche. Voici toutes les autres.</p>{/if}
    <div class="tools">
      <div class="row">
        <Segmented label="Rang des ennemis" bind:value={view.rank} options={[{ id: "", label: "Tous" }, { id: "now", label: "En ce moment" }, { id: "boss", label: "Boss" }, { id: "elite", label: "Élites" }, { id: "normal", label: "Ordinaires" }]} />
        <label class="search"><Icon name="search" /><input type="search" placeholder="Rechercher" aria-label="Rechercher un ennemi, en français ou en anglais" bind:value={view.search} /></label>
        <span class="grow"></span>
        <select bind:value={view.camp} aria-label="Camp">
          <option value={0}>Tous les camps</option>
          {#each camps as [id, c] (id)}<option value={Number(id)}>{c.fr}</option>{/each}
        </select>
      </div>
      <div class="row">
        <div class="icons" role="group" aria-label="Filtrer par faiblesse">
          <span class="small dim">Faible à</span>
          {#each elementIds as id, i (id)}
            <button class="ghost icon-only" aria-pressed={view.weak === i} aria-label={element(i)?.name} title={element(i)?.name} onclick={() => (view.weak = view.weak === i ? -1 : i)}><GameImage path={element(i)?.icon ?? ""} alt="" size={24} bare /></button>
          {/each}
        </div>
        <span class="small dim">{shown.length} ennemi{shown.length > 1 ? "s" : ""}</span>
        {#if filtered}<button class="ghost small" onclick={() => Object.assign(view, { search: "", rank: "", weak: -1, camp: 0 })}><Icon name="close" size={15} />Effacer les filtres</button>{/if}
      </div>
    </div>

    {#if shown.length}
      <ul class="grid" style:--min="270px">
        {#each shown as e (e.id)}
          <li>
            <button class="panel foe" onclick={() => app.go("enemies", { foe: String(e.id) })}>
              <FoeArt icon={e.sans_image ? "" : e.icone} size={58} />
              <span class="text">
                <strong>{enemyName(e)}</strong>
                <span class="small dim">{rankNames[e.rang]}{places.has(e.id) ? " · en ce moment" : ""}</span>
                <span class="weak">{#each e.faible as w (w)}<GameImage path={element(w)?.icon ?? ""} alt={element(w)?.name ?? ""} size={20} bare />{:else}<span class="small dim">Aucune faiblesse</span>{/each}</span>
              </span>
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <Empty icon="search" title="Aucun ennemi ne correspond à ces filtres" />
    {/if}
    <p class="small dim foot">Lu le {date(pack.info.built_at)} dans les données publiques du jeu (DimbreathBot). © HoYoverse.</p>
  {:else if reference.error}
    <Empty icon="boss" title="Fiches illisibles" text={reference.error}><button onclick={() => reference.loadEnemies()}>Réessayer</button></Empty>
  {/if}
{/if}

<style>
  .tools { display: flex; flex-direction: column; gap: var(--s3); margin-bottom: var(--s4); }
  .notice { margin-bottom: var(--s4); }
  .icons { display: flex; align-items: center; flex-wrap: wrap; gap: 2px; }
  .icons .small { margin-right: var(--s2); }
  .icons button { opacity: 0.6; }
  .icons button:hover, .icons button[aria-pressed="true"] { opacity: 1; }
  .icons button[aria-pressed="true"] { background: var(--fill-strong); box-shadow: inset 0 0 0 1.5px var(--accent); }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; }
  .foe { flex: 1; display: flex; justify-content: flex-start; align-items: center; gap: var(--s3); padding: var(--s3); text-align: left; border-radius: var(--radius); content-visibility: auto; contain-intrinsic-size: auto 92px; }
  .text { display: flex; flex-direction: column; gap: 3px; min-width: 0; }
  strong { font-weight: 600; }
  .weak { display: flex; gap: 3px; min-height: 20px; }
  .foot { margin-top: var(--s5); }
</style>
