<script lang="ts">
  // Menu dessiné comme une ligne de train : chaque page est une gare, et le
  // repère se déplace le long du rail jusqu'à la page ouverte.
  import { app } from "../lib/store.svelte";
  import { pageTitle } from "../lib/format";
  import { menu, route, type Page, type Route } from "../lib/routes";
  import { glide } from "../lib/glide";
  import { phone } from "../lib/screen.svelte";
  import Icon from "./Icon.svelte";
  import PhoneNav from "./PhoneNav.svelte";

  const groups: Route["group"][] = ["account", "endgame", "collection", "system"];
  const current = $derived((route(app.page).parent ?? app.page) as Page);
  const shown = $derived(groups.map((g) => menu(g).filter((p) => p === "settings" || p === current || !app.prefs.hiddenPages.includes(p))));
  const layout = $derived(app.theme.nav);
  const iconsOnly = $derived(layout === "compact");
</script>

{#if phone.current}
<PhoneNav pages={shown.flat()} {current} />
{:else}
<nav class={layout} aria-label="Navigation principale">
  <button class="brand" onclick={() => app.go("home")} aria-label="The Station, accueil">
    <img src="{import.meta.env.BASE_URL}logo.svg" alt="" width="34" height="34" />
    {#if !iconsOnly}<span>The Station</span>{/if}
  </button>

  <button class="find" aria-label="Recherche rapide" title={layout === "full" ? undefined : "Recherche rapide (Ctrl + K)"} onclick={() => (app.searching = true)}>
    <Icon name="search" size={18} />{#if layout === "full"}<span class="grow">Rechercher</span><kbd>Ctrl K</kbd>{/if}
  </button>

  <div class="line" {@attach glide([current, layout, app.prefs.hiddenPages, app.prefs.plainNames, app.theme.textSize, app.theme.density])}>
    {#each shown as pages, g}
      {#each pages as p, i (p)}
        <button
          class="stop"
          class:gap={g > 0 && i === 0}
          class:last={groups[g] === "system"}
          data-active={current === p}
          aria-current={current === p ? "page" : undefined}
          aria-label={pageTitle(p)}
          title={layout !== "full" ? pageTitle(p) : app.prefs.plainNames ? undefined : route(p).plain}
          onclick={() => app.go(p)}
        >
          <Icon name={route(p).icon} size={19} />
          {#if !iconsOnly}<span>{pageTitle(p)}</span>{/if}
        </button>
      {/each}
    {/each}
  </div>

  {#if app.accounts.length > 1 && !iconsOnly}
    <select class="account" aria-label="Compte actif" value={app.account?.id ?? ""} onchange={(e) => app.savePrefs({ activeAccount: e.currentTarget.value }).then(() => app.revision++)}>
      {#each app.accounts as a (a.id)}<option value={a.id}>{a.nickname || a.uid}</option>{/each}
    </select>
  {/if}
</nav>
{/if}

<style>
  nav { flex: none; display: flex; gap: var(--s4); }
  .full { width: max-content; min-width: max(232px, 14.5rem); flex-direction: column; padding: var(--s4) var(--s3); overflow-y: auto; }
  .compact { width: 76px; flex-direction: column; align-items: center; padding: var(--s4) 0; overflow-y: auto; }
  .top { align-items: center; padding: var(--s3) var(--s5); border-bottom: 1px solid var(--edge); overflow-x: auto; }

  .brand { justify-content: flex-start; gap: var(--s3); padding: var(--s1) var(--s2); background: none; border-color: transparent !important; font-family: var(--font-display); font-weight: 600; font-size: 1.12rem; white-space: nowrap; }
  .brand:hover:not(:disabled) { background: none; }
  .brand img { border-radius: 9px; }

  .find { flex: none; justify-content: flex-start; gap: var(--s3); padding: var(--s1) var(--s2) var(--s1) var(--s3); color: var(--text-dim); font-weight: 400; text-align: left; border-radius: var(--radius-s); }
  .compact .find, .top .find { width: 40px; justify-content: center; padding: 0; background: none; }
  .top .find { order: 1; }
  .top .account { order: 2; }

  .line { position: relative; display: flex; flex: 1; }
  .full .line, .compact .line { flex-direction: column; gap: 2px; padding-left: 14px; }
  .top .line { gap: var(--s1); padding-bottom: 8px; margin-bottom: -8px; }

  /* Le rail. */
  .line::before { content: ""; position: absolute; background: var(--line); }
  .full .line::before, .compact .line::before { left: 3px; top: 0; bottom: 0; width: 1px; }
  .top .line::before { left: 0; right: 0; bottom: 2px; height: 1px; }
  /* Le repère, qui roule jusqu'à la page ouverte. */
  .line::after { content: ""; position: absolute; left: 0; top: 0; background: var(--accent); border-radius: 9px; box-shadow: 0 0 14px color-mix(in srgb, var(--accent) 65%, transparent); transition: transform var(--glide), width var(--glide), height var(--glide); }
  .full .line::after, .compact .line::after { width: 7px; height: calc(var(--gh, 0px) - 18px); transform: translateY(calc(var(--gy, 0px) + 9px)); }
  .top .line::after { top: auto; bottom: 0; height: 5px; width: calc(var(--gw, 0px) - 28px); transform: translateX(calc(var(--gx, 0px) + 14px)); }

  .stop { position: relative; justify-content: flex-start; gap: var(--s3); padding: var(--s2) var(--s3); min-height: 2.6rem; background: none; border-color: transparent !important; color: var(--text-dim); font-size: 1rem; white-space: nowrap; border-radius: var(--radius-s); }
  .stop:hover:not(:disabled) { color: var(--text); background: var(--fill); }
  .stop[data-active="true"] { color: var(--text); font-weight: 600; }
  .stop[data-active="true"] :global(svg) { color: var(--accent); }
  .full .gap, .compact .gap { margin-top: var(--s4); }
  .top .gap { margin-left: var(--s4); }
  .full .last, .compact .last { margin-top: auto; }
  .top .last { margin-left: auto; }
  .compact .stop { width: 46px; justify-content: center; padding: 0; }
  .top .account { max-width: 180px; }
  /* Fenêtre basse : tout le menu tient sans défiler. */
  @media (max-height: 760px) {
    .full, .compact { gap: var(--s2); padding-block: var(--s2); }
    .full .stop, .compact .stop { min-height: 2.2rem; padding-block: 0; }
    .full .gap, .compact .gap { margin-top: var(--s2); }
  }
  @media (max-width: 1340px) { .top .stop:not([data-active="true"]) span, .top .brand span { display: none; } }
</style>
