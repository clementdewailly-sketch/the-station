<script lang="ts">
  import { api } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { date, gendered, int, pageTitle } from "../lib/format";
  import { ask } from "../lib/dialogs";
  import { allAchievements, allSeries, loadDone, loadMarks, saveMarks, type Ach, type Marks } from "../lib/achievements.svelte";
  import { difficulty, loadGuides, type Guides } from "../lib/achievement-guides";
  import { fold } from "../lib/search";
  import { JADES_PER_WARP } from "../lib/warps.svelte";
  import AnimatedNumber from "../components/AnimatedNumber.svelte";
  import Empty from "../components/Empty.svelte";
  import Icon from "../components/Icon.svelte";
  import Guide from "../components/achievements/Guide.svelte";
  import ImportList from "../components/achievements/ImportList.svelte";
  import Meter from "../components/Meter.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import Segmented from "../components/Segmented.svelte";
  import Switch from "../components/Switch.svelte";

  type Show = "todo" | "done" | "all" | "pinned" | "aside";
  const NEW = -1;

  let done = $state.raw(new Map<number, number>());
  let marks = $state.raw<Marks>({ pinned: [], aside: [] });
  let all = $state.raw<Ach[]>([]);
  let series = $state(0);
  let search = $state("");
  let show = $state<Show>("todo");
  let sort = $state<"game" | "jades" | "recent">("game");
  let reveal = $state(false);
  let limit = $state(100);
  let importing = $state(false);
  let guides = $state.raw<Guides>({});
  /** Difficulté choisie, 0 pour toutes. */
  let level = $state(0);
  let opened = $state.raw(new Set<number>());

  void app.run(async () => { guides = await loadGuides(); });

  function toggle(id: number) {
    const next = new Set(opened);
    if (!next.delete(id)) next.add(id);
    opened = next;
  }

  async function load() {
    const acc = app.account;
    const [d, m] = await Promise.all([loadDone(acc?.id), acc ? loadMarks(acc.id) : { pinned: [], aside: [] }]);
    if (acc?.id !== app.account?.id) return;
    done = d;
    marks = m;
    all = allAchievements();
  }
  $effect(() => {
    void app.revision;
    void app.account?.id;
    void app.run(load);
  });
  $effect(() => {
    void series; void search; void show; void sort; void level;
    limit = 100;
  });

  const groups = $derived(allSeries(all));
  const version = $derived(catalogue.suivi?.version ?? "");
  const fresh = $derived(all.filter((a) => a.since && a.since === version));
  const pinned = $derived(new Set(marks.pinned));
  const aside = $derived(new Set(marks.aside));
  const left = $derived(all.filter((a) => !done.has(a.id) && !aside.has(a.id)));
  const jades = $derived(left.reduce((n, a) => n + a.jades, 0));
  const obtained = $derived(all.filter((a) => done.has(a.id)).length);
  /** Le profil du jeu donne le vrai total : l'écart dit ce qu'il reste à cocher ici. */
  const behind = $derived((app.account?.achievement_count ?? 0) - obtained);
  const count = (list: Ach[]) => list.reduce((n, a) => n + (done.has(a.id) ? 1 : 0), 0);

  // Compteurs calculés une fois par série, pas à chaque frappe dans la recherche.
  const shelves = $derived([
    { id: 0, name: "Toutes les séries", n: obtained, total: all.length },
    ...(fresh.length ? [{ id: NEW, name: `Nouveautés de la ${version}`, n: count(fresh), total: fresh.length }] : []),
    ...groups.map((g) => ({ id: g.id, name: gendered(g.name), n: count(g.list), total: g.list.length })),
  ]);

  const inShelf = $derived(series === 0 ? all : series === NEW ? fresh : (groups.find((g) => g.id === series)?.list ?? []));
  const list = $derived.by(() => {
    const words = fold(search).split(" ").filter(Boolean);
    const out = inShelf.filter((a) => {
      const d = done.has(a.id);
      if (show === "todo" ? d || aside.has(a.id) : show === "done" ? !d : show === "pinned" ? !pinned.has(a.id) : show === "aside" ? !aside.has(a.id) : false) return false;
      if (level && guides[a.id]?.d !== level) return false;
      return words.every((w) => a.text.includes(w));
    });
    if (sort === "jades") out.sort((a, b) => b.jades - a.jades);
    else if (sort === "recent") out.sort((a, b) => (done.get(b.id) ?? 0) - (done.get(a.id) ?? 0) || b.id - a.id);
    // Les épingles restent en tête de ce qu'il reste à faire.
    if (show === "todo" && pinned.size) out.sort((a, b) => Number(pinned.has(b.id)) - Number(pinned.has(a.id)));
    return out;
  });
  const elsewhere = $derived.by(() => {
    if (list.length || !search.trim()) return 0;
    const words = fold(search).split(" ").filter(Boolean);
    return all.filter((a) => words.every((w) => a.text.includes(w))).length;
  });

  async function set(ids: number[], value: boolean) {
    const acc = app.account;
    if (!acc || !ids.length) return false;
    const next = new Map(done);
    for (const id of ids) value ? next.set(id, Math.floor(Date.now() / 1000)) : next.delete(id);
    done = next;
    const ok = await app.run(async () => { await api.achievementsSet(acc.id, ids, value); return true; });
    if (!ok) await load();
    return !!ok;
  }

  async function many(ids: number[], value: boolean) {
    // Décocher efface la date d'obtention : seule la coche s'annule d'un clic.
    if (await set(ids, value)) app.toast("ok", `${int(ids.length)} succès ${value ? "cochés" : "décochés"}.`, value ? { label: "Annuler", run: () => void set(ids, false) } : undefined);
  }

  async function markShown(value: boolean) {
    const ids = list.filter((a) => done.has(a.id) !== value).map((a) => a.id);
    if (ids.length && (await ask(`${value ? "Cocher" : "Décocher"} les ${int(ids.length)} succès de cette liste ?`))) await many(ids, value);
  }

  function mark(kind: keyof Marks, id: number) {
    const acc = app.account;
    if (!acc) return;
    const on = marks[kind].includes(id);
    const other = kind === "pinned" ? "aside" : "pinned";
    marks = { ...marks, [kind]: on ? marks[kind].filter((x) => x !== id) : [...marks[kind], id], [other]: marks[other].filter((x) => x !== id) };
    void saveMarks(acc.id, marks);
  }
