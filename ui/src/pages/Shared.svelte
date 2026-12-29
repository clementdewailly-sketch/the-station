<script lang="ts">
  // Partage reçu : app.go("shared", { code }). Le lien contient tout, rien n'est téléchargé.
  import { api, type OwnedCharacter } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import Term from "../components/Term.svelte";
  import { characterName, date, endgameNames, gendered, int, runOutcome } from "../lib/format";
  import { changes } from "../lib/history";
  import { asOwned, buildData, open, remember, titleOf } from "../lib/share/make";
  import type { SharedBuild, Snapshot } from "../lib/share/snapshot";
  import { duration, modeNames, percent, simulation, verdict } from "../lib/simulation.svelte";
  import BuildView from "../components/character/BuildView.svelte";
  import CharacterCard from "../components/CharacterCard.svelte";
  import ElementBadge from "../components/ElementBadge.svelte";
  import Empty from "../components/Empty.svelte";
  import GameImage from "../components/GameImage.svelte";
  import Icon from "../components/Icon.svelte";
  import Meter from "../components/Meter.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import Segmented from "../components/Segmented.svelte";
  import ShareButton from "../components/share/ShareButton.svelte";
  import Team from "../components/Team.svelte";

  let s = $state.raw<Snapshot | null>(null);
  let error = $state("");
  let mine = $state.raw<OwnedCharacter[]>([]);
  let shown = $state(0);

  $effect(() => {
    const code = app.params.code ?? "";
    let current = true;
    s = null;
    error = "";
    shown = 0;
    open(code).then(
      (x) => {
        if (!current) return;
        s = x;
        void remember(code, x);
      },
      (e) => current && (error = e instanceof Error ? e.message : String(e)),
    );
    return () => (current = false);
  });
  $effect(() => {
    void app.revision;
    const acc = app.account;
    if (acc) void api.characters(acc.id).then((c) => (mine = c), () => {});
    else mine = [];
  });
  $effect(() => {
    if (s?.kind === "sim") void simulation.load();
  });

  const builds = $derived<SharedBuild[]>(s?.kind === "build" ? [s.build] : s?.kind === "team" ? s.builds : []);
  const one = $derived(builds[shown]);
  const c = $derived(one && catalogue.characters.get(one.character));
  const theirs = $derived(one && s ? asOwned(one, s.at) : null);
  const own = $derived(one && mine.find((o) => o.character_id === one.character));
  const diff = $derived(one?.data && own ? changes(buildData(own), one.data) : []);
  /** Le même combat est-il encore en cours ? */
  const live = $derived(s?.kind === "sim" && simulation.now?.modes.some((m) => m.mode === (s as { mode: string }).mode && m.id === (s as { event: number }).event));
  const nameOf = (id: number) => characterName(catalogue.characters.get(id));
</script>

