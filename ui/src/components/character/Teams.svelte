<script lang="ts">
  // Équipes de référence, puis celles du joueur.
  import type { OwnedCharacter } from "../../lib/api";
  import { app, catalogue } from "../../lib/store.svelte";
  import { gendered } from "../../lib/format";
  import { either, nameOf } from "../../lib/kits";
  import { links, ownedSet, replacements, sameAs, shownAs } from "../../lib/teams";
  import { allTeams, myTeams } from "../../lib/my-teams";
  import Empty from "../Empty.svelte";
  import GameImage from "../GameImage.svelte";
  import Team from "../Team.svelte";
  import Partners from "./Partners.svelte";
  import Synergies from "./Synergies.svelte";

  let { id, characters }: { id: number; characters: OwnedCharacter[] } = $props();
  let lineups = $state.raw<ReturnType<typeof allTeams>>([]);
  const data = $derived(catalogue.kits.get(id));
  const owned = $derived(ownedSet(characters.map((c) => c.character_id), [...catalogue.characters.keys()]));
  const has = (x: number) => owned.has(sameAs(x));
  const bond = $derived(links());
  // Les équipes déjà possibles avec le compte passent devant.
  const teams = $derived.by(() => {
    const cone = (x: number) => catalogue.kits.get(x)?.kits[0]?.cones[0] ?? 0;
    const known = (data?.teams ?? []).map((members) => ({ kind: "known", members: members.map((m) => ({ ...m, id: shownAs(m.id) })) }));
    const ours = (data?.review?.teams ?? []).map((t) => ({ kind: t.kind as string, members: t.ids.map(shownAs).map((x) => ({ id: x, cone: cone(x) })) }));
    return [...ours.filter((t) => t.kind === "proposed"), ...known, ...ours.filter((t) => t.kind === "accessible")]
      .map((t, i) => {
        const ids = t.members.map((m) => m.id);
        const missing = owned.size ? ids.filter((x) => !has(x) && sameAs(x) !== sameAs(id)) : [];
        const others = (owned.size ? missing : ids.filter((x) => sameAs(x) !== sameAs(id)))
          .map((out) => ({ out, by: replacements(bond, ids, out, id, owned).map(shownAs) }))
          .filter((r) => r.by.length);
        return { ...t, rank: i + 1, missing: missing.length, have: ids.filter(has).length, others };
      })
      .sort((a, b) => Number(a.missing > 0) - Number(b.missing > 0));
  });

  $effect(() => {
    void app.revision;
    const acc = app.account;
    let stale = false;
    if (acc) void app.run(() => myTeams(acc.id)).then((r) => !stale && r && (lineups = allTeams(r).filter((l) => l.characters.some((c) => sameAs(c) === sameAs(id))).slice(0, 6)));
    return () => (stale = true);
  });
</script>

<div class="stack all">
  {#if data?.review}<section class="panel stack"><h2>Avec qui</h2><p class="long">{data.review.team}</p>{#if data.review.synergies?.length}<Synergies list={data.review.synergies} {owned} />{:else if !teams.length}<Partners text={data.review.team} self={id} />{/if}</section>{/if}

  {#if teams.length}
    <div class="teams">
      {#each teams as { members, rank, have, kind, others }}
        <section class="panel stack">
          <div class="row"><h2 class="grow">{kind === "accessible" ? "Équipe accessible" : `Équipe ${rank}`}</h2>
            {#if owned.size}<span class="tag" class:ok={have === 4}>{have === 4 ? "Tu les as tous" : have ? `${have} sur 4 dans ton compte` : "Aucun dans ton compte"}</span>{/if}
          </div>
          <ul>
            {#each members as m (m.id)}
              {@const c = catalogue.characters.get(m.id)}
              {@const cone = catalogue.lightCones.get(m.cone)}
              <li>
                <button class="ghost" disabled={m.id === id} onclick={() => app.go("character", { id: String(m.id), tab: "build" })}>
                  <span class="face q{c?.rarity}" class:absent={owned.size > 0 && !has(m.id)}><GameImage path={c?.icon ?? ""} alt="" size={58} round bare /></span>
                  <span class="who">
                    <strong>{nameOf(m.id)}</strong>
                    <span class="small dim">{catalogue.kits.get(m.id)?.review?.role ?? ""}</span>
                    {#if cone}<span class="small cone"><GameImage path={cone.icon} alt="" size={20} bare />{gendered(cone.name)}</span>{/if}
                  </span>
                </button>
              </li>
            {/each}
          </ul>
          {#if kind === "accessible"}<p class="small dim">Aucun autre personnage 5★ limité dans cette équipe.</p>{/if}
          {#if others.length && owned.size}
            <div class="swap">
              <p class="small dim">Avec tes personnages</p>
              <ul class="swaps">{#each others as r}<li>À la place de {nameOf(r.out)} : <strong>{either(r.by.map(nameOf))}</strong></li>{/each}</ul>
            </div>
          {:else if others.length}
            <details class="small"><summary>Remplaçants possibles</summary>
              <ul class="swaps">{#each others as r}<li>À la place de {nameOf(r.out)} : <strong>{either(r.by.map(nameOf))}</strong></li>{/each}</ul>
            </details>
          {/if}
        </section>
      {/each}
    </div>
    <p class="small dim">{#if data?.teams.length}Les équipes numérotées viennent des plus jouées en fin de jeu (relevés de LvlUrArti), puis de Fribbels hsr-optimizer : elles sont souvent très investies, vois-les comme un idéal.{" "}{/if}{#if data?.review?.teams?.length}{data.teams.length ? "L'équipe accessible est proposée" : "Ces équipes sont proposées"} par The Station d'après les textes du jeu.{" "}{/if}Les remplaçants ont un rôle proche et s'associent bien avec le reste de l'équipe.</p>
  {:else if !data?.review}
    <Empty icon="characters" title="Pas encore d'équipe conseillée" />
  {/if}

  {#if lineups.length}
    <section class="panel stack">
      <div class="row"><h2 class="grow">Tes équipes avec ce personnage</h2><button class="ghost" onclick={() => app.go("teams")}>Toutes mes équipes</button></div>
      {#each lineups as l (l.key)}
        <div class="row played"><span class="grow"><Team ids={l.characters} size={40} names /></span><span class="small dim">{l.name || "Jouée, pas enregistrée"}</span></div>
      {/each}
    </section>
  {/if}
</div>

<style>
  .all { gap: var(--s4); }
  .long { max-width: 74ch; }
  .teams { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 420px), 1fr)); gap: var(--s4); }
  ul { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: var(--s1); }
  li button { width: 100%; justify-content: flex-start; gap: var(--s3); padding: var(--s2); text-align: left; border-radius: var(--radius-s); font-weight: 400; }
  li button:disabled { opacity: 1; cursor: default; }
  .swap { border-top: 1px solid var(--edge); padding-top: var(--s3); }
  .swaps { display: flex; flex-direction: column; gap: var(--s1); margin-top: var(--s1); }
  .who { display: flex; flex-direction: column; min-width: 0; line-height: 1.3; }
  strong { font-weight: 600; }
  .cone { display: flex; align-items: center; gap: 4px; }
  .face { line-height: 0; border-radius: 50%; background: var(--fill-strong); box-shadow: 0 0 0 2px var(--rare); flex: none; }
  .face.absent { opacity: 0.45; }
  .q5 { --rare: var(--r5); }
  .q4 { --rare: var(--r4); }
</style>
