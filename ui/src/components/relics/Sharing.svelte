<script lang="ts">
  // Répartition conseillée : qui prend quelle relique.
  import { api, type RelicOverview, type RelicPlan, type RelicRank } from "../../lib/api";
  import { app, catalogue } from "../../lib/store.svelte";
  import { slotNames, statName, statValue } from "../../lib/format";
  import { nameOf, setName } from "../../lib/kits";
  import { byId, rankNames, relics, score, setEnglish } from "../../lib/relics.svelte";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import Meter from "../Meter.svelte";
  import Term from "../Term.svelte";

  let { data }: { data: RelicOverview } = $props();
  const known = $derived(byId(data.relics));
  const moving = $derived(data.report.characters.filter((c) => c.changes.length));
  const settled = $derived([...data.report.characters.filter((c) => !c.changes.length)].sort((a, b) => b.now - a.now));
  const swaps = $derived(moving.reduce((n, c) => n + c.changes.length, 0));
  let saving = $state(0);
  let all = $state(false);
  const shown = $derived(all || moving.length <= 10 ? moving : moving.slice(0, 8));

  async function done(c: RelicPlan) {
    const account = app.account;
    if (!account) return;
    saving = c.id;
    const ok = await app.run(async () => (await api.relicsWear(account.id, c.id, c.changes.map((x) => x.relic)), true), `Équipement de ${nameOf(c.id)} mis à jour dans l'app.`);
    if (ok) app.revision++;
    saving = 0;
  }
</script>

{#snippet rankPicker(c: RelicPlan)}
  <select aria-label="Place de {nameOf(c.id)} dans la répartition" title={rankNames.find((r) => r.id === c.rank)?.hint} value={c.rank} onchange={(e) => relics.rank(c.id, e.currentTarget.value as RelicRank)}>
    {#each rankNames as r (r.id)}<option value={r.id}>{r.label}</option>{/each}
  </select>
{/snippet}

<p class="lead">
  {#if swaps}
    <strong>{swaps} échange{swaps > 1 ? "s" : ""}</strong> à faire pour <strong>{moving.length} personnage{moving.length > 1 ? "s" : ""}</strong>, du plus utile au moins utile. Fais-les en jeu, puis coche-les ici.
  {:else}
    Tes reliques connues sont déjà bien réparties : aucun échange n'apporterait un vrai gain.
  {/if}
</p>

<div class="plans">
  {#each shown as c (c.id)}
    <section class="panel plan">
      <header>
        <button class="ghost who" onclick={() => app.go("character", { id: String(c.id), tab: "moi" })}>
          <GameImage path={catalogue.characters.get(c.id)?.icon ?? ""} alt="" size={52} round />
          <h3>{nameOf(c.id)}</h3>
        </button>
        <span class="grow"></span>
        <span class="gain num" aria-label="Équipement noté {score(c.now)} sur 100, {score(c.after)} après les échanges"><span class="dim">{score(c.now)}</span><Icon name="to" size={16} /><b>{score(c.after)}</b></span>
        {@render rankPicker(c)}
      </header>
      <ul>
        {#each c.changes as x (x.slot)}
          {@const r = known.get(x.relic)}
          {#if r}
            <li>
              <GameImage path={catalogue.relics.get(r.piece_id)?.icon ?? ""} alt="" size={40} />
              <div class="what">
                <span><strong>{slotNames[x.slot]}</strong> <span title={setEnglish(r.set_id)}>{setName(r.set_id)}</span></span>
                <span class="small dim">{statName(r.main.property)} · {r.subs.map((s) => `${statName(s.property)} ${statValue(s.property, s.value)}`).join(", ")}</span>
              </div>
              <span class="small num dim">+{r.level}{#if r.level < (catalogue.relics.get(r.piece_id)?.max_level ?? 15)}, à monter{/if}</span>
              <span class="from">
                {#if x.from !== null}
                  <span class="small dim">chez</span><GameImage path={catalogue.characters.get(x.from)?.icon ?? ""} alt="" size={26} round /><span class="small">{nameOf(x.from)}</span>
                {:else}<span class="small dim">dans ton sac</span>{/if}
              </span>
            </li>
          {/if}
        {/each}
      </ul>
      <footer><button disabled={saving !== 0 || relics.working} onclick={() => done(c)}><Icon name="check" size={16} />C'est fait en jeu</button></footer>
    </section>
  {/each}
</div>
{#if moving.length > shown.length}
  <p class="more"><button onclick={() => (all = true)}>Voir les {moving.length - shown.length} autres personnages</button></p>
{/if}

{#if settled.length}
  <section class="panel stack settled">
    <h2>Rien à changer</h2>
    <ul class="grid" style:--min="320px">
      {#each settled as c (c.id)}
        <li class="calm">
          <GameImage path={catalogue.characters.get(c.id)?.icon ?? ""} alt="" size={36} round />
          <span class="name">{nameOf(c.id)}</span>
          <Meter value={c.now} label="Équipement de {nameOf(c.id)}" ring size={38} />
          {@render rankPicker(c)}
        </li>
      {/each}
    </ul>
  </section>
{/if}

<p class="small dim foot">
  L'équipement est noté sur 100 d'après le kit Expert du personnage : ensembles, stats principales, sous-stats et stats visées. C'est un classement, pas un combat simulé : un écart d'un ou deux points ne veut rien dire. Une relique à monter compte pour ce qu'elle donne en moyenne une fois au maximum. Voir aussi la <Term word="Note de relique">note d'une relique</Term>.
  {#if data.report.unknown.length}
    {data.report.unknown.length > 1 ? `${data.report.unknown.length} personnages sont laissés de côté, car leurs reliques ne sont pas connues` : "Un personnage est laissé de côté, car ses reliques ne sont pas connues"} : {data.report.unknown.slice(0, 6).map(nameOf).join(", ")}{data.report.unknown.length > 6 ? "…" : ""}.
  {/if}
</p>

<style>
  .lead { margin: var(--s4) 0; }
  .plans { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(520px, 100%), 1fr)); gap: var(--s4); align-items: start; }
  .plan { display: flex; flex-direction: column; gap: var(--s3); min-width: 0; }
  header { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s2) var(--s3); }
  .who { padding: 0; gap: var(--s3); border-radius: var(--radius-s); text-align: left; }
  .gain { display: inline-flex; align-items: center; gap: var(--s2); font-size: 1.15rem; }
  .gain b { color: var(--accent); font-size: 1.4rem; font-family: var(--font-figures); font-weight: 600; }
  ul { list-style: none; margin: 0; padding: 0; }
  .plan li { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s2) var(--s3); padding: var(--s2) 0; border-top: 1px solid var(--edge); }
  .what { flex: 1 1 220px; min-width: 0; display: flex; flex-direction: column; }
  .from { display: inline-flex; align-items: center; gap: var(--s1); min-width: 8.5em; }
  footer { display: flex; justify-content: flex-end; }
  strong { font-weight: 600; }
  .more { text-align: center; margin-top: var(--s4); }
  .settled { margin-top: var(--s4); }
  .calm { display: flex; align-items: center; gap: var(--s3); min-width: 0; }
  .name { flex: 1; min-width: 0; }
  .foot { margin-top: var(--s4); max-width: 95ch; }
</style>