<PageHeader title={s ? titleOf(s) : "Partage reçu"}>
  {#if s}Partagé {s.by ? `par ${s.by} ` : ""}le {date(s.at)}. Ces données viennent de la personne qui a fait le lien : rien n'est ajouté à ton compte.{:else if !error}Lecture du lien…{/if}
  {#snippet actions()}{#if s}<ShareButton label="Image et lien" make={() => $state.snapshot(s) as Snapshot} />{/if}{/snippet}
</PageHeader>

{#if error}
  <Empty icon="link" title="Lien illisible" text={error}><button onclick={() => app.back()}>Retour</button></Empty>
{:else if s}
  <div class="stack all rise">
    {#if builds.length > 1}
      <section class="panel stack">
        <div class="row">
          <Team ids={builds.map((b) => b.character)} size={52} names />
          <span class="grow"></span>
          <button onclick={() => app.go("simulation", { team: builds.map((b) => b.character).join(",") })}><Icon name="simulation" size={16} />Simuler avec mes personnages</button>
        </div>
      </section>
      <div><Segmented label="Personnage affiché" bind:value={shown} options={builds.map((b, i) => ({ id: i, label: nameOf(b.character) }))} /></div>
    {/if}

    {#if one}
      <section class="panel row">
        {#if c}<GameImage path={c.icon} alt="" size={72} round />{/if}
        <div class="grow stack" style="gap: var(--s1)">
          <h2>{nameOf(one.character)}</h2>
          {#if c}<ElementBadge element={c.element} path={c.path} />{/if}
          {#if one.data}<p>Niveau <strong class="num">{one.data.level}</strong> · Eidolon <strong class="num">{one.data.eidolon}</strong>{#if one.data.ex_eidolon}{" + "}<strong><Term word="Ex-eidolon" /></strong>{/if}</p>{/if}
        </div>
        {#if c}<button onclick={() => app.go("character", { id: String(c.id) })}><Icon name="guide" size={16} />Sa fiche et ses kits</button>{/if}
      </section>
      {#if own && one.data}
        <section class="panel stack">
          <h2>Par rapport au tien</h2>
          {#if diff.length}
            <div class="scroll"><table>
              <thead><tr><th></th><th>Le tien</th><th>Ce build</th></tr></thead>
              <tbody>{#each diff as d}<tr><td class="dim">{d.label}</td><td class="num">{d.from}</td><td class="num"><strong>{d.to}</strong></td></tr>{/each}</tbody>
            </table></div>
          {:else}<p class="dim">Les deux builds sont identiques.</p>{/if}
        </section>
      {/if}
      {#if theirs}<BuildView owned={theirs} foreign />{:else}<p class="dim">Le build de ce personnage n'a pas été partagé.</p>{/if}
    {:else if s.kind === "run"}
      <section class="panel stack">
        <p class="big-num">{runOutcome(s)}</p>
        <p>{endgameNames[s.mode]}{#if s.stage !== null}, étage {s.stage}{/if}{#if s.stars !== null}, <span class="r5">{s.stars} ★</span>{/if}{#if !s.success}{" "}<span class="tag danger">Échec</span>{/if}</p>
        <p class="dim">Joué le {date(s.date)}</p>
      </section>
      {#each s.teams as t, i}
        <section class="panel row">
          <div class="grow stack"><h3>Équipe {i + 1}{#if s.nodes.length === s.teams.length}<span class="dim num">, {int(s.nodes[i])} {s.score !== null ? "points" : "cycles"}</span>{/if}</h3><Team ids={t} size={56} names /></div>
          <button onclick={() => app.go("simulation", { team: t.join(",") })}><Icon name="simulation" size={16} />Simuler avec mes personnages</button>
        </section>
      {/each}
    {:else if s.kind === "sim"}
      {@const v = verdict(s.clear, s.goal, s.mode)}
      <section class="panel stack">
        <div class="row"><span class="tag {v.tone}">{v.title}</span></div>
        <p class="big-num">{duration(s.mode, s.clear, s.first)}</p>
        <p>{modeNames[s.mode]}, {s.title}, {s.fight}{#if s.bossName}. Contre {s.bossName}{/if}</p>
        <p class="dim">Repère : {duration(s.mode, s.goal, s.first)}.{#if s.choice}{" "}Effet choisi : {s.choice}.{/if} Résultat estimé avec les personnages de l'autre joueur.</p>
        {#each s.team as id, i (i)}
          <div class="row ally">
            <GameImage path={catalogue.characters.get(id)?.icon ?? ""} alt="" size={44} round />
            <div class="grow"><div class="row"><strong class="grow">{nameOf(id)}</strong><span class="num">{percent(s.shares[i] ?? 0)}</span></div><Meter value={(s.shares[i] ?? 0) * 100} label="Part des dégâts de {nameOf(id)}" thin /></div>
          </div>
        {/each}
        {#if live}
          {@const x = s}
          <div><button class="primary" onclick={() => app.go("simulation", { mode: x.mode, node: String(x.node), team: x.team.join(",") })}><Icon name="simulation" size={16} />Essayer avec mes personnages</button></div>
        {:else}<p class="small dim">Ce combat n'est plus en cours : il ne peut plus être rejoué dans la simulation.</p>{/if}
      </section>
    {:else if s.kind === "roster"}
      {#if s.records.length}
        <div class="grid" style:--min="220px">
          {#each s.records as r (r.mode)}<section class="panel"><p class="dim small">{endgameNames[r.mode]}{#if r.stage !== null}, étage {r.stage}{/if}</p><p class="record num">{runOutcome(r)}{#if r.stars}{" "}<span class="r5">{r.stars} ★</span>{/if}</p></section>{/each}
        </div>
      {/if}
      <div class="grid" style:--min={app.theme.cards === "portrait" ? "158px" : "260px"}>
        {#each s.characters as [id, level, eidolon, lc, rank] (id)}
          {#if catalogue.characters.has(id)}
            <CharacterCard {id} note={lc ? `${gendered(catalogue.lightCones.get(lc)?.name ?? "Cône")} S${rank}` : ""} owned={asOwned({ character: id, data: { level, eidolon, light_cone: null, traces: [], relics: [], stats: null } }, s.at) ?? undefined} />
          {/if}
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .all { gap: var(--s4); align-items: stretch; }
  .scroll { overflow-x: auto; }
  .ally { flex-wrap: nowrap; }
  .record { font-size: 1.4rem; font-weight: 600; }
  strong { font-weight: 600; }
</style>
