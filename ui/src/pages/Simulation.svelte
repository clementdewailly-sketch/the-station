<script lang="ts">
  import { tick } from "svelte";
  import { api, type Live, type ModeView, type NodePlan, type OwnedCharacter, type Report } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { date, pageTitle } from "../lib/format";
  import { cyclesFor, duration, inCycles, modeNames, percent, remaining, simulation, verdict, type Mode } from "../lib/simulation.svelte";
  import { allTeams, myTeams, type MyTeams } from "../lib/my-teams";
  import BossPanel from "../components/simulation/BossPanel.svelte";
  import Odds from "../components/simulation/Odds.svelte";
  import Replay from "../components/simulation/Replay.svelte";
  import ReportView from "../components/simulation/ReportView.svelte";
  import TeamPicker from "../components/simulation/TeamPicker.svelte";
  import Empty from "../components/Empty.svelte";
  import Icon from "../components/Icon.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import ShareButton from "../components/share/ShareButton.svelte";
  import { fromSimulation, fromTeam } from "../lib/share/make";
  import Segmented from "../components/Segmented.svelte";
  import Tabs from "../components/Tabs.svelte";
  import Team from "../components/Team.svelte";

  let owned = $state.raw<OwnedCharacter[]>([]);
  let mine = $state.raw<MyTeams>({ saved: [], seen: [] });
  let loaded = $state(false);
  let plans = $state.raw<NodePlan[] | null>(null);
  let planError = $state("");
  let report = $state.raw<Report | null>(null);
  let live = $state.raw<Live | null>(null);
  let working = $state(false);
  let failure = $state("");
  let picking = $state(false);
  let results = $state<HTMLElement>();

  // Mode, combat et équipe vivent dans l'adresse de la page : on les retrouve en revenant.
  const mode = $derived((app.params.mode as Mode) || "moc");
  const index = $derived(Number(app.params.node ?? 0));
  const team = $derived((app.params.team ?? "").split(",").filter(Boolean).map(Number));

  const views = $derived(simulation.now?.modes ?? []);
  const view = $derived<ModeView | undefined>(views.find((m) => m.mode === mode) ?? views[0]);
  const node = $derived(view?.nodes[index] ?? view?.nodes[0]);
  const covered = $derived(new Set(simulation.now?.covered ?? []));
  const ranked = $derived(plans?.[index]?.ranked ?? []);
  const picks = $derived(plans?.map((p) => (p.pick === null ? null : p.ranked[p.pick])) ?? []);
  const shared = $derived(picks.slice(0, view?.distinct ?? 0));
  const cycles = $derived(view && shared.every(Boolean) ? shared.reduce((n, t, i) => n + cyclesFor(t!.clear, view.nodes[i].first), 0) : null);
  const goal = $derived(view ? view.nodes.slice(0, view.distinct).reduce((n, x) => n + cyclesFor(x.goal, x.first), 0) : 0);
  const total = $derived(view && inCycles(view.mode) && cycles !== null ? ` Total : ${cycles > 60 ? "plus de 60" : cycles} cycles, pour un repère de ${goal}.` : "");
  const seen = $derived(allTeams(mine).filter((t) => t.characters.length === 4 && t.characters.every((c) => covered.has(c))).slice(0, 8));

  $effect(() => {
    void app.revision;
    const acc = app.account;
    void simulation.load();
    // Les noms des traces majeures viennent des fiches.
    void catalogue.needSheets().catch(() => {});
    if (!acc) return void (loaded = true);
    void Promise.all([api.characters(acc.id), myTeams(acc.id)]).then(
      ([c, m]) => { owned = c; mine = m; loaded = true; },
      () => (loaded = true),
    );
  });

  // Meilleures équipes du mode ouvert.
  $effect(() => {
    void app.revision;
    const acc = app.account;
    const m = view?.mode;
    plans = null;
    planError = "";
    if (!acc || !m || owned.length < 4) return;
    let current = true;
    simulation.plan(acc.id, m).then(
      (p) => { if (current) plans = p; },
      (e) => { if (current) planError = e instanceof Error ? e.message : String(e); },
    );
    return () => (current = false);
  });

  // Analyse de l'équipe choisie.
  $effect(() => {
    void app.revision;
    const acc = app.account;
    const m = view?.mode;
    const ids = team;
    report = null;
    live = null;
    failure = "";
    working = false;
    if (!acc || !m || !node || !ids.length) return;
    let current = true;
    working = true;
    // Les combats complets arrivent bien avant l'analyse : on les montre dès qu'ils sont là.
    simulation.live(acc.id, m, index, ids).then((l) => { if (current) live = l; }, () => {});
    simulation.analyse(acc.id, m, index, ids).then(
      (r) => { if (current) { report = r; working = false; } },
      (e) => { if (current) { failure = e instanceof Error ? e.message : String(e); working = false; } },
    );
    return () => (current = false);
  });

  function open(p: { mode?: string; node?: number; team?: number[] }) {
    app.setParams({
      ...(p.mode ? { mode: p.mode } : {}),
      ...(p.node !== undefined ? { node: String(p.node) } : {}),
      ...(p.team ? { team: p.team.join(",") } : {}),
    });
    // Le résultat s'affiche sous la liste des équipes : on y amène le regard.
    if (p.team?.length) void tick().then(() => results?.scrollIntoView({ behavior: app.theme.motion === "full" ? "smooth" : "auto", block: "start" }));
  }

  const time = (clear: number, i = index) => (view ? duration(view.mode, clear, view.nodes[i].first) : "");
