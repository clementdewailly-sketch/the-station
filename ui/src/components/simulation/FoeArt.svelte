<script lang="ts">
  // Image d'un ennemi, avec une silhouette quand la source n'en a pas.
  import { catalogue } from "../../lib/store.svelte";
  import Icon from "../Icon.svelte";

  let { icon, alt = "", figure = false, size = 44 }: { icon: string; alt?: string; /** En pied, sans cadre ; sinon un médaillon. */ figure?: boolean; size?: number } = $props();
  const src = $derived(icon && icon !== "Monster_Unknown" ? catalogue.asset(`monster/${figure ? "figure" : "icon"}/${icon}.png`) : "");
  let failed = $state(false);
  $effect(() => {
    void src;
    failed = false;
  });
</script>

<!-- Le wiki qui fournit les images les plus récentes refuse celles demandées depuis un autre site. -->
{#if src && !failed}
  <img {src} {alt} class:figure width={figure ? undefined : size} height={figure ? undefined : size} decoding="async" referrerpolicy="no-referrer" onerror={() => (failed = true)} />
{:else}
  <span class="none" class:figure style:--size="{size}px" role="img" aria-label={alt}><Icon name="boss" size={figure ? 48 : Math.round(size * 0.5)} /></span>
{/if}

<style>
  img, .none { display: block; flex: none; border-radius: 50%; background: var(--fill); object-fit: cover; }
  .none { display: grid; place-items: center; width: var(--size); height: var(--size); color: var(--text-dim); }
  .figure { width: 100%; height: 100%; border-radius: 0; background: none; object-fit: contain; object-position: 50% 100%; }
</style>
