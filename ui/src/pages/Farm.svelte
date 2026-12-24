<script lang="ts">
  import { app, catalogue } from "../lib/store.svelte";
  import { int, pageTitle } from "../lib/format";
  import { amount, farm, itemText, type FarmGoal } from "../lib/farm.svelte";
  import { nameOf } from "../lib/kits";
  import AnimatedNumber from "../components/AnimatedNumber.svelte";
  import Empty from "../components/Empty.svelte";
  import GameImage from "../components/GameImage.svelte";
  import Icon from "../components/Icon.svelte";
  import Meter from "../components/Meter.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import Switch from "../components/Switch.svelte";
  import Tabs from "../components/Tabs.svelte";
  import GoalEditor from "../components/farm/GoalEditor.svelte";
  import GoalPicker from "../components/farm/GoalPicker.svelte";
  import Goals from "../components/farm/Goals.svelte";
  import Items from "../components/farm/Items.svelte";
  import LiveNote from "../components/LiveNote.svelte";
  import Today from "../components/farm/Today.svelte";
  import Upcoming from "../components/farm/Upcoming.svelte";

  let picking = $state(false);
  let editing = $state.raw<FarmGoal | null>(null);
  const tab = $derived(app.params.tab === "materiaux" ? "materiaux" : "planning");
  const saved = $derived(farm.saved);
  const spent = $derived(farm.done.energy);
  const fromAccount = $derived(!!app.account && app.account.level > 0);

  $effect(() => {
    void app.revision;
    void app.account;
    void farm.load();
  });
  const value = (e: Event) => Number((e.currentTarget as HTMLInputElement | HTMLSelectElement).value);
</script>

