<script lang="ts">
  // Image de la source communautaire, avec repli lisible si elle ne charge pas.
  import { catalogue } from "../lib/store.svelte";

  let { path, alt, size = 48, round = false, bare = false, mark = "" }: { path: string; alt: string; size?: number; round?: boolean; /** Sans fond : icônes d'élément, de voie… */ bare?: boolean; /** Texte dont les initiales remplacent l'image absente, si `alt` est vide. */ mark?: string } = $props();
  let failed = $state(false);
  const src = $derived(catalogue.asset(path));
  const initials = $derived(
    (alt || mark)
      .split(/[\s(]+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((w) => w[0]?.toUpperCase() ?? "")
      .join(""),
  );
  // Une image refusée est redemandée une fois : la connexion a pu revenir.
  let again = $state(false);
  $effect(() => {
    void src;
    failed = false;
    again = false;
  });
  $effect(() => {
    if (!failed || again) return;
    const t = setTimeout(() => {
      again = true;
      failed = false;
    }, 15_000);
    return () => clearTimeout(t);
  });
</script>

{#if src && !failed}
  <img src={again ? `${src}?2` : src} {alt} width={size} height={size} class:round class:bare loading="lazy" decoding="async" referrerpolicy="no-referrer" onerror={() => (failed = true)} />
{:else}
  <span class="fallback" class:round class:bare style:width="{size}px" style:height="{size}px" style:font-size="{size * 0.36}px" role="img" aria-label={alt} aria-hidden={!alt}>{initials}</span>
{/if}

<style>
  img, .fallback {
    flex: none;
    object-fit: cover;
    background: var(--fill);
    border-radius: var(--radius-s);
  }
  .round { border-radius: 50%; }
  .bare { background: none; }
  .fallback {
    display: inline-grid;
    place-items: center;
    font-family: var(--font-display);
    font-weight: 700;
    color: var(--text-dim);
  }
</style>
