<script lang="ts">
  // Défi de la semaine de l'Univers parallèle et saison des Guerres des monnaies.
  import type { HomeData } from "../../lib/home";
  import { nextWeek, weeksUntil } from "../../lib/modes";
  import { left, modes, offset } from "../../lib/modes.svelte";
  import { app, catalogue } from "../../lib/store.svelte";
  import { gendered, plural } from "../../lib/format";
  import GameImage from "../GameImage.svelte";
  import Meter from "../Meter.svelte";

  let { size }: { data: HomeData; size: number } = $props();
  $effect(() => {
    void app.revision;
    void app.account?.id;
    void modes.load();
    void modes.logs.universe.load();
    void modes.logs.currency.load();
  });
  const now = Date.now() / 1000;
  const week = $derived(modes.pack && weeksUntil(modes.pack.universe.weeks, now, offset()).current);
  const boss = $derived(week?.planes.at(-1)?.length === 1 ? week.planes.at(-1)![0] : null);
  const done = $derived(modes.logs.universe.of<{ weekly?: string; week?: string }>("goal").some((e) => e.data.weekly === "challenge" && e.data.week === week?.begin));
  const progress = (mode: "universe" | "currency") => {
    const all = modes.pack![mode].goals.flatMap((g) => g.goals.map((x) => x.id));
    const reached = new Set(modes.logs[mode].of<{ goal?: number }>("goal").map((e) => e.data.goal));
    return { done: all.filter((id) => reached.has(id)).length, all: all.length };
  };
</script>

{#if modes.pack}
  <ul class:wide={size > 1}>
    <li>
      <button class="ghost" onclick={() => app.go("universe")}>
        <span class="row head"><strong class="grow">Univers parallèle</strong><span class="small dim">{done ? "défi terminé" : `encore ${left(nextWeek(now, offset()), now)}`}</span></span>
        {#if boss}
          <span class="row small"><span class="grow name dim" title={gendered(boss.name)}>{gendered(boss.name)}</span>{#each boss.weak as e (e)}<GameImage path={catalogue.elements.get(e)?.icon ?? ""} alt={catalogue.elements.get(e)?.name ?? ""} size={18} bare />{/each}</span>
        {:else}<span class="small dim">Équations, bénédictions et masques</span>{/if}
        {@render goals("universe")}
      </button>
    </li>
    <li>
      <button class="ghost" onclick={() => app.go("currency")}>
        <span class="row head"><strong class="grow">Guerres des monnaies</strong><span class="small dim">saison {modes.pack.currency.season}</span></span>
        <span class="small dim">Composer une équipe, synergies</span>
        {@render goals("currency")}
      </button>
    </li>
  </ul>
{:else if modes.error}<p class="dim">{modes.error}</p>{/if}

{#snippet goals(mode: "universe" | "currency")}
  {@const p = progress(mode)}
  {#if p.done}<Meter value={(p.done / p.all) * 100} label="Objectifs de la saison" thin /><span class="small dim num">{plural(p.done, "objectif")} sur {p.all}</span>{/if}
{/snippet}

<style>
  ul { list-style: none; margin: 0 calc(var(--s2) * -1); padding: 0; display: grid; gap: var(--s2); }
  .wide { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  button { width: 100%; height: 100%; flex-direction: column; align-items: stretch; justify-content: flex-start; text-align: left; gap: 6px; padding: var(--s2); border-radius: var(--radius-s); font-weight: 400; }
  .row { gap: var(--s1); flex-wrap: nowrap; }
  .head { gap: var(--s2); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  strong { font-weight: 600; }
  @media (max-width: 760px) { .wide { grid-template-columns: 1fr; } }
</style>
