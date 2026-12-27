<script lang="ts">
  // Le point choisi : ce que c'est, une capture de l'endroit, et le bouton « trouvé ».
  import { kindOf, tracked, type Label, type RawPoint } from "../../lib/carte";
  import { carte } from "../../lib/carte.svelte";
  import Icon from "../Icon.svelte";
  import Modal from "../Modal.svelte";

  let { raw, label, onmark, onjump, onclose }: { raw: RawPoint; label: Label; onmark: () => void; onjump: (floor: number) => void; onclose: () => void } = $props();
  let big = $state(false);
  let failed = $state(false);
  const done = $derived(carte.found.has(raw[0]));
  const shot = $derived(carte.image(raw[4], "capture"));
  const target = $derived(raw[5] ? carte.places.get(raw[5]) : undefined);
  $effect(() => {
    void raw[0];
    failed = false;
  });
</script>

<aside class="panel rise" aria-label="Point choisi">
  <header>
    <div class="grow">
      <p class="caps">{kindOf(label.kind).one}{raw[7] === 1 ? ", à l'Aube" : raw[7] === 2 ? ", à l'Éternuitée" : ""}</p>
      <h3>{label.name}{raw[6] > 1 ? ` × ${raw[6]}` : ""}</h3>
    </div>
    <button class="ghost icon-only" aria-label="Fermer" onclick={onclose}><Icon name="close" /></button>
  </header>
  {#if shot && !failed}
    {#key shot}
      <button class="shot" aria-label="Agrandir la capture de l'endroit" onclick={() => (big = true)}><img src={shot} alt="L'endroit dans le jeu" onerror={() => (failed = true)} /></button>
    {/key}
  {:else}
    <p class="small dim">{failed ? "La capture de l'endroit n'a pas pu être chargée." : "Pas de capture de l'endroit pour ce point."}</p>
  {/if}
  {#if tracked(label.kind)}
    <button class:primary={!done} onclick={onmark}><Icon name={done ? "undo" : "check"} size={17} />{done ? "Remettre à trouver" : "Trouvé"}</button>
  {/if}
  {#if target}
    <button onclick={() => onjump(raw[5])}><Icon name="to" size={17} />Aller à : {target.zone.name}</button>
  {/if}
</aside>

{#if big}
  <Modal title={label.name} wide onclose={() => (big = false)}><img class="full" src={shot} alt="L'endroit dans le jeu" /></Modal>
{/if}

<style>
  aside { display: flex; flex-direction: column; gap: var(--s3); padding: var(--s3); background: var(--panel-strong); box-shadow: var(--shadow); }
  header { display: flex; gap: var(--s2); align-items: flex-start; }
  h3 { overflow-wrap: anywhere; }
  .shot { padding: 0; min-height: 0; border-radius: var(--radius-s); overflow: hidden; background: var(--fill); aspect-ratio: 16 / 10; cursor: zoom-in; }
  .shot img { width: 100%; height: 100%; object-fit: cover; }
  @media (max-width: 700px) { .shot { aspect-ratio: 21 / 9; } }
  .full { width: 100%; border-radius: var(--radius-s); }
</style>
