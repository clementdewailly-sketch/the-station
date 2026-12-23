<script lang="ts">
  // Nombre qui défile jusqu'à sa valeur (immédiat si les animations sont réduites).
  import { untrack } from "svelte";
  import { cubicOut } from "svelte/easing";
  import { Tween } from "svelte/motion";
  import { app } from "../lib/store.svelte";
  import { int } from "../lib/format";

  let { value }: { value: number } = $props();
  const shown = new Tween(untrack(() => (app.theme.motion === "full" ? 0 : value)), { duration: 700, easing: cubicOut });
  $effect(() => void shown.set(value, app.theme.motion === "full" ? undefined : { duration: 0 }));
</script>

<span class="num" aria-label={int(value)}>{int(Math.round(shown.current))}</span>
