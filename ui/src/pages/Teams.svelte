<script lang="ts">
  // Les équipes du joueur : celles qu'il garde, et celles qu'il a jouées.
  import { api, type EndgameRun, type OwnedCharacter, type SavedTeam } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { ago, characterName, endgameNames, pageTitle } from "../lib/format";
  import { flat, matches } from "../lib/names";
  import { myTeams, teamKey, teamName, type MyTeams, type SeenTeam } from "../lib/my-teams";
  import { sameAs } from "../lib/teams";
  import { ask } from "../lib/dialogs";
  import { fromTeam } from "../lib/share/make";
  import Empty from "../components/Empty.svelte";
  import Icon from "../components/Icon.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import ShareButton from "../components/share/ShareButton.svelte";
  import Team from "../components/Team.svelte";
  import TeamCard from "../components/teams/TeamCard.svelte";
  import TeamEditor from "../components/teams/TeamEditor.svelte";

  const SHOWN = 8;

  let mine = $state.raw<MyTeams | null>(null);
  let characters = $state.raw<OwnedCharacter[]>([]);
  let progress = $state.raw(new Map<number, number>());
  let runs = $state.raw<EndgameRun[]>([]);
  let editing = $state.raw<SavedTeam | null>(null);
  let search = $state("");
  let all = $state(false);
  let reload = $state(0);

  $effect(() => {
    void [app.revision, reload];
    const acc = app.account;
    let stale = false;
    if (!acc) return void (mine = null);
    void app.run(() => Promise.all([myTeams(acc.id), api.characters(acc.id), api.kitsCompare(acc.id), api.endgame(acc.id)])).then((r) => {
      if (stale || !r) return;
      [mine, characters] = r;
      progress = new Map(r[2].flatMap(([id, c]) => { const x = c.find((k) => k.tier === "recommended"); return x ? [[sameAs(id), x.progress] as const] : []; }));
      runs = [...r[3]].sort((a, b) => b.at - a.at);
    });
    return () => (stale = true);
  });

  const owned = $derived(new Map(characters.map((c) => [sameAs(c.character_id), c])));
  const has = (ids: number[], name = "") => !search.trim() || flat(name).includes(flat(search)) || ids.some((id) => matches(search, id, characterName(catalogue.characters.get(id))));
  const saved = $derived((mine?.saved ?? []).filter((t) => has(t.characters, teamName(t))));
  const seen = $derived((mine?.seen ?? []).filter((t) => has(t.characters)));
  const lastRun = (t: SavedTeam) => runs.find((r) => r.teams.some((x) => teamKey(x) === teamKey(t.characters)));

  const blank = (more: Partial<SavedTeam> = {}): SavedTeam => ({
    id: "", name: "", game_slot: null, game_name: "", characters: [], note: "", favorite: false, created_at: 0, source: "manuel", updated_at: 0, ...more,
  });

  /** Des membres différents changent aussi les équipes essayées par la simulation. */
  function refresh(members: boolean) {
    if (members) app.revision++;
    else reload++;
  }

  async function save(t: SavedTeam, message = "Équipe enregistrée.") {
    const acc = app.account;
    if (!acc) return;
    const before = mine?.saved.find((x) => x.id === t.id);
    if ((await app.run(() => api.teamSave(acc.id, t), message)) === undefined) return;
    editing = null;
    refresh(before?.characters.join() !== t.characters.join());
  }

  async function remove(t: SavedTeam) {
    const acc = app.account;
    const back = t.game_slot ? " Elle reviendra à la prochaine lecture des équipes du jeu." : "";
    if (!acc || !(await ask(`Supprimer « ${teamName(t)} » ?${back}`))) return;
    if ((await app.run(() => api.teamDelete(acc.id, t.id).then(() => true))) !== undefined) refresh(true);
  }

  async function forget(t: SeenTeam) {
    const acc = app.account;
    if (!acc || !t.lineup || !(await ask("Oublier cette équipe ? Elle reviendra si tu la rejoues."))) return;
    if ((await app.run(() => api.lineupDelete(acc.id, t.lineup!).then(() => true))) !== undefined) refresh(true);
  }
