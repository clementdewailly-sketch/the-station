<script lang="ts">
  // Le plan de tirages : objectifs dans l'ordre, chances, stock et rentrées.
  import { app, catalogue } from "../../lib/store.svelte";
  import { ago, date, int } from "../../lib/format";
  import { chance, itemInfo, mood, now, warps, type Goal } from "../../lib/warps.svelte";
  import AnimatedNumber from "../AnimatedNumber.svelte";
  import Empty from "../Empty.svelte";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import Meter from "../Meter.svelte";
  import Segmented from "../Segmented.svelte";
  import Switch from "../Switch.svelte";
  import Term from "../Term.svelte";
  import GoalPicker from "./GoalPicker.svelte";

  let { jadesLeft }: { /** Jades encore à gagner avec les succès. */ jadesLeft: number } = $props();
  let picking = $state(false);

  const plan = $derived(warps.plan);
  const counters = $derived(warps.counters);
  const odds = $derived(warps.odds && warps.odds.goals.length === plan.goals.length ? warps.odds : null);
  const last = $derived(plan.goals.length ? Math.max(...plan.goals.map((g) => g.until)) : now() + 42 * 86400);
  const budget = $derived(warps.budget(last, true));
  const today = $derived(warps.budget(now()).warps);
  const gifts = $derived((catalogue.suivi?.income ?? []).filter((g) => g.until > now()));
  const kinds = [["character", "Personnage", 89], ["light_cone", "Cône de lumière", 79]] as const;

  const value = (e: Event) => Number((e.currentTarget as HTMLInputElement).value);
  const setCounter = (kind: "character" | "light_cone", p: { pity?: number; guaranteed?: boolean }) =>
    warps.change({ fromHistory: false, counters: { ...counters, [kind]: { ...counters[kind], ...p } } });

  const maxCopies = (g: Goal) => (g.kind === "character" ? 7 : 5);
  const what = (g: Goal) => {
    if (g.kind === "character") return g.copies > 1 ? `${g.copies} exemplaires` : "Un exemplaire";
    return g.copies > 1 ? `${g.copies} exemplaires du cône` : "Cône de lumière";
  };
  const isoDay = (s: number) => {
    const d = new Date(s * 1000);
    return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
  };
  function setDate(g: Goal, e: Event) {
    const t = Date.parse(`${(e.currentTarget as HTMLInputElement).value}T12:00:00`) / 1000;
    if (t > now()) warps.edit(g.id, { until: t });
  }
</script>

