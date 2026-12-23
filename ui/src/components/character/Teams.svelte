<script lang="ts">
  // Équipes de référence, puis celles que le joueur a vraiment jouées.
  import { api, type OwnedCharacter, type SeenLineup } from "../../lib/api";
  import { app, catalogue } from "../../lib/store.svelte";
  import { ago, gendered } from "../../lib/format";
  import { nameOf } from "../../lib/kits";
  import Empty from "../Empty.svelte";
  import GameImage from "../GameImage.svelte";
  import Team from "../Team.svelte";
  import Partners from "./Partners.svelte";

  let { id, characters }: { id: number; characters: OwnedCharacter[] } = $props();
  let lineups = $state.raw<SeenLineup[]>([]);
  const data = $derived(catalogue.kits.get(id));
  const owned = $derived(new Set(characters.map((c) => c.character_id)));
  // Les équipes déjà possibles avec le compte passent devant.
  const teams = $derived(
    (data?.teams ?? [])
      .map((members) => ({ members, missing: members.filter((m) => !owned.has(m.id)).length }))
      .sort((a, b) => (owned.size ? Number(a.missing > 0) - Number(b.missing > 0) : 0)),
  );

  $effect(() => {
    void app.revision;
    const acc = app.account;
    let stale = false;
    if (acc) void app.run(() => api.lineups(acc.id)).then((r) => !stale && r && (lineups = r.filter((l) => l.characters.includes(id)).slice(0, 6)));
    return () => (stale = true);
  });
</script>

<div class="stack all">
  {#if data?.review}<section class="panel stack"><h2>Avec qui le jouer</h2><p class="long">{data.review.team}</p>{#if !teams.length}<Partners text={data.review.team} self={id} />{/if}</section>{/if}

  {#if teams.length}
    <div class="teams">
      {#each teams as { members, missing }, i}
        <section class="panel stack">
          <div class="row"><h2 class="grow">Équipe {i + 1}</h2>
            {#if owned.size}<span class="tag" class:ok={!missing}>{missing ? `${4 - missing} sur 4 enregistrés` : "Tu les as tous"}</span>{/if}
          </div>
          <ul>
            {#each members as m (m.id)}
              {@const c = catalogue.characters.get(m.id)}
              {@const cone = catalogue.lightCones.get(m.cone)}
              <li>
                <button class="ghost" disabled={m.id === id} onclick={() => app.go("character", { id: String(m.id), tab: "build" })}>
                  <span class="face q{c?.rarity}" class:absent={owned.size > 0 && !owned.has(m.id)}><GameImage path={c?.icon ?? ""} alt="" size={58} round bare /></span>
                  <span class="who">
                    <strong>{nameOf(m.id)}</strong>
                    <span class="small dim">{catalogue.kits.get(m.id)?.review?.role ?? ""}</span>
                    {#if cone}<span class="small cone"><GameImage path={cone.icon} alt="" size={20} bare />{gendered(cone.name)}</span>{/if}
                  </span>
                </button>
              </li>
            {/each}
          </ul>
        </section>
      {/each}
    </div>
    <p class="small dim">Équipes utilisées par Fribbels hsr-optimizer pour ses calculs. Elles sont souvent très investies : vois-les comme un idéal, et remplace un absent par quelqu'un du même rôle.</p>
  {:else if !data?.review}
    <Empty icon="characters" title="Pas encore d'équipe conseillée" />
  {/if}

  {#if lineups.length}
    <section class="panel stack">
      <h2>Tes équipes avec ce personnage</h2>
      {#each lineups as l (l.id)}
        <div class="row played"><span class="grow"><Team ids={l.characters} size={40} names /></span><span class="small dim">vue {ago(l.last_at)}</span></div>
      {/each}
    </section>
  {/if}
</div>

<style>
  .all { gap: var(--s4); }
  .long { max-width: 74ch; }
  .teams { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 420px), 1fr)); gap: var(--s4); }
  ul { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: var(--s1); }
  li button { width: 100%; justify-content: flex-start; gap: var(--s3); padding: var(--s2); text-align: left; border-radius: var(--radius-s); font-weight: 400; }
  li button:disabled { opacity: 1; cursor: default; }
  .who { display: flex; flex-direction: column; min-width: 0; line-height: 1.3; }
  strong { font-weight: 600; }
  .cone { display: flex; align-items: center; gap: 4px; }
  .face { line-height: 0; border-radius: 50%; background: var(--fill-strong); box-shadow: 0 0 0 2px var(--rare); flex: none; }
  .face.absent { opacity: 0.45; }
  .q5 { --rare: var(--r5); }
  .q4 { --rare: var(--r4); }
</style>
