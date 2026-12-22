<script lang="ts">
  import { api, type OwnedCharacter } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { ago, characterName, pageTitle, sourceName } from "../lib/format";
  import { ask } from "../lib/dialogs";
  import Term from "../components/Term.svelte";
  import GameImage from "../components/GameImage.svelte";
  import Stars from "../components/Stars.svelte";
  import ElementBadge from "../components/ElementBadge.svelte";
  import CharacterDetail from "../components/CharacterDetail.svelte";
  import ScreenReader from "../components/ScreenReader.svelte";
  import CharacterEditor from "../components/CharacterEditor.svelte";

  let uid = $state("");
  let busy = $state(false);
  let characters = $state<OwnedCharacter[]>([]);
  let search = $state("");
  let element = $state("");
  let path = $state("");
  let sort = $state<"rarity" | "level" | "name">("rarity");
  let detail = $state<OwnedCharacter | null>(null);
  let editing = $state<OwnedCharacter | "new" | null>(null);
  let now = $state(Math.floor(Date.now() / 1000));

  $effect(() => {
    const t = setInterval(() => (now = Math.floor(Date.now() / 1000)), 1000);
    return () => clearInterval(t);
  });

  async function load() {
    const acc = app.account;
    characters = acc ? await api.characters(acc.id) : [];
    // La fiche ouverte suit ce qui vient d'être lu à l'écran.
    if (detail) detail = characters.find((c) => c.id === detail?.id) ?? null;
  }
  $effect(() => {
    void app.revision;
    void app.account?.id;
    void load();
  });

  async function addAccount(e: Event) {
    e.preventDefault();
    busy = true;
    const acc = await app.run(() => api.accountAdd(uid.trim()));
    if (acc) {
      await app.savePrefs({ activeAccount: acc.id });
      await app.refreshAccounts();
      uid = "";
      await importShowcase();
    }
    busy = false;
  }

  async function importShowcase() {
    const acc = app.account;
    if (!acc) return;
    busy = true;
    const r = await app.run(() => api.importShowcase(acc.id));
    if (r) {
      const { added, updated, relics, skipped } = r.report;
      let msg = `Vitrine lue : ${added} personnage(s) ajouté(s), ${updated} mis à jour, ${relics} relique(s).`;
      if (skipped) msg += ` ${skipped} élément(s) trop récent(s) pour le catalogue ont été ignorés.`;
      app.toast("ok", msg);
      await app.refreshAccounts();
    }
    busy = false;
  }

  let renaming = $state(false);
  let newName = $state("");

  function startRename() {
    newName = app.account?.nickname ?? "";
    renaming = true;
  }

  async function rename(e: Event) {
    e.preventDefault();
    const acc = app.account;
    if (!acc) return;
    await app.run(() => api.accountRename(acc.id, newName));
    renaming = false;
    await app.refreshAccounts();
  }

  async function remove() {
    const acc = app.account;
    if (!acc) return;
    const ok = await ask(
      `Supprimer le compte ${acc.nickname || acc.uid} et toutes ses données (personnages, vœux, succès) de cet ordinateur ? Cette action est définitive.`,
    );
    if (!ok) return;
    await app.run(() => api.accountDelete(acc.id), "Compte supprimé.");
    await app.savePrefs({ activeAccount: "" });
    await app.refreshAccounts();
  }

  const wait = $derived(app.account?.showcase_next_at ? Math.max(0, app.account.showcase_next_at - now) : 0);

  const shown = $derived.by(() => {
    const q = search.trim().toLowerCase();
    const list = characters
      .map((o) => ({ o, c: catalogue.characters.get(o.character_id) }))
      .filter(({ c }) => c)
      .filter(({ o, c }) => (!q || characterName(c).toLowerCase().includes(q)) && (!element || c!.element === element) && (!path || c!.path === path));
    list.sort((a, b) =>
      sort === "name"
        ? characterName(a.c).localeCompare(characterName(b.c), "fr")
        : sort === "level"
          ? b.o.level - a.o.level || b.c!.rarity - a.c!.rarity
          : b.c!.rarity - a.c!.rarity || b.o.level - a.o.level || characterName(a.c).localeCompare(characterName(b.c), "fr"),
    );
    return list;
  });
</script>

<header class="head">
  <h1>{pageTitle("roster")}</h1>
  <p class="dim">Tes comptes, ta <Term word="Vitrine" /> et les personnages que tu ajoutes toi-même.</p>
</header>

