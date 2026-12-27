// Essais de l'aide en direct (ui/src/lib/live.ts) sur le vrai paquet, avec des
// parties inventées. Usage : node --test tools/modes/direct.mjs

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import * as l from "../../ui/src/lib/live.ts";

const { currency } = JSON.parse(readFileSync(new URL("../../src-tauri/catalogue/modes.json", import.meta.url), "utf8"));
const names = { unit: (u) => `perso ${u.character ?? u.id}`, bond: (b) => b.name };
const bond = (en) => currency.bonds.find((b) => b.en === en || b.name === en);
const members = (en) => currency.units.filter((u) => u.bonds.includes(bond(en).id));
const card = (u) => ({ kind: "unit", unit: u.id, price: u.cost });
const own = (u, stars = 1, row = "front") => ({ unit: u.id, cost: u.cost, stars, row });
const partie = (x) => ({
  phase: [2, 3], level: 6, exp: [0, 40], gold: 30, interest: 3, health: 90, refresh: { free: false, count: 2 }, odds: null, shop: null, units: [], ...x,
});
const conseil = (x, pinned) => l.advise(currency, partie(x), names, pinned);

const [a, b, c, d] = members("Break");
/** Quelqu'un qui n'aide en rien l'équipe Rupture. */
const etranger = currency.units.find((u) => u.cost === 3 && !u.bonds.some((x) => [a, b, c].some((y) => y.bonds.includes(x))));

test("exemplaires : une étoile de plus en vaut trois", () => {
  const h = l.holdings(currency, [own(a, 2), own(a, 1, "bench"), { unit: null, cost: 3, stars: 1, row: "front" }]);
  assert.equal(h.size, 1);
  assert.deepEqual([h.get(a.id).copies, h.get(a.id).stars, h.get(a.id).fielded], [4, 2, true]);
});

test("une carte qui complète des étoiles passe avant les intérêts", () => {
  const r = conseil({ gold: 30, units: [own(a), own(a, 1, "bench"), own(b)], shop: [card(etranger), card(a)] });
  assert.equal(r.cards[1].verdict, "buy");
  assert.match(r.cards[1].reason, /2 étoiles/);
  const trois = conseil({ units: [own(a, 2), own(a, 2, "bench"), own(a, 1, "bench"), own(a, 1, "bench")], shop: [card(a)] });
  assert.match(trois.cards[0].reason, /3 étoiles/);
});

test("deux cartes identiques en boutique comptent ensemble", () => {
  const r = conseil({ units: [own(a)], shop: [card(a), card(a)] });
  assert.deepEqual(r.cards.map((x) => x.verdict), ["buy", "buy"]);
});

test("rien à acheter : hors plan, déjà à 3 étoiles, trop cher, inconnu, vide", () => {
  const r = conseil({
    gold: 0, units: [own(a, 3), own(b), own(b, 1, "bench")],
    shop: [card(a), card(b), { kind: "other", name: "Objet", price: 3 }, { kind: "empty" }],
  });
  assert.deepEqual(r.cards.map((x) => x.verdict), ["skip", "poor", "other", "empty"]);
});

test("réserve pleine : seulement ce qui fusionne", () => {
  const banc = members("DoT").concat(members("Energy")).filter((u) => u !== a && u !== b).slice(0, 8).map((u) => own(u, 1, "bench"));
  const r = conseil({ gold: 100, units: [own(a), own(a, 1, "bench"), own(b), ...banc], shop: [card(b), card(a)] });
  assert.deepEqual(r.cards.map((x) => x.verdict), ["maybe", "buy"]);
  assert.ok(r.todo.some((t) => t.includes("vendre")));
});

test("synergie visée : la plus avancée, avec ceux qui manquent", () => {
  const r = conseil({ level: 7, units: [own(a, 2), own(b, 2), own(c, 2, "bench")] });
  const [but] = r.aims;
  assert.equal(but.bond.id, bond("Break").id);
  assert.deepEqual([but.count, but.at, but.need, but.ready[0].id], [2, 4, 1, c.id]);
  assert.ok(but.missing.every((u) => u.bonds.includes(but.bond.id) && u.id !== c.id));
  assert.ok(but.missing.some((u) => u.id === d.id) || d.cost === 5);
  // Le joueur garde le dernier mot.
  const autre = r.aims[1].bond.id;
  assert.equal(conseil({ level: 7, units: [own(a, 2), own(b, 2), own(c, 2, "bench")] }, autre).aims[0].bond.id, autre);
});

test("or : épargner, puis monter avec le surplus, puis actualiser", () => {
  const e = (x) => conseil(x).economy;
  assert.equal(e({ gold: 27 }).action, "save");
  assert.match(e({ gold: 27 }).detail, /3 pièces/);
  assert.equal(e({ gold: 55, exp: [0, 40] }).action, "level");
  assert.match(e({ gold: 55, exp: [0, 40] }).title, /1 fois/);
  assert.match(e({ gold: 95, exp: [0, 40] }).title, /niveau 7/);
  assert.equal(e({ gold: 70, level: 10, exp: null }).action, "refresh");
  // Quatre pièces suffisent et la dizaine reste la même.
  assert.match(e({ gold: 28, exp: [36, 40] }).title, /niveau 7/);
  assert.equal(e({ gold: null }).action, "unknown");
});

test("dernier combat, intérêts coupés, vie basse : l'or se dépense", () => {
  const e = (x) => conseil({ units: [own(a), own(b)], ...x }).economy;
  assert.equal(e({ phase: [3, 7], gold: 40, exp: [0, 60] }).action, "refresh");
  assert.equal(e({ phase: [3, 7], gold: 60, exp: [0, 60] }).action, "level");
  assert.equal(e({ phase: [3, 5], gold: 40, exp: [0, 60], interest: 4 }).action, "save");
  assert.equal(e({ phase: [3, 5], gold: 40, exp: [0, 60], interest: 0 }).action, "refresh");
  assert.equal(e({ gold: 40, exp: [0, 60], interest: 0 }).action, "level");
  assert.equal(e({ gold: 40, health: 20 }).action, "refresh");
});

test("actualisations gratuites : d'abord, avec la suite annoncée", () => {
  const { economy } = conseil({ refresh: { free: true, count: 2 }, gold: 27 });
  assert.match(economy.title, /2 actualisations gratuites/);
  assert.match(economy.detail, /Ensuite : garde ton or/);
});

test("chances : bornées, et plus faibles quand on a déjà les exemplaires", () => {
  const cotes = currency.levels[6].odds;
  const rien = l.chancePerCard(currency, cotes, new Map(), currency.units);
  assert.ok(Math.abs(rien - 1) < 1e-9);
  const x = currency.units.find((u) => u.cost === 1);
  const p = (stars) => l.chancePerCard(currency, cotes, l.holdings(currency, stars ? [own(x, stars)] : []), [x]);
  assert.ok(p(0) > p(2) && p(2) > p(3) && p(3) > 0);
  assert.ok(l.chanceIn(p(0), 1) > p(0) && l.chanceIn(p(0), 50) < 1);
});

test("partie à peine lue : aucun conseil inventé, aucune erreur", () => {
  const vide = { phase: null, level: null, exp: null, gold: null, interest: null, health: null, refresh: null, odds: null, shop: null, units: [] };
  const r = l.advise(currency, vide, names);
  assert.deepEqual([r.todo, r.cards, r.aims], [[], [], []]);
  assert.equal(r.economy.action, "unknown");
});
