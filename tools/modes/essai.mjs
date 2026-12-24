// Essais des calculs de l'interface (ui/src/lib/modes.ts) sur le vrai paquet.
// Usage : node --test tools/modes/essai.mjs

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as m from "../../ui/src/lib/modes.ts";

const pack = JSON.parse(readFileSync(new URL("../../src-tauri/catalogue/modes.json", import.meta.url), "utf8"));
const { currency, universe } = pack;
const bond = (nom) => currency.bonds.find((b) => b.name === nom || b.en === nom);
const souhait = (x) => ({ targets: [], keep: [], avoid: [], size: 8, maxCost: 5, emblems: {}, ...x });
const chrono = (f) => {
  const t = performance.now();
  return [f(), performance.now() - t];
};

test("paliers : normal, exact, suivant", () => {
  const b = { id: 1, tiers: [{ at: 2 }, { at: 4 }], exact: false };
  assert.equal(m.bondState(b, 1).tier, null);
  assert.equal(m.bondState(b, 3).tier.at, 2);
  assert.equal(m.bondState(b, 3).next.at, 4);
  assert.equal(m.bondState(b, 9).tier.at, 4);
  const e = { ...b, tiers: [{ at: 1 }, { at: 4 }], exact: true };
  assert.equal(m.bondState(e, 2).tier, null);
  assert.equal(m.bondState(e, 4).tier.at, 4);
});

test("un emblème ne compte pas pour un membre", () => {
  const b = bond("Follow-Up ATK");
  const membres = currency.units.filter((u) => u.bonds.includes(b.id)).slice(0, 3);
  const autre = currency.units.find((u) => !u.bonds.includes(b.id));
  assert.equal(m.bondCounts(membres, { [b.id]: 2 }).get(b.id), 3);
  assert.equal(m.bondCounts([...membres, autre], { [b.id]: 2 }).get(b.id), 4);
});

test("toutes les synergies atteignables le sont, équipe plaçable, assez vite", () => {
  for (const b of currency.bonds.filter((x) => x.kind === "class" || x.kind === "faction")) {
    const membres = currency.units.filter((u) => u.bonds.includes(b.id));
    for (const t of b.tiers) {
      const [[p], ms] = chrono(() => m.compose(currency, souhait({ targets: [{ bond: b.id, at: t.at }], size: 10 })));
      const max = Math.min(t.at, membres.length);
      const n = p.states.find((s) => s.bond.id === b.id).count;
      if (b.exact) assert.ok(n >= max, b.name);
      else assert.ok(n >= max || !m.fits(membres), `${b.name} ${t.at} : ${n}`);
      assert.equal(p.units.length, 10);
      assert.ok(m.fits(p.units));
      assert.equal(new Set(p.units).size, 10);
      assert.ok(ms < 5000, `${b.name} : ${ms} ms`);
    }
  }
});

test("personnages imposés, écartés et coût maximal respectés", () => {
  const garde = currency.units.find((u) => u.cost === 5);
  const ecarte = currency.units.filter((u) => u.cost === 1).map((u) => u.id);
  for (const p of m.compose(currency, souhait({ keep: [garde.id], avoid: ecarte, maxCost: 3, size: 6 }))) {
    assert.ok(p.units.includes(garde));
    assert.ok(p.units.every((u) => u === garde || u.cost <= 3));
    assert.ok(!p.units.some((u) => ecarte.includes(u.id)));
  }
});

test("emblèmes manquants annoncés", () => {
  const b = bond("Beast Garden");
  const [p] = m.compose(currency, souhait({ targets: [{ bond: b.id, at: 10 }], size: 10 }));
  assert.deepEqual(p.missing, [{ bond: b.id, count: 3 }]);
  const [q] = m.compose(currency, souhait({ targets: [{ bond: b.id, at: 10 }], size: 10, emblems: { [b.id]: 3 } }));
  assert.deepEqual(q.missing, []);
});

test("ajouts proposés : ouvrent ou nourrissent une synergie", () => {
  const b = bond("Break");
  const un = currency.units.filter((u) => u.bonds.includes(b.id)).slice(0, 1);
  const l = m.additions(currency, un, {});
  assert.ok(l.length && l[0].opens.length);
});

test("disposition : rien ne se perd, quatre devant au plus", () => {
  const [p] = m.compose(currency, souhait({ targets: [{ bond: bond("Break").id, at: 6 }], size: 9 }));
  const a = m.arrange(p.units);
  assert.equal(a.front.length + a.back.length, 9);
  assert.ok(a.front.length <= 4);
});

test("équations : le plus grand besoin décide, les bonus sont détectés", () => {
  const e = (id, needs) => ({ id, needs, rank: 1 });
  const a = e(1, [[121, 4], [122, 2]]);
  const b = e(2, [[121, 2], [124, 3]]);
  assert.deepEqual([...m.requirements([a, b])], [[121, 4], [122, 2], [124, 3]]);
  assert.equal(m.lackingTotal(a, { 121: 3 }), 3);
  assert.deepEqual(m.byproducts([a, b, e(3, [[121, 3]]), e(4, [[129, 2]])], [a, b], {}, 1).map((x) => x.equation.id), [3]);
});

test("semaine : lundi 4 h du serveur", () => {
  const t = (s) => Date.parse(s) / 1000;
  assert.equal(m.mondayOf(t("2026-12-21T02:59:00Z"), 1), "2026-12-14");
  assert.equal(m.mondayOf(t("2026-12-21T03:01:00Z"), 1), "2026-12-21");
  assert.equal(m.mondayOf(t("2026-12-20T20:01:00Z"), 8), "2026-12-21");
  assert.equal(m.mondayOf(t("2026-12-21T08:59:00Z"), -5), "2026-12-14");
  const semaines = [118, 119, 120, 121].map((id, i) => ({ id, begin: `2026-12-${String(7 + 7 * i).padStart(2, "0")}` }));
  const { current, past } = m.weeksUntil(semaines, t("2026-12-24T06:00:00Z"), 1);
  assert.equal(current.id, 120);
  assert.deepEqual(past.map((w) => w.id), [119, 118], "la semaine à venir n'apparaît pas");
  // Un défi par semaine dans le paquet, dans l'ordre.
  const lundis = universe.weeks.map((w) => t(`${w.begin}T00:00:00Z`));
  assert.ok(lundis.every((x, i) => new Date(x * 1000).getUTCDay() === 1 && (!i || x - lundis[i - 1] === 7 * 86400)));
});

test("recherche : accents, ordre des mots, anglais", () => {
  assert.ok(m.matches("degats duree", "Dégâts sur la durée"));
  assert.ok(m.matches("dot", "Dégâts sur la durée", "DoT"));
  assert.ok(!m.matches("rupture", "Énergie"));
});
