<script lang="ts">
  // Bannières en cours et annoncées, et ce que chaque personnage apporterait au joueur.
  import { api, type Banner, type OwnedCharacter } from "../../lib/api";
  import { app, catalogue } from "../../lib/store.svelte";
  import { date, eidolonShort } from "../../lib/format";
  import { complete, gains, gainText, modeName, score, simulated, worth, type Candidate, type Gains } from "../../lib/gains.svelte";
  import { remaining, simulation, percent } from "../../lib/simulation.svelte";
  import { itemInfo, now, warps } from "../../lib/warps.svelte";
  import ElementBadge from "../ElementBadge.svelte";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import Meter from "../Meter.svelte";
  import Term from "../Term.svelte";

  let owned = $state.raw<OwnedCharacter[]>([]);
  let loaded = $state(false);
  let ranking = $state<"off" | "busy" | "done">("off");
  let shown = $state(12);

  $effect(() => {
    void app.revision;
    const acc = app.account;
    ranking = "off";
    if (!acc) return void ((owned = []), (loaded = true));
    let current = true;
    void app.run(() => api.characters(acc.id)).then((c) => { if (current) { owned = c ?? []; loaded = true; } });
    return () => (current = false);
  });

  const mine = $derived(new Map(owned.map((o) => [o.character_id, o])));
  const signature = (c: number): number | null => catalogue.suivi?.signatures[c] ?? null;
  const cards = $derived(warps.banners.filter((b) => b.kind === "character"));
  const live = $derived(cards.filter((b) => b.begin <= now()));
  const next = $derived(cards.filter((b) => b.begin > now()));
  const enough = $derived(owned.filter((o) => o.level >= 60).length >= 4);
  const modes = $derived(simulation.now?.modes.map((m) => m.mode) ?? []);
  const news = $derived((catalogue.suivi?.news ?? []).filter((n) => n.until > now()));

  const alone = (c: number): Candidate => ({ character: c, cone: null });
  const equipped = (c: number): Candidate => ({ character: c, cone: signature(c) });

  $effect(() => {
    if (enough && cards.length) void gains.need(cards.flatMap((b) => [alone(b.item), equipped(b.item)]));
  });

  // Le plus utile des personnages qu'il n'a pas, parmi les bannières datées.
  const best = $derived.by(() => {
    const list = cards.filter((b) => !mine.has(b.item)).map((b) => ({ b, g: gains.of(alone(b.item)) }));
    if (!list.length || list.some((x) => !complete(x.g))) return null;
    const top = list.filter((x) => simulated(x.g)).sort((a, b) => score(b.g) - score(a.g))[0];
    return top && score(top.g) >= 0.02 ? top : null;
  });
  const unknown = $derived(cards.filter((b) => complete(gains.of(alone(b.item))) && !simulated(gains.of(alone(b.item)))));

  // Tous les limités qu'il n'a pas.
  const missing = $derived(Object.keys(catalogue.suivi?.signatures ?? {}).map(Number).filter((c) => !mine.has(c) && catalogue.characters.has(c)));
  const ranked = $derived(missing.map((c) => ({ c, g: gains.of(alone(c)) })).filter((x) => simulated(x.g)).sort((a, b) => score(b.g) - score(a.g)));
  async function rank() {
    ranking = "busy";
    await gains.need(missing.map(alone));
    ranking = "done";
  }

  const coneBonus = (c: number): number | null => {
    const a = gains.of(alone(c)), b = gains.of(equipped(c));
    return complete(a) && complete(b) && simulated(a) ? score(b) - score(a) : null;
  };
  const gift = (c: number) => catalogue.suivi?.gifts.find((g) => g.id === c)?.text;
</script>

