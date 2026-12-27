<script lang="ts">
  // Carte d'exploration : les plans du jeu, tout ce qu'on y trouve, et ce qu'il
  // reste à trouver.
  import { app } from "../lib/store.svelte";
  import { ago, date, int, pageTitle } from "../lib/format";
  import { phone } from "../lib/screen.svelte";
  import { busiest, byLevel, chestPoints, family, kinds, opened, tally, unfinished, tracked, type Kind, type World, type Zone } from "../lib/carte";
  import { search, type Hit } from "../lib/carte-search";
  import { carte } from "../lib/carte.svelte";
  import Empty from "../components/Empty.svelte";
  import Icon from "../components/Icon.svelte";
  import MapView from "../components/map/MapView.svelte";
  import Meter from "../components/Meter.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import PointCard from "../components/map/PointCard.svelte";
  import Segmented from "../components/Segmented.svelte";
  import Switch from "../components/Switch.svelte";

  let query = $state("");
  let selected = $state(0);
  let filtering = $state(false);
  let listing = $state(false);

  $effect(() => {
    void carte.load();
  });
  $effect(() => {
    void app.revision;
    void app.account?.id;
    void carte.loadFound();
  });

  const here = $derived.by(() => {
    const p = carte.pack;
    if (!p) return null;
    const known = carte.places.get(Number(app.params.floor)) ?? carte.places.get(carte.view.floor);
    if (known) return known;
    const world = p.worlds.find((w) => w.zones.some((z) => tally([z], carte.labels, new Set()).total > 0)) ?? p.worlds[0];
    return { world, zone: world.zones[0], floor: busiest(world.zones[0]) };
  });
  const main = $derived(here && (here.world.zones.find((z) => z.id === here.zone.parent) ?? here.zone));
  const rooms = $derived(here && main ? here.world.zones.filter((z) => z.parent === main.id) : []);
  const zones = $derived(here?.world.zones.filter((z) => !z.parent) ?? []);
  const hidden = $derived(new Set(carte.view.hidden));

  const all = $derived((here?.floor.points ?? []).map((raw) => ({ raw, label: carte.labels.get(raw[1])! })));
  const present = $derived(kinds.map((k) => ({ ...k, n: all.filter((p) => p.label.kind === k.id).length, found: all.filter((p) => p.label.kind === k.id && carte.found.has(p.raw[0])).length })).filter((k) => k.n));
  const points = $derived(all.filter((p) => p.raw[0] === selected || (!hidden.has(p.label.kind) && !(carte.view.left && carte.found.has(p.raw[0])))));
  const current = $derived(all.find((p) => p.raw[0] === selected));

  const hits = $derived(carte.pack ? search(carte.pack, carte.labels, query) : []);
  const progress = (list: readonly Zone[]) => tally(list, carte.labels, carte.found);
  const worldTally = $derived(here ? progress(here.world.zones) : { found: 0, total: 0 });
  const zoneTally = $derived(here && main ? progress(family(here.world, main.id)) : { found: 0, total: 0 });

  const worldChests = $derived(opened(here?.world.zones ?? [], carte.chests));
  const zoneChests = $derived(opened(main ? [main] : [], carte.chests));
  /** Coffres comptés par HoYoLAB dans cette zone, salles comprises : placés sur la carte, et cochés. */
  const candidates = $derived(here && main ? chestPoints(here.world, main.id, carte.labels) : []);
  const ticked = $derived(candidates.filter((p) => carte.found.has(p.id)).length);
  const missing = $derived(carte.pack ? unfinished(carte.pack, carte.chests) : []);

  function go(floor: number, point = 0) {
    listing = false;
    selected = point;
    carte.setView({ floor });
    app.setParams({ floor: String(floor) });
  }
  function openWorld(id: number) {
    const w = carte.pack!.worlds.find((x) => x.id === id)!;
    go(busiest(w.zones[0]).id);
  }
  function openHit(h: Hit) {
    query = "";
    if (h.label && hidden.has(h.label.kind)) toggle(h.label.kind);
    go(h.floor.id, h.label ? h.floor.points.find((p) => p[1] === h.label!.id)?.[0] : 0);
  }
  function toggle(k: Kind) {
    carte.setView({ hidden: hidden.has(k) ? carte.view.hidden.filter((x) => x !== k) : [...carte.view.hidden, k] });
  }

  /** Ne montre plus que les coffres comptés par HoYoLAB et pas encore cochés. */
  const onlyChests = () => carte.setView({ left: true, hidden: kinds.filter((k) => k.id !== "visible").map((k) => k.id) });

  function mark(id: number) {
    const p = all.find((q) => q.raw[0] === id);
    if (here && p && tracked(p.label.kind)) carte.mark([{ zone: here.zone.id, id }], !carte.found.has(id));
  }
  /** Coche tout ce qui compte dans la progression, avec un retour en arrière. */
  function finish(list: readonly Zone[], name: string) {
    const points = list.flatMap((z) => z.floors.flatMap((f) => f.points.filter((p) => {
      const k = carte.labels.get(p[1])?.kind;
      return k && k !== "reading" && tracked(k);
    }).map((p) => ({ zone: z.id, id: p[0] }))));
    const changed = carte.mark(points, true);
    if (changed.length) app.toast("ok", `${name} : ${int(changed.length)} points cochés.`, { label: "Annuler", run: () => void carte.mark(changed, false) });
  }

  function onkeydown(e: KeyboardEvent) {
    if (!selected || e.ctrlKey || e.altKey || e.metaKey || document.querySelector("dialog[open]") || (e.target as Element).closest("input, select, textarea")) return;
    if (e.key === "Escape") selected = 0;
    else if (e.key.toLowerCase() === "t") mark(selected);
  }
  const left = (w: World) => {
    const t = progress(w.zones);
    return t.total ? ` (${t.found}/${t.total})` : "";
  };
