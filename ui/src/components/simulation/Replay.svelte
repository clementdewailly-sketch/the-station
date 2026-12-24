<script lang="ts">
  // Un combat typique, à regarder étape par étape.
  import { onDestroy, untrack } from "svelte";
  import type { Live, ModeView, Shot } from "../../lib/api";
  import { app, catalogue } from "../../lib/store.svelte";
  import { cyclesFor, elementIds, inCycles, percent, who } from "../../lib/simulation.svelte";
  import { order, Replay, short, sums, whole } from "../../lib/replay";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import FoeArt from "./FoeArt.svelte";

  let { live, mode }: { live: Live; mode: ModeView["mode"] } = $props();

  const replay = $derived(new Replay(live));
  const last = $derived(replay.steps.length - 1);
  let at = $state(0);
  let playing = $state(false);
  let speed = $state(1);
  /** Unité dont on lit le détail ; sinon l'action en cours. */
  let picked = $state<number | null>(null);
  /** Change à chaque étape jouée en avant, pour relancer les animations. */
  let beat = $state(0);
  let timer: ReturnType<typeof setTimeout> | undefined;

  const step = $derived(replay.steps[Math.min(at, last)]);
  const words = $derived(replay.text(Math.min(at, last)));
  const line = $derived(order(step).slice(0, 12));
  const foes = $derived(step.state.filter((s) => s.foe && !guest(s)));
  const allies = $derived(live.team.map((t, i) => ({ id: t.id, shot: step.state.find((s) => s.unit === i) })));
  const pets = $derived(step.state.filter((s) => !s.foe && s.unit >= live.team.length && s.owner >= 0 && s.hp > 0));
  const struck = $derived(new Set([...step.blows.map((b) => b.to), ...step.marks.filter((m) => m[0] === "touche").map((m) => m[1])]));
  const chosen = $derived(picked === null ? undefined : step.state.find((s) => s.unit === picked));
  const hits = $derived([...step.blows].sort((a, b) => b.dmg - a.dmg));
  const mild = $derived(app.theme.motion !== "full");
  const pct = (a: number, b: number) => (b > 0 ? Math.max(0, Math.min(1, a / b)) * 100 : 0);
  const nextKey = $derived(replay.keys.find((k) => k.step > at));
  const lastKey = $derived(replay.keys.filter((k) => k.step < at).at(-1));

  /** Les effets de terrain sont des unités pour le moteur, pas des ennemis à montrer. */
  function guest(s: Shot) {
    const f = live.foes[s.foe];
    return !f || (!f.icon && !f.weak.length);
  }

  function go(to: number, forward = false) {
    at = Math.max(0, Math.min(last, to));
    if (picked !== null && !replay.steps[at].state.some((s) => s.unit === picked)) picked = null;
    if (forward) beat++;
  }
  function stop() {
    clearTimeout(timer);
    playing = false;
  }
  function tick() {
    const f = replay.steps[at];
    const wait = f.kind === "cycle" ? 500 : f.kind === "wave" || f.kind === "start" ? 1300 : 850 + Math.min(f.blows.length, 12) * 60;
    timer = setTimeout(() => {
      if (at >= last) return stop();
      go(at + 1, true);
      tick();
    }, wait / speed);
  }
  function toggle() {
    if (playing) return stop();
    picked = null;
    if (at >= last) at = 0;
    playing = true;
    tick();
  }
  function jump(to: number | undefined) {
    stop();
    if (to !== undefined) go(to);
  }
  function pick(u: number) {
    stop();
    picked = picked === u ? null : u;
  }
  function keydown(e: KeyboardEvent) {
    const el = e.target as HTMLElement;
    if (el.matches("input, select, summary")) return;
    if (e.key === "ArrowRight") jump(at + 1);
    else if (e.key === "ArrowLeft") jump(at - 1);
    else return;
    e.preventDefault();
  }

  $effect(() => {
    void live;
    untrack(() => {
      stop();
      at = 0;
      picked = null;
    });
  });
  onDestroy(() => clearTimeout(timer));

  /** Chiffres qui s'envolent au-dessus d'une unité. */
  function floats(u: number): { text: string; kind: string }[] {
    const out: { text: string; kind: string }[] = step.blows
      .filter((b) => b.to === u)
      .sort((a, b) => b.dmg - a.dmg)
      .slice(0, 5)
      .map((b) => ({ text: short(b.dmg), kind: b.crit ? "crit" : "" }));
    const sum = (what: string) => step.marks.filter((m) => m[0] === what && m[1] === u).reduce((n, m) => n + m[2], 0);
    if (sum("touche")) out.push({ text: `−${whole(sum("touche"))}`, kind: "hurt" });
    if (sum("soin") >= 50) out.push({ text: `+${whole(sum("soin"))}`, kind: "heal" });
    if (step.marks.some((m) => m[0] === "faille" && m[1] === u)) out.push({ text: "Rupture", kind: "word" });
    return out;
  }
  const lasting = (e: Shot["effects"][number]) => (e[1] > 1 ? `×${whole(e[1])}` : "") + (e[2] > 0 ? `${e[1] > 1 ? ", " : ""}${e[2]} tour${e[2] > 1 ? "s" : ""}` : "");