<div class="cols">
  <section class="stack">
    <div class="row">
      <h2 class="grow">Tes objectifs</h2>
      {#if plan.goals.length}<button onclick={() => (picking = true)}><Icon name="plus" size={16} />Ajouter</button>{/if}
    </div>

    {#if !plan.goals.length}
      <div class="panel">
        <Empty icon="target" title="Aucun objectif" text="Choisis les personnages et les cônes que tu vises : l'app calcule tes chances, bannière par bannière.">
          <button class="primary" onclick={() => (picking = true)}>Choisir un objectif</button>
        </Empty>
      </div>
    {:else}
      <ol class="goals">
        {#each plan.goals as g, i (g.id)}
          {@const it = itemInfo(g.item)}
          {@const o = odds?.goals[i]}
          {@const m = o && mood(o.chance)}
          <li class="panel goal">
            <div class="moves">
              <button class="ghost icon-only" disabled={!warps.movable(i, -1)} aria-label="Tirer {it.name} plus tôt" title="Plus tôt" onclick={() => warps.move(i, -1)}><Icon name="up" size={16} /></button>
              <b class="num dim">{i + 1}</b>
              <button class="ghost icon-only" disabled={!warps.movable(i, 1)} aria-label="Tirer {it.name} plus tard" title="Plus tard" onclick={() => warps.move(i, 1)}><Icon name="down" size={16} /></button>
            </div>
            <GameImage path={it.icon} alt={it.name} size={64} round={!it.cone} />
            <div class="what">
              <h3>{it.name}</h3>
              <span class="small dim">
                {what(g)},
                {#if g.dated}{g.begin > now() ? `du ${date(g.begin)} au ${date(g.until)}` : `jusqu'au ${date(g.until)}`}{:else}<label class="day">pas de bannière datée, d'ici le <input type="date" min={isoDay(now() + 86400)} value={isoDay(g.until)} aria-label="Date visée pour {it.name}" onchange={(e) => setDate(g, e)} /></label>{/if}
              </span>
              <div class="row copies">
                <button class="icon-only" disabled={g.copies <= 1} aria-label="Un exemplaire de moins de {it.name}" onclick={() => warps.edit(g.id, { copies: g.copies - 1 })}><Icon name="minus" size={14} /></button>
                <span class="num">× {g.copies}</span>
                <button class="icon-only" disabled={g.copies >= maxCopies(g)} aria-label="Un exemplaire de plus de {it.name}" onclick={() => warps.edit(g.id, { copies: g.copies + 1 })}><Icon name="plus" size={14} /></button>
              </div>
            </div>
            <div class="odds">
              {#if o && m}
                <div class="row line"><span class="big-num">{chance(o.chance)}</span><span class="tag {m.tone}">{m.text}</span></div>
                <Meter value={o.chance * 100} label="Chance d'obtenir {it.name}" />
                <p class="small dim">
                  {#if plan.goals.length > 1 && o.alone - o.chance > 0.02}{chance(o.alone)} en ne visant que ça.{" "}{/if}Compte <span class="num">{o.half}</span> sauts une fois sur deux, <span class="num">{o.most}</span> neuf fois sur dix, <span class="num">{o.worst}</span> au pire.
                </p>
              {:else}<span class="dim small">Calcul…</span>{/if}
            </div>
            <button class="ghost icon-only" aria-label="Retirer {it.name}" title="Retirer" onclick={() => warps.remove(g.id)}><Icon name="close" size={16} /></button>
          </li>
        {/each}
      </ol>
      {#if odds && plan.goals.length > 1}
        <p class="notice">Tout obtenir : <strong>{chance(odds.all)}</strong>.{#if odds.left > 0}{" "}Une fois sur deux, il te restera au moins <strong class="num">{odds.left}</strong> sauts à la fin.{/if}</p>
      {/if}
      <p class="small dim">
        Le plan tire dans cet ordre, chaque objectif jusqu'à l'obtenir ou jusqu'à la fin de sa bannière. La pitié et la garantie passent à la bannière suivante du même type.
      </p>
    {/if}
  </section>

  <aside class="stack">
    <section class="panel stack">
      <div class="row"><h2 class="grow">Ton stock</h2>{#if plan.stockAt}<span class="small dim">saisi {ago(plan.stockAt)}</span>{/if}</div>
      <div class="two">
        <label class="field"><span><Term word="Jades" /></span><input type="number" min="0" inputmode="numeric" value={plan.jades} onchange={(e) => warps.change({ jades: value(e) })} /></label>
        <label class="field"><span><Term word="Pass spéciaux" /></span><input type="number" min="0" inputmode="numeric" value={plan.passes} onchange={(e) => warps.change({ passes: value(e) })} /></label>
      </div>
      <p><span class="big-num"><AnimatedNumber value={today} /></span> <span class="dim">sauts aujourd'hui</span></p>
    </section>

    <section class="panel stack">
      <h2>Compteurs</h2>
      {#if warps.hasHistory}
        <Segmented label="Origine des compteurs" value={plan.fromHistory} options={[{ id: true, label: "Historique" }, { id: false, label: "À la main" }]} onchange={(v) => warps.change(v ? { fromHistory: true } : { fromHistory: false, counters })} />
      {/if}
      {#each kinds as [kind, name, max] (kind)}
        <div class="counter">
          <strong>{name}</strong>
          <label class="field"><span><Term word="Pitié" /></span><input type="number" min="0" {max} inputmode="numeric" value={counters[kind].pity} aria-label="Pitié, {name}" onchange={(e) => setCounter(kind, { pity: value(e) })} /></label>
          <label class="sure"><input type="checkbox" checked={counters[kind].guaranteed} onchange={(e) => setCounter(kind, { guaranteed: e.currentTarget.checked })} />Garanti</label>
        </div>
      {/each}
      {#if !warps.hasHistory}<p class="small dim">En jeu, ouvre l'historique de la bannière et compte les sauts depuis ton dernier 5★. Un historique importé ou ton compte HoYoLAB les remplit tout seul.</p>{/if}
    </section>

    <section class="panel stack">
      <h2>Rentrées prévues</h2>
      <Switch checked={plan.daily} label="Entraînement quotidien" hint="60 jades par jour" onchange={(v) => warps.change({ daily: v })} />
      <Switch checked={plan.supply} label="Pass d'approvisionnement" hint="90 jades par jour, payant" onchange={(v) => warps.change({ supply: v })} />
      <Switch checked={plan.shop} label="Boutique des Braises" hint="5 pass spéciaux par mois" onchange={(v) => warps.change({ shop: v })} />
      <div class="two">
        <label class="field"><span>Univers, par semaine</span><input type="number" min="0" step="25" value={plan.weekly} onchange={(e) => warps.change({ weekly: value(e) })} /></label>
        <label class="field"><span>Fin de jeu, par semaine</span><input type="number" min="0" step="50" value={plan.endgame} onchange={(e) => warps.change({ endgame: value(e) })} /></label>
      </div>
      {#each gifts as g (g.id)}
        <Switch checked={!plan.received.includes(g.id)} label={g.name} hint="{[g.jades ? `${int(g.jades)} jades` : '', g.passes ? `${g.passes} sauts` : ''].filter(Boolean).join(' et ')}, à décocher une fois reçu" onchange={(v) => warps.change({ received: v ? plan.received.filter((x) => x !== g.id) : [...plan.received, g.id] })} />
      {/each}
      <div class="total fill">
        <p><strong class="num">{int(budget.warps)} sauts</strong> d'ici le {date(last)}</p>
        <ul class="small dim">
          {#each budget.lines as l (l.name)}<li class="row"><span class="grow">{l.name}</span><span class="num">{[l.jades ? `${int(l.jades)} jades` : "", l.passes ? `${l.passes} sauts` : ""].filter(Boolean).join(" + ")}</span></li>{/each}
        </ul>
      </div>
      <p class="small dim">Les montants par semaine sont des estimations : ajuste-les à ce que tu gagnes vraiment.</p>
      {#if jadesLeft}
        <button class="ghost tip" onclick={() => app.go("achievements")}><Icon name="achievements" size={16} />{int(jadesLeft)} jades t'attendent encore dans les succès<Icon name="right" size={16} /></button>
      {/if}
    </section>
  </aside>
</div>

{#if picking}<GoalPicker onclose={() => (picking = false)} />{/if}

<style>
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) minmax(280px, 360px); gap: var(--s5); align-items: start; }
  .goals { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s3); }
  .goal { display: grid; grid-template-columns: auto auto minmax(150px, 1fr) minmax(200px, 1.2fr) auto; gap: var(--s4); align-items: center; }
  .moves { display: flex; flex-direction: column; align-items: center; }
  .moves button { min-height: 1.6rem; width: 1.9rem; }
  .what { display: flex; flex-direction: column; gap: var(--s1); min-width: 0; }
  .copies { gap: var(--s2); }
  .copies button { width: 1.8rem; min-height: 1.8rem; }
  .odds { display: flex; flex-direction: column; gap: var(--s2); }
  .odds .big-num { font-size: 2rem; white-space: nowrap; }
  .day { flex-wrap: wrap; }
  .day input { min-height: 1.9rem; padding: 2px var(--s2); }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: var(--s3); align-items: end; }
  .two input { width: 100%; }
  .counter { display: grid; grid-template-columns: minmax(0, 1fr) 5.5rem auto; gap: var(--s3); align-items: end; }
  .counter strong { font-weight: 500; align-self: center; }
  .sure { min-height: 2.25rem; }
  .total ul { list-style: none; margin: var(--s2) 0 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  .total li { flex-wrap: nowrap; }
  .total .num { white-space: nowrap; }
  .tip { justify-content: flex-start; text-align: left; border-radius: var(--radius-s); }
  @media (max-width: 1180px) {
    .cols { grid-template-columns: minmax(0, 1fr); }
    .goal { grid-template-columns: auto auto minmax(0, 1fr) auto; }
    .odds { grid-column: 1 / -1; grid-row: 2; }
  }
</style>
