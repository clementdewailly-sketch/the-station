<script lang="ts">
  // Une équipe enregistrée : ses membres, où en est leur équipement, et quoi en faire.
  import type { EndgameRun, OwnedCharacter, SavedTeam } from "../../lib/api";
  import { app, catalogue } from "../../lib/store.svelte";
  import { ago, characterName, eidolonShort, endgameNames, runOutcome } from "../../lib/format";
  import { teamName } from "../../lib/my-teams";
  import { sameAs } from "../../lib/teams";
  import { fromTeam } from "../../lib/share/make";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import Meter from "../Meter.svelte";
  import ShareButton from "../share/ShareButton.svelte";

  let { team, owned, progress, run, onfavorite, onedit, oncopy, ondelete }: {
    team: SavedTeam;
    owned: Map<number, OwnedCharacter>;
    /** Progression de chaque personnage vers son kit recommandé. */
    progress: Map<number, number>;
    /** Dernier défi joué avec cette équipe. */
    run?: EndgameRun;
    onfavorite: () => void;
    onedit: () => void;
    oncopy: () => void;
    ondelete: () => void;
  } = $props();

  const name = $derived(teamName(team));
  const members = $derived(
    team.characters.map((id) => ({ id, c: catalogue.characters.get(id), own: owned.get(sameAs(id)), done: progress.get(sameAs(id)) })),
  );
  // Le membre le moins avancé, s'il l'est nettement moins que son kit.
  const weakest = $derived(members.filter((m) => m.done !== undefined && m.done < 80).sort((a, b) => a.done! - b.done!)[0]);
</script>

<section class="panel card">
  <header>
    <div class="grow title">
      <h2>{name}</h2>
      <p class="small dim">{team.game_slot ? `Emplacement ${team.game_slot} du jeu, lu ${ago(team.updated_at)}` : "Composée dans l'app"}</p>
    </div>
    <button class="ghost icon-only star" aria-pressed={team.favorite} title={team.favorite ? "Retirer des favorites" : "Mettre en favorite"} aria-label="Favorite : {name}" onclick={onfavorite}><Icon name="star" size={18} /></button>
  </header>

  <ul>
    {#each members as m (m.id)}
      <li>
        <button class="ghost" onclick={() => app.go("character", { id: String(m.id) })}>
          <span class="face q{m.c?.rarity}" class:absent={!m.own}><GameImage path={m.c?.icon ?? ""} alt="" size={64} round bare /></span>
          <strong>{characterName(m.c)}</strong>
          <span class="small dim num">{m.own ? `Niv. ${m.own.level}, ${eidolonShort(m.own)}` : "Pas dans l'app"}</span>
          {#if m.done !== undefined}<span class="kit" title="Progression vers le kit recommandé : {Math.floor(m.done)} %"><Meter value={m.done} label="Progression de {characterName(m.c)} vers son kit" thin /></span>{/if}
        </button>
      </li>
    {/each}
    {#each { length: 4 - members.length } as _, i (i)}<li class="hole" aria-hidden="true"><span></span></li>{/each}
  </ul>

  {#if team.note}<p class="note">{team.note}</p>{/if}
  {#if run || weakest}
    <p class="small dim">
      {#if run}Dernier défi : {endgameNames[run.mode]}, {runOutcome(run) === "–" ? (run.success ? "réussi" : "échec") : runOutcome(run)}, {ago(run.at)}.{/if}
      {#if weakest}À équiper en premier : <button class="link" onclick={() => app.go("character", { id: String(weakest.id), tab: "build" })}>{characterName(weakest.c)}</button>, à {Math.floor(weakest.done!)} % de son kit.{/if}
    </p>
  {/if}

  <footer>
    <button onclick={() => app.go("simulation", { team: team.characters.join() })}><Icon name="simulation" size={16} />Simuler</button>
    <button class="ghost" onclick={onedit}><Icon name="edit" size={16} />Modifier</button>
    <span class="grow"></span>
    <ShareButton iconOnly ghost label="Partager cette équipe" make={() => fromTeam(team.characters)} />
    <button class="ghost icon-only" title="Dupliquer" aria-label="Dupliquer {name}" onclick={oncopy}><Icon name="copy" size={16} /></button>
    <button class="ghost icon-only" title="Supprimer" aria-label="Supprimer {name}" onclick={ondelete}><Icon name="delete" size={16} /></button>
  </footer>
</section>

<style>
  .card { display: flex; flex-direction: column; gap: var(--s3); }
  header, footer { display: flex; align-items: center; gap: var(--s2); }
  header { align-items: flex-start; }
  footer { margin-top: auto; }
  .title { min-width: 0; }
  h2 { overflow-wrap: anywhere; }
  .star { color: var(--text-dim); }
  .star[aria-pressed="true"] { color: var(--accent); }
  .star[aria-pressed="true"] :global(svg) { fill: currentColor; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: var(--s1); }
  li button { width: 100%; height: 100%; flex-direction: column; justify-content: flex-start; gap: 2px; padding: var(--s2) var(--s1); border-radius: var(--radius-s); font-weight: 400; text-align: center; }
  strong { font-weight: 600; line-height: 1.2; margin-top: var(--s1); max-width: 100%; overflow-wrap: break-word; }
  .kit { width: min(64px, 100%); margin-top: 4px; }
  .face { line-height: 0; border-radius: 50%; background: var(--fill-strong); box-shadow: 0 0 0 2px var(--rare); }
  .face.absent { opacity: 0.45; }
  .q5 { --rare: var(--r5); }
  .q4 { --rare: var(--r4); }
  .hole { display: flex; justify-content: center; padding-top: var(--s2); }
  .hole span { width: 64px; height: 64px; border-radius: 50%; border: 1px dashed var(--line); }
  .note { white-space: pre-line; overflow-wrap: anywhere; }
  @media (max-width: 700px) { footer { gap: 0; } footer button:not(:global(.icon-only)) { padding-inline: var(--s3); } }
  .link { display: inline; min-height: 0; padding: 0; background: none; font-size: inherit; color: var(--accent); text-decoration: underline; text-underline-offset: 3px; }
</style>
