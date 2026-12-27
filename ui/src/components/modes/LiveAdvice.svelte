<script lang="ts">
  // Conseils de la partie en cours, du plus pressé au plus lointain.
  import type { Verdict } from "../../lib/live";
  import { live, waiting } from "../../lib/live.svelte";
  import { unitName } from "../../lib/modes.svelte";
  import Icon from "../Icon.svelte";
  import UnitFace from "./UnitFace.svelte";

  const board = $derived(live.state.board);
  const advice = $derived(live.advice);
  const verdicts: Record<Verdict, string> = { buy: "Prends", maybe: "Peut-être", skip: "Laisse", poor: "Trop cher", other: "À toi de voir", empty: "" };
  const icons = { level: "up", refresh: "refresh", save: "currency", unknown: "info" } as const;
  const [aim, others] = $derived([advice?.aims[0], advice?.aims.slice(1) ?? []]);
  const unread = $derived(board?.units.filter((u) => u.unit === null).length ?? 0);
</script>

{#if !board || !advice}
  <p class="wait" role="status">{waiting()}</p>
{:else}
  <div class="stack all">
    <p class="facts num dim">
      {#if board.phase}<span title="Plan et nœud">{board.phase[0]}-{board.phase[1]}</span>{/if}
      {#if board.level !== null}<span>Niv. {board.level}</span>{/if}
      <span><Icon name="currency" size={13} /> {board.gold ?? "?"}</span>
      {#if board.health !== null}<span><Icon name="heart" size={13} /> {board.health}</span>{/if}
    </p>

    {#each advice.todo as t (t)}<p class="notice">{t}</p>{/each}

    <section class="move {advice.economy.action}">
      <Icon name={icons[advice.economy.action]} size={20} />
      <div><strong>{advice.economy.title}</strong><p class="small">{advice.economy.detail}</p></div>
    </section>

    <section>
      <h3>Boutique</h3>
      {#if advice.cards.length}
        <ul class="cards">
          {#each advice.cards as c, i (i)}
            {#if c.verdict !== "empty"}
              <li class={c.verdict}>
                {#if c.unit}<UnitFace unit={c.unit} size={34} />{:else}<span class="thing"><Icon name="curio" size={18} /></span>{/if}
                <span class="who"><strong>{c.name}</strong><span class="small dim">{c.reason}</span></span>
                <span class="verdict">{verdicts[c.verdict]}</span>
              </li>
            {/if}
          {/each}
        </ul>
      {:else}
        <p class="small dim">Ouvre la boutique du jeu pour savoir quelles cartes prendre.</p>
      {/if}
    </section>

    {#if aim}
      <section>
        <h3>Synergie à viser</h3>
        <p><strong class="aim">{aim.bond.name}</strong>{#if aim.bond.en}{" "}<span class="small dim" lang="en">({aim.bond.en})</span>{/if} <span class="num">{aim.count}/{aim.at}</span>
          {#if live.pinned === aim.bond.id}<button class="link small" onclick={() => (live.pinned = null)}>Revenir au choix de l'app</button>{/if}
        </p>
        {#if aim.ready.length}<p class="small">En réserve : {aim.ready.map(unitName).join(", ")}.</p>{/if}
        {#if aim.need}
          <p class="small dim">Il en manque {aim.need}, parmi :</p>
          <div class="faces">{#each aim.missing.slice(0, 6) as u (u.id)}<span class="face"><UnitFace unit={u} size={32} /> <span class="small">{unitName(u)}</span></span>{/each}</div>
        {/if}
        {#if others.length}
          <div class="row others">
            <span class="small dim">Ou plutôt</span>
            {#each others as o (o.bond.id)}<button class="tag" title={o.bond.en ?? o.bond.name} onclick={() => (live.pinned = o.bond.id)}>{o.bond.name} <span class="num">{o.count}/{o.at}</span></button>{/each}
          </div>
        {/if}
      </section>
    {/if}

    {#if unread}<p class="small dim">{unread} portrait{unread > 1 ? "s" : ""} pas reconnu{unread > 1 ? "s" : ""} : l'aide n'en tient pas compte.</p>{/if}
  </div>
{/if}

<style>
  .all { gap: var(--s3); }
  .wait { padding: var(--s4) 0; text-align: center; color: var(--text-dim); }
  .facts { display: flex; gap: var(--s3); flex-wrap: wrap; }
  .facts span { display: inline-flex; align-items: center; gap: 4px; }
  h3 { font-size: 0.95rem; margin-bottom: var(--s2); }
  .move { display: flex; gap: var(--s3); align-items: flex-start; padding: var(--s3); border-radius: var(--radius-s); corner-shape: var(--corner); background: color-mix(in srgb, var(--accent) 14%, transparent); }
  .move > :global(svg) { color: var(--accent); margin-top: 2px; }
  .move.save, .move.unknown { background: var(--fill); }
  .cards { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s2); }
  .cards li { display: flex; align-items: center; gap: var(--s3); }
  .who { flex: 1; min-width: 0; display: flex; flex-direction: column; line-height: 1.25; }
  .verdict { font-weight: 600; font-size: 0.875rem; color: var(--text-dim); white-space: nowrap; }
  .buy .verdict { color: var(--ok); }
  .maybe .verdict { color: var(--accent); }
  .skip { opacity: 0.6; }
  .thing { display: grid; place-items: center; width: 38px; height: 38px; border-radius: 50%; background: var(--fill); }
  .aim { color: var(--accent); }
  .faces { display: flex; flex-wrap: wrap; gap: var(--s3); margin-top: var(--s2); }
  .face { display: inline-flex; align-items: center; gap: var(--s2); }
  .others { gap: var(--s2); margin-top: var(--s3); }
  .others button { min-height: 0; border: none; font-weight: 500; }
  .link { min-height: 0; padding: 0; border: none; background: none; color: var(--accent); text-decoration: underline; }
</style>
