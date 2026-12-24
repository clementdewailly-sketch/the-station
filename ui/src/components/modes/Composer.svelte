<script module lang="ts">
  // Réglages gardés d'une visite à l'autre.
  const pool = $state({ search: "", cost: 0, bond: 0, place: "" as "" | "front" | "back" });
  const wish = $state({ first: 0, firstAt: 0, second: 0, secondAt: 0, maxCost: 5, keep: true });
</script>

<script lang="ts">
  // Composeur d'équipe des Guerres des monnaies : synergies en direct, qui
  // ajouter, et recherche d'équipes pour une synergie visée.
  import { BACK_MAX, FRONT_MAX, additions, bondStates, compose, matches, type Bond, type Comp, type Proposal, type Unit } from "../../lib/modes";
  import { bondKinds, bondName, modes, placeNames, unitName } from "../../lib/modes.svelte";
  import { app } from "../../lib/store.svelte";
  import { ask } from "../../lib/dialogs";
  import { plural } from "../../lib/format";
  import Empty from "../Empty.svelte";
  import Icon from "../Icon.svelte";
  import Segmented from "../Segmented.svelte";
  import BondChip from "./BondChip.svelte";
  import SearchBox from "./SearchBox.svelte";
  import UnitFace from "./UnitFace.svelte";
  import UnitModal from "./UnitModal.svelte";

  let { target }: { /** Synergie demandée par un objectif. */ target?: { bond: number; at: number } } = $props();

  const pack = $derived(modes.pack!.currency);
  const comp = $derived(modes.comp);
  const maxLevel = $derived(Math.min(10, pack.levels.length));
  const rows = $derived({ front: list(comp.front), back: list(comp.back) });
  const team = $derived([...rows.front, ...rows.back]);
  const states = $derived(bondStates(pack, team, comp.emblems));
  const next = $derived(team.length && team.length < maxLevel ? additions(pack, team, comp.emblems, 6) : []);
  const emblems = $derived(new Set(pack.items.flatMap((i) => i.bond ?? [])));
  const choices = $derived(pack.bonds.filter((b) => b.kind === "class" || b.kind === "faction"));
  const plans = $derived(modes.logs.currency.of<Comp>("plan"));

  let detail = $state.raw<Unit | null>(null);
  let proposals = $state.raw<Proposal[] | null>(null);
  let searching = $state(false);
  let name = $state("");

  function list(ids: number[]) {
    return ids.flatMap((id) => modes.units.get(id) ?? []);
  }

  const shown = $derived(
    pack.units
      .filter((u) => !comp.front.includes(u.id) && !comp.back.includes(u.id))
      .filter((u) => (!pool.cost || u.cost === pool.cost) && (!pool.bond || u.bonds.includes(pool.bond)) && (!pool.place || !u.place || u.place === pool.place))
      .filter((u) => matches(pool.search, unitName(u), u.en, ...u.bonds.map(bondName)))
      .sort((a, b) => a.cost - b.cost || unitName(a).localeCompare(unitName(b), "fr")),
  );

  function add(u: Unit) {
    if (team.length >= maxLevel) return app.toast("info", `L'équipe est complète : ${maxLevel} personnages au niveau ${maxLevel}.`);
    const room = { front: comp.front.length < FRONT_MAX, back: comp.back.length < BACK_MAX };
    const place = u.place ?? (room.front ? "front" : "back");
    if (!room[place]) return app.toast("info", `${placeNames[place]} pleine : ${place === "front" ? FRONT_MAX : BACK_MAX} places. Fais passer quelqu'un sur l'autre ligne.`);
    comp[place].push(u.id);
    comp.level = Math.max(comp.level, team.length);
  }
  function remove(id: number) {
    comp.front = comp.front.filter((x) => x !== id);
    comp.back = comp.back.filter((x) => x !== id);
  }
  function swap(u: Unit) {
    const from = comp.front.includes(u.id) ? "front" : "back";
    const to = from === "front" ? "back" : "front";
    if (u.place) return app.toast("info", `${unitName(u)} ne joue qu'en ${placeNames[u.place].toLowerCase()}.`);
    if (comp[to].length >= (to === "front" ? FRONT_MAX : BACK_MAX)) return app.toast("info", `${placeNames[to]} pleine.`);
    remove(u.id);
    comp[to].push(u.id);
  }
  function emblem(bond: number, step: number) {
    comp.emblems[bond] = Math.max(0, Math.min(5, (comp.emblems[bond] ?? 0) + step));
  }

  const tiersOf = (id: number) => modes.bonds.get(id)?.tiers ?? [];
  function pickFirst(id: number, at = tiersOf(id)[Math.min(1, tiersOf(id).length - 1)]?.at ?? 0) {
    wish.first = id;
    wish.firstAt = at;
  }
  function pickSecond(id: number) {
    wish.second = id;
    wish.secondAt = tiersOf(id)[0]?.at ?? 0;
  }

  async function search() {
    searching = true;
    // Laisse l'écran afficher l'attente avant le calcul.
    await new Promise((r) => setTimeout(r, 30));
    proposals = compose(pack, {
      targets: [{ bond: wish.first, at: wish.firstAt }, { bond: wish.second, at: wish.secondAt }].filter((t) => t.bond),
      keep: wish.keep ? team.map((u) => u.id) : [],
      avoid: [],
      size: comp.level,
      maxCost: wish.maxCost,
      emblems: $state.snapshot(comp.emblems),
    });
    searching = false;
  }
  // Un objectif ouvre le composeur sur sa synergie, au niveau maximal et sans l'équipe en cours.
  $effect(() => {
    if (!target) return;
    pickFirst(target.bond, target.at);
    pickSecond(0);
    wish.keep = false;
    wish.maxCost = 5;
    comp.level = maxLevel;
    void search();
  });

  async function savePlan(e: Event) {
    e.preventDefault();
    const label = name.trim() || states.filter((s) => s.tier && s.bond.kind !== "unique").slice(0, 2).map((s) => `${s.bond.name} ${s.tier!.at}`).join(" + ") || "Composition";
    if (await modes.logs.currency.save("plan", { ...$state.snapshot(comp), name: label.slice(0, 60) }, undefined, `« ${label} » enregistrée.`)) name = "";
  }
  async function removePlan(id: string, label: string) {
    if (await ask(`Supprimer la composition « ${label} » ?`)) await modes.logs.currency.remove(id);
  }
