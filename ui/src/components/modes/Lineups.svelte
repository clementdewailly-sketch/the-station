<script lang="ts">
  // Équipes publiées par des joueurs sur HoYoLAB : qui jouer à chaque étape, et
  // avec quoi. L'explication de l'auteur se lit chez lui.
  import { actus, lineupUrl, phaseNames, type Lineup, type Stage } from "../../lib/actus.svelte";
  import { api } from "../../lib/api";
  import { date } from "../../lib/format";
  import { bondStates, matches } from "../../lib/modes";
  import { bondName, modes, placeNames, unitName } from "../../lib/modes.svelte";
  import { app } from "../../lib/store.svelte";
  import Empty from "../Empty.svelte";
  import Icon from "../Icon.svelte";
  import Segmented from "../Segmented.svelte";
  import BondChip from "./BondChip.svelte";
  import SearchBox from "./SearchBox.svelte";
  import UnitFace from "./UnitFace.svelte";

  let search = $state("");
  /** Étape affichée pour chaque équipe ; la fin par défaut. */
  let phases = $state<Record<string, Stage["phase"]>>({});

  const pack = $derived(modes.pack!.currency);
  const units = (ids: number[]) => ids.flatMap((id) => modes.units.get(id) ?? []);
  const named = (list: { id: number; name: string; desc: string }[], ids: number[]) => ids.flatMap((id) => list.find((x) => x.id === id) ?? []);
  // Une autre saison a d'autres personnages : ses équipes n'ont plus de sens.
  const lineups = $derived(actus.pack?.season === pack.season ? actus.pack.lineups : []);
  const shown = $derived(
    lineups.filter((l) => {
      const team = units(l.stages.flatMap((s) => [...s.front, ...s.back]));
      return matches(search, l.title, l.author, ...team.flatMap((u) => [unitName(u), u.en, ...u.bonds.map(bondName)]));
    }),
  );
  const stageOf = (l: Lineup) => l.stages.find((s) => s.phase === phases[l.id]) ?? l.stages.at(-1)!;

  function use(l: Lineup, s: Stage) {
    const [front, back] = [units(s.front), units(s.back)].map((x) => x.map((u) => u.id));
    modes.comp = { name: "", front, back, emblems: {}, level: Math.min(10, Math.max(front.length + back.length, 1)) };
    app.toast("ok", `Équipe de ${l.author} placée dans le composeur.`);
    app.setParams({ tab: "compose" });
  }
</script>

<div class="stack all">
  <div class="row">
    <SearchBox bind:value={search} label="Personnage, synergie ou auteur" />
    <span class="small dim grow">Équipes les plus suivies sur HoYoLAB, dans leur ordre. Ce sont des avis de joueurs, pas un classement de l'app. Sur la page de l'auteur, tu trouves aussi le « code de guide » à copier.</span>
  </div>
  {#each shown as l (l.id)}
    {@const s = stageOf(l)}
    {@const team = units([...s.front, ...s.back])}
    <article class="panel stack">
      <div class="row head">
        <div class="grow">
          <h2>{l.title}</h2>
          <p class="small dim">par <strong>{l.author}</strong>, version {l.version}, revue le {date(l.edited_at)}{["", ...l.labels, ...(l.hard ? ["Compatible avec Jeu surcadencé"] : [])].join(". ")}</p>
        </div>
        <Segmented label="Étape de la partie, {l.title}" value={s.phase} onchange={(p) => (phases[l.id] = p)} options={l.stages.map((x) => ({ id: x.phase, label: phaseNames[x.phase] }))} />
      </div>
      <div class="rows">
        {#each ["front", "back"] as const as place (place)}
          {#if s[place].length}
            <div class="line">
              <span class="small dim">{placeNames[place]}</span>
              <ul class="team">
                {#each units(s[place]) as u (u.id)}
                  {@const gear = named(pack.items, s.items[u.id] ?? [])}
                  <li class:carry={s.carry.includes(u.id)}>
                    <UnitFace unit={u} size={52} />
                    <span class="small who">{unitName(u)}</span>
                    {#if gear.length}<span class="gear dim">{gear.map((g) => g.name).join(", ")}</span>{/if}
                  </li>
                {/each}
              </ul>
            </div>
          {/if}
        {/each}
      </div>
      {#if s.others.length}<p class="small dim">Avec aussi : {s.others.join(", ")}.</p>{/if}
      <div class="row bonds">{#each bondStates(pack, team).filter((b) => b.tier) as b (b.bond.id)}<BondChip state={b} />{/each}</div>
      {#if l.strategies.length || l.environments.length}
        <p class="small">
          {#if l.strategies.length}<span class="dim">Stratégies :</span> {#each named(pack.strategies, l.strategies) as x, i (x.id)}{i ? ", " : ""}<span title={x.desc}>{x.name}</span>{/each}.{/if}
          {#if l.environments.length}<span class="dim">Environnements :</span> {#each named(pack.environments, l.environments) as x, i (x.id)}{i ? ", " : ""}<span title={x.desc}>{x.name}</span>{/each}.{/if}
        </p>
      {/if}
      <div class="row">
        <button onclick={() => use(l, s)}><Icon name="suggest" size={16} />Ouvrir dans le composeur</button>
        <button class="ghost" onclick={() => api.openLink(lineupUrl(l))}><Icon name="external" size={16} />Lire l'explication de {l.author}</button>
      </div>
    </article>
  {:else}
    <Empty icon="characters" title={lineups.length ? "Aucune équipe trouvée" : "Pas encore d'équipes"} text={lineups.length ? "Essaie un autre personnage ou une autre synergie." : "Les équipes de la saison arrivent dès que des joueurs en publient sur HoYoLAB."} />
  {/each}
</div>

<style>
  .all { gap: var(--s4); }
  .head { align-items: flex-start; }
  /* Certains auteurs écrivent leur titre sans une seule espace. */
  .head > .grow { flex-basis: min(100%, 260px); min-width: 0; overflow-wrap: anywhere; }
  h2 { font-size: 1.1rem; }
  .rows { display: flex; flex-direction: column; gap: var(--s4); }
  .line { display: flex; flex-direction: column; gap: var(--s2); }
  .team { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(116px, 1fr)); gap: var(--s3); }
  li { display: flex; flex-direction: column; align-items: center; text-align: center; gap: var(--s1); padding: var(--s2); border-radius: var(--radius-s); }
  .carry { background: color-mix(in srgb, var(--accent) 10%, transparent); }
  .who { font-weight: 600; margin-top: var(--s1); }
  .gear { font-size: 0.8rem; line-height: 1.3; }
  .bonds { gap: var(--s2); }
</style>
