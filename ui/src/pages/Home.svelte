<script lang="ts">
  import { api, type EndgameRun, type OwnedCharacter, type PoolStats } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { ago, date, endgameNames, int, pageTitle, poolNames } from "../lib/format";
  import Term from "../components/Term.svelte";

  let characters = $state<OwnedCharacter[]>([]);
  let stats = $state<PoolStats[]>([]);
  let achieved = $state(0);
  let runs = $state<EndgameRun[]>([]);

  $effect(() => {
    void app.revision;
    const acc = app.account;
    if (!acc) return;
    void Promise.all([api.characters(acc.id), api.warps(acc.id), api.achievements(acc.id), api.endgame(acc.id)]).then(([c, w, a, e]) => {
      characters = c;
      stats = w.stats;
      achieved = a.length;
      runs = e;
    });
  });

  const totalAch = $derived(catalogue.pack?.achievements.length ?? 0);
  const info = $derived(app.info?.catalogue);
  const clock = new Intl.DateTimeFormat("fr-FR", { weekday: "long", day: "numeric", month: "long" }).format(new Date());

  function pity(pool: string) {
    return stats.find((s) => s.pool === pool);
  }
</script>

<header class="head">
  <div>
    <p class="caps dim">{clock}</p>
    <h1>{pageTitle("home")}</h1>
  </div>
</header>

{#if !app.account}
  <section class="panel accent-edge welcome stack">
    <h2>Bienvenue à bord</h2>
    <p>
      Pour commencer, ajoute ton compte avec son <Term word="UID" />. The Station lira ta <Term word="Vitrine" /> publique :
      aucun mot de passe, aucune connexion au jeu.
    </p>
    <div class="row">
      <button class="primary" onclick={() => (app.page = "roster")}>Ajouter mon compte</button>
      <button onclick={() => (app.page = "warps")}>Importer mes vœux</button>
    </div>
  </section>
{:else}
  {@const acc = app.account}
  <section class="board panel" aria-label="Tableau des départs">
    <div class="board-head caps">
      <span>Voie</span><span>Destination</span><span>Information</span><span>État</span>
    </div>

    <div class="line">
      <span class="track num">01</span>
      <span class="dest">Compte</span>
      <span class="info">
        <strong>{acc.nickname || "Pseudo inconnu"}</strong>
        <span class="dim">· UID {acc.uid} · {acc.server}{acc.level ? ` · Niveau ${acc.level}, Équilibre ${acc.world_level}` : ""}</span>
      </span>
      <span class="state">
        {#if acc.showcase_at}<span class="tag ok">Lu {ago(acc.showcase_at)}</span>{:else}<span class="tag">Vitrine non lue</span>{/if}
      </span>
    </div>

    <div class="line">
      <span class="track num">02</span>
      <span class="dest">Personnages</span>
      <span class="info"><strong class="num">{characters.length}</strong> <span class="dim">enregistrés{acc.character_count ? ` sur ${acc.character_count} possédés en jeu` : ""}</span></span>
      <span class="state"><button onclick={() => (app.page = "roster")}>Voir</button></span>
    </div>

    {#each ["character", "light_cone"] as pool}
      {@const s = pity(pool)}
      <div class="line">
        <span class="track num">{pool === "character" ? "03" : "04"}</span>
        <span class="dest">Vœux · {poolNames[pool]}</span>
        <span class="info">
          {#if s}
            <Term word="Pitié" /> <strong class="num">{s.pity5}</strong><span class="dim"> / {s.hard_pity}</span>
            <span class="bar mini" aria-hidden="true"><i style:width="{(s.pity5 / s.hard_pity) * 100}%"></i></span>
          {:else}
            <span class="dim">Aucun historique importé</span>
          {/if}
        </span>
        <span class="state">
          {#if s?.guaranteed}<span class="tag accent"><Term word="Garantie">Garanti</Term></span>{:else if s}<span class="tag"><Term word="50/50" /></span>{:else}<button onclick={() => (app.page = "warps")}>Importer</button>{/if}
        </span>
      </div>
    {/each}

    <div class="line">
      <span class="track num">05</span>
      <span class="dest">Succès</span>
      <span class="info">
        <strong class="num">{int(achieved)}</strong><span class="dim"> / {int(totalAch)} cochés</span>
        <span class="bar mini" aria-hidden="true"><i style:width="{totalAch ? (achieved / totalAch) * 100 : 0}%"></i></span>
      </span>
      <span class="state"><span class="tag">{totalAch ? Math.floor((achieved / totalAch) * 100) : 0} %</span></span>
    </div>

    <div class="line">
      <span class="track num">06</span>
      <span class="dest">Fin de jeu</span>
      <span class="info">
        {#if runs.length}
          <strong>{endgameNames[runs[0].mode]}</strong> <span class="dim">· dernier résultat {ago(runs[0].at)}</span>
        {:else}
          <span class="dim">Aucun résultat noté</span>
        {/if}
      </span>
      <span class="state"><button onclick={() => (app.page = "endgame")}>Voir</button></span>
    </div>
  </section>
{/if}

{#if info}
  <p class="foot small dim">
    Catalogue du jeu : {catalogue.pack?.characters.length} personnages, {catalogue.pack?.light_cones.length} cônes, données du {date(info.built_at)}.
    Mis à jour automatiquement.
  </p>
{/if}

<style>
  .head { display: flex; align-items: end; justify-content: space-between; margin-bottom: var(--s5); }
  .welcome { max-width: 720px; }
  .board { padding: 0; }
  .board-head, .line {
    display: grid;
    grid-template-columns: 64px 240px 1fr 160px;
    gap: var(--s3);
    align-items: center;
    padding: var(--s3) var(--s4);
  }
  .board-head { color: var(--text-dim); border-bottom: 1px solid var(--line); font-size: 0.72rem; }
  .line { border-bottom: 1px solid color-mix(in srgb, var(--line) 60%, transparent); }
  .line:last-child { border-bottom: none; }
  .track {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 1.4rem;
    color: var(--accent);
  }
  .dest { font-family: var(--font-display); font-weight: 600; font-size: 1.1rem; letter-spacing: 0.03em; }
  .info { display: flex; gap: var(--s2); align-items: center; flex-wrap: wrap; }
  .state { justify-self: end; }
  .mini { width: 140px; display: inline-block; }
  .foot { margin-top: var(--s4); }
</style>
