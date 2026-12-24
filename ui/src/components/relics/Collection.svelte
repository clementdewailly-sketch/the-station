<script module lang="ts">
  import type { RelicVerdict } from "../../lib/api";
  // Gardés d'une visite à l'autre.
  const view = $state({ verdict: "" as "" | RelicVerdict, slot: "", where: "" as "" | "worn" | "bag", search: "" });
</script>

<script lang="ts">
  // Toutes les reliques connues, avec quoi en faire.
  import { api, type JudgedRelic, type RelicOverview } from "../../lib/api";
  import { app, catalogue } from "../../lib/store.svelte";
  import { slotNames } from "../../lib/format";
  import { nameOf, setName } from "../../lib/kits";
  import { advice, byId, score, setEnglish, verdictNames } from "../../lib/relics.svelte";
  import { ask } from "../../lib/dialogs";
  import Empty from "../Empty.svelte";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import RelicCard from "./RelicCard.svelte";

  let { data }: { data: RelicOverview } = $props();
  const PAGE = 60;
  let limit = $state(PAGE);

  const known = $derived(byId(data.relics));
  const order = Object.keys(verdictNames) as RelicVerdict[];
  const counts = $derived(new Map(order.map((v) => [v, data.report.relics.filter((r) => r.verdict === v).length])));
  const flat = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  const fit = (j: JudgedRelic) => j.best.find((b) => b.id === j.to) ?? j.worn ?? j.best[0];

  const list = $derived.by(() => {
    const q = flat(view.search.trim());
    return data.report.relics
      .flatMap((j) => {
        const r = known.get(j.id);
        return r ? [{ j, r }] : [];
      })
      .filter(({ j, r }) =>
        (!view.verdict || j.verdict === view.verdict)
        && (!view.slot || r.slot === view.slot)
        && (!view.where || (r.owner === null) === (view.where === "bag"))
        && (!q || flat([setName(r.set_id), setEnglish(r.set_id), r.owner === null ? "" : nameOf(r.owner), j.to === null ? "" : nameOf(j.to)].join(" ")).includes(q)))
      .sort((a, b) => order.indexOf(a.j.verdict) - order.indexOf(b.j.verdict) || (fit(b.j)?.full ?? 0) - (fit(a.j)?.full ?? 0));
  });
  const trash = $derived(view.verdict === "salvage" ? list.filter((x) => x.r.owner === null).map((x) => x.r.id) : []);

  $effect(() => {
    void [view.verdict, view.slot, view.where, view.search];
    limit = PAGE;
  });

  async function forget(ids: string[]) {
    const account = app.account;
    if (!account) return;
    if (ids.length > 1 && !(await ask(`Retirer ${ids.length} reliques de l'app ? Fais-le après les avoir recyclées en jeu. Rien ne change dans le jeu.`))) return;
    const ok = await app.run(async () => (await api.relicsForget(account.id, ids), true), ids.length > 1 ? `${ids.length} reliques retirées de l'app.` : "Relique retirée de l'app.");
    if (ok) app.revision++;
  }
</script>