</script>

{#snippet face(s: Shot, size: number)}
  {#if s.foe}<FoeArt icon={replay.face(s)?.icon ?? ""} alt={replay.name(at, s.unit)} {size} />
  {:else if s.unit < live.team.length}<GameImage path={catalogue.characters.get(live.team[s.unit].id)?.icon ?? ""} alt={who(live.team[s.unit].id)} {size} round />
  {:else if s.owner >= 0}<span class="pet-face" title={replay.name(at, s.unit)}><GameImage path={catalogue.characters.get(live.team[s.owner]?.id)?.icon ?? ""} alt={replay.name(at, s.unit)} {size} round /></span>
  {:else}<span class="aha" style:width="{size}px" style:height="{size}px" title="Moment d'Aha">Aha</span>{/if}
{/snippet}

{#snippet numbers(u: number)}
  {#if playing || beat}
    {#key `${beat}`}<span class="floats" class:mild aria-hidden="true">{#each floats(u) as f, i (i)}<b class={f.kind} style:--i={i}>{f.text}</b>{/each}</span>{/key}
  {/if}
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section class="panel replay" aria-label="Combat à regarder" onkeydown={keydown}>
  <header class="row">
    <div class="grow">
      <h2>Regarder le combat</h2>
      <p class="small dim">{live.won ? "Une victoire" : "Une défaite"} typique parmi les {live.fights} combats joués.</p>
    </div>
    <div class="clock num"><strong>{whole(step.at)} VA</strong>{#if inCycles(mode)}<span class="small dim">Cycle {cyclesFor(Math.max(step.at, 1), live.first)}</span>{/if}</div>
  </header>

  <div class="board">
    <div class="stage">
      <ol class="order" aria-label="Ordre d'action">
        {#each line as s, i (s.unit)}
          <li class:now={i === 0 && s.unit === step.who}>{@render face(s, 34)}<span class="small num">{i === 0 && s.unit === step.who ? "joue" : whole(s.wait)}</span></li>
        {/each}
      </ol>

      <div class="foes" class:many={foes.length > 4}>
        {#each foes as s (s.unit)}
          {@const f = replay.face(s)}
          <button class="ghost foe" class:big={(f?.rank ?? 0) > 0} class:hit={struck.has(s.unit)} class:act={s.unit === step.who} aria-pressed={picked === s.unit} onclick={() => pick(s.unit)}>
            {@render numbers(s.unit)}
            <span class="art" class:broken={s.broken}><FoeArt icon={f?.icon ?? ""} figure /></span>
            <span class="name">{replay.name(at, s.unit)}</span>
            <span class="hp foe-hp"><i style:width="{pct(s.hp, s.max_hp)}%"></i></span>
            {#if s.max_tough > 0}<span class="hp tough"><i style:width="{pct(s.tough, s.max_tough)}%"></i></span>{/if}
            <span class="under small num"><span>{s.broken ? "Brisé" : short(Math.max(0, s.hp))}</span><span class="weak">{#each f?.weak ?? [] as e (e)}<GameImage path={catalogue.elements.get(elementIds[e])?.icon ?? ""} alt={catalogue.elements.get(elementIds[e])?.name ?? ""} size={16} bare />{/each}</span></span>
          </button>
        {/each}
      </div>

      <div class="say" aria-live={playing ? "off" : "polite"}><strong>{words.title}</strong><span class="small dim">{words.detail || "\u00a0"}</span></div>

      <div class="team">
        {#each allies as { id, shot }, i (i)}
          {@const down = !shot || (shot.hp <= 0 && !shot.speed)}
          <button class="ghost ally" class:down class:hit={struck.has(i)} class:act={i === step.who} aria-pressed={picked === i} disabled={!shot} onclick={() => pick(i)}>
            {@render numbers(i)}
            <span class="art"><img src={catalogue.asset(catalogue.preview(catalogue.characters.get(id)!))} alt="" decoding="async" /></span>
            {#if pets.some((p) => p.owner === i)}<span class="tag pet" title="Son allié est sur le terrain">+{pets.filter((p) => p.owner === i).length}</span>{/if}
            <span class="name">{who(id)}</span>
            {#if shot}
              <span class="hp"><i class:low={shot.hp < 0.3 * shot.max_hp} style:width="{pct(shot.hp, shot.max_hp)}%"></i>{#if shot.shield > 0}<u style:width="{pct(shot.shield, shot.max_hp)}%"></u>{/if}</span>
              <span class="under small num"><span class:neg={shot.hp <= 0}>{whole(shot.hp)}</span><span class:full={shot.energy >= shot.cap && shot.cap > 0} title="Énergie">{shot.cap ? `${whole(pct(shot.energy, shot.cap))} %` : ""}</span></span>
            {:else}<span class="small dim">À terre</span>{/if}
          </button>
        {/each}
      </div>

      <div class="sp small" title="Points de compétence">
        <span class="dim">Points de compétence</span>
        <span class="pips" aria-hidden="true">{#each { length: Math.round(step.sp_max) } as _, k (k)}<i class:on={k < Math.round(step.sp)}></i>{/each}</span>
        <span class="num">{whole(step.sp)}/{whole(step.sp_max)}</span>
        {#if step.punch >= 1}<span class="dim">Panache <span class="num">{whole(step.punch)}</span></span>{/if}
      </div>

      <div class="track">
        <input type="range" min="0" max={last} value={at} aria-label="Position dans le combat" aria-valuetext="{whole(step.at)} VA, {words.title}" oninput={(e) => jump(+e.currentTarget.value)} />
        {#each replay.keys as k, i (i)}<s style:left="{(100 * k.step) / last}%"></s>{/each}
      </div>
      <div class="controls">
        <button class="ghost icon-only" aria-label="Moment clé précédent" title={lastKey?.title ?? "Début"} disabled={at === 0} onclick={() => jump(lastKey?.step ?? 0)}><Icon name="earlier" size={18} /></button>
        <button class="ghost icon-only" aria-label="Étape précédente" title="Étape précédente" disabled={at === 0} onclick={() => jump(at - 1)}><Icon name="before" size={18} /></button>
        <button class="primary" onclick={toggle}><Icon name={playing ? "pause" : "play"} size={18} />{playing ? "Pause" : at >= last ? "Revoir" : "Lire"}</button>
        <button class="ghost icon-only" aria-label="Étape suivante" title="Étape suivante" disabled={at >= last} onclick={() => { stop(); go(at + 1, true); }}><Icon name="after" size={18} /></button>
        <button class="ghost icon-only" aria-label="Moment clé suivant" title={nextKey?.title ?? "Fin"} disabled={at >= last} onclick={() => jump(nextKey?.step ?? last)}><Icon name="later" size={18} /></button>
        <button class="ghost num" aria-label="Vitesse de lecture" title="Vitesse de lecture" onclick={() => (speed = speed === 4 ? 1 : speed * 2)}>×{speed}</button>
      </div>
    </div>

    <div class="fill detail">
      {#if chosen}
        <div class="row head"><h3 class="grow">{replay.name(at, chosen.unit)}</h3><button class="ghost" onclick={() => (picked = null)}>Voir l'action</button></div>
        <dl class="num">
          <div><dt>PV</dt><dd>{whole(chosen.hp)} / {whole(chosen.max_hp)}</dd></div>
          <div><dt>VIT</dt><dd>{whole(chosen.speed)}</dd></div>
          {#if chosen.foe}
            <div><dt>Robustesse</dt><dd>{whole(chosen.tough / 3)} / {whole(chosen.max_tough / 3)}</dd></div>
          {:else}
            <div><dt>ATQ</dt><dd>{whole(chosen.stats[0])}</dd></div>
            <div><dt>Taux CRIT</dt><dd>{percent(Math.min(1, chosen.stats[1]))}</dd></div>
            <div><dt>DGT CRIT</dt><dd>{percent(chosen.stats[2])}</dd></div>
            {#if chosen.stats[3] > 0.01}<div><dt>Effet de Rupture</dt><dd>{percent(chosen.stats[3])}</dd></div>{/if}
            {#if chosen.stats[4] > 0.01}<div><dt>Allégresse</dt><dd>{percent(chosen.stats[4])}</dd></div>{/if}
            {#if chosen.shield > 0}<div><dt>Bouclier</dt><dd>{whole(chosen.shield)}</dd></div>{/if}
            {#if chosen.cap}<div><dt>Énergie</dt><dd>{whole(chosen.energy)} / {whole(chosen.cap)}</dd></div>{/if}
          {/if}
        </dl>
        {#if chosen.effects.length}
          <h4>Effets posés par les ennemis</h4>
          <ul class="lines small">{#each chosen.effects as e, i (i)}<li><span class:bad={e[3]}>{e[0]}</span><span class="dim num">{lasting(e)}</span></li>{/each}</ul>
        {/if}
      {:else if hits.length}
        <h3>Les coups de cette action</h3>
        <p class="small dim">Du plus fort au plus faible. Ouvre un coup pour voir son calcul.</p>
        <div class="hits">
          {#each hits.slice(0, 24) as b, i (i)}
            <details>
              <summary class="num"><span class="grow">{replay.name(at, b.from)} sur {replay.name(at, b.to)}</span>{#if b.crit}<span class="crit small">critique</span>{/if}<b>{whole(b.dmg)}</b></summary>
              <table class="small num"><tbody>{#each sums(b) as [a, note, v] (a)}<tr><td>{a}<br /><span class="dim">{note}</span></td><td>{v}</td></tr>{/each}<tr><td><strong>Total</strong></td><td><strong>{whole(b.dmg)}</strong></td></tr></tbody></table>
            </details>
          {/each}
        </div>
      {:else if step.marks.length}
        <h3>Ce qui se passe</h3>
        <ul class="lines small">
          {#each step.marks.filter((m) => m[0] === "touche" || m[0] === "soin" || m[0] === "terre").slice(0, 30) as [what, u, n], i (i)}
            <li><span>{replay.name(at, u)}</span><span class="num" class:bad={what !== "soin"} class:good={what === "soin"}>{what === "terre" ? "à terre" : `${what === "soin" ? "+" : "−"}${whole(n)} PV`}</span></li>
          {/each}
        </ul>
      {:else}
        <h3>Moments clés</h3>
        <ul class="keys">{#each replay.keys as k, i (i)}<li><button class="ghost" aria-current={k.step === at} onclick={() => jump(k.step)}><span class="num dim small">{whole(replay.steps[k.step].at)}</span>{k.title}</button></li>{/each}</ul>
      {/if}
    </div>
  </div>
</section>

<style>
  .replay { container-type: inline-size; display: flex; flex-direction: column; gap: var(--s3); }
  .clock { display: flex; flex-direction: column; align-items: flex-end; line-height: 1.2; }
  .clock strong { font-family: var(--font-figures); font-size: 1.4rem; font-weight: 600; }
  .board { display: grid; gap: var(--s4); align-items: stretch; }
  .stage { min-width: 0; display: flex; flex-direction: column; gap: var(--s3); }
  @container (min-width: 900px) {
    .board { grid-template-columns: minmax(0, 1.7fr) minmax(270px, 1fr); }
  }
  .order { list-style: none; margin: 0; padding: 0; display: flex; gap: var(--s2); overflow: hidden; height: 60px; }
  .order li { flex: none; width: 42px; display: flex; flex-direction: column; align-items: center; gap: 2px; color: var(--text-dim); }
  .order li :global(img), .order li :global(.none), .order li .aha { display: grid; }
  .order .now { color: var(--text); }
  .order .now :global(img), .order .now :global(.none), .order .now .aha { outline: 2px solid var(--accent); outline-offset: 1px; }
  .aha { display: grid; place-items: center; border-radius: 50%; background: var(--fill-strong); font-size: 0.75rem; font-weight: 600; color: var(--accent); }
  .pet-face { filter: saturate(0.4) brightness(0.85); }

  .foes, .team { display: grid; gap: var(--s2); }
  .foes { grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); align-items: end; min-height: 256px; }
  .foes.many { grid-auto-flow: row; grid-template-columns: repeat(auto-fit, minmax(96px, 1fr)); }
  .team { grid-template-columns: repeat(4, minmax(0, 1fr)); }
  .foe, .ally { position: relative; flex-direction: column; align-items: stretch; gap: 4px; min-width: 0; padding: var(--s2); border-radius: var(--radius-s); font-weight: 400; text-align: left; }
  .foe[aria-pressed="true"], .ally[aria-pressed="true"] { background: var(--fill); box-shadow: inset 0 0 0 1px var(--accent); }
  .foe .art { height: 118px; min-width: 0; }
  .foe.big .art { height: 180px; }
  .many .foe .art { height: 74px; }
  .many .foe.big .art { height: 108px; }
  .art { transition: transform var(--speed) var(--ease), filter var(--speed); }
  .art.broken { filter: grayscale(0.85) brightness(0.75); }
  .act .art { transform: translateY(-5px) scale(1.03); }
  .name { font-weight: 600; font-size: 0.9rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .hp { position: relative; display: block; height: 7px; border-radius: 99px; background: var(--fill-strong); overflow: hidden; }
  .hp i, .hp u { position: absolute; inset: 0 auto 0 0; border-radius: 99px; background: var(--ok); transition: width calc(var(--speed) * 2) var(--ease); }
  .hp i.low { background: var(--danger); }
  .hp u { height: 3px; background: var(--r3); }
  .foe-hp i { background: var(--danger); }
  .tough { height: 4px; }
  .tough i { background: var(--text); }
  .under { display: flex; justify-content: space-between; align-items: center; gap: 4px; min-height: 20px; color: var(--text-dim); }
  .weak { display: flex; }
  .full { color: var(--accent); }
  .neg, .bad { color: var(--danger); }
  .good { color: var(--ok); }
  .ally .art { height: 104px; border-radius: var(--radius-s); overflow: hidden; background: var(--fill); }
  .ally img { width: 100%; height: 100%; object-fit: cover; object-position: 50% 16%; display: block; }
  .ally.down { opacity: 0.4; filter: grayscale(1); }
  .pet { position: absolute; top: 14px; right: 14px; background: var(--panel-strong); }

  .say { display: flex; flex-direction: column; align-items: center; text-align: center; min-height: 3.2rem; }
  .say strong { font-size: 1.15rem; font-weight: 600; }
  .sp { display: flex; align-items: center; gap: var(--s3); }
  .pips { display: flex; gap: 4px; flex: 1; max-width: 260px; }
  .pips i { flex: 1; height: 6px; border-radius: 2px; background: var(--fill-strong); transition: background var(--speed); }
  .pips i.on { background: var(--text); }
  .track { position: relative; display: flex; }
  .track input { width: 100%; margin: 0; }
  .track s { position: absolute; bottom: -5px; width: 2px; height: 6px; background: var(--text-dim); transform: translateX(-50%); pointer-events: none; }
  .controls { display: flex; justify-content: center; align-items: center; gap: var(--s2); }
  .controls .primary { min-width: 7.5rem; }

  .detail { overflow: auto; display: flex; flex-direction: column; gap: var(--s2); min-height: 220px; }
  @container (min-width: 900px) {
    /* Le détail défile dans la hauteur de la scène, sans l'agrandir. */
    .detail { height: 0; min-height: 100%; }
  }
  dl { display: grid; grid-template-columns: repeat(auto-fit, minmax(110px, 1fr)); gap: var(--s2) var(--s3); margin: 0; }
  dt { color: var(--text-dim); font-size: 0.85rem; }
  dd { margin: 0; font-weight: 600; }
  h4 { margin-top: var(--s2); }
  .lines, .keys { list-style: none; margin: 0; padding: 0; }
  .lines li { display: flex; justify-content: space-between; gap: var(--s3); padding: 5px 0; border-bottom: 1px solid var(--edge); }
  .keys button { width: 100%; justify-content: flex-start; text-align: left; gap: var(--s3); font-weight: 400; border-radius: var(--radius-s); }
  .keys button[aria-current="true"] { background: var(--fill); }
  .keys .num { min-width: 2.6em; text-align: right; }
  .hits summary { display: flex; align-items: baseline; gap: var(--s2); padding: 5px 0; color: var(--text); border-bottom: 1px solid var(--edge); }
  .hits summary b { font-weight: 600; }
  .crit { color: var(--accent); }
  .hits td { padding: 4px 0; }
  .hits td:last-child { text-align: right; white-space: nowrap; vertical-align: top; }
  .hits tbody tr:hover { background: none; }
  strong { font-weight: 600; }

  .floats { position: absolute; inset: 0; z-index: 2; pointer-events: none; }
  .floats b {
    position: absolute;
    left: calc(50% + (mod(var(--i) * 2, 5) - 2) * 15%);
    top: calc(8% + mod(var(--i), 3) * 15%);
    font-family: var(--font-figures);
    font-size: 1.15rem;
    font-weight: 700;
    white-space: nowrap;
    text-shadow: 0 1px 3px var(--bg), 0 0 10px var(--bg);
    animation: float 1.1s ease-out calc(var(--i) * 70ms) both;
  }
  .floats .crit { font-size: 1.4rem; }
  .floats .hurt { color: var(--danger); }
  .floats .heal { color: var(--ok); }
  .floats .word { font-size: 1.05rem; }
  .floats.mild b { animation-name: fade; }
  @keyframes float {
    0% { opacity: 0; transform: translate(-50%, 8px) scale(0.8); }
    18%, 65% { opacity: 1; transform: translate(-50%, 0); }
    100% { opacity: 0; transform: translate(-50%, -26px); }
  }
  @keyframes fade { 0%, 80% { opacity: 1; transform: translate(-50%, 0); } 100% { opacity: 0; transform: translate(-50%, 0); } }
  @container (max-width: 560px) {
    .ally .art { height: 72px; }
    .foe.big .art { height: 116px; }
    .pips { min-width: 60px; }
  }
</style>
