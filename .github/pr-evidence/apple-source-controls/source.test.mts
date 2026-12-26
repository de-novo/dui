import assert from "node:assert/strict";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { checkRows, model, properties, series, type Row } from "./source.mts";
import { cellUses, withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
const rows: Row[] = readFileSync(new URL("facts.jsonl", import.meta.url), "utf8")
  .trimEnd()
  .split("\n")
  .map((r) => JSON.parse(r));
test("all sources, variants, viewport sizes and scales are required exactly once", () => {
  checkRows(rows);
  assert.throws(() => checkRows(rows.slice(1)));
  assert.throws(() => checkRows([...rows, rows[0]]));
  assert.throws(() => checkRows(rows.filter((r) => r.scale !== 2)));
  assert.throws(() => checkRows(rows.map((r) => ({ ...r, scale: 3 }))));
});
for (const name of series) {
  const cases = rows.filter((r) => r.series === name);
  test(name + " rejects missing source facts and ambiguous color bindings", () => {
    for (const row of cases) {
      for (const field of Object.keys(row.facts)) {
        const copy = structuredClone(row);
        Reflect.deleteProperty(copy.facts, field);
        assert.throws(() => model(copy), field);
      }
      for (const field of ["rootFontSize", "appearance"]) {
        const copy = structuredClone(row);
        Reflect.deleteProperty(copy, field);
        assert.throws(() => model(copy), field);
      }
      if (row.variant !== "bound") continue;
      const copy = structuredClone(row);
      copy.facts.binding = "literal";
      assert.throws(() => model(copy));
      const bad = structuredClone(row);
      if ("parent" in bad.facts) bad.facts.instanceColor = [255, 255, 255];
      else bad.facts.arguments[bad.facts.slot] = bad.facts.palette[bad.facts.slot];
      assert.throws(() => model(bad));
    }
  });
  test(name + " removes only the reference and retains the contrasting parent", () => {
    const cell =
      "style." + properties[name] + "=" + (name === "copies" ? "inherit" : "currentcolor");
    for (const row of cases.filter((r) => r.variant === "bound")) {
      const root = model(row).components[0].root;
      const removed = model(row, true).components[0].root;
      assert.ok(cellUses(root).has(cell));
      assert.ok(!cellUses(removed).has(cell));
      assert.ok(cellUses(removed).has("style." + properties[name] + "=color"));
      assert.deepEqual(removed, withoutCell(root, cell));
      const off = cases.find((r) => r.id === row.id.replace(/bound$/, "off"));
      assert.ok(off);
      assert.deepEqual(removed, model(off).components[0].root);
    }
  });
}

function readScores(file: string) {
  const [header, ...lines] = readFileSync(new URL(file, import.meta.url), "utf8")
    .trimEnd()
    .split("\n");
  const columns = header.split("\t");
  return lines.map((line) => {
    const values = line.split("\t");
    assert.equal(values.length, columns.length);
    return Object.fromEntries(columns.map((key, i) => [key, values[i]]));
  });
}

test("the only changed pictures are both palette slots at 2× and all controls must match", () => {
  const before = readScores("before.tsv"),
    after = readScores("after.tsv");
  for (const scores of [before, after])
    assert.deepEqual(
      scores.map((r) => r.id),
      rows.map((r) => r.id),
    );
  for (const [i, row] of rows.entries()) {
    const a = before[i],
      b = after[i];
    assert.match(a.nativeSHA256, /^[a-f0-9]{64}$/);
    assert.equal(a.nativeSHA256, b.nativeSHA256);
    if (row.series === "copies" || row.scale === 1) assert.deepEqual(a, b);
    else {
      assert.equal(a.pass, "false");
      assert.notEqual(a.gpuiSHA256, b.gpuiSHA256);
      assert.ok(Number(a.maxRGB) > 2);
      if (row.variant === "bound") assert.ok(Number(a.maskMismatch) > 0);
    }
    assert.equal(b.pass, "true");
    assert.equal(b.gpuiSHA256, b.nativeSHA256);
    for (const k of ["rgbDifferent", "maxRGB", "alphaDifferent", "edgeMarks", "maskMismatch"])
      assert.equal(b[k], "0");
    assert.equal(b.removedEqual, row.variant === "bound" ? "true" : "-");
    assert.equal(b.nativeVisible, b.gpuiVisible);
    if (row.variant !== "off") assert.ok(Number(b.nativeVisible) > 8);
  }
});
