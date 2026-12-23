<script lang="ts">
  import { api, type Pool, type PoolStats, type Pull } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { gameDate, gendered, int, pageTitle, poolNames } from "../lib/format";
  import { openFile } from "../lib/dialogs";
  import AnimatedNumber from "../components/AnimatedNumber.svelte";
  import Icon from "../components/Icon.svelte";
  import Meter from "../components/Meter.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import Segmented from "../components/Segmented.svelte";
  import Term from "../components/Term.svelte";
  import Stars from "../components/Stars.svelte";
  import GameImage from "../components/GameImage.svelte";

  let stats = $state<PoolStats[]>([]);
  let pulls = $state<Pull[]>([]);
  let busy = $state(false);
  let poolFilter = $state<Pool | "">("");
  let rankFilter = $state(0);
  let page = $state(0);
  const PAGE = 50;

  async function load() {
    const acc = app.account;
    if (!acc) {
      stats = [];
      pulls = [];
      return;
    }
    const w = await api.warps(acc.id);
    stats = w.stats;
    pulls = w.pulls;
  }
  $effect(() => {
    void app.revision;
    void app.account?.id;
    void load();
  });

  async function importFile() {
    const path = await openFile("Choisir un fichier d'historique de vœux", ["json"], "Historique SRGF / UIGF");
    if (!path) return;
    busy = true;
    const r = await app.run(() => api.warpsImport(path));
    busy = false;
    if (!r) return;
    for (const f of r) {
      app.toast("ok", `${f.format}, UID ${f.uid} : ${f.report.added} saut(s) ajouté(s), ${f.report.already_known} déjà connu(s).`);
    }
    if (r[0]) await app.savePrefs({ activeAccount: r[0].account.id });
    await app.refreshAccounts();
  }

  const order: Pool[] = ["character", "light_cone", "standard", "departure", "other"];
  const sortedStats = $derived([...stats].sort((a, b) => order.indexOf(a.pool) - order.indexOf(b.pool)));

  const poolOf = (t: number): Pool => (t === 11 || t === 21 ? "character" : t === 12 || t === 22 ? "light_cone" : t === 1 ? "standard" : t === 2 ? "departure" : "other");

  const filtered = $derived(
    pulls
      .filter((p) => (!poolFilter || poolOf(p.gacha_type) === poolFilter) && (!rankFilter || p.rank === rankFilter))
      .reverse(),
  );
  const pages = $derived(Math.max(1, Math.ceil(filtered.length / PAGE)));
  const visible = $derived(filtered.slice(page * PAGE, page * PAGE + PAGE));
  $effect(() => {
    void poolFilter;
    void rankFilter;
    page = 0;
  });

  function icon(itemId: number): { path: string; name: string } | null {
    const c = catalogue.characters.get(itemId);
    if (c) return { path: c.icon, name: c.name };
    const l = catalogue.lightCones.get(itemId);
    if (l) return { path: l.icon, name: l.name };
    return null;
  }
</script>

