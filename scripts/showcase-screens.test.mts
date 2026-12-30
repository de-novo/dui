import { selectKeepScreenIds } from "./lib/pagesGraph.ts";
import assert from "node:assert/strict";
import test from "node:test";

test("reviewed model routes survive missing or unrelated captures without substitution", () => {
  const screens = ["/", "/other", "/article"].map((route) => ({
    id: "id:" + route,
    route,
  }));
  const select = (input: typeof screens, routes: string[], cells: { path: string }[] = []) =>
    selectKeepScreenIds(input, 2, "/", cells, undefined, routes);
  for (const cells of [[], [{ path: "/other" }]]) {
    assert.deepEqual([...select(screens, ["/", "/article"], cells)], ["id:/", "id:/article"]);
  }
  assert.throws(() => select(screens, ["/", "/gone"]), /Missing or ambiguous/);
  assert.throws(() => select([...screens, screens[0]!], ["/", "/article"]), /ambiguous/);
  assert.throws(() => select(screens, ["/", "/"]), /limit/);
});
