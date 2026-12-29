import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { cells, classify, type Score } from "./forms.mts";
import { checkObservation, controls, direct } from "./inputs.mts";
const read = (file: string) => readFileSync(new URL(file, import.meta.url), "utf8");
const rows = (name: string) =>
  read(name + ".tsv")
    .trimEnd()
    .split("\n")
    .slice(1)
    .map((line) => line.split("\t"));
const comparisons = rows("direct");
const hashes = new Map(comparisons.map(([view, key, , hash]) => [view + "-" + key, hash]));
const scores: Score[] = rows("forms").map(
  ([view, side, cell, amount, value, basis, omission, alternate, hash, result]) => {
    assert.equal(hash, hashes.get(view + "-" + side + (amount === "14" ? "-given" : "-other")));
    if (/=length:r?(ch|ex|cap|ic|lh)$/.test(cell)) {
      assert.ok(Number.isFinite(Number(basis)) && Number(basis) > 0);
      assert.equal(Number(value), Number(amount) / Number(basis));
    } else assert.deepEqual([value, basis], ["", ""]);
    return {
      view,
      side,
      cell,
      amount: Number(amount),
      omission: Number(omission),
      alternate: Number(alternate),
      equal: result === "equal",
    };
  },
);

test("each finding needs both signs on each side in all four views", () => {
  assert.equal(scores.length, 1120);
  const findings = classify(scores);
  assert.deepEqual(findings, JSON.parse(read("findings.json")));
  assert.equal(Object.keys(findings).length, 35);
  assert.deepEqual(
    Object.keys(findings).filter((k) => findings[k].startsWith("shown in ")),
    [direct],
  );
  assert.ok(cells.every((k) => findings[k]));
  assert.throws(() => classify(scores.slice(1)), /missing/);
  assert.throws(() => classify([...scores, scores[0]]), /duplicate/);
  const change = (partial: Partial<Score>) =>
    classify([{ ...scores[0], ...partial }, ...scores.slice(1)]);
  for (const invalid of [
    { side: "start" },
    { cell: "style.popoverArrowHeight=length:dp" },
    { amount: 0 },
    { view: "390x844-3" },
    { omission: 8 },
    { alternate: 0 },
    { equal: false },
  ])
    assert.throws(() => change(invalid));
  const rejected = scores.find((r) => r.cell.endsWith(":rch"));
  assert.ok(rejected);
  const partial = classify(scores.map((r) => (r === rejected ? { ...r, equal: false } : r)));
  assert.equal(Object.keys(partial).length, 34);
  assert.ok(!Object.hasOwn(partial, rejected.cell));
});

test("the detached host keeps failed edges, defaults and weak effects out of the findings", () => {
  assert.equal(hashes.size, 120);
  assert.equal(comparisons.length, 120);
  assert.equal(comparisons.filter((r) => r[3] !== r[4]).length, 56);
  const observed = JSON.parse(read("captures/observations.json"));
  for (const [view, key, delta, sdk, gpui] of comparisons) {
    const c = controls().find((row) => row.key === key);
    assert.ok(c);
    const fact = observed[view + "-" + key];
    checkObservation(c, fact);
    assert.throws(() => checkObservation(c, { ...fact, offset: fact.offset + 1 }));
    const expected =
      /^(top|bottom|left|right)-/.test(key) || /^(base|rise)-(given|other)$/.test(key);
    assert.equal(sdk === gpui, expected);
    assert.equal(Number(delta) === 0, expected);
  }
  const weak = rows("effects").filter((r) => r[1] === "Width-other" && r[0].endsWith("-1"));
  assert.equal(weak.length, 2);
  assert.ok(weak.every((row) => row[3] === "8"));
});
