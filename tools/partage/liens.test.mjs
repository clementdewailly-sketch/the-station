// Vérifie que les liens de partage gardent tout, restent courts et refusent
// n'importe quoi. Lancer : node --test tools/partage/
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { Receiver, Sender, SIZES, expand, squeeze } from "../../ui/src/lib/transfer/codes.ts";
import { decode, encode, findCode, linkFor, pieceInfo } from "../../ui/src/lib/share/snapshot.ts";

const pack = JSON.parse(readFileSync(new URL("../../src-tauri/catalogue/fr.json", import.meta.url)));
const sub = (property, value, rolls = 2, steps = 1) => ({ property, value, rolls, steps });
const relics = [
  [61021, "HPDelta", 705.6], [61022, "AttackDelta", 352.8], [61023, "CriticalChanceBase", 0.324],
  [61024, "SpeedDelta", 25], [63015, "PhysicalAddedRatio", 0.3888], [63016, "SPRatioBase", 0.1944],
].map(([piece_id, property, value]) => ({
  piece_id, ...pieceInfo(piece_id), level: 15, main: { property, value },
  subs: [sub("CriticalDamageBase", 0.1231), sub("AttackAddedRatio", 0.0778), sub("StatusResistanceBase", 0.0389), sub("DefenceDelta", 19)],
}));
const data = {
  level: 80, eidolon: 2, light_cone: { id: 23001, level: 80, promotion: 6, superimposition: 1 },
  traces: [[1102001, 6], [1102002, 10], [1102003, 10], [1102004, 10], [1102101, 1], [1102201, 1]],
  relics, stats: { MaxHP: 3025, Attack: 2968, Speed: 134.2, CriticalChance: 0.811, CriticalDamage: 1.802 },
};
const base = { at: 1798000000, by: "" };
const samples = [
  { ...base, kind: "build", build: { character: 1102, data } },
  { ...base, by: "Trail Blazer é★", kind: "team", builds: [{ character: 1102, data }, { character: 1303, data: { ...data, stats: null, light_cone: null, traces: [] } }, { character: 1306, data: null }] },
  { ...base, kind: "team", builds: [{ character: 1308, data: { ...data, traces: [], ex_eidolon: true } }, { character: 1204, data: { ...data, traces: [], stats: null, ex_eidolon: true } }] },
  { ...base, kind: "run", mode: "pure_fiction", date: 1797990000, success: true, stage: 4, cycles: null, score: 38452, stars: 3, nodes: [20000, 18452], teams: [[1310, 1225, 1303, 1301], [1006, 1213]] },
  { ...base, kind: "sim", mode: "moc", event: 1030, node: 1, title: "Mémoire « test »", fight: "12, nœud 2", boss: [300201001], bossName: "Boss", team: [1102, 1303], shares: [0.9, 0.1], clear: 210.4, goal: 250, best: 190, worst: 260.3, first: 150, choice: "", assumed: [1303] },
  { ...base, kind: "roster", characters: pack.characters.map((c) => [c.id, 80, 6, 23001, 5]), records: [{ mode: "memory_of_chaos", stage: 12, cycles: 3, score: null, stars: 3 }] },
];

for (const s of samples) {
  test(`aller-retour : ${s.kind}`, async () => {
    const code = await encode(s);
    console.log(`  ${s.kind} : lien de ${linkFor(code).length} caractères`);
    assert.deepEqual(await decode(code), s);
    // Discord coupe un message à 2 000 caractères.
    assert.ok(linkFor(code).length < 1990);
  });
}

test("équipe complète : le lien tient dans un message", async () => {
  // Quatre personnages, chacun avec ses propres valeurs.
  const vary = (i) => ({ ...data, relics: relics.map((r, j) => ({ ...r, subs: r.subs.map((x, k) => sub(x.property, x.property === "DefenceDelta" ? 17 + i + j : Math.round((0.03 + 0.0117 * ((i * 7 + j * 5 + k * 3) % 11)) * 1e4) / 1e4, 1 + ((i + j + k) % 4), (i + k) % 5)) })) });
  const code = await encode({ ...base, kind: "team", builds: [1102, 1303, 1306, 1217].map((character, i) => ({ character, data: { ...vary(i), traces: data.traces.map(([t, l]) => [t - 1102000 + character * 1000, l]) } })) });
  console.log(`  équipe : ${linkFor(code).length} caractères`);
  assert.ok(linkFor(code).length < 1990);
});