<PageHeader title={pageTitle("warps")}>
  Ta <Term word="Pitié" />, ta <Term word="Garantie" /> et l'historique de chaque bannière.
  {#snippet actions()}<button class="primary" disabled={busy} onclick={importFile}><Icon name="upload" />Importer un fichier</button>{/snippet}
</PageHeader>

{#if pulls.length === 0}
  <section class="panel stack how">
    <h2>Comment importer ton historique</h2>
    <ol>
      <li>Exporte ton historique de vœux depuis un outil d'export communautaire, au format <Term word="SRGF" /> ou UIGF v4 (un fichier <code>.json</code>).</li>
      <li>Clique sur « Importer un fichier » et choisis ce fichier. Le compte correspondant est créé s'il n'existe pas.</li>
      <li>Tu peux réimporter un fichier plus récent à tout moment : les sauts déjà connus ne sont jamais comptés deux fois.</li>
    </ol>
    <p class="small dim">The Station lit uniquement le fichier que tu lui donnes ; elle ne touche jamais au jeu.</p>
  </section>
{:else}
  <section class="grid stagger pools" style="--min: 300px">
    {#each sortedStats as s (s.pool)}
      <article class="panel stack">
        <div class="row"><h2 class="grow">{poolNames[s.pool]}</h2><span class="dim small num">{int(s.total)} sauts</span></div>
        <div>
          <div class="row" style="align-items: baseline">
            <span class="big-num"><AnimatedNumber value={s.pity5} /></span><span class="dim">/ {s.hard_pity}</span>
            <span class="grow"></span>
            {#if s.pool === "character" || s.pool === "light_cone"}
              {#if s.guaranteed}<span class="tag accent">Garanti</span>{:else}<span class="tag"><Term word="50/50" /></span>{/if}
            {/if}
          </div>
          <div class="caps"><Term word="Pitié" /> 5★</div>
          <div style="margin-top: var(--s2)"><Meter value={(s.pity5 / s.hard_pity) * 100} label="Pitié 5★" /></div>
        </div>
        <dl class="facts">
          <div><dt>Pitié 4★</dt><dd class="num">{s.pity4} / 10</dd></div>
          <div><dt>5★ obtenus</dt><dd class="num">{s.five_stars.length}</dd></div>
          <div><dt>Moyenne par 5★</dt><dd class="num">{s.average_pity ? s.average_pity.toFixed(1).replace(".", ",") : "–"}</dd></div>
          <div><dt>4★ obtenus</dt><dd class="num">{s.four_star_count}</dd></div>
        </dl>
        {#if s.five_stars.length}
          <ul class="fives">
            {#each [...s.five_stars].reverse() as f}
              {@const ic = icon(f.item_id)}
              <li class="row">
                {#if ic}<GameImage path={ic.path} alt={f.name} size={28} />{/if}
                <span class="grow r5">{gendered(f.name)}</span>
                {#if f.lost_fifty_fifty}<span class="tag danger" title="Objet de la bannière permanente : 50/50 perdu">50/50 perdu</span>{/if}
                <span class="num pity">{f.pity}</span>
              </li>
            {/each}
          </ul>
        {/if}
      </article>
    {/each}
  </section>
  <p class="small dim note">
    La garantie est déduite de l'historique : si ton dernier 5★ d'événement était un personnage ou un cône de la bannière permanente, le suivant est garanti.
  </p>

  <section class="panel stack history">
    <div class="row">
      <h2 class="grow">Historique</h2>
      <select bind:value={poolFilter} aria-label="Filtrer par bannière">
        <option value="">Toutes les bannières</option>
        {#each order as p}<option value={p}>{poolNames[p]}</option>{/each}
      </select>
      <Segmented label="Filtrer par rareté" bind:value={rankFilter} options={[{ id: 0, label: "Toutes" }, { id: 5, label: "5★" }, { id: 4, label: "4★" }, { id: 3, label: "3★" }]} />
    </div>
    <table>
      <thead><tr><th>Date</th><th>Objet</th><th>Rareté</th><th>Bannière</th></tr></thead>
      <tbody>
        {#each visible as p (p.id)}
          <tr class:hl={p.rank >= 4}>
            <td class="num dim">{gameDate(p.time)}</td>
            <td class="r{p.rank}">{gendered(p.name)}</td>
            <td><Stars n={p.rank} /></td>
            <td class="dim">{poolNames[poolOf(p.gacha_type)]}</td>
          </tr>
        {/each}
      </tbody>
    </table>
    <div class="row pager">
      <button disabled={page === 0} onclick={() => page--}><Icon name="left" size={16} />Plus récents</button>
      <span class="dim num">Page {page + 1} / {pages} · {int(filtered.length)} sauts</span>
      <button disabled={page >= pages - 1} onclick={() => page++}>Plus anciens<Icon name="right" size={16} /></button>
    </div>
  </section>
{/if}

<style>
  .how { max-width: 760px; }
  .how ol { margin: 0; padding-left: 1.2rem; display: flex; flex-direction: column; gap: var(--s2); }
  .facts { display: grid; grid-template-columns: 1fr 1fr; gap: var(--s2) var(--s4); margin: 0; }
  .facts dt { font-size: 0.8rem; color: var(--text-dim); }
  .facts dd { margin: 0; font-weight: 600; font-size: 1.05rem; }
  .fives { list-style: none; margin: 0; padding: var(--s2) 0 0; border-top: 1px solid var(--edge); display: flex; flex-direction: column; gap: var(--s2); max-height: 230px; overflow-y: auto; }
  .fives li { flex-wrap: nowrap; gap: var(--s2); }
  .pity { min-width: 2.2em; text-align: right; font-weight: 600; }
  .note { margin: var(--s2) 0 var(--s5); }
  tr.hl td:nth-child(2) { font-weight: 600; }
  .pager { justify-content: space-between; }
</style>
