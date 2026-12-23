<script lang="ts">
  // Progression de 0 à 100 : barre, ou anneau avec le chiffre au centre.
  let { value, label, ring = false, size = 44, thin = false }: { value: number; label: string; ring?: boolean; size?: number; thin?: boolean } = $props();
  const v = $derived(Math.max(0, Math.min(100, Number.isFinite(value) ? value : 0)));
</script>

{#if ring}
  <span class="ring" style:--size="{size}px" role="meter" aria-label={label} aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.floor(v)}>
    <svg viewBox="0 0 44 44" aria-hidden="true">
      <circle cx="22" cy="22" r="19" pathLength="100" />
      <circle class="value" cx="22" cy="22" r="19" pathLength="100" stroke-dasharray="{v} 100" />
    </svg>
    <b>{Math.floor(v)}</b>
  </span>
{:else}
  <span class="bar" class:thin role="meter" aria-label={label} aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.floor(v)}><i style:width="{v}%"></i></span>
{/if}

<style>
  .bar { display: block; width: 100%; }
  .thin { height: 3px; }
  .ring { position: relative; display: inline-grid; place-items: center; width: var(--size); height: var(--size); flex: none; }
  svg { position: absolute; inset: 0; transform: rotate(-90deg); }
  circle { fill: none; stroke: var(--fill-strong); stroke-width: 3; }
  .value { stroke: var(--accent); stroke-linecap: round; transition: stroke-dasharray calc(var(--speed) * 4) var(--ease); }
  b { font-family: var(--font-figures); font-weight: 600; font-size: calc(var(--size) * 0.36); font-variant-numeric: tabular-nums; }
</style>
