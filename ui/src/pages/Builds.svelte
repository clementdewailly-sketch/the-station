<script lang="ts">
  import { api } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { characterName, pageTitle } from "../lib/format";
  import { improvementText, tierName, tiers } from "../lib/kits";
  import type { Comparison, Tier } from "../lib/types";
  import ElementBadge from "../components/ElementBadge.svelte";
  import GameImage from "../components/GameImage.svelte";
  import KitPanel from "../components/KitPanel.svelte";
  import Modal from "../components/Modal.svelte";
  import Stars from "../components/Stars.svelte";

  let search = $state("");
  let element = $state("");
  let path = $state("");
  let scope = $state<"mine" | "all">("all");
  let tier = $state<Tier>("recommended");
  let selected = $state<number | null>(null);
  let compared = $state.raw(new Map<number, Comparison[]>());

  let first = true;
  $effect(() => {
    void app.revision;
    const acc = app.account;
    let stale = false;
    if (!acc) compared = new Map();
    else
      void app.run(() => api.kitsCompare(acc.id)).then((r) => {
        if (stale || !r) return;
        compared = new Map(r);
        // Avec des personnages enregistrés, on ouvre directement sur les siens.
        if (first && r.length) scope = "mine";
        first = false;
      });
    return () => (stale = true);
  });

  const shown = $derived.by(() => {
    void catalogue.kitPack;
    const q = search.trim().toLowerCase();
    return (catalogue.pack?.characters ?? [])
      .filter((c) => scope === "all" || compared.has(c.id))
      .filter((c) => (!q || characterName(c).toLowerCase().includes(q)) && (!element || c.element === element) && (!path || c.path === path))
      .map((c) => ({ c, cmp: compared.get(c.id)?.find((x) => x.tier === tier) }))
      .sort((a, b) =>
        scope === "mine"
          ? (b.cmp?.progress ?? 0) - (a.cmp?.progress ?? 0) || characterName(a.c).localeCompare(characterName(b.c), "fr")
          : b.c.rarity - a.c.rarity || characterName(a.c).localeCompare(characterName(b.c), "fr"),
      );
  });
</script>

<header class="head">
  <h1>{pageTitle("builds")}</h1>
  <p class="dim">Les kits conseillés pour chaque personnage, et ce qu'il te manque pour les atteindre.</p>
</header>

<div class="stack">
  <div class="row filters">
    <input type="search" placeholder="Rechercher un personnage" bind:value={search} aria-label="Rechercher un personnage" />
    <select bind:value={scope} aria-label="Personnages affichés">
      <option value="mine">Mes personnages</option>
      <option value="all">Tous les personnages</option>
    </select>
    <select bind:value={element} aria-label="Filtrer par élément">
      <option value="">Tous les éléments</option>
      {#each catalogue.pack?.elements ?? [] as e (e.id)}<option value={e.id}>{e.name}</option>{/each}
    </select>
    <select bind:value={path} aria-label="Filtrer par voie">
      <option value="">Toutes les voies</option>
      {#each catalogue.pack?.paths ?? [] as p (p.id)}<option value={p.id}>{p.text}</option>{/each}
    </select>
    <label>Kit visé
      <select bind:value={tier}>
        {#each tiers as t (t.id)}<option value={t.id}>{t.name}</option>{/each}
      </select>
    </label>
  </div>

  {#if scope === "mine" && compared.size === 0}
    <div class="panel stack">
      <p>Aucun personnage enregistré : ajoute ton compte pour comparer tes builds aux kits.</p>
      <div class="row"><button class="primary" onclick={() => (app.page = "roster")}>Ajouter mes personnages</button><button onclick={() => (scope = "all")}>Voir tous les kits</button></div>
    </div>
  {:else if shown.length === 0}
    <p class="dim">Aucun personnage ne correspond à ces filtres.</p>
  {/if}

  <div class="grid" style="--min: 300px">
    {#each shown as { c, cmp } (c.id)}
      <button class="card panel" onclick={() => (selected = c.id)}>
        <span class="row top">
          <GameImage path={c.icon} alt="" size={56} />
          <span class="grow names">
            <span class="row" style="gap: var(--s2)"><strong class="cname">{characterName(c)}</strong><Stars n={c.rarity} /></span>
            <ElementBadge element={c.element} path={c.path} />
          </span>
          {#if cmp}<span class="num pct">{Math.floor(cmp.progress)} %</span>{/if}
        </span>
        {#if cmp}
          <span class="bar"><i style:width="{cmp.progress}%"></i></span>
          <span class="small">
            {#if cmp.improvements[0]}<span class="dim">En premier :</span> {improvementText(cmp.improvements[0])}
            {:else if cmp.relics_known}Kit {tierName(tier).toLowerCase()} atteint
            {:else}<span class="dim">Reliques inconnues</span>{/if}
          </span>
        {/if}
      </button>
    {/each}
  </div>
</div>

{#if selected !== null}
  <Modal title={characterName(catalogue.characters.get(selected))} wide onclose={() => (selected = null)}>
    <KitPanel characterId={selected} {tier} />
  </Modal>
{/if}

<style>
  .head { margin-bottom: var(--s5); display: flex; flex-direction: column; gap: var(--s1); }
  .filters input[type="search"] { flex: 1; min-width: 200px; max-width: 320px; }
  .card { display: flex; flex-direction: column; gap: var(--s3); text-align: left; font-family: var(--font-body); font-weight: 400; letter-spacing: 0; }
  .card:hover { border-color: var(--accent); }
  .top { flex-wrap: nowrap; }
  .names { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .cname { font-family: var(--font-display); font-size: 1.15rem; font-weight: 600; }
  .pct { font-family: var(--font-display); font-size: 1.4rem; font-weight: 700; color: var(--accent); white-space: nowrap; }
</style>
