import assert from "node:assert/strict";
import test from "node:test";
import { failures, inventory } from "./audit.mts";

test("diagnostics, identical controls and a mismatched window cannot pass", () => {
  const sdk = ["a", "b", "c"].map((s) => s.repeat(64));
  const row = {
    id: "example",
    key: "390x844/1",
    change: [2, 3, 4],
    sdk,
    all: sdk.map((rgba, i) => ({
      diff: 0,
      wrong: i === 2 ? 3 : 2,
      issues: [] as unknown[],
      model: rgba,
      rgba,
    })),
  };
  assert.deepEqual(failures(row), []);
  const diagnostic = structuredClone(row);
  diagnostic.all[2].issues.push("unresolved");
  assert.deepEqual(failures(diagnostic), ["diagnostic"]);
  const bad = structuredClone(row);
  bad.all[1].rgba = sdk[0];
  bad.all[1].diff = 2;
  bad.all[1].wrong = 0;
  assert.deepEqual(failures(bad), ["pixel mismatch", "wrong control matches"]);
  const same = structuredClone(row);
  same.sdk[2] = sdk[0];
  same.all[2].rgba = sdk[0];
  same.change = [2, 0, 2];
  same.all[2].wrong = 0;
  assert.deepEqual(failures(same), ["omission matches original", "wrong control matches"]);
  const broken = structuredClone(row);
  broken.all[0].wrong = 0;
  assert.throws(() => failures(broken));
  assert.throws(() => inventory([row]));
});
