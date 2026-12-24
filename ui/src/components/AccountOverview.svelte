<script lang="ts">
  // Vue d'ensemble du compte : ce qu'on possède, par élément et par voie, et les fiches à compléter.
  import { api, type OwnedCharacter } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { characterName } from "../lib/format";
  import AnimatedNumber from "./AnimatedNumber.svelte";
  import GameImage from "./GameImage.svelte";

  let owned = $state.raw<OwnedCharacter[]>([]);
  $effect(() => {
    void app.revision;
    const id = app.account?.id;
    if (!id) {
      owned = [];
      return;
    }
    let current = true;
    void app.run(() => api.characters(id)).then((r) => {
      if (r && current) owned = r;
    });
    return () => (current = false);
  });

  const all = $derived(
    owned.flatMap((o) => {
      const c = catalogue.characters.get(o.character_id);
      return c ? [{ o, c, name: characterName(c) }] : [];
    }).sort((a, b) => b.c.rarity - a.c.rarity || b.o.level - a.o.level || a.name.localeCompare(b.name, "fr")),
  );
  const elements = $derived([...catalogue.elements.values()]);
  const paths = $derived([...catalogue.paths.values()].filter((p) => [...catalogue.characters.values()].some((c) => c.path === p.id)));
  const cells = $derived.by(() => {
    const m = new Map<string, typeof all>();
    for (const x of all) {
      const key = `${x.c.element} ${x.c.path}`;
      const cell = m.get(key);
      if (cell) cell.push(x);
      else m.set(key, [x]);
    }
    return m;
  });

  const missing = $derived(
    all.flatMap(({ o, c, name }) => {
      const parts = [!o.light_cone && "cône", o.relics.length < 6 && (o.relics.length ? `${6 - o.relics.length} relique${o.relics.length < 5 ? "s" : ""}` : "reliques"), !o.traces.length && "traces"].filter(Boolean);
      return parts.length ? [{ o, c, name, what: parts.join(", ") }] : [];
    }),
  );
  const figures = $derived([
    { label: "Personnages", value: all.length },
    { label: "Au niveau 80", value: all.filter(({ o }) => o.level >= 80).length },
    { label: "5 étoiles", value: all.filter(({ c }) => c.rarity === 5).length },
    { label: "Fiches complètes", value: all.length - missing.length },
  ]);
  let every = $state(false);
  const shown = $derived(every ? missing : missing.slice(0, 12));
</script>

{#if all.length}
  <section class="panel stack">
    <h2>Mon compte en un coup d'œil</h2>
    <dl>
      {#each figures as f (f.label)}<div><dd class="big-num"><AnimatedNumber value={f.value} /></dd><dt class="small dim">{f.label}</dt></div>{/each}
    </dl>
    <div class="scroll">
      <table aria-label="Mes personnages par élément et par voie">
        <thead>
          <tr><td></td>{#each paths as p (p.id)}<th scope="col" title={p.text} aria-label={p.text}><span class="path-icon"><GameImage path={p.icon} alt="" size={20} bare /></span><span class="name">{p.text}</span></th>{/each}</tr>
        </thead>
        <tbody>
          {#each elements as e (e.id)}
            <tr>
              <th scope="row"><GameImage path={e.icon} alt="" size={20} bare />{e.name}</th>
              {#each paths as p (p.id)}
                <td>
                  <span class="faces">
                    {#each cells.get(`${e.id} ${p.id}`) ?? [] as { o, c, name } (o.id)}
                      <button class="face" class:low={o.level < 80} title="{name}, niveau {o.level}" aria-label="{name}, niveau {o.level}" onclick={() => app.go("character", { id: String(c.id) })}><GameImage path={c.icon} alt="" size={36} round /></button>
                    {/each}
                  </span>
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    <p class="small dim">Une case vide : aucun personnage de cet élément sur cette voie. Un visage atténué : pas encore au niveau 80.</p>
  </section>

  {#if missing.length}
    <section class="panel stack">
      <div><h2>Fiches à compléter</h2><p class="small dim">Il manque ces éléments pour que les conseils et les simulations soient justes.</p></div>
      <ul>
        {#each shown as { o, c, name, what } (o.id)}
          <li><button class="ghost" onclick={() => app.go("character", { id: String(c.id) })}><GameImage path={c.icon} alt="" size={40} round /><span class="who"><strong>{name}</strong><span class="small dim">Manque : {what}</span></span></button></li>
        {/each}
      </ul>
      {#if missing.length > shown.length}<button class="more" onclick={() => (every = true)}>Voir les {missing.length} fiches</button>{/if}
    </section>
  {/if}
{/if}

<style>
  section { margin-top: var(--s4); gap: var(--s4); }
  dl { display: grid; grid-template-columns: repeat(auto-fit, minmax(130px, 1fr)); gap: var(--s4); margin: 0; }
  dd { margin: 0; }
  .scroll { overflow-x: auto; }
  table { width: 100%; border-collapse: collapse; }
  th { font-weight: 500; font-size: 0.82rem; color: var(--text-dim); text-align: left; white-space: nowrap; }
  th > :global(img), th .path-icon :global(img) { vertical-align: middle; margin-right: 6px; }
  td, th { padding: var(--s1) var(--s2); border-bottom: 1px solid var(--edge); height: 48px; }
  tbody tr:last-child > * { border-bottom: 0; }
  /* Fenêtre étroite : l'icône de la voie suffit, son nom reste au survol. */
  @media (max-width: 1200px) { .name { display: none; } }
  .faces { display: flex; flex-wrap: wrap; gap: 4px; }
  .face { padding: 0; border: 0; border-radius: 50%; background: none; min-height: 0; transition: transform var(--speed) var(--ease); }
  .face:hover:not(:disabled) { transform: scale(1.12); background: none; }
  .low { opacity: 0.45; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: var(--s1) var(--s3); }
  li button { width: 100%; justify-content: flex-start; text-align: left; padding: var(--s2); border-radius: var(--radius-s); font-weight: 400; }
  .who { display: flex; flex-direction: column; min-width: 0; }
  strong { font-weight: 600; }
  .more { align-self: flex-start; }
</style>
