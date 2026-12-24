<script lang="ts">
  // Journal des parties de l'Univers parallèle.
  import { matches, type ModeEntry } from "../../lib/modes";
  import { modes } from "../../lib/modes.svelte";
  import { app } from "../../lib/store.svelte";
  import { dateTime } from "../../lib/format";
  import { nameOf } from "../../lib/kits";
  import { ask } from "../../lib/dialogs";
  import Empty from "../Empty.svelte";
  import Icon from "../Icon.svelte";
  import Modal from "../Modal.svelte";
  import Segmented from "../Segmented.svelte";
  import Team from "../Team.svelte";
  import PickTeam from "./PickTeam.svelte";
  import RunStats from "./RunStats.svelte";

  interface Run { won: boolean; weekly: boolean; protocol: number; mask: number; team: number[]; equations: number[]; note: string }
  const log = modes.logs.universe;
  const pack = $derived(modes.pack!.universe);
  const runs = $derived(log.of<Run>("run"));
  let editing = $state<{ entry?: ModeEntry<Run>; data: Run } | null>(null);
  let search = $state("");
  const found = $derived(search.trim() && editing ? pack.equations.filter((e) => !editing!.data.equations.includes(e.id) && matches(search, e.name, e.en)).slice(0, 6) : []);
  const best = $derived.by(() => {
    const n = new Map<string, { played: number; won: number }>();
    for (const { data } of runs)
      for (const id of data.team) {
        const x = n.get(nameOf(id)) ?? { played: 0, won: 0 };
        n.set(nameOf(id), { played: x.played + 1, won: x.won + Number(data.won) });
      }
    return [...n].map(([name, x]) => ({ name, ...x })).sort((a, b) => b.won - a.won || a.played - b.played).slice(0, 5);
  });

  const blank = (): Run => ({ won: true, weekly: false, protocol: runs[0]?.data.protocol ?? 1, mask: 0, team: [...modes.plan.team], equations: [...modes.plan.targets], note: "" });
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
    <div class="row"><p class="dim grow">L'équipe et les équations visées sont reprises dans la nouvelle partie.</p><button class="primary" onclick={() => { search = ""; editing = { data: blank() }; }}><Icon name="plus" />Ajouter une partie</button></div>
    {#if runs.length}
      <RunStats runs={runs.map((r) => r.data)} title="Tes personnages" rows={best} />
      <ul>
        {#each runs as r (r.id)}
          <li class="panel stack">
            <div class="row">
              <span class="tag" class:ok={r.data.won} class:danger={!r.data.won}>{r.data.won ? "Victoire" : "Défaite"}</span>
              <strong>{r.data.weekly ? "Défi de la semaine" : `Protocole ${r.data.protocol}`}</strong>
              {#if r.data.mask}<span class="small dim">{pack.masks.find((m) => m.id === r.data.mask)?.name ?? ""}</span>{/if}
              <span class="grow"></span><span class="small dim num">{dateTime(r.at)}</span>
              <button class="ghost icon-only" title="Modifier" aria-label="Modifier la partie" onclick={() => { search = ""; editing = { entry: r, data: structuredClone($state.snapshot(r.data)) }; }}><Icon name="edit" size={16} /></button>
              <button class="ghost icon-only" title="Supprimer" aria-label="Supprimer la partie" onclick={() => remove(r)}><Icon name="delete" size={16} /></button>
            </div>
            {#if r.data.team.length}<Team ids={r.data.team} size={40} names />{/if}
            {#if r.data.equations.length}<div class="row chips">{#each r.data.equations as id (id)}<span class="tag accent">{modes.equations.get(id)?.name ?? "Équation d'une autre saison"}</span>{/each}</div>{/if}
            {#if r.data.note}<p class="small pre">{r.data.note}</p>{/if}
          </li>
        {/each}
      </ul>
    {:else}<Empty icon="universe" title="Aucune partie notée" text="Note tes parties pour retrouver ce qui marche : équipe, masque, équations." />{/if}
  </div>
{/if}

{#if editing}
  {@const d = editing.data}
  <Modal title={editing.entry ? "Modifier la partie" : "Ajouter une partie"} onclose={() => (editing = null)}>
    <form class="stack" onsubmit={save}>
      <div class="row">
        <Segmented label="Résultat" bind:value={d.won} options={[{ id: true, label: "Victoire" }, { id: false, label: "Défaite" }]} />
        <Segmented label="Type de partie" bind:value={d.weekly} options={[{ id: false, label: "Partie normale" }, { id: true, label: "Défi de la semaine" }]} />
      </div>
      <div class="row">
        {#if !d.weekly}<label class="field"><span>Protocole</span><select bind:value={d.protocol}>{#each pack.protocols as p (p.level)}<option value={p.level}>{p.level}</option>{/each}</select></label>{/if}
        <label class="field"><span>Masque</span><select bind:value={d.mask}><option value={0}>Non précisé</option>{#each pack.masks as m (m.id)}<option value={m.id}>{m.name}{m.en ? ` (${m.en})` : ""}</option>{/each}</select></label>
      </div>
      <div class="field"><span>Équipe</span><PickTeam bind:ids={d.team} /></div>
      <div class="field"><span>Équations résolues</span>
        <div class="row chips">{#each d.equations as id (id)}<button type="button" class="tag accent" title="Retirer" onclick={() => (d.equations = d.equations.filter((x) => x !== id))}>{modes.equations.get(id)?.name ?? "Autre saison"} ×</button>{/each}</div>
        <input type="search" placeholder="Ajouter une équation" aria-label="Ajouter une équation" bind:value={search} onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); if (found[0]) { d.equations.push(found[0].id); search = ""; } } }} />
        {#if found.length}<div class="row chips">{#each found as e (e.id)}<button type="button" onclick={() => { d.equations.push(e.id); search = ""; }}>{e.name}</button>{/each}</div>{/if}
      </div>
      <label class="field"><span>Note</span><textarea rows="3" maxlength="1000" bind:value={d.note}></textarea></label>
      <div class="row"><span class="grow"></span><button type="button" onclick={() => (editing = null)}>Annuler</button><button type="submit" class="primary">Enregistrer</button></div>
    </form>
  </Modal>
{/if}

<style>
  .all { gap: var(--s4); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s3); }
  .chips { gap: var(--s1); }
  .chips .tag { min-height: 0; border: none; }
  .pre { white-space: pre-line; }
</style>
