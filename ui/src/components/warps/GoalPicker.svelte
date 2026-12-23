<script lang="ts">
  // Choix d'un objectif : bannières datées d'abord, puis tous les 5★ limités.
  import { catalogue } from "../../lib/store.svelte";
  import { fold } from "../../lib/search";
  import { itemInfo, now, warps } from "../../lib/warps.svelte";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import Modal from "../Modal.svelte";
  import Segmented from "../Segmented.svelte";

  let { onclose }: { onclose: () => void } = $props();
  let search = $state("");
  let kind = $state<"character" | "light_cone">("character");

  const dated = $derived(new Map(warps.banners.map((b) => [b.item, b])));
  const signatures = $derived(Object.entries(catalogue.suivi?.signatures ?? {}).map(([c, l]) => [Number(c), l] as const));
  const list = $derived.by(() => {
    const ids = new Set(kind === "character" ? signatures.map(([c]) => c) : signatures.map(([, l]) => l));
    const owner = new Map(signatures.map(([c, l]) => [l, itemInfo(c).name]));
    const q = fold(search);
    return [...ids]
      .map((id) => ({ ...itemInfo(id), of: owner.get(id) ?? "", b: dated.get(id) }))
      .filter((x) => !q || fold(`${x.name} ${x.of}`).includes(q))
      .sort((a, b) => Number(!!b.b) - Number(!!a.b) || (a.b?.begin ?? 0) - (b.b?.begin ?? 0) || b.id - a.id);
  });
</script>

<Modal title="Ajouter un objectif" wide {onclose}>
  <div class="row">
    <Segmented label="Type d'objectif" bind:value={kind} options={[{ id: "character", label: "Personnages" }, { id: "light_cone", label: "Cônes de signature" }]} />
    <label class="search"><Icon name="search" /><input type="search" placeholder="Nom" aria-label="Rechercher un objectif" bind:value={search} /></label>
  </div>
  <div class="grid list" style="--min: 220px">
    {#each list as x (x.id)}
      {@const on = warps.has(x.id)}
      <button class="item" aria-pressed={on} onclick={() => (on ? warps.remove(String(x.id)) : warps.add(x.id))}>
        <GameImage path={x.icon} alt="" size={44} round={!x.cone} />
        <span class="grow name"><strong>{x.name}</strong><span class="small dim">{x.b ? (x.b.begin > now() ? "Bientôt" : "En ce moment") : x.of || "Pas de bannière datée"}</span></span>
        <Icon name={on ? "check" : "plus"} size={16} />
      </button>
    {:else}
      <p class="dim">Aucun résultat.</p>
    {/each}
  </div>
  <div class="row end"><button class="primary" onclick={onclose}>Terminé</button></div>
</Modal>

<style>
  .list { max-height: 55vh; overflow-y: auto; }
  .item { justify-content: flex-start; text-align: left; border-radius: var(--radius-s); padding: var(--s2) var(--s3); }
  .item[aria-pressed="true"] { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 12%, transparent); }
  .name { display: flex; flex-direction: column; min-width: 0; }
  strong { font-weight: 600; }
  .end { justify-content: flex-end; }
</style>
