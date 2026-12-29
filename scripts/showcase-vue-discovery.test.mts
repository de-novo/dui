import { selectKeepScreenIds } from "./lib/pagesGraph.ts";
import assert from "node:assert/strict";
import test from "node:test";

test("a fresh capture of all routes keeps the prior capped set and fills spare slots", () => {
  const screens = ["/", "/a", "/b", "/c", "/d"].map((route) => ({ id: route, route }));
  const cells = screens.map((s) => ({ path: s.route }));
  const discovery = { navigationTargets: { "/": {}, "/a": {}, "/b": {} } };
  assert.deepEqual([...selectKeepScreenIds(screens, 3, "/", cells, discovery)], ["/", "/c", "/d"]);
  assert.deepEqual(
    [...selectKeepScreenIds(screens, 4, "/", cells, discovery)],
    ["/", "/c", "/d", "/a"],
  );
  assert.deepEqual([...selectKeepScreenIds(screens, 2, "/b", cells, discovery)], ["/b", "/"]);
});