test("les pièces du catalogue se retrouvent par leur numéro", () => {
  const special = pack.relics.filter((r) => pieceInfo(r.id).set_id !== r.set_id);
  console.log(`  ${special.length} pièces hors règle, lues dans le catalogue`);
  assert.ok(special.length < 40);
  for (const r of pack.relics.filter((r) => !special.includes(r))) assert.deepEqual(pieceInfo(r.id), { rarity: r.rarity, set_id: r.set_id, slot: r.slot }, String(r.id));
});

test("un lien se retrouve dans un message", async () => {
  const code = await encode(samples[3]);
  assert.equal(findCode(`regarde ! ${linkFor(code)} et dis-moi`), code);
  assert.equal(findCode(` ${code}\n`), code);
  assert.equal(findCode("bonjour tout le monde"), null);
});

const wire = async (v) => {
  const s = new Blob([JSON.stringify(v)]).stream().pipeThrough(new CompressionStream("deflate-raw"));
  return Buffer.from(await new Response(s).arrayBuffer()).toString("base64url");
};

test("les liens faux sont refusés avec une phrase claire", async () => {
  const good = await encode(samples[0]);
  for (const code of ["", "coucou", "a".repeat(50), good.slice(0, -20), "é".repeat(20), "A".repeat(40000)]) await assert.rejects(decode(code), /\.$/, code.slice(0, 20));
  const wrong = [{ v: 1 }, [1, 0, 0], [1, 0, 0, "", [1102, 99, 0, 0, [], []]], [1, 0, 0, "", [1102, 80, 0, 0, [1], []]], [1, 1, 0, "", []], [1, 2, 0, "", 0, 0, 1, "x"], [1, 0, 0, "", ["<img>"]], [1, 0, 0, "", [1102, 80, 0, 0, [], [[61029, 15, 0, 1]]]]];
  for (const w of wrong) await assert.rejects(decode(await wire(w)), /rien de lisible\.$/, JSON.stringify(w));
  await assert.rejects(decode(await wire([2, 0, 0, ""])), /plus récente/);
  await assert.rejects(decode(await wire([1, 9, 0, ""])), /plus récente/);
  // Un petit lien qui se déplie en un énorme contenu.
  await assert.rejects(decode(await wire(["a".repeat(5_000_000)])), /abîmé/);
});

test("la signature est nettoyée", async () => {
  const s = await decode(await wire([1, 1, 0, "a\u202eb\u0000c" + "x".repeat(60), [[1102]]]));
  assert.equal(s.by, "abc" + "x".repeat(21));
});

test("codes du PC à l'iPhone : lus dans le désordre, avec des pertes et des intrus", async () => {
  const text = JSON.stringify({ format: "the-station-1", tables: Array.from({ length: 9000 }, (_, i) => Math.sin(i).toString(36)) });
  const data = await squeeze(text);
  for (const size of Object.values(SIZES)) {
    const sender = new Sender(data, size);
    let extra = 0;
    for (let round = 0; round < 5; round++) {
      const r = new Receiver();
      let all = null;
      let read = 0;
      for (let seq = round * 977; !all; seq++) {
        if (seq % 3 === 1) continue; // manqué
        const frame = sender.frame(seq);
        assert.ok(r.add(frame));
        assert.ok(r.add(frame), "le même deux fois");
        assert.equal(r.add(new TextEncoder().encode("https://exemple.fr/une-affiche-dans-la-piece")), false);
        read++;
        all = r.done();
      }
      assert.deepEqual(all, data);
      extra = Math.max(extra, read - sender.blocks);
    }
    assert.ok(extra <= 14, `${extra} codes de trop`);
    console.log(`  ${data.length} octets, ${sender.blocks} blocs, au plus ${extra} codes en trop`);
  }
  assert.equal(await expand(data), text);

  // Un nouvel envoi remplace celui en cours de lecture.
  const r = new Receiver();
  r.add(new Sender(data, SIZES.fast).frame(1));
  const other = new Uint8Array([1, 2, 3]);
  r.add(new Sender(other, SIZES.fast).frame(1));
  assert.deepEqual(r.done(), other);
});
