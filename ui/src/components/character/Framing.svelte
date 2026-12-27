<script lang="ts">
  // Cadrage d'une illustration : sur la page d'un personnage ou sur une image à partager.
  import type { Focus } from "../../lib/art/art";

  let { value, onchange }: { value: Focus; onchange: (change: Partial<Focus>) => void } = $props();
</script>

<label class="field"><span>Gauche ou droite</span><input type="range" min="0" max="100" value={value.x} oninput={(e) => onchange({ x: +e.currentTarget.value })} /></label>
<label class="field"><span>Haut ou bas</span><input type="range" min="0" max="100" value={value.y} oninput={(e) => onchange({ y: +e.currentTarget.value })} /></label>
<label class="field"><span>Zoom : {value.zoom} %</span><input type="range" min="100" max="300" step="5" value={value.zoom} oninput={(e) => onchange({ zoom: +e.currentTarget.value })} /></label>
