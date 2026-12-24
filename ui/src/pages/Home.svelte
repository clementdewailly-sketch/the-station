<script lang="ts">
  // Accueil modulable : les blocs se déplacent, s'élargissent et se masquent.
  import { flip } from "svelte/animate";
  import { cubicOut } from "svelte/easing";
  import { api, inWeb } from "../lib/api";
  import { app, catalogue, type HomeBlock } from "../lib/store.svelte";
  import { date } from "../lib/format";
  import { blocks, layoutOf, type HomeData } from "../lib/home";
  import CharacterCard from "../components/CharacterCard.svelte";
  import Icon from "../components/Icon.svelte";
  import PhoneLink from "../components/transfer/PhoneLink.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import Term from "../components/Term.svelte";

  let data = $state.raw<HomeData | null>(null);
  let editing = $state(false);

  $effect(() => {
    void app.revision;
    const acc = app.account;
    if (!acc) return;
    let stale = false;
    void app
      .run(() => Promise.all([api.characters(acc.id), api.kitsCompare(acc.id), api.warps(acc.id), api.achievements(acc.id), api.endgame(acc.id)]))
      .then((r) => {
        if (stale || !r) return;
        data = { characters: r[0], compared: r[1], pools: r[2].stats, achieved: r[3].map(([id]) => id), runs: r[4] };
      });
    return () => (stale = true);
  });

  const layout = $derived(layoutOf(app.prefs.home));
  const visible = $derived(layout.filter((b) => !b.hidden));
  const hidden = $derived(layout.filter((b) => b.hidden));
  const today = new Intl.DateTimeFormat("fr-FR", { weekday: "long", day: "numeric", month: "long" }).format(new Date());

  const save = (home: HomeBlock[]) => void app.savePrefs({ home });
  const change = (id: string, p: Partial<HomeBlock>) => save(layout.map((b) => (b.id === id ? { ...b, ...p } : b)));

  function move(id: string, step: number) {
    const list = [...visible];
    const i = list.findIndex((b) => b.id === id);
    const [b] = list.splice(i, 1);
    list.splice(i + step, 0, b);
    save([...list, ...hidden]);
  }

  /** Sans compte : quelques personnages récents, pour découvrir les kits. */
  const discover = $derived((catalogue.pack?.characters ?? []).filter((c) => c.rarity === 5 && c.id < 8000 && catalogue.kits.has(c.id)).slice(-6));
</script>

{#if !app.account}
  <PageHeader title="Bienvenue à bord">
    {#if inWeb}Récupère les données de ton PC en filmant le code qu'il affiche, ou ajoute ton compte et remplis-le à la main.{:else}
    Ajoute ton compte avec son <Term word="UID" /> : The Station lit ta <Term word="Vitrine" /> publique, sans mot de passe ni connexion au jeu.{/if}
  </PageHeader>
  <div class="row start">
    {#if inWeb}<PhoneLink kind="primary" />{/if}
    <button class={inWeb ? "" : "primary"} onclick={() => app.go("account")}>Ajouter mon compte</button>
    <button onclick={() => app.go("warps")}>Importer mes vœux</button>
  </div>
  <h2 class="discover">Ou découvre les kits conseillés</h2>
  <div class="grid stagger" style="--min: 158px">
    {#each discover as c (c.id)}<CharacterCard id={c.id} />{/each}
  </div>
{:else}
  <PageHeader title={app.account.nickname ? `Bonjour, ${app.account.nickname}` : "Bonjour"}>
    <span class="today">{today}</span>
    {#snippet actions()}
      {#if editing}
        <button onclick={() => save([])}>Remettre comme au départ</button>
        <button class="primary" onclick={() => (editing = false)}><Icon name="check" />Terminé</button>
      {:else}
        <PhoneLink kind="ghost" />
        <button class="ghost" onclick={() => (editing = true)}><Icon name="customize" />Personnaliser</button>
      {/if}
    {/snippet}
  </PageHeader>

  {#if data}
    <div class="blocks" class:stagger={!editing}>
      {#each visible as b, i (b.id)}
        {@const info = blocks[b.id]}
        {@const Block = info.component}
        <section class="panel block size{b.size}" class:editing animate:flip={{ duration: app.theme.motion === "full" ? 320 : 0, easing: cubicOut }}>
          <header>
            <h2 class="grow">{info.title}</h2>
            {#if editing}
              <button class="icon-only" disabled={i === 0} aria-label="Avancer {info.title}" title="Avancer" onclick={() => move(b.id, -1)}><Icon name="left" /></button>
              <button class="icon-only" disabled={i === visible.length - 1} aria-label="Reculer {info.title}" title="Reculer" onclick={() => move(b.id, 1)}><Icon name="right" /></button>
              <button aria-label="Largeur de {info.title} : {b.size} sur 3" title="Changer la largeur" onclick={() => change(b.id, { size: ((b.size % 3) + 1) as HomeBlock["size"] })}><Icon name="wide" size={16} />{b.size}/3</button>
              <button class="icon-only" aria-label="Masquer {info.title}" title="Masquer" onclick={() => change(b.id, { hidden: true })}><Icon name="hide" /></button>
            {:else}
              <button class="ghost icon-only" aria-label="Ouvrir : {info.title}" title="Ouvrir" onclick={() => app.go(info.page)}><Icon name="right" /></button>
            {/if}
          </header>
          <div class="body" inert={editing}><Block {data} size={b.size} /></div>
        </section>
      {/each}
    </div>
    {#if editing && hidden.length}
      <section class="panel stack hidden-blocks">
        <h2>Blocs masqués</h2>
        <div class="row">
          {#each hidden as b (b.id)}<button onclick={() => change(b.id, { hidden: false })}><Icon name="plus" size={16} />{blocks[b.id].title}</button>{/each}
        </div>
      </section>
    {/if}
  {/if}
{/if}

{#if app.info}
  <p class="foot small dim">{catalogue.pack?.characters.length} personnages et {catalogue.pack?.light_cones.length} cônes au catalogue, données du {date(app.info.catalogue.built_at)}{app.data.checking ? ", vérification en cours…" : app.data.error ? ", vérification impossible pour le moment." : app.data.checkedAt ? ", à jour." : "."}</p>
{/if}

<style>
  .today::first-letter { text-transform: uppercase; }
  .today { display: inline-block; }
  .start { margin-bottom: var(--s6); }
  .discover { margin-bottom: var(--s3); }
  .blocks { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); grid-auto-flow: dense; gap: var(--s4); }
  .size2 { grid-column: span 2; }
  .size3 { grid-column: span 3; }
  .block { display: flex; flex-direction: column; gap: var(--s3); min-width: 0; }
  .block header { display: flex; align-items: center; gap: var(--s1); min-height: 2.25rem; flex-wrap: wrap; }
  .block.editing { border: 1px dashed color-mix(in srgb, var(--accent) 60%, transparent); }
  .body { flex: 1; display: flex; flex-direction: column; min-width: 0; transition: opacity var(--speed); }
  .editing .body { opacity: 0.45; }
  .hidden-blocks { margin-top: var(--s4); }
  .foot { margin-top: var(--s5); }
  @media (max-width: 1080px) {
    .blocks { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .size3 { grid-column: span 2; }
  }
  @media (max-width: 700px) {
    .blocks { grid-template-columns: minmax(0, 1fr); }
    .size2, .size3 { grid-column: auto; }
  }
</style>