</script>

<svelte:window {onkeydown} />

<PageHeader title={pageTitle("map")}>Coffres, énigmes, objets cachés et ancres de chaque zone. Coche ce que tu as trouvé pour voir ce qu'il te reste.</PageHeader>

{#if carte.pack && here && main}
  <div class="tools row">
    <label class="field world"><span class="sr-only">Monde</span>
      <select value={here.world.id} onchange={(e) => openWorld(Number(e.currentTarget.value))}>
        {#each carte.pack.worlds as w (w.id)}<option value={w.id}>{w.name}{left(w)}</option>{/each}
      </select>
    </label>
    {#if phone.current}
      <label class="field world"><span class="sr-only">Zone</span>
        <select value={main.id} onchange={(e) => go(busiest(zones.find((z) => z.id === Number(e.currentTarget.value))!).id)}>
          {#each zones as z (z.id)}{@const t = progress(family(here.world, z.id))}<option value={z.id}>{z.name}{t.total ? ` (${t.found}/${t.total})` : ""}</option>{/each}
        </select>
      </label>
    {/if}
    <label class="search"><Icon name="search" size={17} /><input type="search" placeholder="Une zone, un objet, un ennemi…" aria-label="Chercher sur la carte" bind:value={query} /></label>
    {#if missing.length}<button aria-expanded={listing} onclick={() => ((listing = !listing), (query = ""))}><Icon name="map" size={17} />Coffres manquants</button>{/if}
    {#if phone.current}<button aria-expanded={filtering} onclick={() => (filtering = !filtering)}><Icon name="customize" size={17} />Afficher</button>{/if}
  </div>

  <div class="layout" class:phone={phone.current}>
    {#if !phone.current}
      <nav class="panel zones" aria-label="Zones de {here.world.name}">
        <div class="total">
          <p class="caps">{here.world.name}</p>
          <p><b class="num">{int(worldTally.found)}</b> <span class="dim">sur {int(worldTally.total)} trouvés</span></p>
          <Meter value={worldTally.total ? (worldTally.found / worldTally.total) * 100 : 0} label="Progression du monde" />
          {#if worldChests.total}<p class="small dim">Coffres ouverts en jeu : <span class="num" class:full={worldChests.found === worldChests.total}>{int(worldChests.found)} sur {int(worldChests.total)}</span></p>{/if}
        </div>
        {#each zones as z (z.id)}
          {@const t = progress(family(here.world, z.id))}
          {@const c = opened([z], carte.chests)}
          <button class="ghost zone" aria-current={z.id === main.id ? "true" : undefined} onclick={() => go(busiest(z).id)}>
            <span class="grow">{z.name}{#if c.total}<br /><span class="small dim" class:full={c.found === c.total}>{c.found === c.total ? "Tous les coffres" : `Coffres : ${c.found} sur ${c.total}`}</span>{/if}</span>
            {#if t.total}<span class="num small" class:full={t.found === t.total}>{t.found}/{t.total}</span>{/if}
          </button>
        {/each}
      </nav>
    {/if}

    <div class="panel plan">
      <MapView covered={phone.current && !!current} floor={here.floor} {points} {selected} onselect={(id) => (selected = id)} onmark={mark} />
      {#if here.zone.floors.length > 1 || here.zone.id !== main.id}
        <div class="floors">
          {#if here.zone.id !== main.id}<button onclick={() => go(busiest(main).id)}><Icon name="back" size={16} />{main.name}</button>{/if}
          {#if here.zone.floors.length > 1}
            <Segmented label="Étage" value={here.floor.id} options={byLevel(here.zone.floors).map((f) => ({ id: f.id, name: f.name, label: f.name }))} onchange={(id) => go(id)} />
          {/if}
        </div>
      {/if}
      {#if current && phone.current}
        <div class="card"><PointCard raw={current.raw} label={current.label} onmark={() => mark(selected)} onjump={(f) => go(f)} onclose={() => (selected = 0)} /></div>
      {/if}
    </div>

    {#if !phone.current || filtering}
      <div class="panel stack side">
        {#if current && !phone.current}
          <PointCard raw={current.raw} label={current.label} onmark={() => mark(selected)} onjump={(f) => go(f)} onclose={() => (selected = 0)} />
        {/if}
        <div class="total">
          <p class="caps">{main.name}</p>
          <p><b class="num">{int(zoneTally.found)}</b> <span class="dim">sur {int(zoneTally.total)} trouvés</span></p>
          <Meter value={zoneTally.total ? (zoneTally.found / zoneTally.total) * 100 : 0} label="Progression de la zone" />
        </div>
        {#if zoneChests.total}
          <div class="total">
            <p class="caps">Coffres ouverts en jeu</p>
            <p><b class="num" class:full={zoneChests.found === zoneChests.total}>{int(zoneChests.found)}</b> <span class="dim">sur {int(zoneChests.total)}</span></p>
            <p class="small dim">Compte de HoYoLAB, lu {ago(carte.chests!.at)} : les coffres visibles, salles à part comprises, sans les énigmes ni les coffres cachés.</p>
            {#if zoneChests.found < zoneChests.total}
              {#if ticked === zoneChests.found && candidates.length === zoneChests.total}
                <p class="small">Tu as coché tous ceux que tu as ouverts : les autres sont ceux qui te manquent.</p>
              {:else}
                <p class="small">HoYoLAB ne dit pas lesquels. Coche ceux que tu sais ouverts ({int(ticked)} pour l'instant)&nbsp;: les autres sont à vérifier.</p>
              {/if}
              {#if candidates.length > ticked}<button onclick={onlyChests}>Voir ceux à vérifier</button>{/if}
            {/if}
          </div>
        {:else if main.chests}
          <p class="small dim inset">HoYoLAB compte {int(main.chests)} coffres ici.{#if app.hoyolab?.supported && !app.hoyolab.connected}&nbsp;Connecte ton compte HoYoLAB pour voir combien tu en as ouvert.{/if}</p>
          {#if app.hoyolab?.supported && !app.hoyolab.connected}<button onclick={() => app.go("account")}>Connecter HoYoLAB</button>{/if}
        {/if}
        <div class="kinds" role="group" aria-label="Ce que la carte affiche">
          {#each present as k (k.id)}
            <label class="kind"><input type="checkbox" checked={!hidden.has(k.id)} onchange={() => toggle(k.id)} /><span class="dot {k.id}"></span><span class="grow">{k.name}</span><span class="num small dim">{k.tracked ? `${k.found}/${k.n}` : k.n}</span></label>
          {:else}<p class="small dim">Rien à signaler sur ce plan.</p>{/each}
        </div>
        <Switch checked={carte.view.left} onchange={(v) => carte.setView({ left: v })} label="Seulement ce qui reste" />
        {#if rooms.length}
          <details open={here.zone.id !== main.id}>
            <summary>{rooms.length === 1 ? "Une salle à part" : `${rooms.length} salles à part`}</summary>
            <div class="rooms">
              {#each rooms as r (r.id)}
                {@const t = progress([r])}
                <button class="ghost zone small" aria-current={r.id === here.zone.id ? "true" : undefined} onclick={() => go(busiest(r).id)}><span class="grow">{r.name}</span>{#if t.total}<span class="num" class:full={t.found === t.total}>{t.found}/{t.total}</span>{/if}</button>
              {/each}
            </div>
          </details>
        {/if}
        <div class="stack done">
          <button disabled={zoneTally.found === zoneTally.total} onclick={() => finish(family(here.world, main.id), main.name)}><Icon name="check" size={17} />J'ai fini cette zone</button>
          <button class="ghost" disabled={worldTally.found === worldTally.total} onclick={() => finish(here.world.zones, here.world.name)}>J'ai fini tout ce monde</button>
        </div>
        {#if !phone.current}<p class="small dim">Clic droit sur un point, ou touche T une fois ouvert : trouvé.</p>{/if}
      </div>
    {/if}

    {#if listing && missing.length && query.trim().length < 2}
      <div class="panel results rise">
        <p class="small dim">Coffres pas encore ouverts d'après HoYoLAB, lu {ago(carte.chests!.at)} : <b class="num">{int(missing.reduce((n, u) => n + u.left, 0))}</b>, dans {int(missing.length)} {missing.length > 1 ? "zones" : "zone"}.</p>
        {#each missing as u (u.zone.id)}
          <button class="ghost zone" onclick={() => go(busiest(u.zone).id)}>
            <span class="grow"><b>{u.zone.name}</b><br /><span class="small dim">{u.world.name}</span></span>
            <span class="tag num">{u.left} à trouver</span>
          </button>
        {/each}
      </div>
    {:else if query.trim().length > 1}
      <div class="panel results rise">
        {#each hits as h (`${h.floor.id} ${h.label?.id ?? 0}`)}
          <button class="ghost zone" onclick={() => openHit(h)}>
            <span class="grow"><b>{h.name}</b><br /><span class="small dim">{h.label ? `${h.zone.parent ? `${h.world.zones.find((z) => z.id === h.zone.parent)?.name}, ${h.zone.name}` : h.zone.name}, ${h.world.name}` : h.world.name}</span></span>
            {#if h.count > 1}<span class="tag num">× {h.count}</span>{/if}
          </button>
        {:else}<p class="dim">Rien trouvé pour « {query.trim()} ».</p>{/each}
      </div>
    {/if}
  </div>
  <p class="small dim foot">Plans, points et captures : carte interactive officielle de HoYoLAB, relevée le {date(carte.pack.info.built_at)}. Il faut être connecté pour ouvrir un plan la première fois.</p>
{:else if carte.error}
  <Empty icon="map" title="Carte illisible" text={carte.error}><button onclick={() => carte.load()}>Réessayer</button></Empty>
{/if}

<style>
  .tools { margin-bottom: var(--s3); }
  .world select { min-width: 240px; }
  .layout { position: relative; display: grid; grid-template-columns: 240px minmax(0, 1fr) 280px; gap: var(--s3); height: max(480px, calc(100vh - 250px)); }
  .zones, .side { overflow-y: auto; padding: var(--s3); min-height: 0; }
  .zones { display: flex; flex-direction: column; gap: 2px; }
  .total { display: flex; flex-direction: column; gap: 4px; padding: 0 var(--s2) var(--s3); }
  .total b { font-size: 1.3rem; font-family: var(--font-figures); }
  .zone { justify-content: flex-start; text-align: left; padding: var(--s2); border-radius: var(--radius-s); flex: none; width: 100%; }
  .zone .num { color: var(--text-dim); }
  .zone .full, .total .full { color: var(--ok); }
  .inset { padding: 0 var(--s2); }
  .zone[aria-current] { background: var(--fill-strong); font-weight: 600; }
  .plan { padding: 0; overflow: hidden; min-height: 0; }
  .floors { position: absolute; left: var(--s3); top: var(--s3); right: var(--s3); display: flex; flex-wrap: wrap; gap: var(--s2); pointer-events: none; }
  .floors > :global(*) { pointer-events: auto; background: var(--panel-strong); }
  .card { position: absolute; left: var(--s2); right: var(--s2); bottom: var(--s2); max-height: 60%; overflow-y: auto; }
  .side :global(aside) { box-shadow: none; flex: none; }
  .kinds { display: flex; flex-direction: column; gap: 2px; }
  .kind { display: flex; padding: 5px var(--s2); border-radius: var(--radius-s); cursor: pointer; font-size: 0.95rem; }
  .kind:hover { background: var(--fill); }
  .dot { width: 10px; height: 10px; border-radius: 50%; border: 2px solid var(--text-dim); flex: none; }
  .dot.visible { border-color: var(--r4); }
  .dot.hidden { border-color: var(--danger); }
  .dot.puzzle { border-color: var(--r5); }
  .dot.collect { border-color: var(--ok); }
  .rooms { display: flex; flex-direction: column; margin-top: var(--s2); }
  .done { gap: var(--s1); margin-top: auto; }
  .results { position: absolute; z-index: 5; top: 0; left: 0; width: min(520px, 100%); max-height: 100%; overflow-y: auto; padding: var(--s2); background: var(--panel-strong); box-shadow: var(--shadow); }
  .results p { padding: var(--s3); }
  .foot { margin-top: var(--s3); max-width: 90ch; }
  @media (max-width: 1150px) { .layout:not(.phone) { grid-template-columns: 200px minmax(0, 1fr) 220px; } }
  .layout.phone { display: flex; flex-direction: column; height: auto; }
  .phone .plan { height: 56dvh; }
  .phone .side { overflow: visible; order: -1; }
  @media (max-width: 700px) { .world { width: 100%; } .world select { min-width: 0; width: 100%; } .tools .search { flex: 1 1 60%; } }
</style>
