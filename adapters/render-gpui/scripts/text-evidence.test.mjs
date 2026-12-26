// This check uses only the committed comparison rows. No SDK or renderer is needed.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { readProofs } from "./platform-proofs.mjs";

const apple = "appkit-values-truncation";
const flutter = "flutter-text-mask";
const controls = {
  [apple]: { middle: "style.truncationPosition=middle-balanced", reset: "style.truncationPosition=end", end: null },
  [flutter]: { star: "style.textMask=text", hash: "style.textMask=text", plain: null },
};

function required(host) {
  const file = host === apple ? "balanced-middle/after.tsv" : `text-effects/${host}.tsv`;
  const path = new URL(`../../../.github/pr-evidence/${file}`, import.meta.url);
  const [header, ...rows] = readFileSync(path, "utf8").trimEnd().split("\n");
  assert.equal(header, "sample\tscale\tverdict\tRGB>2\tSDK change\tGPUI change\tcomparator\ttext\tvalues\tpainted\tomission change\tomission vs SDK");
  const samples = new Map();
  for (const row of rows) {
    const fields = row.split("\t");
    assert.equal(fields.length, 12, row);
    const [id, scale, verdict] = fields;
    const key = `${id}@${scale}x`;
    assert.ok(!samples.has(key), key);
    assert.ok(["equal", "near", "different"].includes(verdict), row);
    samples.set(key, fields);
  }
  const expected = {};
  for (const width of [390, 1440]) {
    for (const scale of [1, 2]) {
      for (const frame of host === apple ? ["", "-columns"] : [""]) {
        for (const [state, cell] of Object.entries(controls[host])) {
          const key = `${width}${frame}-${state}@${scale}x`;
          const fields = samples.get(key);
          assert.ok(fields, key);
          samples.delete(key);
          if (cell) (expected[`${host} ${cell}`] ??= {})[key] = fields[2];
          if (state === "end") assert.equal(fields[10], "0", key);
          if (["middle", "reset", "star", "hash"].includes(state)) assert.ok(Number(fields[10]) > 0, key);
        }
      }
    }
  }
  assert.deepEqual([...samples.keys()], []);
  return expected;
}

test("every text series includes all measured controls and their actual verdicts", () => {
  const { series } = readProofs();
  for (const host of Object.keys(controls)) {
    const entries = Object.entries(series).filter(([key]) => key.startsWith(host + " "));
    assert.deepEqual(Object.fromEntries(entries), required(host));
  }
});
