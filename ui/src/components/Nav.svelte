<script lang="ts">
  import { app, type Page } from "../lib/store.svelte";
  import { pageNames } from "../lib/format";

  const items: { page: Page; glyph: string }[] = [
    { page: "home", glyph: "◈" },
    { page: "roster", glyph: "◎" },
    { page: "warps", glyph: "✦" },
    { page: "achievements", glyph: "✧" },
  ];
  // Quais prévus aux étapes suivantes, affichés pour situer la feuille de route.
  const soon = [
    { station: "Quai Fin de jeu", plain: "Fin de jeu", hint: "Étape 2" },
    { station: "Atelier des builds", plain: "Builds et équipes", hint: "Étape 2" },
  ];
  const s = pageNames.settings;
</script>

<nav class="nav" aria-label="Navigation principale">
  <div class="brand">
    <img src="/logo.svg" alt="" width="44" height="44" />
    <div>
      <div class="name">The Station</div>
      <div class="caps dim tagline">Suivi Star Rail</div>
    </div>
  </div>

  <ul>
    {#each items as it (it.page)}
      {@const n = pageNames[it.page]}
      <li>
        <button class="item" class:active={app.page === it.page} aria-current={app.page === it.page ? "page" : undefined} onclick={() => (app.page = it.page)}>
          <span class="glyph" aria-hidden="true">{it.glyph}</span>
          <span class="labels">
            <span class="title">{app.prefs.plainNames ? n.plain : n.station}</span>
            <span class="hint">{app.prefs.plainNames ? n.hint : n.plain}</span>
          </span>
        </button>
      </li>
    {/each}
  </ul>

  <div class="caps dim section">Bientôt</div>
  <ul>
    {#each soon as next (next.station)}
      <li>
        <div class="item disabled" aria-disabled="true">
          <span class="glyph" aria-hidden="true">◇</span>
          <span class="labels">
            <span class="title">{app.prefs.plainNames ? next.plain : next.station}</span>
            <span class="hint">{next.hint}</span>
          </span>
        </div>
      </li>
    {/each}
  </ul>

  <div class="grow"></div>

  <button class="item" class:active={app.page === "settings"} aria-current={app.page === "settings" ? "page" : undefined} onclick={() => (app.page = "settings")}>
    <span class="glyph" aria-hidden="true">⚙</span>
    <span class="labels">
      <span class="title">{app.prefs.plainNames ? s.plain : s.station}</span>
      <span class="hint">{app.prefs.plainNames ? s.hint : s.plain}</span>
    </span>
  </button>

  {#if app.accounts.length > 0}
    <label class="field account">
      <span>Compte actif</span>
      <select value={app.account?.id ?? ""} onchange={(e) => app.savePrefs({ activeAccount: e.currentTarget.value }).then(() => app.revision++)}>
        {#each app.accounts as a (a.id)}
          <option value={a.id}>{a.nickname || "Sans pseudo"} · {a.uid}</option>
        {/each}
      </select>
    </label>
  {/if}
</nav>

<style>
  .nav {
    display: flex;
    flex-direction: column;
    gap: var(--s2);
    padding: var(--s4) var(--s3);
    border-right: 1px solid var(--line);
    background: color-mix(in srgb, var(--bg) 70%, transparent);
    backdrop-filter: blur(8px);
    width: 250px;
    flex: none;
    overflow-y: auto;
  }
  .brand { display: flex; gap: var(--s3); align-items: center; padding: 0 var(--s2) var(--s4); }
  .name { font-family: var(--font-display); font-weight: 700; font-size: 1.4rem; letter-spacing: 0.06em; color: var(--accent); }
  .tagline { font-size: 0.7rem; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; }
  .section { padding: var(--s4) var(--s2) var(--s1); font-size: 0.7rem; }
  .item {
    width: 100%;
    display: flex;
    gap: var(--s3);
    align-items: center;
    text-align: left;
    padding: var(--s2) var(--s3);
    border: 1px solid transparent;
    border-left: 3px solid transparent;
    font-family: var(--font-body);
    letter-spacing: 0;
    clip-path: none;
    border-radius: var(--radius);
  }
  .item:hover:not(.disabled) { background: var(--accent-soft); border-color: transparent; border-left-color: var(--accent); }
  .item.active { background: var(--accent-soft); border-left-color: var(--accent); }
  .item.active .title { color: var(--accent); }
  .item.disabled { opacity: 0.55; cursor: default; }
  .glyph { width: 1.2rem; text-align: center; color: var(--accent); }
  .labels { display: flex; flex-direction: column; line-height: 1.2; }
  .title { font-family: var(--font-display); font-weight: 600; font-size: 1.02rem; letter-spacing: 0.03em; }
  .hint { font-size: 0.78rem; color: var(--text-dim); }
  .account { margin-top: var(--s3); padding: 0 var(--s2); }
  .account select { width: 100%; }
</style>