<section class="panel stack accounts">
  {#if app.account}
    {@const acc = app.account}
    <div class="row">
      <div class="grow stack" style="gap: 2px">
        {#if renaming}
          <form class="row" onsubmit={rename}>
            <input aria-label="Nom du compte" bind:value={newName} maxlength="40" />
            <button type="submit" class="primary">Enregistrer</button>
            <button type="button" onclick={() => (renaming = false)}>Annuler</button>
          </form>
        {:else}
          <h2>{acc.nickname || "Compte sans pseudo"}</h2>
        {/if}
        <p class="dim">
          <Term word="UID" /> <span class="num">{acc.uid}</span> · Serveur {acc.server}
          {#if acc.level} · Niveau de pionnier {acc.level} · Équilibre {acc.world_level}{/if}
          {#if acc.achievement_count} · {acc.achievement_count} succès en jeu{/if}
        </p>
        {#if acc.signature}<p class="small dim">« {acc.signature} »</p>{/if}
      </div>
      <div class="row">
        <button class="primary" disabled={busy || wait > 0} onclick={importShowcase}>
          {wait > 0 ? `Relire dans ${wait} s` : acc.showcase_at ? "Relire ma vitrine" : "Lire ma vitrine"}
        </button>
        <button onclick={startRename}>Renommer</button>
        <button class="danger" onclick={remove}>Supprimer</button>
      </div>
    </div>
    <p class="small dim">
      {#if acc.showcase_at}Vitrine lue {ago(acc.showcase_at)}.{:else}Vitrine jamais lue.{/if}
      Seuls les personnages affichés dans ton profil en jeu sont lisibles ; pour les autres, active la lecture à l'écran ou ajoute-les à la main.
    </p>
  {/if}
  <form class="row" onsubmit={addAccount}>
    <label class="field grow" style="max-width: 360px">
      <span>{app.accounts.length ? "Ajouter un autre compte" : "Ajoute ton compte"} : <Term word="UID" /> (9 ou 10 chiffres)</span>
      <input inputmode="numeric" pattern="[0-9]{'{'}9,10{'}'}" maxlength="10" placeholder="ex. 700123456" bind:value={uid} required />
    </label>
    <button type="submit" class="primary" style="align-self: end" disabled={busy || !/^\d{9,10}$/.test(uid.trim())}>Ajouter et lire la vitrine</button>
  </form>
</section>

<ScreenReader />

{#if app.account}
  <section class="stack" style="margin-top: var(--s5)">
    <div class="row">
      <h2 class="grow">Personnages <span class="dim num">({characters.length})</span></h2>
      <button class="primary" onclick={() => (editing = "new")}>+ Ajouter un personnage</button>
    </div>

    <div class="row filters">
      <input type="search" placeholder="Rechercher un personnage" aria-label="Rechercher un personnage" bind:value={search} />
      <select bind:value={element} aria-label="Filtrer par élément">
        <option value="">Tous les éléments</option>
        {#each catalogue.pack?.elements ?? [] as el (el.id)}<option value={el.id}>{el.name}</option>{/each}
      </select>
      <select bind:value={path} aria-label="Filtrer par voie">
        <option value="">Toutes les voies</option>
        {#each catalogue.pack?.paths ?? [] as p (p.id)}<option value={p.id}>{p.text}</option>{/each}
      </select>
      <select bind:value={sort} aria-label="Trier">
        <option value="rarity">Tri : rareté</option>
        <option value="level">Tri : niveau</option>
        <option value="name">Tri : nom</option>
      </select>
    </div>

    {#if characters.length === 0}
      <p class="panel dim">Aucun personnage pour l'instant. Lis ta vitrine ou ajoute un personnage à la main.</p>
    {:else if shown.length === 0}
      <p class="dim">Aucun personnage ne correspond à ces filtres.</p>
    {/if}

    <div class="grid" style="--min: 300px">
      {#each shown as { o, c } (o.id)}
        {@const lc = o.light_cone ? catalogue.lightCones.get(o.light_cone.id) : undefined}
        <button class="card panel" onclick={() => (detail = o)}>
          <div class="row top">
            <GameImage path={c!.icon} alt={characterName(c)} size={64} />
            <div class="grow stack" style="gap: 2px">
              <div class="row" style="gap: var(--s2)"><strong class="cname">{characterName(c)}</strong><Stars n={c!.rarity} /></div>
              <div class="row" style="gap: var(--s2)"><ElementBadge element={c!.element} path={c!.path} /></div>
            </div>
          </div>
          <div class="row stats">
            <span><span class="dim small">Niv.</span> <strong class="num">{o.level}</strong></span>
            <span><Term word="Eidolon"><span class="dim small">E</span></Term><strong class="num">{o.eidolon}</strong></span>
            <span><span class="dim small">Reliques</span> <strong class="num">{o.relics.length}</strong>/6</span>
            <span class="grow"></span>
            <span class="tag" title={sourceName(o.source).long}>{sourceName(o.source).short}</span>
          </div>
          <div class="lc row">
            {#if lc && o.light_cone}
              <GameImage path={lc.icon} alt={lc.name} size={32} />
              <span class="grow small">{lc.name}</span>
              <span class="small num"><Term word="Superposition">S</Term>{o.light_cone.superimposition} · Niv. {o.light_cone.level}</span>
            {:else}
              <span class="small dim">Aucun cône de lumière</span>
            {/if}
          </div>
        </button>
      {/each}
    </div>
  </section>
{/if}

{#if detail}
  <CharacterDetail owned={detail} onclose={() => (detail = null)} onedit={() => { editing = detail; detail = null; }} />
{/if}
{#if editing}
  <CharacterEditor owned={editing === "new" ? null : editing} existing={characters} onclose={() => (editing = null)} onsaved={() => { editing = null; void load(); }} />
{/if}

<style>
  .head { margin-bottom: var(--s5); display: flex; flex-direction: column; gap: var(--s1); }
  .filters input[type="search"] { flex: 1; max-width: 320px; }
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--s3);
    text-align: left;
    font-family: var(--font-body);
    letter-spacing: 0;
    padding: var(--s4);
  }
  .card:hover { border-color: var(--accent); }
  .cname { font-family: var(--font-display); font-size: 1.15rem; font-weight: 600; }
  .top { flex-wrap: nowrap; align-items: center; }
  .stats { gap: var(--s4); }
  .lc { border-top: 1px solid var(--line); padding-top: var(--s2); flex-wrap: nowrap; }
</style>
