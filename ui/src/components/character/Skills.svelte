<script lang="ts">
  // Compétences avec leurs valeurs, au niveau choisi.
  import type { OwnedCharacter } from "../../lib/api";
  import { catalogue } from "../../lib/store.svelte";
  import { gendered } from "../../lib/format";
  import { boost, skillCaps, skillGroups } from "../../lib/sheets";
  import { effectRows } from "../../lib/effects";
  import { sheetParams, type KitLine } from "../../lib/reference";
  import type { Skill, Variant } from "../../lib/types";
  import GameImage from "../GameImage.svelte";
  import Segmented from "../Segmented.svelte";
  import EffectLines from "./EffectLines.svelte";
  import GameText from "./GameText.svelte";

  let { variant, owned, lines }: { variant: Variant; owned?: OwnedCharacter; /** Effets lus dans les scripts du jeu. */ lines?: KitLine[] } = $props();
  type Preset = "start" | "max" | "eidolons" | "mine" | "";

  const mine = $derived(new Map((owned?.traces ?? []).map(([id, n]) => [id % 1000, n])));
  const known = $derived(variant.skills.some((s) => mine.has(s.point % 1000)));
  let choice = $state<Preset | null>(null);
  const preset = $derived<Preset>(choice ?? (known ? "mine" : "max"));
  /** Niveaux réglés à la main, par trace. */
  let custom = $state<Record<number, number>>({});

  const groups = $derived(skillGroups(variant));
  const options = $derived([
    ...(known ? [{ id: "mine" as Preset, label: "Mes niveaux" }] : []),
    { id: "start" as Preset, label: "Niveau 1" },
    { id: "max" as Preset, label: "Maximum" },
    { id: "eidolons" as Preset, label: "Avec eidolons" },
  ]);

  function levelOf(s: Skill): number {
    const caps = skillCaps(variant, s);
    if (custom[s.point]) return Math.min(custom[s.point], caps.full);
    if (preset === "start") return 1;
    if (preset === "eidolons") return caps.full;
    if (preset === "mine") return Math.min((mine.get(s.point % 1000) ?? 1) + boost(variant, s, owned?.eidolon ?? 0), caps.full);
    return caps.natural;
  }
  const params = $derived(sheetParams(variant, (id) => {
    const s = variant.skills.find((x) => x.id === id);
    return s ? levelOf(s) : 1;
  }));
</script>

<div class="row tools">
  <Segmented label="Niveau des compétences" value={preset} {options} onchange={(v) => { choice = v; custom = {}; }} />
  <p class="small dim">Les valeurs <strong class="mark">colorées</strong> changent avec le niveau.</p>
</div>

<div class="stack all">
  {#each groups as g (g.id)}
    <section class="panel stack">
      <h2>{g.title}</h2>
      {#each g.skills as s (s.id)}
        {@const caps = skillCaps(variant, s)}
        {@const level = levelOf(s)}
        <article>
          <span class="icon"><GameImage path={s.icon} alt="" mark={gendered(s.name)} size={46} bare /></span>
          <div class="grow stack">
            <div class="row head">
              <h3>{gendered(s.name)}</h3>
              {#if s.stronger}<span class="tag accent">Renforcée</span>{/if}
              {#if s.effect}<span class="tag">{s.effect}</span>{/if}
              {#if s.element}<span class="small" style:color="var(--el-{s.element.toLowerCase()})">{catalogue.elements.get(s.element)?.name}</span>{/if}
              <span class="grow"></span>
              {#if caps.full > 1}
                <label class="level">
                  <span class="num">Niv. {level}</span>
                  <input type="range" min="1" max={caps.full} value={level} aria-label="Niveau de {gendered(s.name)}" oninput={(e) => (custom[s.point] = Number(e.currentTarget.value))} />
                </label>
              {/if}
            </div>
            <GameText desc={s.desc} rows={s.params} {level} />
            <EffectLines rows={effectRows(lines, String(s.id), params)} />
          </div>
        </article>
      {/each}
    </section>
  {/each}
</div>

<style>
  .tools { margin-bottom: var(--s4); }
  .mark { color: var(--accent); font-weight: 600; }
  .all { gap: var(--s4); }
  article { display: flex; gap: var(--s4); align-items: flex-start; }
  article + article { padding-top: var(--s4); border-top: 1px solid var(--edge); }
  .icon { flex: none; line-height: 0; padding: 5px; border-radius: 50%; background: color-mix(in srgb, #10131c 78%, var(--accent)); }
  .stack { min-width: 0; }
  .head { gap: var(--s1) var(--s3); }
  .level { gap: var(--s3); font-weight: 600; white-space: nowrap; }
  .level input { width: 130px; }
</style>
