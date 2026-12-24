<script module lang="ts">
  import type { Tier } from "../lib/types";

  // Gardés d'une visite à l'autre : on retrouve sa liste en revenant d'une fiche.
  const view = $state({ search: "", element: "", path: "", tier: "recommended" as Tier, sort: "progress" as "progress" | "level" | "rarity" | "name", scope: "" as "" | "mine" | "all" });
</script>

<script lang="ts">
  import { api, type OwnedCharacter } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { characterName, pageTitle } from "../lib/format";
  import { improvementText, tiers } from "../lib/kits";
  import type { Comparison } from "../lib/types";
  import CharacterCard from "../components/CharacterCard.svelte";
  import CharacterEditor from "../components/CharacterEditor.svelte";
  import Empty from "../components/Empty.svelte";
  import GameImage from "../components/GameImage.svelte";
  import Icon from "../components/Icon.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import ShareButton from "../components/share/ShareButton.svelte";
  import { fromRoster } from "../lib/share/make";
  import Segmented from "../components/Segmented.svelte";

  let characters = $state.raw<OwnedCharacter[]>([]);
  let compared = $state.raw(new Map<number, Comparison[]>());
  let loaded = $state(false);
  let adding = $state(false);

  $effect(() => {
    void app.revision;
    const acc = app.account;
    let stale = false;
    void app
      .run(async () => (acc ? Promise.all([api.characters(acc.id), api.kitsCompare(acc.id)]) : ([[], []] as [OwnedCharacter[], [number, Comparison[]][]])))
      .then((r) => {
        if (stale || !r) return;
        characters = r[0];
        compared = new Map(r[1]);
        loaded = true;
      });
    return () => (stale = true);
  });

  const owned = $derived(new Map(characters.map((o) => [o.character_id, o])));
  const scope = $derived(view.scope || (characters.length ? "mine" : "all"));

  const shown = $derived.by(() => {
    void catalogue.kitPack;
    const q = view.search.trim().toLowerCase();
    const name = (id: number) => characterName(catalogue.characters.get(id));
    return (catalogue.pack?.characters ?? [])
      .filter((c) => scope === "all" || owned.has(c.id))
      .filter((c) => (!q || name(c.id).toLowerCase().includes(q)) && (!view.element || c.element === view.element) && (!view.path || c.path === view.path))
      .map((c) => ({ c, o: owned.get(c.id), cmp: compared.get(c.id)?.find((x) => x.tier === view.tier) }))
      .sort((a, b) => {
        const by =
          view.sort === "progress" ? (b.cmp?.progress ?? -1) - (a.cmp?.progress ?? -1)
          : view.sort === "level" ? (b.o?.level ?? -1) - (a.o?.level ?? -1)
          : view.sort === "rarity" ? b.c.rarity - a.c.rarity
          : 0;
        return by || b.c.rarity * Number(view.sort !== "name") - a.c.rarity * Number(view.sort !== "name") || name(a.c.id).localeCompare(name(b.c.id), "fr");
      });
  });
  const filtered = $derived(!!(view.search || view.element || view.path));
</script>