</script>

<PageHeader title={pageTitle("teams")}>
  Les équipes que tu gardes, et celles que tu as jouées.
  {#snippet actions()}
    {#if app.account}
      {#if app.screen?.supported}<button onclick={() => app.go("account", { read: "teams" })}><Icon name="scan" size={16} />Lire dans le jeu</button>{/if}
      <button class="primary" onclick={() => (editing = blank())}><Icon name="plus" />Nouvelle équipe</button>
    {/if}
  {/snippet}
</PageHeader>

{#if !app.account}
  <Empty icon="teams" title="Ajoute d'abord ton compte" text="Tes équipes lui seront rattachées.">
    <button class="primary" onclick={() => app.go("account")}>Ajouter mon compte</button>
  </Empty>
{:else if mine}
  {#if mine.saved.length + mine.seen.length > 6}
    <div class="row filter"><label class="search row"><Icon name="search" size={17} /><input type="search" placeholder="Une équipe ou un personnage" aria-label="Chercher une équipe ou un personnage" bind:value={search} /></label></div>
  {/if}

  {#if saved.length}
    <div class="teams stagger">
      {#each saved as t (t.id)}
        <TeamCard team={t} {owned} {progress} run={lastRun(t)}
          onfavorite={() => save({ ...t, favorite: !t.favorite }, t.favorite ? "Retirée des favorites." : "Ajoutée aux favorites.")}
          onedit={() => (editing = t)}
          oncopy={() => (editing = blank({ name: `${teamName(t)} (copie)`.slice(0, 40), characters: t.characters, note: t.note }))}
          ondelete={() => remove(t)} />
      {/each}
    </div>
  {:else if mine.saved.length === 0}
    <section class="panel"><Empty icon="teams" title="Aucune équipe enregistrée" text={mine.seen.length ? "Compose une équipe, ou garde une de celles que tu as déjà jouées, juste en dessous." : "Compose ta première équipe avec tes personnages."}>
      <button class="primary" onclick={() => (editing = blank())}><Icon name="plus" />Nouvelle équipe</button>
    </Empty></section>
  {:else}
    <p class="dim">Aucune équipe enregistrée ne correspond.</p>
  {/if}

  {#if seen.length}
    <section class="panel stack played">
      <div><h2>Déjà jouées</h2><p class="small dim">Lues dans tes résultats de fin de jeu ou pendant que tu explores. Garde celles que tu veux retrouver au-dessus.</p></div>
      <ul>
        {#each all ? seen : seen.slice(0, SHOWN) as t (t.key)}
          <li class="row">
            <Team ids={t.characters} size={44} names />
            <span class="grow"></span>
            <span class="small dim">{t.mode ? `${endgameNames[t.mode]}, ` : "vue "}{ago(t.at)}</span>
            <span class="row tools">
              <button onclick={() => (editing = blank({ characters: t.characters }))}><Icon name="save" size={16} />Garder</button>
              <ShareButton iconOnly ghost label="Partager cette équipe" make={() => fromTeam(t.characters)} />
              {#if t.lineup}<button class="ghost icon-only" title="Oublier" aria-label="Oublier cette équipe" onclick={() => forget(t)}><Icon name="delete" size={16} /></button>{/if}
            </span>
          </li>
        {/each}
      </ul>
      {#if seen.length > SHOWN}<button class="ghost more" onclick={() => (all = !all)}>{all ? "Montrer moins" : `Tout montrer (${seen.length})`}</button>{/if}
    </section>
  {/if}
{/if}

{#if editing}{#key editing}<TeamEditor team={editing} owned={characters} onsave={(t) => save(t)} onclose={() => (editing = null)} />{/key}{/if}

<style>
  .filter { margin-bottom: var(--s4); }
  .teams { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 430px), 1fr)); gap: var(--s4); }
  .played { margin-top: var(--s4); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s3); }
  .tools { gap: var(--s1); flex-wrap: nowrap; }
  .more { align-self: center; }
</style>
