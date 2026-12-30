<script lang="ts">
  // Résultat d'une simulation : verdict, dégâts de chacun, constats et conseils.
  import type { Advice, CombatNode, ModeView, Report, Rescue } from "../../lib/api";
  import { app, catalogue } from "../../lib/store.svelte";
  import { gendered, statName } from "../../lib/format";
  import { adviceText, big, cyclesFor, duration, effortNames, findingText, inCycles, mainKinds, percent, verdict, who } from "../../lib/simulation.svelte";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import Meter from "../Meter.svelte";

  let { report, mode, node, onswap }: {
    report: Report;
    mode: ModeView["mode"];
    node: CombatNode;
    onswap: (out: number, into: number) => void;
  } = $props();

  const v = $derived(verdict(report.clear, report.goal, mode));
  const time = (av: number) => duration(mode, av, node.first);
  const spread = $derived(
    inCycles(mode)
      ? cyclesFor(report.best, node.first) === cyclesFor(report.worst, node.first) ? "" : `Entre ${cyclesFor(report.best, node.first)} et ${time(report.worst)} selon le déroulé.`
      : mode === "pf" ? `Entre ${time(report.worst)} et ${time(report.best)} selon le déroulé.`
      : `Entre ${Math.round(report.best)} et ${Math.round(report.worst)} VA selon le déroulé.`,
  );
  const builds: Advice[] = $derived(report.advices.filter((a) => a.kind !== "swap"));
  const swaps = $derived(report.advices.filter((a) => a.kind === "swap"));
  const icon = (id: number) => catalogue.characters.get(id)?.icon ?? "";
  const special = $derived(node.waves.flat().some((f) => f.rank === 2 && f.toughness <= 0));
  const assumed = $derived(report.allies.filter((a) => a.assumed));
  /** Effets du combat que la simulation ne connaît pas encore : à dire avec le résultat, pas en bas de page. */
  const ignored = $derived([...node.effects, ...node.choices].filter((e) => !e.simulated).map((e) => `«\u00a0${gendered(e.name)}\u00a0»`));
  const approximations = $derived([
    ...report.allies.flatMap((a) => a.gaps.map((g) => `${who(a.id)} : ${g}`)),
    ...node.waves.flat().filter((f) => f.gaps !== 0).map((f) => (f.gaps === null ? `Le comportement de ${gendered(f.name)} est inconnu.` : `${gendered(f.name)} : ${f.gaps} ${f.gaps > 1 ? "détails de son comportement ne sont" : "détail de son comportement n'est"} pas encore ${f.gaps > 1 ? "reproduits" : "reproduit"}.`)),
    ...(special ? ["Un ennemi a une barre de robustesse spéciale, que la simulation ne sait pas vider : les équipes de Rupture valent mieux que ce résultat."] : []),
    ...[...node.effects, ...node.choices.filter((c) => c.id === report.choice)].flatMap((e) => (!e.simulated ? [`${e.name} n'est pas compté.`] : e.note ? [e.note] : [])),
  ]);
  /** « 2, 3 et 4 », selon la numérotation affichée. */
  const planned = $derived(
    new Intl.ListFormat("fr-FR").format((report.plan?.steps ?? []).map((s) => String(builds.indexOf(report.advices[s]) + 1))),
  );
  let all = $state(false);
  const first = 5;
</script>

