import assert from "node:assert/strict";
import { test } from "node:test";
import { decodeOverview } from "./overview.ts";
import { pruneGraphToScreens } from "./pagesGraph.ts";

const nodes = [
  { kind: "screen", id: "home", label: "/" },
  { kind: "screen", id: "blog", label: "/blog/" },
  { kind: "screen", id: "other", label: "/other" },
];
const overview = nodes.map(({ label }) => ({ path: label, width: 390, status: "unverified" }));
const edges = [
  { kind: "linksTo", source: "home", target: "blog" },
  { kind: "redirectsTo", from: "/old", target: "blog" },
  { kind: "linksTo", source: "other", target: "home" },
  { kind: "linksTo", source: "home", target: "other" },
  { kind: "redirectsTo", from: "/gone", target: "other" },
];
const screens = [{ id: "home" }, { id: "model-blog", route: "/blog" }];

test("pruned overview and optional details match exact retained labels", () => {
  for (const detailed of [true, false]) {
    const graph = {
      nodes,
      edges,
      overview,
      ...(detailed ? { cells: overview.map((row) => ({ ...row, width: 1440 })) } : {}),
    };
    const pruned = pruneGraphToScreens(graph, screens);
    assert.deepEqual(pruned.edges, edges.slice(0, 2));
    assert.equal("cells" in pruned, detailed);
    const decoded = decodeOverview(pruned);
    assert.deepEqual(
      decoded.screens.map((s) => s.path),
      ["/", "/blog/"],
    );
    assert.equal(decoded.screens[1]?.cells[0]?.width, detailed ? 1440 : 390);
    assert.equal(decoded.screens[1]?.entries?.[0]?.width, detailed ? 390 : undefined);
    assert.equal(decoded.screens[1]?.redirectedFrom?.[0]?.route, "/old");
    assert.equal(decoded.links.length, 1);
    assert.equal(decodeOverview(graph).screens.length, 3);
  }
});

test("pruning cannot hide invalid input", () => {
  const graph = { nodes, edges, overview };
  for (const key of ["overview", "cells"]) {
    assert.throws(
      () => pruneGraphToScreens({ ...graph, [key]: [{ ...overview[0], path: "/blog" }] }, screens),
      /missing screen/,
    );
  }
  assert.throws(
    () =>
      pruneGraphToScreens(
        { ...graph, edges: [{ kind: "linksTo", source: "other", target: "missing" }] },
        screens,
      ),
    /Invalid discovery link/,
  );
});

test("only descendants exclusive to removed screens are pruned", () => {
  const state = { kind: "state", id: "default" };
  const cell = { kind: "cell", id: "default/390" };
  const owned = [
    { kind: "rendersAt", source: state.id, target: cell.id },
    { kind: "plans", source: "other", target: state.id },
  ];
  const graph = { nodes: [...nodes, state, cell], overview, edges: owned };
  const pruned = pruneGraphToScreens(graph, screens);
  assert.deepEqual(pruned.nodes, nodes.slice(0, 2));
  assert.deepEqual(pruned.edges, []);
  const shared = { kind: "plans", source: "home", target: state.id };
  const retained = pruneGraphToScreens({ ...graph, edges: [...owned, shared] }, screens);
  assert.deepEqual(retained.nodes, [...nodes.slice(0, 2), state, cell]);
  assert.deepEqual(retained.edges, [owned[0], shared]);
  assert.equal(decodeOverview(retained).screens.length, 2);
});
