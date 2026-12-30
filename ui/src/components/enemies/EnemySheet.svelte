<script lang="ts">
  // Fiche d'un ennemi : statistiques à un niveau choisi, résistances, attaques, guide.
  import { app, catalogue } from "../../lib/store.svelte";
  import { gendered, int } from "../../lib/format";
  import { controlName, enemyName, hitTarget, percentText, plainText, rankNames, stateEffect } from "../../lib/effects";
  import { enemyStats, type Enemy, type EnemyHit, type EnemyPack, type EnemyState } from "../../lib/reference";
  import { elementIds, modeNames, type Mode } from "../../lib/simulation.svelte";
  import FoeArt from "../simulation/FoeArt.svelte";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";

  let { enemy, pack, places, version = "" }: { enemy: Enemy; pack: EnemyPack; /** Numéro du monstre dans le combat en cours, quand on vient de là. */ version?: string; /** Modes de fin de jeu où il se trouve en ce moment. */ places: string[] } = $props();
  let level = $state(95);
  const s = $derived(enemyStats(pack, enemy, level));
  const element = (i: number) => catalogue.elements.get(elementIds[i]);
  const pct = (n: number) => `${int(n * 100)} %`;
  /** Une phase n'est montrée que si elle change quelque chose. */
  const phases = $derived((enemy.phases ?? []).filter((p) => String(p.faible) !== String(enemy.faible) || String(p.res) !== String(enemy.res)));
  const attacks = $derived(enemy.attaques.map((a) => ({ ...a, coups: enemy.versions?.[version]?.[a.id] ?? a.coups })).filter((a) => a.texte || a.coups?.some((h) => h.pct !== undefined) || a.etats?.length));
  const guard = $derived(Object.entries(enemy.res_malus ?? {}));

  const hit = (h: EnemyHit) => `${percentText(h.pct!)} ${h.base === "pv" ? "des PV max" : "de son ATQ"} sur ${hitTarget(h.sur)}${h.n ? `, en ${h.n} coups` : ""}${h.si ? ", sous condition" : ""}`;
  function stateText(e: EnemyState): string {
    const values = (e.v ?? []).map(stateEffect).filter(Boolean);
    return [
      `sur ${hitTarget(e.sur)}`,
      values.join(", "),
      e.chance !== undefined ? `${percentText(e.chance)} de chances de base` : "",
      e.duree !== undefined ? `${plainText(e.duree)} tour${e.duree === 1 ? "" : "s"}` : "",
      e.max !== undefined && e.max !== 1 ? `${plainText(e.max)} cumuls au plus` : "",
      e.si ? "sous condition" : "",
    ].filter(Boolean).join(" · ");
  }
</script>

