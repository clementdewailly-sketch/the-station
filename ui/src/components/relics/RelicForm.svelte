<script lang="ts">
  // Une relique recopiée depuis l'écran du jeu : l'app dit quoi en faire.
  import { api, type JudgedRelic, type RelicInput } from "../../lib/api";
  import { app, catalogue } from "../../lib/store.svelte";
  import { slotNames, statName } from "../../lib/format";
  import { nameOf, setName } from "../../lib/kits";
  import { advice, score, setEnglish, verdictNames } from "../../lib/relics.svelte";
  import type { SlotId } from "../../lib/types";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import Modal from "../Modal.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let setId = $state(0);
  let slot = $state<SlotId>("head");
  let rarity = $state(5);
  let level = $state(0);
  let main = $state("");
  const blank = () => [0, 1, 2, 3].map(() => ({ property: "", value: "" }));
  let subs = $state(blank());
  let judged = $state.raw<JudgedRelic | null>(null);
  let error = $state("");
  let working = $state(false);

  const sets = $derived([...catalogue.relicSets.values()].map((s) => ({ id: s.id, planar: s.planar, name: setName(s.id), en: setEnglish(s.id) })).sort((a, b) => a.name.localeCompare(b.name, "fr")));
  const planar = $derived(catalogue.relicSets.get(setId)?.planar ?? false);
  const slots = $derived((planar ? ["sphere", "rope"] : ["head", "hands", "body", "feet"]) as SlotId[]);
  const piece = $derived([...catalogue.relics.values()].find((p) => p.set_id === setId && p.slot === slot && p.rarity === rarity));
  const mains = $derived(catalogue.pack?.main_affixes.find((g) => g.id === piece?.main_group)?.affixes.map((a) => a.property) ?? []);
  const stats = $derived(catalogue.pack?.sub_affixes.find((g) => g.id === piece?.sub_group)?.affixes.map((a) => a.property) ?? []);
  const flat = (p: string) => /Delta$/.test(p);

  $effect(() => { if (!slots.includes(slot)) slot = slots[0]; });
  $effect(() => { if (!mains.includes(main)) main = mains[0] ?? ""; });
  // Un changement rend le conseil affiché caduc.
  $effect(() => {
    void [setId, slot, rarity, level, main, JSON.stringify(subs)];
    judged = null;
    error = "";
  });

  function input(): RelicInput {
    const list = subs.filter((s) => s.property || s.value.trim()).map((s): [string, number] => {
      const n = Number(s.value.replace(",", ".").replace(/[\s%]/g, ""));
      if (!s.property) throw new Error("Choisis le nom de chaque sous-stat.");
      if (!s.value.trim() || !Number.isFinite(n) || n <= 0) throw new Error(`Recopie la valeur de « ${statName(s.property)} » telle que le jeu l'affiche.`);
      return [s.property, flat(s.property) ? n : n / 100];
    });
    return { set_id: setId, slot, rarity, level, main, subs: list };
  }

  async function send(save: boolean) {
    const account = app.account;
    if (!account) return;
    working = true;
    error = "";
    try {
      const x = input();
      if (save) {
        const r = await api.relicAdd(account.id, x);
        app.toast("ok", r === "added" ? "Relique ajoutée à ton sac." : r === "updated" ? "Relique mise à jour dans ton sac." : "Cette relique est déjà connue.");
        app.revision++;
        subs = blank();
      } else judged = await api.relicJudge(account.id, x);
    } catch (e) {
      const m = e instanceof Error ? e.message : String(e);
      error = m[0].toUpperCase() + m.slice(1);
    } finally {
      working = false;
    }
  }
</script>

