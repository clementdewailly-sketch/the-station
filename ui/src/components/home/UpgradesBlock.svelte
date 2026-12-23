<script lang="ts">
  // Les améliorations les plus rentables, tous personnages confondus.
  import type { HomeData } from "../../lib/home";
  import { app, catalogue } from "../../lib/store.svelte";
  import { characterName } from "../../lib/format";
  import { effortNames, improvementText } from "../../lib/kits";
  import GameImage from "../GameImage.svelte";

  let { data }: { data: HomeData; size: number } = $props();
  // Une seule par personnage : la première de sa liste, déjà classée par rendement.
  const list = $derived(
    data.compared
      .flatMap(([id, c]) => {
        const first = c.find((x) => x.tier === "recommended")?.improvements[0];
        return first ? [{ id, first }] : [];
      })
      .sort((a, b) => b.first.points - a.first.points)
      .slice(0, 5),
  );
</script>

{#if list.length}
  <ul>
    {#each list as { id, first } (id)}
      {@const c = catalogue.characters.get(id)}
      <li>
        <button class="ghost" onclick={() => app.go("character", { id: String(id), tab: "moi" })}>
          <GameImage path={c?.icon ?? ""} alt="" size={42} round />
          <span class="grow what"><strong>{characterName(c)}</strong><span class="small dim">{improvementText(first)}</span></span>
          <span class="tag">{effortNames[first.effort]}</span>
        </button>
      </li>
    {/each}
  </ul>
{:else}
  <p class="dim">Rien à signaler : les conseils apparaissent dès que les reliques d'un personnage sont connues.</p>
{/if}

<style>
  ul { list-style: none; margin: 0 calc(var(--s2) * -1); padding: 0; display: flex; flex-direction: column; }
  button { width: 100%; justify-content: flex-start; text-align: left; gap: var(--s3); padding: var(--s2); border-radius: var(--radius-s); font-weight: 400; }
  .what { display: flex; flex-direction: column; min-width: 0; }
  strong { font-weight: 600; }
</style>