{#snippet row(a: Advice | Rescue, rank: number | null)}
  {@const t = adviceText(a)}
  <li>
    <button class="ghost advice" onclick={() => (a.kind === "swap" ? onswap(a.out, a.in) : app.go("character", { id: String(a.character), tab: "moi" }))}>
      {#if rank !== null}<span class="rank num">{rank}</span>{/if}
      <GameImage path={icon(a.kind === "swap" ? a.in : a.character)} alt={who(a.character)} size={44} round />
      <span class="grow what"><strong>{t.title}</strong><span class="small dim">{a.kind === "swap" ? t.detail : `${who(a.character)}. ${t.detail}`}</span></span>
      {#if "wins" in a}
        <span class="gain"><b class="num">{percent(a.wins)}</b><span class="small dim">de victoires</span></span>
      {:else}
        <span class="gain"><b class="num">−{percent(a.gain)}</b><span class="small dim num">{time(a.clear)}</span></span>
      {/if}
      <span class="tag effort">{effortNames[a.effort]}</span>
    </button>
  </li>
{/snippet}

<section class="panel stack verdict">
  <div class="row top">
    <div class="grow stack" style="gap: var(--s1)">
      <span class="tag {v.tone}">{v.title}</span>
      <p class="big-num">{time(report.clear)}</p>
      <p class="small dim">{mode === "pf" ? "Score" : "Rythme"} moyen, si personne ne tombe</p>
      <p>{v.text}</p>
      <p class="small dim">Repère : {time(report.goal)}{inCycles(mode) || mode === "pf" ? " pour ce combat" : ", notre estimation d'un très bon rythme (VA : valeur d'action, le temps du combat)"}. {spread}</p>
    </div>
    <div class="allies">
      {#each report.allies as a (a.id)}
        <div class="ally">
          <GameImage path={icon(a.id)} alt="" size={38} round />
          <div class="grow">
            <div class="row line"><strong class="grow">{who(a.id)}</strong><span class="num">{percent(a.share)}</span></div>
            <Meter value={a.share * 100} label="Part des dégâts de {who(a.id)}" thin />
            <span class="small dim">{#if a.share >= 0.05}{mainKinds(a.kinds)}{:else}{a.healing + a.shielding > 0 ? "protège l'équipe" : "soutient l'équipe"}{/if}</span>
            {#if a.share >= 0.05}<span class="small dim num rate">{big(a.rate)} de dégâts pour 100 VA</span>{/if}
          </div>
        </div>
      {/each}
      <p class="small dim">Équipe : <span class="num">{big(report.allies.reduce((sum, a) => sum + a.rate, 0))}</span> de dégâts pour 100 VA. La VA est la valeur d'action, le temps du combat.</p>
    </div>
  </div>
  {#if ignored.length}
    <p class="notice small">Résultat à prendre avec prudence : la simulation ne compte pas encore {new Intl.ListFormat("fr-FR").format(ignored)}, {ignored.length > 1 ? "des effets" : "un effet"} de ce combat.</p>
  {/if}
  {#if assumed.length}
    <p class="notice small">Reliques inconnues pour {assumed.map((a) => who(a.id)).join(", ")} : un build recommandé est supposé. Importe tes personnages pour un résultat qui te ressemble.</p>
  {/if}
</section>

{#if report.odds.wins < 0.95 && !(mode === "pf" && !report.odds.rescues.length)}
  <section class="panel stack">
    <header>
      <h2>{mode === "pf" ? "Pour marquer tous les points plus souvent" : "Pour gagner plus souvent"}</h2>
      <p class="small dim">Chaque changement a été rejoué avec les mêmes tirages que l'équipe actuelle, {mode === "pf" ? `qui marque tous les points dans ${percent(report.odds.wins)} des combats` : `qui gagne ${percent(report.odds.wins)} du temps`}.</p>
    </header>
    {#if report.odds.rescues.length}
      <ol class="stagger">{#each report.odds.rescues as a, i (i)}{@render row(a, i + 1)}{/each}</ol>
    {:else}
      <p>{report.odds.wins < 0.05
        ? `Aucun changement seul ne suffit ici : l'équipe retire en moyenne ${percent(report.odds.done)} des PV adverses. Il faut cumuler plusieurs améliorations, ou essayer une autre équipe.`
        : "Aucun changement seul ne fait nettement monter les chances de victoire. Les conseils de vitesse ci-dessous restent valables."}</p>
    {/if}
  </section>
{/if}

<section class="panel stack">
  <header>
    <h2>{mode === "pf" ? "Pour un meilleur score" : report.odds.wins < 0.95 ? "Pour aller plus vite" : "À améliorer pour ce combat"}</h2>
    <p class="small dim">Chaque conseil a été essayé en simulation. Le gain est la baisse mesurée {mode === "pf" ? "du temps qu'il faudrait pour marquer tous les points" : "de la durée du combat"}, et le classement tient compte de l'effort demandé.</p>
  </header>
  {#if builds.length}
    <ol class="stagger">{#each all ? builds : builds.slice(0, first) as a, i (i)}{@render row(a, i + 1)}{/each}</ol>
    {#if builds.length > first}<button class="more" onclick={() => (all = !all)}>{all ? "Voir moins" : `Voir les ${builds.length - first} autres conseils`}</button>{/if}
    {#if report.plan}
      <p class="fill"><strong>En suivant les conseils {planned}</strong>, {mode === "pf" ? "le score" : "le combat"} passe de {time(report.clear)} à {time(report.plan.clear)}{mode === "pf" ? "" : `, soit −${percent(1 - report.plan.clear / report.clear)}`}.</p>
    {/if}
  {:else}
    <p class="dim">Aucun changement essayé ne fait gagner un temps net et régulier. {swaps.length ? "Le gain le plus sûr est dans la composition de l'équipe." : "Cette équipe est déjà bien réglée pour ce combat."}</p>
  {/if}
  {#if swaps.length}
    <h3>Autres équipiers à essayer</h3>
    <ul>{#each swaps as a (a.kind === "swap" ? `${a.out}/${a.in}` : 0)}{@render row(a, null)}{/each}</ul>
  {/if}
</section>

{#if report.findings.length || report.allies.some((a) => a.wants.length)}
  <section class="panel stack">
    <h2>Ce que montre le combat</h2>
    <div class="findings">
      {#each report.findings as f}
        {@const t = findingText(f)}
        <div class="finding">
          <span class="disc {t.tone}"><Icon name={t.icon} size={18} /></span>
          <div><strong>{t.title}</strong><p class="small dim">{t.text}</p></div>
        </div>
      {/each}
    </div>
    {#if report.allies.some((a) => a.wants.length)}
      <h3>Sous-stats à chercher</h3>
      <div class="wants">
        {#each report.allies.filter((a) => a.wants.length) as a (a.id)}
          <div class="row want">
            <GameImage path={icon(a.id)} alt={who(a.id)} size={32} round />
            {#each a.wants.slice(0, 3) as [p, g] (p)}<span class="tag">{statName(p)} <span class="num dim">−{(g * 100).toLocaleString("fr-FR", { maximumFractionDigits: 1 })} %</span></span>{/each}
          </div>
        {/each}
      </div>
      <p class="small dim">Temps gagné avec quatre jets de plus sur chaque stat, dans cette équipe et contre ces ennemis.</p>
    {/if}
  </section>
{/if}

<details class="panel limits">
  <summary>Comment lire ce résultat</summary>
  <div class="stack small dim">
    <p>{report.tests.toLocaleString("fr-FR")} combats joués pour cette analyse, sur ton ordinateur. Les chances de victoire viennent de combats joués avec de vrais tirages : critiques, cibles des ennemis et effets au hasard. Pour comparer deux réglages, l'analyse prend au contraire des coups moyens, afin que la chance ne fausse pas l'écart. Les écarts entre deux réglages d'une même équipe sont plus fiables que le temps exact, ou que la comparaison de deux équipes très différentes.</p>
    <p>Les ennemis suivent les règles écrites dans les données du jeu : ordre de leurs attaques, cibles, phases et invocations. L'équipe est jouée par l'app, qui ne se trompe pas mais n'a pas tes idées : un bon joueur peut faire mieux. Seuls les gains retrouvés dans au moins trois variantes du combat sur quatre sont montrés.</p>
    {#if approximations.length}<ul>{#each [...new Set(approximations)] as g}<li>{g}</li>{/each}</ul>{/if}
  </div>
</details>

<style>
  .top { align-items: flex-start; gap: var(--s5); }
  .top > .stack { min-width: 260px; align-items: flex-start; }
  .allies { flex: 1; min-width: 280px; display: flex; flex-direction: column; gap: var(--s3); }
  .rate { display: block; }
  .ally { display: flex; gap: var(--s3); align-items: center; }
  .line { gap: var(--s2); flex-wrap: nowrap; }
  strong { font-weight: 600; }
  ol, .panel > ul { list-style: none; margin: 0 calc(var(--s2) * -1); padding: 0; display: flex; flex-direction: column; }
  .advice { width: 100%; justify-content: flex-start; text-align: left; gap: var(--s3); padding: var(--s2); border-radius: var(--radius-s); font-weight: 400; }
  .rank { width: 1.4em; text-align: center; color: var(--text-dim); }
  .what { display: flex; flex-direction: column; min-width: 0; }
  .gain { display: flex; flex-direction: column; align-items: flex-end; white-space: nowrap; }
  .gain b { color: var(--ok); font-weight: 600; }
  .effort { min-width: 7.6em; justify-content: center; text-align: center; }
  .more { align-self: flex-start; }
  .findings { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 320px), 1fr)); gap: var(--s4); }
  .finding { display: flex; gap: var(--s3); }
  .disc { flex: none; display: grid; place-items: center; width: 36px; height: 36px; border-radius: 50%; background: var(--fill); color: var(--accent); }
  .disc.ok { color: var(--ok); }
  .disc.danger { color: var(--danger); }
  .wants { display: flex; flex-wrap: wrap; gap: var(--s3) var(--s5); }
  .want { gap: var(--s2); }
  .limits summary { cursor: pointer; font-weight: 500; }
  .limits > div { margin-top: var(--s3); max-width: 90ch; }
  .limits ul { margin: 0; padding-left: 1.2em; }
  @media (max-width: 760px) { .effort { display: none; } }
</style>