<Modal title="Noter une relique" {onclose}>
  <p class="dim">Recopie ce que le jeu affiche. Plus rapide : ouvre la relique dans ton Sac, et The Station la note si la lecture à l'écran est active.</p>
  <form onsubmit={(e) => { e.preventDefault(); void send(false); }}>
    <label class="field wide"><span>Ensemble</span>
      <select bind:value={setId} required>
        <option value={0} disabled>Choisir un ensemble</option>
        <optgroup label="Cavernes">{#each sets.filter((s) => !s.planar) as s (s.id)}<option value={s.id}>{s.name}{s.en ? ` (${s.en})` : ""}</option>{/each}</optgroup>
        <optgroup label="Ornements">{#each sets.filter((s) => s.planar) as s (s.id)}<option value={s.id}>{s.name}{s.en ? ` (${s.en})` : ""}</option>{/each}</optgroup>
      </select>
    </label>
    {#if setId}
      <div class="three">
        <label class="field"><span>Emplacement</span><select bind:value={slot}>{#each slots as s (s)}<option value={s}>{slotNames[s]}</option>{/each}</select></label>
        <label class="field"><span>Rareté</span><select bind:value={rarity}><option value={5}>5★</option><option value={4}>4★</option></select></label>
        <label class="field"><span>Niveau</span><select bind:value={level}>{#each Array.from({ length: (piece?.max_level ?? 15) + 1 }, (_, i) => i) as n (n)}<option value={n}>+{n}</option>{/each}</select></label>
      </div>
      <label class="field"><span>Stat principale</span><select bind:value={main} disabled={mains.length < 2}>{#each mains as m (m)}<option value={m}>{statName(m)}</option>{/each}</select></label>
      <fieldset>
        <legend class="small dim">Sous-stats (la quatrième peut manquer sur une relique neuve)</legend>
        {#each subs as s, i (i)}
          <div class="sub">
            <select aria-label="Sous-stat {i + 1}" bind:value={s.property}>
              <option value="">Aucune</option>
              {#each stats.filter((p) => p !== main && (p === s.property || !subs.some((o) => o.property === p))) as p (p)}<option value={p}>{statName(p)}</option>{/each}
            </select>
            <span class="value"><input inputmode="decimal" aria-label="Valeur de la sous-stat {i + 1}" placeholder={s.property && !flat(s.property) ? "5,8" : "38"} bind:value={s.value} /><span class="dim unit">{s.property && !flat(s.property) ? "%" : ""}</span></span>
          </div>
        {/each}
      </fieldset>
      {#if error}<p class="notice" role="status">{error}</p>{/if}
      <div class="row end">
        <button type="button" disabled={working} onclick={() => send(true)}><Icon name="plus" size={16} />Ajouter à mon sac</button>
        <button class="primary" disabled={working}>Que vaut-elle ?</button>
      </div>
    {/if}
  </form>
  {#if judged}
    {@const v = verdictNames[judged.verdict]}
    <section class="fill stack rise" aria-live="polite" {@attach (e) => e.scrollIntoView({ block: "nearest" })}>
      <div class="row"><span class="tag {v.tone}"><Icon name={v.icon} size={13} />{v.label}</span><strong>{advice(judged, nameOf)}</strong></div>
      {#each judged.best as b (b.id)}
        <div class="row fit">
          <GameImage path={catalogue.characters.get(b.id)?.icon ?? ""} alt="" size={34} round />
          <span class="grow">{nameOf(b.id)}{#if !b.set_ok}<span class="small dim">, hors de ses ensembles</span>{:else if !b.main_ok}<span class="small dim">, stat principale peu utile</span>{/if}</span>
          <span class="num"><b>{score(b.note)}</b><span class="dim">&nbsp;/ 100{b.full - b.note > 1 ? `, puis ${score(b.full)} en moyenne au maximum` : ""}</span></span>
        </div>
      {/each}
    </section>
  {/if}
</Modal>

<style>
  form { display: flex; flex-direction: column; gap: var(--s3); }
  .three { display: grid; grid-template-columns: 2fr 1fr 1fr; gap: var(--s3); }
  .field select { width: 100%; }
  fieldset { border: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s2); }
  legend { padding: 0; margin-bottom: var(--s1); }
  .sub { display: grid; grid-template-columns: 1fr 9.5em; gap: var(--s2); }
  .value { display: flex; align-items: center; gap: var(--s1); }
  .value input { width: 100%; }
  .unit { width: 1.2em; }
  .end { justify-content: flex-end; }
  .fit { flex-wrap: nowrap; }
  strong, b { font-weight: 600; }
</style>
