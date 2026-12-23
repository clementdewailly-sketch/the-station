<script lang="ts">
  // Rareté : étoiles écrites et couleur, plus un texte pour les lecteurs d'écran.
  let { n }: { n: number } = $props();
</script>

<span class="stars r{n}" aria-label="{n} étoiles" title="{n} étoiles">{n}★</span>

<style>
  .stars {
    font-weight: 600;
    white-space: nowrap;
    font-size: 0.9rem;
  }
</style>