<PageHeader title={pageTitle("roster")}>
  {scope === "mine" ? "Tes personnages et leur progression vers le kit choisi." : "Tous les personnages du jeu. Ouvre-en un pour voir sa page."}
  {#snippet actions()}
    {#if app.account && characters.length}<ShareButton make={async () => fromRoster(characters, await api.endgame(app.account!.id))} />{/if}
    {#if app.account}<button onclick={() => (adding = true)}><Icon name="plus" />Ajouter</button>{/if}
  {/snippet}
</PageHeader>

<div class="tools">
  <div class="row">
    <Segmented
      label="Personnages affichés"
      value={scope}
      options={[{ id: "mine", label: `Les miens${characters.length ? ` (${characters.length})` : ""}` }, { id: "all", label: "Tous" }]}
      onchange={(v) => (view.scope = v)}
    />
    <label class="search"><Icon name="search" /><input type="search" placeholder="Rechercher" aria-label="Rechercher un personnage" bind:value={view.search} /></label>
    <span class="grow"></span>
    <select bind:value={view.sort} aria-label="Trier">
      <option value="progress">Tri : progression</option>
      <option value="level">Tri : niveau</option>
      <option value="rarity">Tri : rareté</option>
      <option value="name">Tri : nom</option>
    </select>
    <select bind:value={view.tier} aria-label="Kit visé">
      {#each tiers as t (t.id)}<option value={t.id}>Kit visé : {t.name.toLowerCase()}</option>{/each}
    </select>
    <Segmented
      label="Affichage"
      value={app.theme.cards}
      options={[{ id: "portrait", label: "Illustrations", icon: "grid", iconOnly: true }, { id: "compact", label: "Liste compacte", icon: "list", iconOnly: true }]}
      onchange={(v) => app.saveTheme({ ...app.theme, cards: v })}
    />
  </div>
  <div class="row filters">
    <div class="icons" role="group" aria-label="Filtrer par élément">
      {#each catalogue.pack?.elements ?? [] as el (el.id)}
        <button class="ghost icon-only" aria-pressed={view.element === el.id} aria-label={el.name} title={el.name} onclick={() => (view.element = view.element === el.id ? "" : el.id)}>
          <GameImage path={el.icon} alt="" size={24} bare />
        </button>
      {/each}
    </div>
    <span class="sep" aria-hidden="true"></span>
    <div class="icons" role="group" aria-label="Filtrer par voie">
      {#each catalogue.pack?.paths ?? [] as p (p.id)}
        <button class="ghost icon-only path-icon" aria-pressed={view.path === p.id} aria-label={p.text} title={p.text} onclick={() => (view.path = view.path === p.id ? "" : p.id)}>
          <GameImage path={p.icon} alt="" size={24} bare />
        </button>
      {/each}
    </div>
    {#if filtered}<button class="ghost small" onclick={() => Object.assign(view, { search: "", element: "", path: "" })}><Icon name="close" size={15} />Effacer les filtres</button>{/if}
  </div>
</div>

{#if loaded && shown.length === 0}
  {#if scope === "mine" && !characters.length}
    <Empty icon="characters" title="Aucun personnage pour l'instant" text="Lis ta vitrine avec ton UID, laisse l'app lire tes fiches en jeu, ou ajoute-les à la main.">
      <button class="primary" onclick={() => app.go("account")}>Importer mes personnages</button>
      <button onclick={() => (view.scope = "all")}>Voir tous les personnages</button>
    </Empty>
  {:else}
    <Empty icon="search" title="Aucun personnage ne correspond à ces filtres" />
  {/if}
{:else if loaded}
  <div class="grid stagger" style:--min={app.theme.cards === "portrait" ? "158px" : "290px"}>
    {#each shown as { c, o, cmp } (c.id)}
      <CharacterCard id={c.id} owned={o} progress={cmp?.progress} note={cmp?.improvements[0] ? improvementText(cmp.improvements[0]) : ""} />
    {/each}
  </div>
{/if}

{#if adding}
  <CharacterEditor owned={null} existing={characters} onclose={() => (adding = false)} onsaved={() => { adding = false; app.revision++; }} />
{/if}

<style>
  .tools { display: flex; flex-direction: column; gap: var(--s3); margin-bottom: var(--s5); }
  .tools .row { gap: var(--s2) var(--s3); }
  .icons { display: flex; flex-wrap: wrap; gap: 2px; }
  .icons button { opacity: 0.6; }
  .icons button:hover, .icons button[aria-pressed="true"] { opacity: 1; }
  .icons button[aria-pressed="true"] { background: var(--fill-strong); box-shadow: inset 0 0 0 1.5px var(--accent); }
  .sep { width: 1px; height: 22px; background: var(--line); }
</style>