</script>

{#snippet slotRow(place: "front" | "back")}
  <div class="line">
    <span class="caps">{placeNames[place]} <span class="num">{rows[place].length}/{place === "front" ? FRONT_MAX : BACK_MAX}</span></span>
    <div class="slots">
      {#each rows[place] as u (u.id)}
        <div class="slot">
          <button class="ghost face" title="{unitName(u)} : voir sa fiche" onclick={() => (detail = u)}><UnitFace unit={u} size={58} /><span class="small">{unitName(u)}</span></button>
          <span class="tools">
            {#if !u.place}<button class="ghost" title="Changer de ligne" aria-label="Changer {unitName(u)} de ligne" onclick={() => swap(u)}><Icon name="swap" size={14} /></button>{/if}
            <button class="ghost" title="Retirer" aria-label="Retirer {unitName(u)}" onclick={() => remove(u.id)}><Icon name="close" size={14} /></button>
          </span>
        </div>
      {/each}
      {#each { length: place === "front" ? FRONT_MAX - rows.front.length : Math.max(0, Math.min(3, comp.level - FRONT_MAX - rows.back.length)) }, i (i)}<span class="empty" aria-hidden="true"></span>{/each}
    </div>
  </div>
{/snippet}

<div class="layout">
  <div class="stack main">
    <section class="panel stack">
      <div class="row">
        <h2 class="grow">Ton équipe <span class="dim num">{team.length}/{comp.level}</span></h2>
        <label>Niveau <select bind:value={comp.level}>{#each { length: maxLevel }, i (i)}{#if i + 1 >= team.length}<option value={i + 1}>{i + 1}</option>{/if}{/each}</select></label>
        <button class="ghost" disabled={!team.length && !Object.values(comp.emblems).some(Boolean)} onclick={() => modes.clear()}><Icon name="undo" size={16} />Vider</button>
      </div>
      {@render slotRow("front")}
      {@render slotRow("back")}
      {#if next.length}
        <div class="stack tight">
          <span class="caps">Qui ajouter</span>
          <div class="next">
            {#each next as a (a.unit.id)}
              <button class="fill" onclick={() => add(a.unit)}>
                <UnitFace unit={a.unit} size={40} />
                <span class="who"><strong>{unitName(a.unit)}</strong>
                  <span class="small dim">
                    {#if a.opens.length}<span class="accent">Active {a.opens.map((s) => `${s.bond.name} ${s.tier!.at}`).join(", ")}</span>
                    {:else}{a.feeds.map((s) => `${s.bond.name} ${s.count}/${s.next!.at}`).join(", ")}{/if}
                  </span>
                </span>
              </button>
            {/each}
          </div>
        </div>
      {/if}
    </section>

    <section class="panel stack">
      <h2>Proposer une équipe</h2>
      <div class="row wish">
        <label class="field"><span>Synergie visée</span>
          <select value={wish.first} onchange={(e) => pickFirst(Number(e.currentTarget.value))}>
            <option value={0}>Aucune en particulier</option>
            {#each ["class", "faction"] as const as k (k)}<optgroup label={bondKinds[k]}>{#each choices.filter((b) => b.kind === k) as b (b.id)}{@render option(b)}{/each}</optgroup>{/each}
          </select>
        </label>
        {#if wish.first}
          <div class="field"><span>Palier</span><Segmented label="Palier visé" bind:value={wish.firstAt} options={tiersOf(wish.first).map((t) => ({ id: t.at, label: String(t.at) }))} /></div>
          <label class="field"><span>Et aussi</span>
            <select value={wish.second} onchange={(e) => pickSecond(Number(e.currentTarget.value))}>
              <option value={0}>Rien d'autre</option>
              {#each choices.filter((b) => b.id !== wish.first) as b (b.id)}{@render option(b)}{/each}
            </select>
          </label>
          {#if wish.second}<div class="field"><span>Palier</span><Segmented label="Palier de la deuxième synergie" bind:value={wish.secondAt} options={tiersOf(wish.second).map((t) => ({ id: t.at, label: String(t.at) }))} /></div>{/if}
        {/if}
        <div class="field"><span>Coût maximal</span><Segmented label="Coût maximal d'un personnage" bind:value={wish.maxCost} options={[2, 3, 4, 5].map((n) => ({ id: n, label: String(n) }))} /></div>
      </div>
      <div class="row">
        {#if team.length}<label class="grow"><input type="checkbox" bind:checked={wish.keep} /> Garder les personnages déjà placés</label>{:else}<span class="grow"></span>{/if}
        <button class="primary" disabled={searching} onclick={search}><Icon name="suggest" />{searching ? "Calcul…" : `Chercher à ${comp.level} personnages`}</button>
      </div>
      {#if proposals}
        {#if !proposals.length}
          <p class="notice">Aucune équipe possible : les personnages gardés ne tiennent pas sur les deux lignes, ou dépassent le niveau choisi.</p>
        {:else}
          <div class="stack">
            {#each proposals as p, i (i)}
              <article class="fill stack">
                <div class="row">
                  <div class="faces grow">{#each p.units as u (u.id)}<button class="ghost bare" title="{unitName(u)} : voir sa fiche" onclick={() => (detail = u)}><UnitFace unit={u} size={44} /></button>{/each}</div>
                  <span class="small dim num" title="Somme des coûts des personnages, en une étoile">{p.cost} pièces d'or</span>
                  <button onclick={() => { modes.use(p.units); app.toast("ok", "Équipe placée dans le composeur."); }}>Utiliser</button>
                </div>
                <div class="row chips">{#each p.states.filter((s) => s.tier) as s (s.bond.id)}<BondChip state={s} />{/each}</div>
                {#each p.missing as x (x.bond)}
                  <p class="small notice">
                    {bondName(x.bond)} : il manque {plural(x.count, "membre")}.
                    {emblems.has(x.bond) ? `À compléter avec ${plural(x.count, "emblème")}, à ajouter dans les synergies.` : "Le jeu n'a pas d'emblème à fabriquer pour cette synergie : il faut une stratégie ou plus de places."}
                  </p>
                {/each}
              </article>
            {/each}
          </div>
          <p class="small dim">Calcul de l'app : elle cherche les équipes qui atteignent ton objectif, puis celles qui activent le plus de paliers, au coût le plus bas. Elle ne juge pas la force d'une synergie : ce n'est pas un classement des meilleures équipes.</p>
        {/if}
      {/if}
    </section>

    <section class="panel stack">
      <div class="row">
        <h2 class="grow">Personnages</h2>
        <SearchBox bind:value={pool.search} label="Nom ou synergie, en français ou en anglais" />
      </div>
      <div class="row">
        <Segmented label="Filtrer par coût" bind:value={pool.cost} options={[{ id: 0, label: "Tous" }, ...[1, 2, 3, 4, 5].map((n) => ({ id: n, label: `Coût ${n}` }))]} />
        <select aria-label="Filtrer par ligne" bind:value={pool.place}><option value="">Les deux lignes</option><option value="front">{placeNames.front}</option><option value="back">{placeNames.back}</option></select>
        <select aria-label="Filtrer par synergie" bind:value={pool.bond}><option value={0}>Toutes les synergies</option>{#each pack.bonds.filter((b) => b.kind !== "armor") as b (b.id)}{@render option(b)}{/each}</select>
      </div>
      {#if shown.length}
        <div class="grid pool" style:--min="215px">
          {#each shown as u (u.id)}
            <div class="fill unit">
              <button class="ghost pick" onclick={() => add(u)} title="Ajouter {unitName(u)}">
                <UnitFace unit={u} size={44} />
                <span class="who"><strong>{unitName(u)}</strong><span class="small dim">{u.bonds.map(bondName).join(", ")}</span></span>
              </button>
              <button class="ghost icon-only" title="Voir sa fiche" aria-label="Fiche de {unitName(u)}" onclick={() => (detail = u)}><Icon name="info" size={16} /></button>
            </div>
          {/each}
        </div>
      {:else}<Empty icon="search" title="Aucun personnage" text="Change les filtres ou la recherche." />{/if}
    </section>
  </div>

  <aside class="stack">
    <section class="panel stack">
      <h2>Synergies</h2>
      {#if states.length}
        <ul class="bonds">
          {#each states as s (s.bond.id)}
            <li class:on={s.tier}>
              <div class="row">
                <button class="ghost bond grow" title="Voir les personnages de cette synergie" onclick={() => (pool.bond = pool.bond === s.bond.id ? 0 : s.bond.id)}>
                  <span class="grow">{s.bond.name}</span><strong class="num">{s.count}</strong>
                </button>
                {#if emblems.has(s.bond.id)}
                  <span class="emblem num" title="Emblèmes : donnent la synergie à un personnage qui ne l'a pas">
                    <button class="ghost" aria-label="Un emblème {s.bond.name} de moins" disabled={!comp.emblems[s.bond.id]} onclick={() => emblem(s.bond.id, -1)}>−</button>
                    {comp.emblems[s.bond.id] ?? 0}
                    <button class="ghost" aria-label="Un emblème {s.bond.name} de plus" onclick={() => emblem(s.bond.id, 1)}>+</button>
                  </span>
                {/if}
              </div>
              <span class="steps num" aria-hidden="true">{#each s.bond.tiers as t (t.at)}<i class:on={s.tier && (s.bond.exact ? t.at === s.tier.at : t.at <= s.tier.at)}>{t.at}</i>{/each}</span>
              <span class="small dim">
                {#if s.tier?.desc}{s.tier.desc}{/if}
                {#if s.next}Encore {s.next.at - s.count} pour le palier {s.next.at}{#if s.bond.exact}, et pas un de plus{/if}.{/if}
              </span>
            </li>
          {/each}
        </ul>
        <p class="small dim">Les − et + comptent tes emblèmes.</p>
      {:else}<p class="dim">Ajoute des personnages : leurs synergies s'affichent ici, avec le prochain palier.</p>{/if}
    </section>

    <section class="panel stack">
      <h2>Mes compositions</h2>
      {#if app.account}
        <form class="row" onsubmit={savePlan}>
          <input class="grow" maxlength="60" placeholder="Nom (facultatif)" aria-label="Nom de la composition" bind:value={name} />
          <button type="submit" disabled={!team.length}><Icon name="save" size={16} />Garder</button>
        </form>
        <ul class="plans">
          {#each plans as p (p.id)}
            <li class="row">
              <button class="ghost grow plan" onclick={() => (modes.comp = structuredClone($state.snapshot(p.data)))}>
                <strong>{p.data.name}</strong>
                <span class="faces">{#each list([...p.data.front, ...p.data.back]) as u (u.id)}<UnitFace unit={u} size={26} cost={false} />{/each}</span>
              </button>
              <button class="ghost icon-only" title="Supprimer" aria-label="Supprimer {p.data.name}" onclick={() => removePlan(p.id, p.data.name)}><Icon name="delete" size={16} /></button>
            </li>
          {:else}<li class="small dim">Aucune pour l'instant.</li>{/each}
        </ul>
      {:else}<p class="dim small">Ajoute ton compte pour garder tes compositions.</p>{/if}
    </section>
  </aside>
</div>

{#snippet option(b: Bond)}<option value={b.id}>{b.name}{b.en ? ` (${b.en})` : ""}</option>{/snippet}

{#if detail}
  {@const u = detail}
  <UnitModal unit={u} onclose={() => (detail = null)} onadd={team.includes(u) ? undefined : () => { add(u); detail = null; }} />
{/if}

<style>
  .layout { display: grid; grid-template-columns: minmax(0, 1fr) 330px; gap: var(--s4); align-items: start; }
  .main { gap: var(--s4); min-width: 0; }
  aside { gap: var(--s4); position: sticky; top: 0; }
  @media (max-width: 1100px) { .layout { grid-template-columns: minmax(0, 1fr); } aside { position: static; } }
  .tight { gap: var(--s2); }
  .line { display: flex; flex-direction: column; gap: var(--s2); }
  .slots { display: flex; flex-wrap: wrap; gap: var(--s2); }
  .slot { position: relative; }
  .slot .face { flex-direction: column; justify-content: flex-start; width: 104px; min-height: 112px; padding: var(--s2); border-radius: var(--radius-s); gap: var(--s2); font-weight: 400; background: var(--fill); }
  .tools { position: absolute; top: 2px; right: 2px; left: 2px; display: flex; justify-content: space-between; pointer-events: none; }
  .tools button { pointer-events: auto; min-height: 26px; width: 26px; padding: 0; color: var(--text-dim); }
  .tools button:last-child { margin-left: auto; }
  .empty { width: 104px; min-height: 112px; border: 1px dashed var(--line); border-radius: var(--radius-s); }
  .next { display: grid; gap: var(--s2); grid-template-columns: repeat(auto-fill, minmax(210px, 1fr)); }
  .next button { justify-content: flex-start; text-align: left; border-radius: var(--radius-s); font-weight: 400; padding: var(--s2); gap: var(--s3); }
  .who { display: flex; flex-direction: column; min-width: 0; line-height: 1.25; }
  .who strong { font-weight: 600; }
  .accent { color: var(--accent); }
  .wish { align-items: flex-end; }
  .wish select { max-width: 270px; }
  .faces { display: inline-flex; flex-wrap: wrap; gap: var(--s2); }
  .bare { padding: 0; min-height: 0; border-radius: 50%; }
  .chips { gap: var(--s1); }
  .unit { display: flex; align-items: center; padding: 0 var(--s1) 0 0; }
  .pick { flex: 1; min-width: 0; justify-content: flex-start; text-align: left; font-weight: 400; gap: var(--s3); padding: var(--s2); border-radius: var(--radius-s); }
  .bonds, .plans { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s3); }
  .bonds li { display: flex; flex-direction: column; gap: 4px; padding-left: var(--s3); border-left: 3px solid var(--line); }
  .bonds li.on { border-color: var(--accent); }
  .bonds .row { flex-wrap: nowrap; gap: var(--s2); }
  .bond { padding: 0; min-height: 0; text-align: left; border-radius: 4px; }
  .emblem { display: inline-flex; align-items: center; font-size: 0.85rem; }
  .emblem button { min-height: 24px; width: 24px; padding: 0; }
  .steps { display: flex; gap: 4px; }
  .steps i { font-style: normal; font-size: 0.78rem; line-height: 18px; min-width: 22px; text-align: center; border-radius: 4px; background: var(--fill); color: var(--text-dim); }
  .steps i.on { background: var(--accent); color: var(--accent-ink); font-weight: 700; }
  .plans .row { flex-wrap: nowrap; gap: 0; }
  .plan { flex-direction: column; align-items: flex-start; gap: var(--s1); padding: var(--s2); border-radius: var(--radius-s); text-align: left; }
</style>
