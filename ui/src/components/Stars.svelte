<script lang="ts">
  // Rareté : étoiles écrites et couleur, plus un texte pour les lecteurs d'écran.
  let { n }: { n: number } = $props();
</script>

<span class="stars r{n}" aria-label="{n} étoiles" title="{n} étoiles">{n}★</span>

<style>
  .stars {
    font-family: var(--font-display);
    font-weight: 700;
    letter-spacing: 0.04em;
    font-size: 0.9rem;
  }
</style>
