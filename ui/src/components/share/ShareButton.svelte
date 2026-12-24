<script lang="ts">
  // Bouton « Partager », à poser partout où il y a quelque chose à montrer :
  // <ShareButton make={() => fromBuild(owned)} />
  import type { Snapshot } from "../../lib/share/snapshot";
  import Icon from "../Icon.svelte";

  let { make, label = "Partager", iconOnly = false, ghost = false }: {
    /** Appelé à l'ouverture : l'instantané montre l'état du moment. */
    make: () => Snapshot | Promise<Snapshot>;
    label?: string;
    iconOnly?: boolean;
    ghost?: boolean;
  } = $props();
  let open = $state(false);
</script>

<button class:icon-only={iconOnly} class:ghost aria-label={label} title={iconOnly ? label : undefined} onclick={() => (open = true)}>
  <Icon name="share" size={16} />{#if !iconOnly}{label}{/if}
</button>
<!-- La fenêtre et le dessin des images ne sont chargés qu'au premier partage. -->
{#if open}{#await import("./ShareDialog.svelte") then { default: ShareDialog }}<ShareDialog {make} onclose={() => (open = false)} />{/await}{/if}
