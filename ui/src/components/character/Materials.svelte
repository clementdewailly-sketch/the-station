<script lang="ts">
  // Tout ce qu'il faut réunir pour monter le personnage au maximum.
  import type { OwnedCharacter } from "../../lib/api";
  import { app, catalogue } from "../../lib/store.svelte";
  import { int } from "../../lib/format";
  import { itemGroup, itemGroups, materials, promotionFor } from "../../lib/sheets";
  import type { Sheet, Variant } from "../../lib/types";
    import { farm } from "../../lib/farm.svelte";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import Segmented from "../Segmented.svelte";

  let { sheet, variant, owned }: { sheet: Sheet; variant: Variant; owned?: OwnedCharacter } = $props();
  const progress = $derived(
    owned && {
      promotion: Math.max(owned.promotion, promotionFor(owned.level)),
      // Les traces lues portent le numéro de la version jouée : on les ramène à celle affichée.
      traces: new Map(owned.traces.map(([id, n]) => [variant.points.find((p) => p.id % 1000 === id % 1000)?.id ?? id, n])),
    },
  );
  // Une vitrine donne aussi les bonus débloqués ; une lecture à l'écran, seulement les niveaux.
  const bonusKnown = $derived(!!owned?.traces.some(([id]) => id % 1000 > 100 && id % 1000 < 300));
  $effect(() => {
    void app.revision;
    void app.account;
    void farm.load();
  });
  let scope = $state<"left" | "all" | null>(null);
  const shown = $derived(scope ?? (progress ? "left" : "all"));
  const need = $derived(materials(sheet, variant, shown === "left" ? progress : undefined));

  const groups = $derived.by(() => {
    const sum = new Map<number, number>();
    for (const [id, n] of [...need.ascension, ...need.traces]) sum.set(id, (sum.get(id) ?? 0) + n);
    return itemGroups
      .map((title) => ({ title, items: [...sum].filter(([id]) => itemGroup(id) === title).sort(([a], [b]) => b - a) }))
      .filter((g) => g.items.length);
  });
  // « Récompense de mission » et les échanges sont vrais partout : on garde l'endroit où aller.
  const places = (from: string[] = []) => from.filter((f) => !/échange|synth|récompense|omni/i.test(f)).slice(0, 2);
</script>

{#if progress || farm.ready}
  <div class="row tools">
    {#if progress}<Segmented label="Quantités" value={shown} options={[{ id: "left", label: "Ce qu'il me reste" }, { id: "all", label: "Tout, depuis le niveau 1" }]} onchange={(v) => (scope = v as "left" | "all")} />{/if}
    <span class="grow"></span>
    {#if farm.ready}
      {#if farm.has(sheet.id)}<button onclick={() => app.go("farm")}><Icon name="calendar" size={16} />Voir dans le planning</button>
      {:else}<button onclick={() => { farm.add(sheet.id); app.toast("ok", "Ajouté au planning de farm.", { label: "Voir", run: () => app.go("farm") }); }}><Icon name="plus" size={16} />Ajouter au planning</button>{/if}
    {/if}
  </div>
{/if}

{#if groups.length}
  <div class="all">
    {#each groups as g (g.title)}
      <section class="panel stack" style:--n={Math.min(g.items.length, 3)}>
        <h2>{g.title}</h2>
        <ul>
          {#each g.items as [id, n] (id)}
            {@const item = catalogue.items.get(id)}
            <li>
              <span class="icon" style:--rare="var(--r{Math.max(3, item?.rarity ?? 3)})"><GameImage path={item?.icon ?? ""} alt="" size={52} bare /></span>
              <div><strong class="num">{int(n)}</strong><p>{item?.name ?? `Objet ${id}`}</p>
                {#if places(item?.from).length}<p class="small dim">{places(item?.from).join(", ")}</p>{/if}
              </div>
            </li>
          {/each}
        </ul>
      </section>
    {/each}
  </div>
  <p class="small dim note">
    Ascension jusqu'au niveau 80, toutes les compétences au maximum et tous les bonus de traces. Les livres d'expérience ne sont pas comptés.
    {#if shown === "left" && !bonusKnown}Les bonus de traces déjà débloqués ne sont pas connus : ils sont comptés comme restants.{/if}
  </p>
{:else}
  <section class="panel"><p>Rien ne manque : ce personnage est au maximum.</p></section>
{/if}

<style>
  .tools { margin-bottom: var(--s4); }
  /* Un panneau de peu d'objets partage sa ligne avec le suivant. */
  .all { display: flex; flex-wrap: wrap; gap: var(--s4); }
  .all > section { flex: var(--n) 1 calc(var(--n) * 235px); }
  ul { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 210px), 1fr)); gap: var(--s4); }
  li { display: flex; gap: var(--s3); align-items: center; line-height: 1.3; }
  strong { font-size: 1.2rem; }
  .icon { flex: none; line-height: 0; padding: 4px; border-radius: var(--radius-s); corner-shape: var(--corner); background: color-mix(in srgb, var(--rare) 20%, var(--fill)); }
  .note { margin-top: var(--s4); max-width: 80ch; }
</style>
