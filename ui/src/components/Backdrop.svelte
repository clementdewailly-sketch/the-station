<script lang="ts">
  // Fond de l'app : uni, dégradé, ciel étoilé ou image choisie (flou et opacité réglables).
  import { app } from "../lib/store.svelte";
</script>

<div class="backdrop {app.theme.background}" aria-hidden="true">
  {#if app.theme.background === "image" && app.theme.image}
    <div class="image" style:background-image="url({app.theme.image})"></div>
  {/if}
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: -1;
    background: var(--bg);
    overflow: hidden;
  }
  .gradient, .stars, .image {
    background:
      radial-gradient(ellipse 80% 60% at 70% 0%, var(--bg-2), transparent 70%),
      radial-gradient(ellipse 60% 50% at 0% 100%, color-mix(in srgb, var(--accent) 10%, transparent), transparent 70%),
      var(--bg);
  }
  .stars::before {
    content: "";
    position: absolute;
    inset: 0;
    opacity: 0.75;
    background-image:
      radial-gradient(1px 1px at 12% 18%, #fff 50%, transparent 51%),
      radial-gradient(1px 1px at 34% 72%, #fff 50%, transparent 51%),
      radial-gradient(1.5px 1.5px at 58% 26%, #fff 50%, transparent 51%),
      radial-gradient(1px 1px at 76% 64%, #fff 50%, transparent 51%),
      radial-gradient(1px 1px at 88% 12%, #fff 50%, transparent 51%),
      radial-gradient(1.5px 1.5px at 22% 88%, #fff 50%, transparent 51%),
      radial-gradient(1px 1px at 66% 90%, #fff 50%, transparent 51%),
      radial-gradient(1px 1px at 94% 42%, #fff 50%, transparent 51%),
      radial-gradient(1px 1px at 46% 48%, #fff 50%, transparent 51%),
      radial-gradient(1px 1px at 6% 52%, #fff 50%, transparent 51%);
    background-size: 420px 420px;
  }
  :global([data-scheme="light"]) .stars::before { opacity: 0; }
  .image .image {
    position: absolute;
    inset: calc(var(--bg-blur) * -2);
    background-size: cover;
    background-position: center;
    filter: blur(var(--bg-blur));
    opacity: var(--bg-opacity);
  }
</style>