<PageHeader title={pageTitle("farm")}>
  Où dépenser ton énergie chaque jour, et quand tes personnages seront prêts.
  {#snippet actions()}
    {#if farm.ready && saved.goals.length}<button onclick={() => (picking = true)}><Icon name="plus" />Ajouter un personnage</button>{/if}
  {/snippet}
</PageHeader>

{#if !app.account}
  <section class="panel"><Empty icon="calendar" title="Ajoute ton compte pour créer ton planning" text="L'app part du niveau de tes personnages pour compter ce qu'il leur manque.">
    <button class="primary" onclick={() => app.go("account")}>Ajouter mon compte</button>
  </Empty></section>
{:else if farm.error}
  <section class="panel"><Empty icon="calendar" title="Planning indisponible" text={farm.error}><button onclick={() => farm.load()}><Icon name="refresh" size={16} />Réessayer</button></Empty></section>
{:else if !farm.ready}
  <p class="dim" aria-live="polite">Calcul du planning…</p>
{:else if !saved.goals.length}
  <section class="panel stack">
    {#if farm.suggestions.length}
      <h2>Une proposition pour commencer</h2>
      <p class="dim">{farm.usage.size ? "Les personnages que tu joues le plus et qui ne sont pas finis, d'abord ceux qui demandent le moins d'énergie." : "Tes personnages pas encore finis, d'abord ceux qui demandent le moins d'énergie."}</p>
      <ol class="grid" style:--min="230px">
        {#each farm.suggestions as v (v.goal.id)}
          <li class="fill suggestion"><GameImage path={catalogue.characters.get(v.goal.id)?.icon ?? ""} alt="" size={48} round /><span><strong>{nameOf(v.goal.id)}</strong><span class="small dim num">{int(v.energy)} d'énergie</span></span></li>
        {/each}
      </ol>
      <div class="row">
        <button class="primary" onclick={() => farm.replace(farm.suggestions.map((v) => v.goal))}>Partir de cette proposition</button>
        <button onclick={() => (picking = true)}>Choisir moi-même</button>
      </div>
    {:else}
      <Empty icon="calendar" title="Aucun personnage à monter" text="Choisis ceux que tu veux finir, ou un personnage que tu comptes obtenir.">
        <button class="primary" onclick={() => (picking = true)}>Choisir un personnage</button>
      </Empty>
    {/if}
  </section>
{:else}
  <Tabs label="Planning" value={tab} tabs={[{ id: "planning", label: "Planning", icon: "calendar" }, { id: "materiaux", label: "Matériaux", icon: "data" }]} onchange={(t) => app.setParams({ tab: t })} />

  {#if farm.used.length}
    <p class="notice used">Tes personnages ont progressé : {farm.used.slice(0, 3).map((id) => itemText(id).name).join(", ")}{farm.used.length > 3 ? " et d'autres objets ont été retirés" : " retiré"} de ton stock.</p>
  {/if}

  {#if tab === "materiaux"}<Items />
  {:else}
    <div class="cols">
      <div class="stack main">
        <section class="panel stack">
          <div class="row"><h2 class="grow">Aujourd'hui</h2><span class="num"><strong><AnimatedNumber value={spent} /></strong> <span class="dim">/ {saved.energy} d'énergie</span></span></div>
          <Meter value={saved.energy ? (spent / saved.energy) * 100 : 0} label="Énergie du jour dépensée" />
          <LiveNote />
          <Today />
        </section>
        {#if !saved.stockAt}
          <div class="notice row"><span class="grow">Les dates partent d'un stock vide. Indique tes crédits et tes matériaux pour les avancer.</span><button onclick={() => app.setParams({ tab: "materiaux" })}>Saisir mon stock</button></div>
        {/if}
        <div class="row head">
          <h2 class="grow">Par ordre de priorité</h2>
          {#if farm.views.length > 1 && !farm.isAdvised}<button class="ghost" title="Tes personnages les plus joués d'abord, puis les moins longs à finir" onclick={() => farm.replace(farm.advised(farm.views).map((v) => v.goal))}><Icon name="upgrade" size={16} />Ordre conseillé</button>{/if}
        </div>
        <Goals onedit={(g) => (editing = g)} />
        <Upcoming />
      </div>

      <aside class="stack">
        <section class="panel stack">
          <h2>Ton rythme</h2>
          <label class="field"><span>Énergie dépensée par jour</span><input type="number" min="0" max="1200" step="10" inputmode="numeric" value={saved.energy} onchange={(e) => farm.change({ energy: value(e) })} /></label>
          <p class="small dim">Le jeu en rend 240 par jour. Ajoute 60 par carburant ou recharge.</p>
          <label class="field"><span>Dont gardée pour les reliques</span>
            <select value={saved.relics} onchange={(e) => farm.change({ relics: value(e) })}>{#each [0, 40, 80, 120, 160, 200, 240] as n (n)}<option value={n}>{n ? `${n}, soit ${n / 40} combat${n > 40 ? "s" : ""}` : "Rien, les matériaux d'abord"}</option>{/each}</select>
          </label>
          <Switch checked={saved.daily} label="Entraînement quotidien" hint="Compte ses crédits et son EXP" onchange={(v) => farm.change({ daily: v })} />
          <label class="field"><span>Niveau d'Équilibre</span>
            <select value={saved.balance ?? -1} onchange={(e) => farm.change({ balance: value(e) < 0 ? null : value(e) })}>
              <option value={-1}>{fromAccount ? `${app.account.world_level}, lu sur ta vitrine` : "6, supposé"}</option>
              {#each [0, 1, 2, 3, 4, 5, 6] as n (n)}<option value={n}>{n}</option>{/each}
            </select>
          </label>
        </section>
        <section class="panel stack">
          <h2>Boss de la semaine</h2>
          <div class="row">
            <span class="grow">Encore <strong class="num">{farm.bossesLeft}</strong> sur 3</span>
            <button class="icon-only" aria-label="Un boss déjà fait de plus" title="Déjà fait" disabled={farm.bossesLeft <= 0} onclick={() => farm.setBosses(farm.bossesLeft - 1)}><Icon name="minus" size={14} /></button>
            <button class="icon-only" aria-label="Un boss encore disponible de plus" title="Encore disponible" disabled={farm.bossesLeft >= 3} onclick={() => farm.setBosses(farm.bossesLeft + 1)}><Icon name="plus" size={14} /></button>
          </div>
          <p class="small dim">Ils passent en premier : trois récompenses par semaine, c'est souvent ce qui fait attendre. Retour lundi à 4 h, heure du serveur.</p>
        </section>
        <section class="panel stack">
          <h2>Fiable à quel point ?</h2>
          <p class="small dim"><strong>Exact</strong> : les coûts, l'EXP, les crédits et les matériaux d'ascension.</p>
          <p class="small dim"><strong>Moyenne</strong> : les calices pourpres et les boss de la semaine, au hasard en jeu. Les quantités viennent de relevés de joueurs. La date peut donc bouger de quelques jours.</p>
          <p class="small dim"><strong>Pas compté</strong> : le butin d'ennemis, les Voies de la destinée, les événements à double gain et ce que tu gagnes ailleurs.</p>
          {#if farm.missing[241]}<p class="small dim">Il te manquera {amount(241, farm.missing[241])} Voies de la destinée, à obtenir sans énergie.</p>{/if}
        </section>
      </aside>
    </div>
  {/if}
{/if}

{#if picking}<GoalPicker onclose={() => (picking = false)} />{/if}
{#if editing}<GoalEditor goal={editing} onclose={() => (editing = null)} />{/if}

<style>
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) minmax(270px, 340px); gap: var(--s4); align-items: start; margin-top: var(--s4); }
  .main { gap: var(--s4); min-width: 0; }
  .head { margin-top: var(--s2); }
  .used { margin-top: var(--s4); }
  strong { font-weight: 600; color: var(--text); }
  ol { list-style: none; margin: 0; padding: 0; }
  .suggestion { display: flex; align-items: center; gap: var(--s3); }
  .suggestion > span { display: flex; flex-direction: column; }
  @media (max-width: 1100px) { .cols { grid-template-columns: minmax(0, 1fr); } }
</style>