{#snippet effect(g: Gains)}
  <ul class="modes small">
    {#each modes as m (m)}
      {@const x = g[m]}
      <li class="row"><span class="grow dim">{modeName(m)}</span><span class:strong={x && (x.opened || x.gain >= 0.02)}>{x === undefined ? "…" : x ? gainText(x) : "–"}</span></li>
    {/each}
  </ul>
{/snippet}

{#snippet card(b: Banner)}
  {@const it = itemInfo(b.item)}
  {@const own = mine.get(b.item)}
  {@const g = gains.of(alone(b.item))}
  {@const cone = signature(b.item)}
  {@const bonus = coneBonus(b.item)}
  <article class="panel banner">
    <button class="face" disabled={!catalogue.characters.has(b.item)} onclick={() => app.go("character", { id: String(b.item) })} aria-label="Fiche de {it.name}">
      <GameImage path={catalogue.characters.has(b.item) ? `image/character_preview/${b.item}.png` : ""} alt={it.name} size={150} />
    </button>
    <div class="stack info">
      <div>
        <h3>{it.name}</h3>
        <div class="row badges"><ElementBadge element={it.element} path={it.path} /></div>
      </div>
      <p class="small">
        {#if b.begin > now()}<strong>Dès le {date(b.begin)}</strong>, jusqu'au {date(b.end)}{:else}<strong>Encore {remaining(b.end)}</strong>, jusqu'au {date(b.end)}{/if}
      </p>
      <div class="row tags">
        <span class="tag">{b.rerun ? "Retour" : "Nouveau"}</span>
        {#if own}<span class="tag ok"><Icon name="check" size={13} />À toi, {eidolonShort(own)}</span>{/if}
        {#if !own && complete(g) && simulated(g)}{@const w = worth(score(g))}<span class="tag {w.tone}">{w.text}</span>{/if}
      </div>
      {#if gift(b.item)}<p class="notice small">{gift(b.item)}</p>{/if}
      {#if enough && !own}
        {#if complete(g) && !simulated(g)}<p class="small dim">Pas encore simulé : ce personnage vient de sortir.</p>
        {:else}{@render effect(g)}{/if}
      {/if}
      {#if cone}
        <div class="row cone small">
          <GameImage path={itemInfo(cone).icon} alt="" size={34} />
          <span class="grow">{itemInfo(cone).name}{#if bonus !== null}<span class="dim">, {bonus >= 0.02 ? `gain moyen de ${percent(bonus)} en plus` : "presque rien de plus en simulation"}</span>{/if}</span>
        </div>
      {/if}
      <p class="small dim">4★ : {b.fours.map((f) => itemInfo(f).name).join(", ")}</p>
      <div class="row actions">
        <button aria-pressed={warps.has(b.item)} onclick={() => (warps.has(b.item) ? warps.remove(String(b.item)) : warps.add(b.item))}><Icon name={warps.has(b.item) ? "check" : "plus"} size={16} />{warps.has(b.item) ? "Dans le plan" : "Viser"}</button>
        {#if cone}<button class="ghost" aria-pressed={warps.has(cone)} onclick={() => (warps.has(cone) ? warps.remove(String(cone)) : warps.add(cone))}><Icon name={warps.has(cone) ? "check" : "plus"} size={16} />{warps.has(cone) ? "Cône dans le plan" : "Son cône"}</button>{/if}
      </div>
    </div>
  </article>
{/snippet}

<div class="stack page">
  {#if loaded}
    {#if !enough}
      <section class="notice row">
        <span class="grow">Importe tes personnages (au moins quatre, niveau 60 ou plus) pour savoir lesquels t'aideraient le plus contre les boss du moment.</span>
        <button onclick={() => app.go("account")}>Importer</button>
      </section>
    {:else if gains.error}
      <p class="notice">{gains.error}</p>
    {:else if best}
      <section class="panel row verdict">
        <GameImage path={itemInfo(best.b.item).icon} alt="" size={56} round />
        <div class="grow">
          <h2>{itemInfo(best.b.item).name} t'aiderait le plus</h2>
          <p class="dim">Parmi les bannières annoncées, contre les boss du moment et avec tes équipes.{#if unknown.length}{" "}Non comparé : {unknown.map((b) => itemInfo(b.item).name).join(", ")}, pas encore dans la simulation.{/if}</p>
        </div>
        {#if !warps.has(best.b.item)}<button class="primary" onclick={() => warps.add(best!.b.item)}><Icon name="plus" size={16} />Viser</button>{/if}
      </section>
    {/if}
  {/if}

  {#if live.length}<h2>En ce moment</h2><div class="grid stagger" style="--min: 420px">{#each live as b (b.id)}{@render card(b)}{/each}</div>{/if}
  {#if next.length}<h2>Bientôt</h2><div class="grid stagger" style="--min: 420px">{#each next as b (b.id)}{@render card(b)}{/each}</div>{/if}
  {#if !cards.length && warps.ready}<p class="notice">Les dates des prochaines bannières ne sont pas encore connues de l'app. Elles arrivent toutes seules, une fois annoncées officiellement.</p>{/if}
  {#each news as n (n.url)}<p class="notice row small"><Icon name="info" size={16} /><span class="grow">{n.text}</span><button class="ghost" onclick={() => api.openLink(n.url)}>Annonce officielle<Icon name="external" size={14} /></button></p>{/each}

  {#if enough}
    <section class="panel stack">
      <div class="row">
        <div class="grow"><h2>Et si un ancien revenait ?</h2><p class="dim small">Tous les personnages limités que tu n'as pas, classés selon ce qu'ils changeraient pour toi.</p></div>
        {#if ranking !== "done"}<button disabled={ranking === "busy"} onclick={rank}><Icon name="play" size={16} />{ranking === "busy" ? `Calcul en cours, ${percent(gains.progress)}` : "Lancer le classement"}</button>{/if}
      </div>
      {#if ranking === "done" || (ranking === "busy" && ranked.length)}
        <div class="scroll">
          <table>
            <thead><tr><th>Personnage</th><th>Intérêt</th>{#each modes as m (m)}<th>{modeName(m)}</th>{/each}<th><span class="sr-only">Plan</span></th></tr></thead>
            <tbody>
              {#each ranked.slice(0, shown) as x, i (x.c)}
                {@const it = itemInfo(x.c)}
                {@const top = score(ranked[0].g) || 1}
                <tr>
                  <td><button class="ghost who" onclick={() => app.go("character", { id: String(x.c) })}><span class="num dim">{i + 1}</span><GameImage path={it.icon} alt="" size={34} round />{it.name}</button></td>
                  <td class="interest"><Meter value={(score(x.g) / top) * 100} label="Intérêt de {it.name}" /></td>
                  {#each modes as m (m)}{@const y = x.g[m]}<td class="small" class:dim={!y || (!y.opened && y.gain < 0.02)}>{y ? gainText(y, true) : y === undefined ? "…" : "–"}</td>{/each}
                  <td><button class="ghost icon-only" aria-pressed={warps.has(x.c)} aria-label={warps.has(x.c) ? `Retirer ${it.name} du plan` : `Viser ${it.name}`} title={warps.has(x.c) ? "Retirer du plan" : "Viser"} onclick={() => (warps.has(x.c) ? warps.remove(String(x.c)) : warps.add(x.c))}><Icon name={warps.has(x.c) ? "check" : "plus"} size={16} /></button></td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        {#if ranked.length > shown}<button class="ghost" onclick={() => (shown += 20)}>Voir la suite</button>{/if}
      {/if}
    </section>
    <p class="small dim">
      Comment lire ces chiffres : la simulation te prête le personnage au niveau 80, sans <Term word="Eidolon" />, avec les reliques conseillées et un cône 4★, puis compare tes meilleures équipes avec et sans lui. « +1 combat » : un combat que tu ne peux pas remplir aujourd'hui, faute de personnages prêts. « −20 % » : des combats 20 % plus courts. Cela vaut pour les boss en cours et penche vers l'optimisme. Ton plaisir de jeu compte aussi.
    </p>
  {/if}
</div>

<style>
  .page { gap: var(--s4); }
  h2 { margin-top: var(--s2); }
  .panel h2 { margin: 0; }
  .verdict { gap: var(--s4); }
  .banner { display: grid; grid-template-columns: 150px minmax(0, 1fr); gap: var(--s4); align-items: start; }
  .face { padding: 0; background: none; border: none; border-radius: var(--radius-s); overflow: hidden; }
  .face:disabled { opacity: 1; cursor: default; }
  .face :global(img) { width: 150px; height: 204px; }
  .face :global(.fallback) { height: 204px !important; }
  .info { gap: var(--s2); min-width: 0; }
  .badges, .tags { gap: var(--s2); }
  .modes { list-style: none; margin: 0; padding: var(--s2) 0; border-block: 1px solid var(--edge); display: flex; flex-direction: column; gap: 2px; }
  .modes .row { gap: var(--s2); }
  .strong { font-weight: 600; }
  .cone { flex-wrap: nowrap; gap: var(--s2); }
  .actions { gap: var(--s2); }
  .actions [aria-pressed="true"] { color: var(--ok); }
  .scroll { overflow-x: auto; position: relative; }
  td { white-space: nowrap; }
  .who { justify-content: flex-start; padding-left: 0; white-space: nowrap; }
  .interest { min-width: 90px; }
</style>
