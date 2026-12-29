import assert from "node:assert/strict";
import { appendFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { baseline } from "./baseline.mts";
import { cases, resources } from "./controls.mts";

test("the pre-migration inputs still match every XML layout and dependency", (t) => {
  const res = mkdtempSync(join(tmpdir(), "dui-sizing-"));
  t.after(() => rmSync(res, { recursive: true, force: true }));
  resources(res);
  const before = baseline(res);
  assert.deepEqual([...before.keys()], [...cases().layouts.keys()]);
  for (const [name, { node }] of before) {
    if (!name.startsWith("invalid_")) assert.deepEqual(node.unresolvedStyle ?? [], [], name);
  }
  appendFileSync(join(res, "values", "sizes.xml"), "\n");
  assert.throws(() => baseline(res), /resources differ/);
});
