<script lang="ts">
  // Réglage d'un objectif : kit visé, ou niveaux à la main.
  import { catalogue } from "../../lib/store.svelte";
  import { gendered } from "../../lib/format";
  import { farm, goalFrom, type FarmGoal } from "../../lib/farm.svelte";
  import { nameOf, tiers } from "../../lib/kits";
  import type { Tier } from "../../lib/types";
  import Modal from "../Modal.svelte";
  import Segmented from "../Segmented.svelte";
  import Switch from "../Switch.svelte";

  let { goal, onclose }: { goal: FarmGoal; onclose: () => void } = $props();
  const g = $derived(farm.saved.goals.find((x) => x.id === goal.id) ?? goal);
  const worn = $derived(farm.owned(g.id)?.light_cone?.id ?? 0);
  const cones = $derived([...new Set([worn, g.cone, ...(catalogue.kits.get(g.id)?.kits ?? []).flatMap((k) => k.cones)])].filter(Boolean));
  const options = $derived([...tiers.map((t) => ({ id: t.id as Tier | "custom", label: t.name })), { id: "custom" as const, label: "Sur mesure" }]);

  const custom = (p: Partial<FarmGoal>) => farm.edit({ ...g, ...p, tier: "custom" });
  const value = (e: Event) => Number((e.currentTarget as HTMLInputElement | HTMLSelectElement).value);
  function pick(t: Tier | "custom") {
    farm.edit(t === "custom" ? { ...g, tier: t } : { ...goalFrom(g.id, t, undefined, g.cone), bonuses: g.bonuses });
  }
</script>

<Modal title="Objectif de {nameOf(g.id)}" {onclose}>
  <Segmented label="Kit visé" value={g.tier} {options} onchange={pick} />
  <div class="grid" style:--min="150px">
    <label class="field"><span>Niveau du personnage</span><select value={g.level} onchange={(e) => custom({ level: value(e) })}>{#each [40, 50, 60, 70, 80] as n (n)}<option value={n}>{n}</option>{/each}</select></label>
    <label class="field"><span>Attaque normale</span><select value={g.basic} onchange={(e) => custom({ basic: value(e) })}>{#each [1, 2, 3, 4, 5, 6] as n (n)}<option value={n}>{n}</option>{/each}</select></label>
    <label class="field"><span>Autres compétences</span><select value={g.skills} onchange={(e) => custom({ skills: value(e) })}>{#each [1, 2, 3, 4, 5, 6, 7, 8, 9, 10] as n (n)}<option value={n}>{n}</option>{/each}</select></label>
  </div>
  <Switch checked={g.bonuses} label="Bonus de traces" hint="Capacités et petits bonus de stats. Coupe-le s'ils sont déjà débloqués." onchange={(v) => farm.edit({ ...g, bonuses: v })} />
  <div class="grid" style:--min="150px">
    <label class="field cone"><span>Cône de lumière à monter</span>
      <select value={g.cone} onchange={(e) => farm.edit({ ...g, cone: value(e) })}>
        <option value={0}>Aucun</option>
        {#each cones as id (id)}<option value={id}>{gendered(catalogue.lightCones.get(id)?.name ?? `Cône ${id}`)}{id === worn ? " (porté)" : ""}</option>{/each}
      </select>
    </label>
    {#if g.cone}<label class="field"><span>Niveau du cône</span><select value={g.coneLevel} onchange={(e) => custom({ coneLevel: value(e) })}>{#each [40, 50, 60, 70, 80] as n (n)}<option value={n}>{n}</option>{/each}</select></label>{/if}
  </div>
  <p class="small dim">Si le personnage dépasse déjà un de ces niveaux, rien n'est compté pour lui. Un cône non porté est compté depuis le niveau 1.</p>
  <div class="row end"><button class="primary" onclick={onclose}>Terminé</button></div>
</Modal>

<style>
  .cone { grid-column: span 2; }
  .end { justify-content: flex-end; }
</style>
