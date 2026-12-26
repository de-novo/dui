// Each row is one full SDK window and its two independent source controls.
// Swapping in either of the other source models must visibly break agreement.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { cases } from "./controls.mts";

type Score =
  | { error: string }
  | { diff: number; wrong: number; issues: unknown[]; rgba: string; model: string };
type Row = { id: string; key: string; change: number[]; all: Score[]; sdk: string[] };
const screens = ["390x844/1", "390x844/2", "1440x920/1", "1440x920/2"];
function checkDigest(s: string) {
  assert.match(s, /^[a-f0-9]{64}$/);
}
function checkCount(n: number) {
  assert.ok(Number.isSafeInteger(n) && n >= 0);
}
export function failures(row: Row) {
  const reasons = new Set<string>();
  assert.equal(row.change.length, 3);
  assert.equal(row.all.length, 3);
  assert.equal(row.sdk.length, 3);
  row.sdk.forEach(checkDigest);
  row.change.forEach(checkCount);
  const pairs = [
    [0, 1],
    [0, 2],
    [1, 2],
  ];
  for (const [i, [a, b]] of pairs.entries()) {
    assert.equal(row.change[i] === 0, row.sdk[a] === row.sdk[b]);
    if (!row.change[i])
      reasons.add(
        ["alternate matches original", "omission matches original", "omission matches alternate"][
          i
        ],
      );
  }
  for (const [i, measurement] of row.all.entries()) {
    if ("error" in measurement) {
      assert.ok(measurement.error);
      reasons.add(measurement.error);
      continue;
    }
    const { issues, wrong, diff, model, rgba } = measurement;
    checkDigest(model);
    checkDigest(rgba);
    checkCount(diff);
    checkCount(wrong);
    assert.equal(diff === 0, rgba === row.sdk[i]);
    assert.equal(wrong === 0, rgba === row.sdk[i === 0 ? 1 : 0]);
    if (diff === 0) assert.equal(wrong, row.change[i === 2 ? 1 : 0]);
    if (issues.length) reasons.add("diagnostic");
    if (diff) reasons.add("pixel mismatch");
    if (!wrong) reasons.add("wrong control matches");
  }
  return [...reasons];
}
export function inventory(rows: Row[]) {
  assert.equal(rows.length, cases.length * screens.length);
  return cases.map((one) => {
    const records = rows.filter((r) => r.id === one.id);
    assert.deepEqual(
      records.map((r) => r.key),
      screens,
    );
    const rejected = [...new Set(records.flatMap(failures))];
    const full = records.flatMap((r) => r.all);
    const exact = full.filter((s) => "diff" in s && s.diff === 0 && !s.issues.length).length;
    return { id: one.id, input: one.input, exact, rejected };
  });
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const dir = process.argv[2];
  const groups = inventory(JSON.parse(fs.readFileSync(join(dir, "results.json"), "utf8")));
  const accepted = groups.filter((g) => !g.rejected.length);
  console.log(
    accepted.length,
    "independent groups",
    groups.reduce((n, g) => n + g.exact, 0),
    "exact windows",
  );
  for (const group of groups)
    if (group.rejected.length) console.log(group.id, group.rejected.join(", "));
}
