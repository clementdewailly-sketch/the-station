<script lang="ts">
  // Défi de la semaine : boss, règles, et qui envoyer.
  import { api, type OwnedCharacter } from "../../lib/api";
  import { nextWeek, weeksUntil, type Week } from "../../lib/modes";
  import { left, modes, offset } from "../../lib/modes.svelte";
  import { universeTips } from "../../lib/modes-tips";
  import { app, catalogue } from "../../lib/store.svelte";
  import { characterName, gendered } from "../../lib/format";
  import CharacterCard from "../CharacterCard.svelte";
  import ElementBadge from "../ElementBadge.svelte";
  import Empty from "../Empty.svelte";
  import Icon from "../Icon.svelte";
  import Name from "./Name.svelte";
  import Tips from "./Tips.svelte";

  let characters = $state.raw<OwnedCharacter[]>([]);
  let now = $state(Date.now() / 1000);
  $effect(() => {
    const t = setInterval(() => (now = Date.now() / 1000), 30000);
    return () => clearInterval(t);
  });
  $effect(() => {
    void app.revision;
    const acc = app.account;
    let stale = false;
    if (acc) void app.run(() => api.characters(acc.id)).then((r) => !stale && r && (characters = r));
    else characters = [];
    return () => (stale = true);
  });

  const pack = $derived(modes.pack!.universe);
  const weeks = $derived(weeksUntil(pack.weeks, now, offset()));
  const week = $derived(weeks.current);
  const log = modes.logs.universe;
  const doneId = $derived(week && log.of<{ week?: string }>("goal").find((e) => e.data.week === week.begin)?.id);
  /** Boss final : ses faiblesses décident de l'équipe. */
  const weak = $derived(week?.planes.at(-1)?.length === 1 ? week.planes.at(-1)![0].weak : []);
  const suited = $derived(
    characters
      .filter((o) => weak.includes(catalogue.characters.get(o.character_id)?.element ?? ""))
      .sort((a, b) => b.level - a.level || b.eidolon - a.eidolon || characterName(catalogue.characters.get(a.character_id)).localeCompare(characterName(catalogue.characters.get(b.character_id)), "fr")),
  );
  let busy = false;
  async function toggle() {
    if (!week || busy) return;
    busy = true;
    if (doneId) await log.remove(doneId);
    else await log.save("goal", { week: week.begin });
    busy = false;
  }
  function aim(w: Week) {
    modes.plan.targets = [...new Set([...modes.plan.targets, ...w.equations])];
    void app.go("universe", { tab: "planner" });
  }
  const short = (name: string) => name.replace(/^Calcul cyclique : /, "");
  const day = (s: string) => new Date(`${s}T12:00:00`).toLocaleDateString("fr-FR", { day: "numeric", month: "long" });
</script>

{#snippet planes(w: Week)}
  <div class="planes">
    {#each w.planes as foes, i (i)}
      <section class="fill stack tight">
        <span class="caps">Plan {i + 1}</span>
        {#each foes as f (f.name)}
          <div class="foe"><Name name={gendered(f.name)} en={f.en === f.name ? "" : f.en} /><span class="row weak">{#each f.weak as e (e)}<ElementBadge element={e} />{/each}</span></div>
        {:else}<p class="small dim">Boss tiré au hasard : impossible de le prévoir.</p>{/each}
        {#if foes.length > 1}<p class="small dim">Un seul des {foes.length}, au hasard.</p>{/if}
      </section>
    {/each}
  </div>
{/snippet}

<div class="stack all">
  {#if week}
    <section class="panel stack">
      <div class="row">
        <div class="grow stack tight"><span class="caps">Défi de la semaine (Calcul cyclique)</span><h2>{short(week.name)}</h2><span class="small dim" lang="en">{week.en?.replace(/^Cyclical Extrapolation: /, "")}</span></div>
        <span class="row dim"><Icon name="time" size={16} />encore {left(nextWeek(now, offset()), now)}</span>
        {#if app.account}<label class="done"><input type="checkbox" checked={!!doneId} onchange={toggle} /> Terminé</label>{/if}
      </div>
      {@render planes(week)}
      {#if week.rules.length}<ul>{#each week.rules as r, i (i)}<li>{r}</li>{/each}</ul>{/if}
      {#if week.equations.length || week.masks.length}
        <div class="row">
          {#if week.equations.length}<button onclick={() => aim(week)}><Icon name="target" size={16} />Viser ces équations</button>{/if}
          {#if week.masks.length}<button onclick={() => app.go("universe", { tab: "masks", q: pack.masks.find((m) => m.id === week.masks[0])?.name ?? "" })}>Voir le masque</button>{/if}
        </div>
      {/if}
      <p class="small dim">Les données du jeu numérotent ces défis sans les dater. L'app déduit la semaine à partir de deux dates connues : si le nom affiché en jeu diffère, fie-toi au jeu.</p>
    </section>
  {:else}
    <Empty icon="calendar" title="Défi de la semaine inconnu" text="Les données ne vont pas jusqu'à cette semaine. L'app les vérifie à chaque lancement." />
  {/if}

  {#if weak.length}
    <section class="panel stack">
      <h2>Qui envoyer contre le boss final</h2>
      <p class="dim row weak">Tes personnages d'un élément auquel il est faible : {#each weak as e (e)}<ElementBadge element={e} />{/each}</p>
      {#if suited.length}
        <div class="grid" style:--min={app.theme.cards === "portrait" ? "130px" : "230px"}>{#each suited.slice(0, 12) as o (o.id)}<CharacterCard id={o.character_id} owned={o} />{/each}</div>
      {:else}<p class="dim">{characters.length ? "Aucun des personnages enregistrés." : "Importe tes personnages pour les voir ici."}</p>{/if}
    </section>
  {/if}

  <Tips tips={universeTips} />

  {#if weeks.past.length}
    <section class="panel stack">
      <h2>Semaines passées</h2>
      {#each weeks.past.slice(0, 8) as w (w.id)}<details><summary>{day(w.begin)} : {short(w.name)}</summary><div class="stack past">{@render planes(w)}<ul class="small">{#each w.rules as r, i (i)}<li>{r}</li>{/each}</ul></div></details>{/each}
    </section>
  {/if}
</div>

<style>
  .all { gap: var(--s4); }
  .tight { gap: var(--s2); }
  .planes { display: grid; gap: var(--s3); grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); }
  .foe { display: flex; flex-direction: column; gap: 4px; }
  .foe + .foe { border-top: 1px solid var(--edge); padding-top: var(--s2); }
  .weak { gap: var(--s1) var(--s3); }
  ul { margin: 0; padding-left: 1.2em; display: flex; flex-direction: column; gap: var(--s1); }
  .done { font-weight: 600; cursor: pointer; }
  .past { margin: var(--s3) 0; }
</style>
