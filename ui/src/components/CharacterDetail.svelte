<script lang="ts">
  import type { OwnedCharacter } from "../lib/api";
  import { catalogue } from "../lib/store.svelte";
  import { characterName, slotNames, sourceName, statName, statValue, dateTime } from "../lib/format";
  import Modal from "./Modal.svelte";
  import GameImage from "./GameImage.svelte";
  import Stars from "./Stars.svelte";
  import ElementBadge from "./ElementBadge.svelte";
  import Term from "./Term.svelte";
  import KitPanel from "./KitPanel.svelte";
  import BuildExtras from "./BuildExtras.svelte";

  let { owned, onclose, onedit }: { owned: OwnedCharacter; onclose: () => void; onedit: () => void } = $props();
  const c = $derived(catalogue.characters.get(owned.character_id));
  const lc = $derived(owned.light_cone ? catalogue.lightCones.get(owned.light_cone.id) : undefined);

  // Ensembles actifs : nombre de pièces portées par ensemble.
  const sets = $derived.by(() => {
    const count = new Map<number, number>();
    for (const r of owned.relics) count.set(r.set_id, (count.get(r.set_id) ?? 0) + 1);
    return [...count.entries()]
      .map(([id, n]) => ({ set: catalogue.relicSets.get(id), n }))
      .filter((x) => x.set && x.n >= 2);
  });
</script>

<Modal title={characterName(c)} {onclose}>
  <div class="row head">
    <GameImage path={c?.icon ?? ""} alt={characterName(c)} size={88} />
    <div class="stack grow" style="gap: var(--s1)">
      <div class="row"><Stars n={c?.rarity ?? 4} /><ElementBadge element={c?.element} path={c?.path} /></div>
      <p>Niveau <strong class="num">{owned.level}</strong> · <Term word="Eidolon">Eidolon</Term> <strong class="num">E{owned.eidolon}</strong></p>
      <p class="small dim">{sourceName(owned.source).long} · modifié le {dateTime(owned.updated_at)}</p>
    </div>
    <button onclick={onedit}>Modifier</button>
  </div>

  {#if catalogue.kits.has(owned.character_id)}
    <section class="stack">
      <h3>Quoi améliorer</h3>
      <KitPanel characterId={owned.character_id} collapsed />
    </section>
  {/if}

  <section class="stack">
    <h3><Term word="Cône de lumière" /></h3>
    {#if lc && owned.light_cone}
      <div class="row">
        <GameImage path={lc.icon} alt={lc.name} size={48} />
        <div class="grow"><strong>{lc.name}</strong> <Stars n={lc.rarity} /></div>
        <span class="num"><Term word="Superposition">S</Term>{owned.light_cone.superimposition} · Niv. {owned.light_cone.level}</span>
      </div>
    {:else}
      <p class="dim">Aucun cône équipé.</p>
    {/if}
  </section>

  <section class="stack">
    <h3>Reliques</h3>
    {#if sets.length}
      <ul class="sets">
        {#each sets as s}
          <li><strong>{s.set!.name}</strong> <span class="tag">{s.n} pièces</span>
            <span class="small dim">{s.set!.desc.slice(0, s.n >= 4 ? 2 : 1).join(" ")}</span></li>
        {/each}
      </ul>
    {/if}
    {#if owned.relics.length === 0}
      <p class="dim">Aucune relique connue. Les reliques sont lues depuis la vitrine ou à l'écran.</p>
    {:else}
      <div class="relics">
        {#each owned.relics as r (r.id)}
          {@const piece = catalogue.relics.get(r.piece_id)}
          <article class="relic">
            <div class="row" style="flex-wrap: nowrap">
              <GameImage path={piece?.icon ?? ""} alt={piece?.name ?? ""} size={40} />
              <div class="grow">
                <div class="caps dim">{slotNames[r.slot] ?? r.slot}</div>
                <div class="small"><Stars n={r.rarity} /> +{r.level}</div>
              </div>
            </div>
            <div class="main row"><span class="grow">{statName(r.main.property)}</span><strong class="num">{statValue(r.main.property, r.main.value)}</strong></div>
            <ul class="subs">
              {#each r.subs as s}
                <li class="row">
                  <span class="grow">{statName(s.property)}</span>
                  <span class="num">{statValue(s.property, s.value)}</span>
                  <span class="rolls dim small" title="{s.rolls} jet(s)">{"▮".repeat(s.rolls)}</span>
                </li>
              {/each}
            </ul>
          </article>
        {/each}
      </div>
      <p class="small dim">▮ = un <Term word="Jet">jet</Term> sur la sous-stat.</p>
    {/if}
  </section>

  <BuildExtras {owned} />
</Modal>

<style>
  .head { flex-wrap: nowrap; align-items: start; }
  .sets { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: var(--s2); }
  .sets li { display: flex; flex-wrap: wrap; gap: var(--s2); align-items: baseline; }
  .relics { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: var(--s3); }
  .relic { border: 1px solid var(--line); border-radius: var(--radius); padding: var(--s3); display: flex; flex-direction: column; gap: var(--s2); }
  .main { border-bottom: 1px solid var(--line); padding-bottom: var(--s1); color: var(--accent); flex-wrap: nowrap; }
  .subs { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; font-size: 0.9rem; }
  .subs li { flex-wrap: nowrap; gap: var(--s2); }
  .rolls { width: 3.2em; text-align: right; letter-spacing: -1px; color: var(--accent); }
</style>
