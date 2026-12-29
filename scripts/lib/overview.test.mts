// Shared archive decoding for scripts and the GPUI WebAssembly viewer.
import assert from "node:assert/strict";
import { test } from "node:test";
import { decodeOverview } from "./overview.ts";

test("decodeOverview reads one screen and rejects a graph that is not an archive", () => {
  const decoded = decodeOverview({
    nodes: [{ kind: "screen", id: "home", label: "/" }],
    edges: [{ kind: "redirectsTo", from: "/old", target: "home", evidence: "observed-all-states" }],
    overview: [{ path: "/", width: 390, status: "verified", image: "home.png" }],
  });
  assert.equal(decoded.screens.length, 1);
  assert.equal(decoded.screens[0]?.path, "/");
  assert.equal(decoded.screens[0]?.cells[0]?.image, "home.png");
  assert.deepEqual(decoded.screens[0]?.redirectedFrom, [
    { route: "/old", evidence: "observed-all-states" },
  ]);
  assert.equal(decoded.links.length, 0);
  assert.throws(() => decodeOverview(null), /Invalid archive graph/);
});
