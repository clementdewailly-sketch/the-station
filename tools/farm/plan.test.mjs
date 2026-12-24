// Contrôle les coûts, les gains et le planning de farm sur les vraies fiches.
// Lancer : node tools/farm/plan.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  aim, ascensionFor, cost, CREDITS, CONE_EXP, daysToWeek, energyFor, ENERGY, EXP, gains, gameDay, gameWeek, HORIZON, kindOf, placeFrom, placeOf, reserve, runsFor, schedule,
} from "../../ui/src/lib/farm-plan.ts";

const read = (f) => JSON.parse(readFileSync(new URL(`../../${f}`, import.meta.url)));
const sheets = read("src-tauri/catalogue/fiches.json");
const pack = read("src-tauri/catalogue/fr.json");
const names = read("ui/src/lib/farm-places.json");

const fresh = { level: 1, promotion: 0, traces: {}, cone: null };
const full = { level: 80, basic: 6, skills: 10, bonuses: true, cone: 0, coneLevel: 80 };
const material = (id, cone) => {
  const s = sheets.characters.find((c) => c.id === id);
  return {
    promotions: s.promotions, points: (s.enhanced ?? s.base).points,
    cone: cone && sheets.cones.find((c) => c.id === cone), coneRarity: cone && pack.light_cones.find((c) => c.id === cone).rarity,
  };
};
const need = (id, target = full, from = fresh) => {
  const m = material(id, target.cone);
  return cost(from, aim(from, target, m.points), m);
};
const base = { balance: 6, energy: 240, today: 240, relics: 0, relicsToday: 0, daily: false, dailyToday: false, bosses: 3, week: 7 };

test("coût d'un 5★ de 1 à 80, traces au maximum", () => {
  const n = need(1102);
  // 290 guides du voyageur, valeur connue des joueurs.
  assert.equal(Math.ceil(n[EXP] / 20000), 290);
  const s = sheets.characters.find((c) => c.id === 1102);
  const shadow = Object.keys(n).map(Number).find((i) => kindOf(i) === "shadow");
  assert.equal(n[shadow], 65);
  // Même total que la fiche, plus les crédits des livres.
  let credits = 0;
  for (const p of s.promotions) for (const [i, k] of p.cost ?? []) if (i === CREDITS) credits += k;
  for (const p of (s.enhanced ?? s.base).points) for (const l of p.levels) for (const [i, k] of l.cost ?? []) if (i === CREDITS) credits += k;
  assert.equal(n[CREDITS], credits + n[EXP] / 10);
});

test("rien à payer une fois au maximum, et jamais moins que l'état actuel", () => {
  const m = material(1102);
  const done = aim(fresh, full, m.points);
  assert.deepEqual(cost(done, aim(done, full, m.points), m), {});
  assert.deepEqual(cost(done, aim(done, { ...full, level: 60, skills: 4, basic: 1 }, m.points), m), {});
});

test("un niveau visé trop bas limite les traces", () => {
  const m = material(1102);
  const t = aim(fresh, { ...full, level: 60 }, m.points);
  assert.equal(t.promotion, 4);
  assert.ok(t.traces[2] < 10 && t.traces[2] >= 5);
  assert.deepEqual([20, 21, 30, 31, 70, 71, 80].map(ascensionFor), [0, 1, 1, 2, 5, 6, 6]);
});

test("cône : l'EXP suit la rareté", () => {
  const rarity = (r) => pack.light_cones.find((c) => c.rarity === r && sheets.cones.some((s) => s.id === c.id)).id;
  const exp = [3, 4, 5].map((r) => need(1102, { ...full, cone: rarity(r) })[CONE_EXP]);
  assert.deepEqual(exp, [597440, 796590, 995700]);
});

test("synthèse : le surplus commun monte, le rare ne descend pas", () => {
  const stock = { 110111: 12, 110112: 0, 110113: 5 };
  assert.deepEqual(reserve(stock, { 110111: 3, 110112: 3, 110113: 5 }), {});
  assert.deepEqual(reserve({ 110113: 9 }, { 110111: 3 }), { 110111: 3 });
  const p = placeOf(110113);
  assert.equal(p.item, 110111);
  // Assez de passages pour tout couvrir, et pas un de trop.
  const missing = { 110111: 15, 110112: 72, 110113: 139 };
  const runs = Math.ceil(runsFor(p, missing, 6));
  const covers = (n) => Object.keys(reserve(Object.fromEntries(Object.entries(gains(p, 6)).map(([k, v]) => [k, v * n])), missing)).length === 0;
  assert.ok(covers(runs));
  assert.ok(!covers(runs - 1));
});