{#snippet table(res: number[], weak: number[])}
  <ul class="res">
    {#each res as r, i (i)}
      <li class:weak={weak.includes(i)}><GameImage path={element(i)?.icon ?? ""} alt={element(i)?.name ?? ""} size={26} bare /><span class="num">{pct(r)}</span>{#if weak.includes(i)}<span class="small">Faible</span>{/if}</li>
    {/each}
  </ul>
{/snippet}

<button class="ghost small back" onclick={() => app.go("enemies")}><Icon name="left" size={16} />Tous les ennemis</button>
<header class="panel">
  <div class="art"><FoeArt icon={enemy.sans_image ? "" : enemy.icone} figure alt="" /></div>
  <div class="stack who">
    <div>
      <h1>{enemyName(enemy)}</h1>
      <p class="dim"><span lang="en">{enemy.en}</span></p>
    </div>
    <div class="row tags">
      <span class="tag" class:accent={enemy.rang >= 2}>{rankNames[enemy.rang]}</span>
      {#if enemy.camp}<span class="tag">{pack.camps[enemy.camp]?.fr}</span>{/if}
      {#each places as m (m)}<button class="tag accent" onclick={() => app.go("simulation", { mode: m })}>En ce moment : {modeNames[m as Mode]}</button>{/each}
    </div>
    <h2 class="caps">Résistances de base</h2>
    {@render table(enemy.res, enemy.faible)}
    {#if guard.length}<p class="small"><span class="dim">Résiste aussi aux effets :</span> {guard.map(([id, v]) => `${controlName(id)} ${pct(v)}`).join(", ")}</p>{/if}
  </div>
</header>

<div class="cols">
  <div class="stack all">
    <section class="panel stack">
      <h2>Attaques et capacités</h2>
      {#if enemy.versions?.[version]}<p class="notice small">Montants de la version affrontée en ce moment, différents de l'ennemi de base.</p>{/if}
      {#each attacks as a (a.id)}
        <article class="stack">
          <div class="row head">
            <h3>{gendered(a.fr)}</h3>
            {#if a.genre}<span class="tag">{a.genre}</span>{/if}
            {#if a.menace}<span class="tag danger">Attaque dangereuse</span>{/if}
            {#if a.el !== undefined}<span class="small" style:color="var(--el-{elementIds[a.el].toLowerCase()})">{element(a.el)?.name}</span>{/if}
            {#if a.phases && (enemy.phases?.length ?? 0) > 1}<span class="small dim">Phase {a.phases.join(" et ")}</span>{/if}
          </div>
          {#if a.texte}<p>{gendered(a.texte)}</p>{/if}
          {#if a.coups?.some((h) => h.pct !== undefined) || a.etats?.length || a.energie}
            <ul class="facts small">
              {#each (a.coups ?? []).filter((h) => h.pct !== undefined) as h, i (i)}<li>{hit(h)}</li>{/each}
              {#each a.etats ?? [] as e, i (i)}<li><strong class:bad={e.malus}>{gendered(e.fr)}</strong> {stateText(e)}</li>{/each}
              {#if a.energie}<li>Donne {a.energie} d'énergie à chaque personnage touché</li>{/if}
            </ul>
          {/if}
        </article>
      {:else}<p class="dim">Aucune attaque connue.</p>{/each}
    </section>
  </div>

  <aside class="stack all">
    <section class="panel stack">
      <div class="row"><h2 class="grow">Statistiques</h2><strong class="num">Niveau {level}</strong></div>
      <input type="range" min="1" max="100" bind:value={level} aria-label="Niveau de l'ennemi" />
      <dl>
        <div><dt>PV</dt><dd class="num">{int(s.hp)}</dd></div>
        <div><dt>ATQ</dt><dd class="num">{int(s.atk)}</dd></div>
        <div><dt>DÉF</dt><dd class="num">{int(s.def)}</dd></div>
        <div><dt>VIT</dt><dd class="num">{String(s.spd).replace(".", ",")}</dd></div>
        <div><dt>Robustesse</dt><dd class="num">{enemy.robustesse || "Spéciale"}{#if (enemy.barres ?? 1) > 1}{" "}× {enemy.barres}{/if}</dd></div>
        <div><dt>Chances d'effet</dt><dd class="num">{pct(s.effectHit)}</dd></div>
        <div><dt>RÉS aux effets</dt><dd class="num">{pct(s.effectRes)}</dd></div>
        {#if enemy.crit}<div><dt>Taux CRIT</dt><dd class="num">{pct(enemy.crit)}</dd></div>{/if}
      </dl>
      <p class="small dim">Valeurs de base. Les modes de fin de jeu multiplient surtout les PV : leurs vraies valeurs sont dans « Boss et simulation ».</p>
    </section>

    {#each phases as p (p.n)}
      <section class="panel stack"><h2>Résistances en phase {p.n}</h2>{@render table(p.res, p.faible)}</section>
    {/each}

    {#if enemy.guide}
      <section class="panel stack">
        <h2>Mécanismes en fin de jeu</h2>
        <p class="notice small">Ces règles et ces chiffres valent pour les modes de fin de jeu, pas pour l'ennemi partout.</p>
        {#each enemy.guide.phases as p, i (i)}
          <div class="stack tight"><h3>{gendered(p.fr)}</h3><p class="small">{gendered(p.texte)}</p>{#if p.reponse}<p class="small fill">{gendered(p.reponse)}</p>{/if}</div>
        {/each}
        {#if enemy.guide.mecanismes.length}
          <details>
            <summary>Tous les effets ({enemy.guide.mecanismes.length})</summary>
            {#each enemy.guide.mecanismes as m, i (i)}<p class="small"><strong>{gendered(m.fr)}.</strong> <span class="dim">{gendered(m.texte)}</span></p>{/each}
          </details>
        {/if}
      </section>
    {/if}
  </aside>
</div>
<p class="small dim foot">Données publiques du jeu, lues dans ses scripts. © HoYoverse.</p>

<style>
  .back { margin-bottom: var(--s3); padding-left: 0; }
  header { display: grid; grid-template-columns: minmax(150px, 260px) 1fr; gap: var(--s5); align-items: center; }
  .art { height: 230px; display: grid; grid-template: minmax(0, 1fr) / minmax(0, 1fr); }
  .who { min-width: 0; }
  .tags { gap: var(--s2); }
  button.tag { min-height: 0; }
  .res { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: var(--s2); }
  .res li { display: flex; flex-direction: column; align-items: center; gap: 2px; min-width: 58px; padding: var(--s2); background: var(--fill); border-radius: var(--radius-s); corner-shape: var(--corner); }
  .res .weak { box-shadow: inset 0 0 0 1.5px var(--accent); }
  .res .weak .small { color: var(--accent); }
  .cols { display: grid; grid-template-columns: minmax(0, 1.9fr) minmax(300px, 1fr); gap: var(--s4); margin-top: var(--s4); align-items: start; }
  .all { gap: var(--s4); min-width: 0; }
  article { gap: var(--s2); }
  article + article { padding-top: var(--s4); border-top: 1px solid var(--edge); }
  article p { max-width: 78ch; }
  .head { gap: var(--s1) var(--s3); }
  .facts { margin: 0; padding-left: 1.2rem; }
  .facts li::marker { color: var(--accent); }
  .facts strong { font-weight: 600; }
  .bad { color: var(--danger); }
  dl { margin: 0; display: flex; flex-direction: column; }
  dl div { display: flex; justify-content: space-between; gap: var(--s3); padding: var(--s1) 0; border-bottom: 1px solid var(--edge); }
  dt { color: var(--text-dim); }
  dd { margin: 0; font-weight: 600; }
  .tight { gap: var(--s2); }
  details p { margin-top: var(--s2); }
  .foot { margin-top: var(--s4); }
  @media (max-width: 900px) { .cols { grid-template-columns: minmax(0, 1fr); } }
  @media (max-width: 700px) { header { grid-template-columns: minmax(0, 1fr); gap: var(--s4); } .art { height: 190px; } }
</style>