</script>

<PageHeader title={pageTitle("achievements")}>
  Ce que tu as obtenu, ce qu'il te reste, et les jades qui t'attendent.
  {#snippet actions()}{#if app.account}<button onclick={() => (importing = true)}><Icon name="upload" />Importer</button>{/if}{/snippet}
</PageHeader>

{#if !app.account}
  <Empty icon="achievements" title="Ajoute d'abord ton compte" text="Tes succès cochés lui seront rattachés.">
    <button class="primary" onclick={() => app.go("account")}>Ajouter mon compte</button>
  </Empty>
{:else if all.length}
  <section class="sums">
    <div class="panel"><p><span class="big-num"><AnimatedNumber value={obtained} /></span> <span class="dim num">/ {int(all.length)}</span></p><p class="caps">succès cochés</p>{#if app.account.achievement_count}<p class="small dim">{int(app.account.achievement_count)} obtenus en jeu</p>{/if}</div>
    <div class="panel"><p><span class="big-num"><AnimatedNumber value={jades} /></span></p><p class="caps">jades à gagner, soit {int(Math.floor(jades / JADES_PER_WARP))} sauts</p></div>
    <div class="panel"><p><span class="big-num"><AnimatedNumber value={marks.pinned.filter((id) => !done.has(id)).length} /></span></p><p class="caps">épinglés à faire</p></div>
  </section>
  {#if behind > 0}
    <p class="notice behind">Ton profil en jeu en compte {int(app.account.achievement_count)} : il t'en reste {int(behind)} à cocher ici pour être à jour.{#if app.hoyolab?.supported && !app.hoyolab.tools} <button class="ghost" onclick={() => app.go("account")}>Les cocher avec HoYoLAB</button>{/if}</p>
  {/if}

  <div class="layout">
    <aside class="panel series" aria-label="Séries de succès">
      {#each shelves as s (s.id)}
        <button class="serie" class:active={series === s.id} aria-pressed={series === s.id} onclick={() => (series = s.id)}>
          <span class="grow">{s.name}</span><span class="num dim">{s.n}/{s.total}</span>
          <span class="bar-line"><Meter value={s.total ? (s.n / s.total) * 100 : 0} label={s.name} thin /></span>
        </button>
      {/each}
    </aside>

    <section class="stack">
      <div class="row">
        <label class="search"><Icon name="search" /><input type="search" placeholder="Mot, en français ou en anglais" aria-label="Rechercher un succès" bind:value={search} /></label>
        <Segmented label="Afficher" bind:value={show} options={[{ id: "todo", label: "À obtenir" }, { id: "done", label: "Obtenus" }, { id: "pinned", label: "Épinglés" }, { id: "aside", label: "De côté" }, { id: "all", label: "Tous" }]} />
      </div>
      <div class="row small">
        <select bind:value={sort} aria-label="Trier">
          <option value="game">Ordre du jeu</option>
          <option value="jades">Le plus de jades</option>
          <option value="recent">Les plus récents</option>
        </select>
        <select bind:value={level} aria-label="Difficulté">
          <option value={0}>Toutes difficultés</option>
          {#each Object.entries(difficulty) as [n, name] (n)}<option value={Number(n)}>{name}</option>{/each}
        </select>
        <Switch bind:checked={reveal} label="Dévoiler les cachés" />
      </div>
      <div class="row small">
        <span class="count dim">{int(list.length)} succès, {int(list.reduce((n, a) => n + a.jades, 0))} jades</span>
        <button class="ghost" disabled={!list.length} onclick={() => markShown(true)}>Tout cocher</button>
        <button class="ghost" disabled={!list.length} onclick={() => markShown(false)}>Tout décocher</button>
      </div>

      {#if list.length}
        <ul class="list panel">
          {#each list.slice(0, limit) as a (a.id)}
            {@const d = done.get(a.id)}
            {@const open = opened.has(a.id)}
            {@const guide = guides[a.id]}
            {@const secret = a.hidden && !d && !reveal && !open}
            <li class="ach" class:done={d}>
              <label class="check">
                <input type="checkbox" checked={!!d} onchange={(e) => set([a.id], e.currentTarget.checked)} />
                <span class="sr-only">Obtenu : {gendered(a.title)}</span>
              </label>
              <div class="grow">
                <div class="title">{gendered(a.title)} {#if a.en && a.en !== a.title}<span class="en small">{gendered(a.en)}</span>{/if}{#if a.hidden}<span class="tag" title="Succès caché en jeu">Caché</span>{/if}{#if !d && guide?.d && guide.d > 1}<span class="tag">{difficulty[guide.d]}</span>{/if}{#if !d && guide?.t}<span class="tag" title="Impossible à finir en un seul jour">Plusieurs jours</span>{/if}</div>
                <div class="small dim desc">
                  {#if secret}{a.hideDesc ? gendered(a.hideDesc) : "Description cachée. Active « Dévoiler les cachés » pour la lire."}{:else}{gendered(a.desc)}{/if}
                </div>
              </div>
              <button class="ghost how" aria-expanded={open} aria-label="Guide : {gendered(a.title)}" onclick={() => toggle(a.id)}><Icon name="guide" size={16} />Guide<Icon name={open ? "up" : "down"} size={14} /></button>
              {#if d}<span class="tag ok" title="Coché le {date(d)}"><Icon name="check" size={13} />{date(d)}</span>
              {:else}
                <button class="ghost icon-only mark" aria-pressed={pinned.has(a.id)} aria-label={pinned.has(a.id) ? "Retirer l'épingle" : "Épingler"} title={pinned.has(a.id) ? "Retirer l'épingle" : "Épingler"} onclick={() => mark("pinned", a.id)}><Icon name="pin" size={16} /></button>
                <button class="ghost icon-only mark" aria-pressed={aside.has(a.id)} aria-label={aside.has(a.id) ? "Ne plus mettre de côté" : "Mettre de côté"} title={aside.has(a.id) ? "Ne plus mettre de côté" : "Mettre de côté : ne compte plus dans ce qu'il reste"} onclick={() => mark("aside", a.id)}><Icon name="aside" size={16} /></button>
              {/if}
              <span class="jades num" title="{a.jades} jades stellaires">{a.jades}<Icon name="jade" size={13} /></span>
              {#if open}<Guide ach={a} {guide} />{/if}
            </li>
          {/each}
        </ul>
        {#if list.length > limit}
          <button onclick={() => (limit += 200)}>Afficher plus ({int(list.length - limit)} restants)</button>
        {/if}
      {:else if elsewhere}
        <div class="panel"><Empty icon="search" title="Rien dans cette liste" text="{elsewhere} succès correspondent ailleurs.">
          <button onclick={() => { series = 0; show = "all"; }}>Chercher partout</button>
        </Empty></div>
      {:else}
        <div class="panel"><Empty icon="achievements" title={show === "pinned" ? "Aucune épingle" : show === "aside" ? "Rien de côté" : "Aucun succès"} text={show === "pinned" ? "Épingle les succès que tu veux faire bientôt : ils passent en tête de liste." : show === "aside" ? "Mets ici les succès que tu ne peux ou ne veux pas obtenir." : show === "todo" && !search ? "Tu as tout obtenu ici." : "Essaie un autre mot ou un autre filtre."} /></div>
      {/if}
    </section>
  </div>
{/if}

{#if importing}<ImportList list={all} {done} onadd={(ids) => void many(ids, true)} onclose={() => (importing = false)} />{/if}

<style>
  .sums { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--s3); margin-bottom: var(--s4); }
  .behind { margin-bottom: var(--s4); }
  .layout { display: grid; grid-template-columns: 270px minmax(0, 1fr); gap: var(--s5); align-items: start; }
  .series { position: sticky; top: 0; display: flex; flex-direction: column; gap: 2px; padding: var(--s2); max-height: 100vh; overflow-y: auto; }
  .serie { display: grid; grid-template-columns: 1fr auto; gap: 5px var(--s2); text-align: left; background: none; border-radius: var(--radius-s); padding: var(--s2) var(--s3); font-weight: 400; }
  .serie:hover:not(:disabled) { background: var(--fill); }
  .serie.active { background: var(--fill-strong); font-weight: 600; }
  .bar-line { grid-column: 1 / -1; }
  .list { list-style: none; margin: 0; padding: var(--s1) var(--s4); }
  .ach { display: flex; flex-wrap: wrap; gap: var(--s3); align-items: center; padding: var(--s3) 0; border-bottom: 1px solid var(--edge); content-visibility: auto; contain-intrinsic-height: auto 62px; }
  .ach:last-child { border-bottom: none; }
  .ach.done .title { color: var(--text-dim); }
  .title { font-weight: 600; display: flex; gap: 2px var(--s2); align-items: baseline; flex-wrap: wrap; }
  .en { font-weight: 400; color: var(--text-dim); }
  .desc { white-space: pre-line; }
  .check input { width: 1.3rem; height: 1.3rem; }
  .ach > .grow { flex-basis: 0; min-width: 0; }
  .how { flex: none; }
  .count { flex: 1; white-space: nowrap; }
  .mark { color: var(--text-dim); }
  .mark[aria-pressed="true"] { color: var(--accent); }
  .jades { display: inline-flex; align-items: center; justify-content: flex-end; gap: 4px; min-width: 2.6rem; font-weight: 600; }
  @media (max-width: 980px) {
    .layout { grid-template-columns: minmax(0, 1fr); }
    .series { position: static; max-height: 260px; }
  }
  /* Téléphone : les séries défilent sur une ligne, au-dessus de la liste. */
  @media (max-width: 700px) {
    .layout { grid-template-columns: minmax(0, 1fr); gap: var(--s4); }
    .series { max-height: none; flex-direction: row; overflow-x: auto; scrollbar-width: none; }
    .serie { flex: 0 0 11.5rem; align-content: space-between; }
    /* Le texte prend toute la ligne, les boutons passent dessous. */
    .ach { row-gap: var(--s1); }
    .ach > .grow { flex-basis: calc(100% - 3rem); }
    .how { margin-left: calc(1.3rem + var(--s3) - 14px); }
    .jades { margin-left: auto; }
    .count { flex-basis: 100%; }
  }
</style>