test("chaque objet qui coûte de l'énergie a un lieu nommé, au niveau 6", () => {
  for (const i of sheets.items) {
    const p = placeOf(i.id);
    if (!p || p.kind === "credits") continue;
    assert.deepEqual(placeFrom(p.key), p);
    assert.ok(names[p.kind === "trace" ? Math.floor(i.id / 10) : i.id], `lieu de ${i.name}`);
    assert.ok(gains(p, 6)[p.item] > 0);
  }
  assert.equal(placeFrom("n'importe quoi"), null);
});

test("planning : budget, boss par semaine et besoins couverts", () => {
  const needs = [1102, 1308, 1407].map((id) => ({ id, need: need(id) }));
  const t0 = performance.now();
  const plan = schedule(needs, {}, base);
  const ms = performance.now() - t0;
  assert.ok(ms < 400, `${ms} ms`);
  assert.equal(plan.ready.size, 3);
  assert.equal(plan.locked.length, 0);
  let bank = 0;
  const got = {};
  const bosses = {};
  for (const d of plan.days) {
    const spent = d.tasks.reduce((n, t) => n + t.energy, 0) + d.relics;
    bank += 240 - spent;
    assert.ok(bank >= -1e-6 && spent <= 300, `jour ${d.index} : ${spent}`);
    for (const t of d.tasks) {
      assert.equal(t.energy, t.runs * ENERGY[t.place.kind]);
      if (t.place.kind === "boss") bosses[Math.floor(d.index / 7)] = (bosses[Math.floor(d.index / 7)] ?? 0) + t.runs;
      for (const [k, n] of Object.entries(gains(t.place, 6))) got[k] = (got[k] ?? 0) + n * t.runs;
    }
  }
  assert.ok(Object.values(bosses).every((n) => n <= 3));
  const left = needs.flatMap((n) => Object.keys(reserve(got, n.need)).map(Number)).filter((i) => kindOf(i));
  assert.deepEqual(left, []);
  // L'ordre compte : le premier est prêt avant de laisser la place.
  assert.ok(plan.ready.get(1102) <= plan.ready.get(1407));
  console.log("3 personnages de zéro :", Object.fromEntries(plan.ready), "jours,", Object.fromEntries(plan.energy), "énergie,", Math.round(ms), "ms");
});

test("planning : cas limites", () => {
  const one = [{ id: 1102, need: need(1102) }];
  const empty = schedule([], {}, base);
  assert.equal(empty.days.length, 1);
  assert.equal(empty.days[0].relics, 240);
  // Déjà tout en stock : prêt aujourd'hui.
  assert.equal(schedule(one, { ...one[0].need }, base).ready.get(1102), 0);
  // Équilibre 1 : pas d'ombre stagnante, donc pas de date.
  const low = schedule(one, {}, { ...base, balance: 1 });
  assert.equal(low.ready.has(1102), false);
  assert.ok(low.locked.some((p) => p.kind === "shadow"));
  // Une part gardée pour les reliques allonge le planning.
  const some = schedule(one, {}, { ...base, relics: 120, relicsToday: 120 });
  assert.ok(some.ready.get(1102) > schedule(one, {}, base).ready.get(1102));
  assert.ok(some.days[0].relics >= 120);
  // Plus d'énergie aujourd'hui : rien à faire avant demain.
  assert.equal(schedule(one, {}, { ...base, today: 0 }).days[0].tasks.length, 0);
  // L'entraînement quotidien raccourcit.
  assert.ok(schedule(one, {}, { ...base, daily: true, dailyToday: true }).ready.get(1102) <= schedule(one, {}, base).ready.get(1102));
  assert.ok(energyFor(one[0].need, {}, 6) > 2000);
  // Sans énergie du tout, l'app s'arrête à l'horizon au lieu de tourner sans fin.
  assert.equal(schedule(one, {}, { ...base, today: 0, energy: 0 }).days.length, HORIZON);
});

test("jours du jeu : 4 h du matin, heure du serveur", () => {
  const at = (s) => Date.parse(s) / 1000;
  assert.equal(gameDay(at("2026-12-24T02:59:00Z"), "Europe") + 1, gameDay(at("2026-12-24T03:01:00Z"), "Europe"));
  assert.equal(gameDay(at("2026-12-24T08:59:00Z"), "Amérique") + 1, gameDay(at("2026-12-24T09:01:00Z"), "Amérique"));
  // Lundi 28 décembre 2026 : nouvelle semaine.
  const monday = gameDay(at("2026-12-28T12:00:00Z"), "Europe");
  assert.equal(gameWeek(monday), gameWeek(monday - 1) + 1);
  assert.equal(daysToWeek(monday - 1), 1);
  assert.equal(daysToWeek(monday), 7);
});