</script>

<PageHeader title={pageTitle("simulation")}>
  Les ennemis en cours, le résultat attendu de tes équipes, et ce qui les ferait vraiment progresser.
</PageHeader>

{#if simulation.error}
  <Empty icon="boss" title="Boss indisponibles" text={simulation.error} />
{:else if view && node}
  <Tabs label="Mode de jeu" value={view.mode} tabs={views.map((m) => ({ id: m.mode, label: modeNames[m.mode] }))} onchange={(m) => open({ mode: m, node: 0, team: [] })} />

  <div class="row bar-row">
    <Segmented label="Combat" value={index} options={view.nodes.map((n, i) => ({ id: i, label: n.name }))} onchange={(i) => open({ node: i, team: [] })} />
    <span class="grow"></span>
    <span class="small dim">
      {view.name}{#if view.end}, jusqu'au {date(view.end)} (encore {remaining(view.end)}){:else}, édition la plus récente connue (dates non fournies){/if}
    </span>
  </div>

  <div class="columns">
    <div class="stack main">
      {#if !app.account}
        <section class="panel"><Empty icon="simulation" title="Ajoute ton compte pour simuler tes équipes" text="Les boss sont visibles sans compte. Avec tes personnages, l'app teste tes équipes et cherche quoi améliorer.">
          <button class="primary" onclick={() => app.go("account")}>Ajouter mon compte</button>
        </Empty></section>
      {:else if loaded}
        <section class="panel stack">
          <div class="row">
            <h2 class="grow">Équipe</h2>
            {#if team.length}
              <ShareButton label={report ? "Partager le résultat" : "Partager"} make={() => (report && view && node ? fromSimulation(view, index, node, report) : fromTeam(team))} />
            {/if}
            <button class={team.length ? "" : "primary"} onclick={() => (picking = true)}><Icon name={team.length ? "edit" : "plus"} size={16} />{team.length ? "Changer" : "Composer une équipe"}</button>
          </div>
          {#if team.length}<div class="fill"><Team ids={team} size={48} names /></div>{/if}

          {#if owned.length < 4}
            <p class="notice small">Importe tes personnages pour que l'app te propose tes meilleures équipes.</p>
          {:else if planError}
            <p class="notice small">{planError}</p>
          {:else if !plans}
            <p class="dim row wait" aria-live="polite"><Icon name="simulation" size={18} /><span class="grow">Recherche de tes meilleures équipes pour ce mode…</span></p>
          {:else if ranked.length}
            <h3>Tes meilleures équipes ici</h3>
            <ul>
              {#each ranked.slice(0, 5) as t (t.team.join())}
                {@const v = verdict(t.clear, node.goal, view.mode)}
                <li>
                  <button class="ghost pick" aria-pressed={t.team.join() === team.join()} onclick={() => open({ team: t.team })}>
                    <Team ids={t.team} size={40} />
                    <span class="grow"></span>
                    {#if picks[index] === t && view.distinct > 1 && index < view.distinct}<span class="tag accent" title="Chaque personnage ne sert qu'une fois entre les combats">Retenue</span>{/if}
                    <span class="num">{time(t.clear)}</span>
                    {#if view.mode !== "pf" && t.wins !== null && t.wins < 0.5}<span class="tag danger word" title="Part des combats gagnés contre le vrai comportement des ennemis">{percent(t.wins)} gagnés</span>
                    {:else}<span class="tag {v.tone} word">{v.title}</span>{/if}
                  </button>
                </li>
              {/each}
            </ul>
          {:else}
            <p class="dim">Aucune équipe complète trouvée avec tes personnages de niveau 60 et plus. Tu peux en composer une toi-même.</p>
          {/if}

          {#if seen.length}
            <h3>Tes équipes</h3>
            <ul class="seen">{#each seen as t (t.key)}<li><button class="ghost pick" aria-pressed={t.characters.join() === team.join()} onclick={() => open({ team: t.characters })}><span class="col">{#if t.name}<span class="small">{t.name}</span>{/if}<Team ids={t.characters} size={34} /></span></button></li>{/each}</ul>
          {/if}
        </section>

        <div bind:this={results} class="anchor">
          {#if live}<div class="rise"><Odds {live} mode={view.mode} {node} /></div>{/if}
        </div>
      {/if}
    </div>

    <aside class="stack">
      {#if plans && view.distinct > 1 && shared.some(Boolean)}
        <section class="panel stack">
          <h2>Répartition conseillée</h2>
          <p class="small dim">Une équipe par combat, sans personnage en double.{total}</p>
          <ul>
            {#each shared as t, i (i)}
              <li>
                <button class="ghost pick" aria-pressed={i === index && t?.team.join() === team.join()} disabled={!t} onclick={() => t && open({ node: i, team: t.team })}>
                  <span class="col grow"><span class="small dim">{view.nodes[i].name}</span>{#if t}<Team ids={t.team} size={36} />{:else}<span>Pas assez de personnages montés</span>{/if}</span>
                  {#if t}<span class="num small">{time(t.clear, i)}</span>{/if}
                </button>
              </li>
            {/each}
          </ul>
        </section>
      {/if}
      <section class="panel stack">
        <h2>Ennemis</h2>
        <BossPanel {node} chosen={report?.choice ?? null} />
      </section>
    </aside>
  </div>

  <div class="stack results below">
    {#if live}<div class="rise"><Replay {live} mode={view.mode} /></div>{/if}
    {#if working}
      <section class="panel wait-panel" aria-live="polite">
        <span class="disc"><Icon name="simulation" size={24} /></span>
        <p><strong>{live ? "Recherche de conseils" : "Simulation en cours"}</strong></p>
        <p class="dim small">L'app rejoue ce combat des milliers de fois en changeant un réglage à la fois. Un long combat peut demander une minute, surtout sur iPhone.</p>
      </section>
    {:else if failure}
      <p class="notice">{failure}</p>
    {:else if report}
      <div class="stack rise results">
        <ReportView {report} mode={view.mode} {node} onswap={(out, into) => open({ team: team.map((x) => (x === out ? into : x)) })} />
      </div>
    {/if}
  </div>

  <p class="small dim foot">Ennemis relevés le {date(simulation.now!.info.built_at)} dans les données publiques du jeu (DimbreathBot), images de StarRailTextures, © HoYoverse. Seul ce qui est déjà en ligne est montré. L'Univers parallèle et les Guerres des monnaies ont leur propre page : ils ne sont pas simulés, car l'équipe s'y construit en cours de partie.</p>
{:else}
  <p class="dim">Lecture des boss…</p>
{/if}

{#if picking}
  <TeamPicker {team} {owned} {covered} onclose={() => (picking = false)} onpick={(t) => { picking = false; open({ team: t }); }} />
{/if}

<style>
  .anchor { scroll-margin-top: var(--s4); }
  .anchor:not(:has(*)) { display: none; }
  .below { margin-top: var(--s4); }
  .below:not(:has(*)) { display: none; }
  .bar-row { margin: var(--s4) 0; }
  .columns { display: grid; grid-template-columns: minmax(0, 1.75fr) minmax(300px, 1fr); gap: var(--s4); align-items: start; }
  .main, aside, .results { gap: var(--s4); min-width: 0; }
  ul { list-style: none; margin: 0 calc(var(--s2) * -1); padding: 0; display: flex; flex-direction: column; }
  .seen { flex-flow: row wrap; gap: var(--s2) var(--s4); }
  .pick { width: 100%; justify-content: flex-start; text-align: left; gap: var(--s3); padding: var(--s2); border-radius: var(--radius-s); font-weight: 400; }
  .pick[aria-pressed="true"] { background: var(--fill); }
  .col { display: flex; flex-direction: column; gap: 4px; }
  .word { min-width: 6.4em; justify-content: center; text-align: center; }
  .wait { gap: var(--s2); }
  .wait :global(svg), .disc :global(svg) { animation: breathe 1.4s ease-in-out infinite; }
  .wait-panel { display: flex; flex-direction: column; align-items: center; text-align: center; gap: var(--s2); padding: var(--s6) var(--s4); }
  .disc { display: grid; place-items: center; width: 56px; height: 56px; border-radius: 50%; background: var(--fill); color: var(--accent); }
  .foot { margin-top: var(--s5); max-width: 90ch; }
  strong { font-weight: 600; }
  @keyframes breathe { 50% { opacity: 0.35; } }
  @media (max-width: 700px) { .pick { flex-wrap: wrap; } }
  @media (max-width: 1080px) { .columns { grid-template-columns: minmax(0, 1fr); } }
</style>
