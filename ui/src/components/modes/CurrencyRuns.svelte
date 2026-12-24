<script lang="ts">
  // Journal des parties des Guerres des monnaies.
  import { bondStates, type ModeEntry } from "../../lib/modes";
  import { modes } from "../../lib/modes.svelte";
  import { app } from "../../lib/store.svelte";
  import { dateTime } from "../../lib/format";
  import { ask } from "../../lib/dialogs";
  import Empty from "../Empty.svelte";
  import Icon from "../Icon.svelte";
  import Modal from "../Modal.svelte";
  import Segmented from "../Segmented.svelte";
  import RunStats from "./RunStats.svelte";
  import UnitFace from "./UnitFace.svelte";

  interface Run { won: boolean; rank: number; fast: boolean; units: number[]; emblems: Record<number, number>; hp: number | null; note: string }
  const log = modes.logs.currency;
  const pack = $derived(modes.pack!.currency);
  const runs = $derived(log.of<Run>("run"));
  let editing = $state<{ entry?: ModeEntry<Run>; data: Run } | null>(null);

  const units = (r: Run) => r.units.flatMap((id) => modes.units.get(id) ?? []);
  const active = (r: Run) => bondStates(pack, units(r), r.emblems).filter((s) => s.tier && s.bond.kind !== "unique");
  const draft = () => [...modes.comp.front, ...modes.comp.back];
  /** Synergies les plus gagnantes : au palier final de chaque partie. */
  const best = $derived.by(() => {
    const n = new Map<string, { played: number; won: number }>();
    for (const { data } of runs)
      for (const s of active(data).slice(0, 3)) {
        const x = n.get(s.bond.name) ?? { played: 0, won: 0 };
        n.set(s.bond.name, { played: x.played + 1, won: x.won + Number(data.won) });
      }
    return [...n].map(([name, x]) => ({ name, ...x })).sort((a, b) => b.won - a.won || a.played - b.played).slice(0, 5);
  });

  const blank = (): Run => ({ won: true, rank: runs[0]?.data.rank ?? 1, fast: false, units: draft(), emblems: $state.snapshot(modes.comp.emblems), hp: null, note: "" });
  async function save(e: Event) {
    e.preventDefault();
    if (!editing) return;
    const data = { ...$state.snapshot(editing.data), note: editing.data.note.trim() };
    if (await log.save("run", data, editing.entry, "Partie enregistrée.")) editing = null;
  }
  async function remove(r: ModeEntry<Run>) {
    if (await ask(`Supprimer la partie du ${dateTime(r.at)} ?`)) await log.remove(r.id);
  }
</script>

{#if !app.account}
  <Empty icon="account" title="Ajoute d'abord ton compte" text="Tes parties lui seront rattachées."><button class="primary" onclick={() => app.go("account")}>Ajouter mon compte</button></Empty>
{:else}
  <div class="stack all">
    <div class="row"><p class="dim grow">Note tes parties : l'app en tire tes synergies les plus sûres.</p><button class="primary" onclick={() => (editing = { data: blank() })}><Icon name="plus" />Ajouter une partie</button></div>
    {#if runs.length}
      <RunStats runs={runs.map((r) => r.data)} title="Tes synergies" rows={best} />
      <ul>
        {#each runs as r (r.id)}
          <li class="panel stack">
            <div class="row">
              <span class="tag" class:ok={r.data.won} class:danger={!r.data.won}>{r.data.won ? "Victoire" : "Défaite"}</span>
              <strong>{pack.ranks.find((x) => x.id === r.data.rank)?.name ?? ""}</strong>{#if r.data.fast}<span class="tag">Surcadencé</span>{/if}
              {#if r.data.hp !== null}<span class="small dim num">{r.data.hp} PV restants</span>{/if}
              <span class="grow"></span><span class="small dim num">{dateTime(r.at)}</span>
              <button onclick={() => { modes.use(units(r.data), r.data.emblems); void app.go("currency", { tab: "compose" }); }} disabled={!r.data.units.length}>Reprendre l'équipe</button>
              <button class="ghost icon-only" title="Modifier" aria-label="Modifier la partie" onclick={() => (editing = { entry: r, data: structuredClone($state.snapshot(r.data)) })}><Icon name="edit" size={16} /></button>
              <button class="ghost icon-only" title="Supprimer" aria-label="Supprimer la partie" onclick={() => remove(r)}><Icon name="delete" size={16} /></button>
            </div>
            {#if r.data.units.length}<div class="faces">{#each units(r.data) as u (u.id)}<UnitFace unit={u} size={36} />{/each}</div>{/if}
            {#if active(r.data).length}<div class="row chips">{#each active(r.data) as s (s.bond.id)}<span class="tag accent">{s.bond.name} {s.tier!.at}</span>{/each}</div>{/if}
            {#if r.data.note}<p class="small pre">{r.data.note}</p>{/if}
          </li>
        {/each}
      </ul>
    {:else}<Empty icon="currency" title="Aucune partie notée" text="Place ton équipe finale dans le composeur, puis ajoute la partie : elle sera reprise d'un coup." />{/if}
  </div>
{/if}

{#if editing}
  {@const d = editing.data}
  <Modal title={editing.entry ? "Modifier la partie" : "Ajouter une partie"} onclose={() => (editing = null)}>
    <form class="stack" onsubmit={save}>
      <div class="row">
        <Segmented label="Résultat" bind:value={d.won} options={[{ id: true, label: "Victoire" }, { id: false, label: "Défaite" }]} />
        <label class="field"><span>Rang</span><select bind:value={d.rank}>{#each pack.ranks as r (r.id)}<option value={r.id}>{r.name}{r.en ? ` (${r.en})` : ""}</option>{/each}</select></label>
        <label class="field"><span>PV de l'escouade restants</span><input type="number" min="0" max="999" bind:value={d.hp} /></label>
      </div>
      <label><input type="checkbox" bind:checked={d.fast} /> Jeu surcadencé</label>
      <div class="field">
        <span>Équipe finale</span>
        {#if d.units.length}<div class="faces">{#each units(d) as u (u.id)}<UnitFace unit={u} size={40} />{/each}</div>{:else}<p class="small dim">Aucune. Place-la d'abord dans le composeur pour la reprendre ici.</p>{/if}
        {#if editing.entry && draft().length}<button type="button" onclick={() => { d.units = draft(); d.emblems = $state.snapshot(modes.comp.emblems); }}>Remplacer par l'équipe du composeur</button>{/if}
      </div>
      <label class="field"><span>Note</span><textarea rows="3" maxlength="1000" bind:value={d.note}></textarea></label>
      <div class="row"><span class="grow"></span><button type="button" onclick={() => (editing = null)}>Annuler</button><button type="submit" class="primary">Enregistrer</button></div>
    </form>
  </Modal>
{/if}

<style>
  .all { gap: var(--s4); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s3); }
  .faces { display: flex; flex-wrap: wrap; gap: var(--s2); }
  .chips { gap: var(--s1); }
  .pre { white-space: pre-line; }
</style>
