import test from "node:test";
import assert from "node:assert/strict";
import { viewportReads } from "./lib/pagesViewportReads.ts";
for (const first of [390, 1440])
  test("lazy model requests from " + first, () => {
    const other = first === 390 ? 1440 : 390;
    const path = (key: string, w: number) =>
      "/demo/archive/" + key + "/expanded-model" + (w === 390 ? "" : "-1440x920") + ".json";
    const reads = viewportReads();
    for (const [key, w] of [
      ["a", first],
      ["b", first],
      ["a", other],
    ] as const) {
      reads.request(path(key, w));
      reads.painted(key, w);
    }
    reads.request("/demo/archive/a/asset-123.png");
    reads.painted("a", first);
    reads.painted("b", first);
    for (const invalid of [
      path("a", first),
      path("a", other),
      path("b", first),
      "/demo/archive/a/source-model.json",
    ]) {
      const bad = viewportReads();
      bad.request(path("a", first));
      bad.request(invalid);
      assert.throws(() => bad.painted("a", first));
    }
    const missing = viewportReads();
    missing.request(path("a", first));
    missing.painted("a", first);
    assert.throws(() => missing.painted("a", other));
  });