<div class="filters">
  <div class="row chips" role="group" aria-label="Conseil">
    <button aria-pressed={!view.verdict} onclick={() => (view.verdict = "")}>Toutes <span class="num dim">{data.report.relics.length}</span></button>
    {#each order as v (v)}
      {#if counts.get(v)}
        <button aria-pressed={view.verdict === v} onclick={() => (view.verdict = view.verdict === v ? "" : v)}><Icon name={verdictNames[v].icon} size={15} />{verdictNames[v].plural} <span class="num dim">{counts.get(v)}</span></button>
      {/if}
    {/each}
  </div>
  <div class="row">
    <label class="search"><Icon name="search" /><input type="search" placeholder="Ensemble ou personnage" aria-label="Chercher un ensemble ou un personnage" bind:value={view.search} /></label>
    <select aria-label="Emplacement" bind:value={view.slot}>
      <option value="">Tous les emplacements</option>
      {#each Object.entries(slotNames) as [id, n] (id)}<option value={id}>{n}</option>{/each}
    </select>
    <select aria-label="Portée ou non" bind:value={view.where}>
      <option value="">Portées et non portées</option>
      <option value="worn">Portées</option>
      <option value="bag">Dans le sac</option>
    </select>
    <span class="grow"></span>
    {#if trash.length > 1}<button class="danger" onclick={() => forget(trash)}><Icon name="delete" size={16} />Retirer ces {trash.length} reliques de l'app</button>{/if}
  </div>
</div>

{#if view.verdict === "salvage"}
  <p class="notice small">Conseil d'après les kits actuels : un futur personnage pourrait changer d'avis. Garde au moins ce qui a deux bonnes sous-stats si ton sac n'est pas plein. L'app ne recycle rien à ta place.</p>
{/if}

{#if list.length}
  <div class="grid cards" style:--min="250px">
    {#each list.slice(0, limit) as { j, r } (r.id)}
      {@const v = verdictNames[j.verdict]}
      {@const f = fit(j)}
      <RelicCard relic={r} watch={j.watch}>
        {#snippet note()}
          {#if f}
            <span class="note" title="Note sur 100 pour {nameOf(f.id)}{f.full - f.note > 1 ? `, puis ${score(f.full)} en moyenne une fois montée` : ''}">
              <b class="num">{score(f.note)}</b>{#if f.full - f.note > 1}<span class="small dim num">→ {score(f.full)}</span>{/if}
            </span>
          {/if}
        {/snippet}
        <div class="foot">
          <span class="row tags"><span class="tag {v.tone}"><Icon name={v.icon} size={13} />{v.label}</span>{#if r.owner === null}<span class="tag">Dans le sac</span>{/if}</span>
          <p class="small">{advice(j, nameOf)}</p>
          {#if j.best.length}
            <div class="best small dim">
              <span>Va le mieux à</span>
              {#each j.best.slice(0, 4) as b (b.id)}<span class="fan" title="{nameOf(b.id)} : {score(b.note)} sur 100{b.set_ok ? '' : ', hors de ses ensembles'}"><GameImage path={catalogue.characters.get(b.id)?.icon ?? ""} alt={nameOf(b.id)} size={26} round /><span class="num">{score(b.full)}</span></span>{/each}
            </div>
          {/if}
          {#if r.owner === null}<button class="ghost forget" onclick={() => forget([r.id])}><Icon name="delete" size={15} />Je ne l'ai plus</button>{/if}
        </div>
      </RelicCard>
    {/each}
  </div>
  {#if list.length > limit}<p class="more"><button onclick={() => (limit += PAGE)}>En voir plus ({list.length - limit} restantes)</button></p>{/if}
{:else}
  <Empty icon="search" title="Aucune relique ne correspond" text="Change les filtres pour en voir d'autres." />
{/if}

<style>
  .filters { display: flex; flex-direction: column; gap: var(--s3); margin: var(--s4) 0; }
  .chips { gap: var(--s2); }
  .chips button { padding: var(--s1) var(--s3); }
  .chips button[aria-pressed="true"] { background: var(--button); color: var(--button-ink); }
  .chips button[aria-pressed="true"] .dim { color: inherit; }
  .search { display: flex; align-items: center; }
  .notice { margin-bottom: var(--s4); }
  .cards { align-items: stretch; }
  .note { display: flex; flex-direction: column; align-items: flex-end; line-height: 1.15; }
  .note b { font-family: var(--font-figures); font-size: 1.5rem; font-weight: 600; }
  .foot { display: flex; flex-direction: column; gap: var(--s2); margin-top: auto; border-top: 1px solid var(--edge); padding-top: var(--s2); }
  .tags { gap: var(--s1); }
  .best { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s1) var(--s2); }
  .fan { display: inline-flex; align-items: center; gap: 4px; }
  .forget { align-self: flex-start; min-height: 0; padding: var(--s1) var(--s2); margin-left: calc(var(--s2) * -1); font-size: 0.85rem; color: var(--text-dim); }
  .more { text-align: center; margin-top: var(--s4); }
  @media (max-width: 700px) { .forget { min-height: 2.2rem; } }
</style>
