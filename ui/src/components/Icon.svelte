<script lang="ts">
  // Icône au trait. Décorative : le texte à côté (ou aria-label du bouton) porte le sens.
  import { icons, type IconName } from "../lib/icons";

  let { name, size = 18 }: { name: IconName; size?: number } = $props();
  const Glyph = $derived(icons[name]);
</script>

<Glyph {size} strokeWidth={1.75} aria-hidden="true" class="icon" />
