import assert from "node:assert/strict";
import { test } from "node:test";
import {
  applyHotUpdate,
  applyModelPatch,
  applySourceGraphPatch,
} from "../src/features/model/hotReload.ts";
import type { Model } from "../src/features/model/modelDocument.ts";

test("model patches preserve unchanged entity object identity", () => {
  const orders = { id: "src/Orders.tsx#Orders", root: { type: "element" } };
  const settings = { id: "src/Settings.tsx#Settings", root: { type: "element" } };
  const model = {
    schemaVersion: 1,
    files: [{ path: "src/Orders.tsx" }, { path: "src/Settings.tsx" }],
    screens: [],
    components: [orders, settings],
  } as unknown as Model;
  const nextOrders = { ...orders, root: { type: "element", text: "changed" } };
  const patched = applyModelPatch(model, {
    components: { upsert: [nextOrders], remove: [] },
    files: { upsert: [], remove: ["src/Settings.tsx"] },
    affectedScreens: ["route:/"],
  });
  assert.equal((patched.components as unknown[])[0], nextOrders);
  assert.equal((patched.components as unknown[])[1], settings);
  assert.deepEqual(patched.files, [{ path: "src/Orders.tsx" }]);
});

test("graph patches clone only invalidated screens and preserve capture cells", () => {
  const orders = {
    id: "route:/",
    path: "/",
    cells: [{ path: "/", width: 390, status: "unverified" as const }],
  };
  const settings = { id: "route:/settings", path: "/settings", cells: [] };
  const archive = {
    screens: [orders, settings],
    links: [
      {
        source: "route:/settings",
        target: "route:/",
        provenance: "extracted" as const,
        replayVerified: false,
        modelEdge: "edge-1",
      },
    ],
  };
  const patched = applySourceGraphPatch(
    archive,
    {
      links: {
        upsert: [
          {
            key: "edge-1",
            source: "route:/",
            target: "route:/settings",
            modelEdge: "edge-1",
          },
        ],
        remove: [],
      },
    },
    ["route:/"],
  );
  assert.notEqual(
    patched.screens.find((s) => s.id === "route:/"),
    orders,
  );
  assert.equal(
    patched.screens.find((s) => s.id === "route:/settings"),
    settings,
  );
  assert.equal(patched.screens.find((s) => s.id === "route:/")?.cells, orders.cells);
  assert.equal(patched.links[0].source, "route:/");
  assert.equal(patched.links[0].modelEdge, "edge-1");
});

const archived = {
  revision: 0,
  archive: {
    screens: [{ id: "old", path: "/old", cells: [] }],
    links: [],
    screenDiscovery: { kind: "old", limitations: ["archived"] },
  },
  model: { schemaVersion: 1, files: [], components: [{ id: "old" }] } as unknown as Model,
};

test("revision zero stays shared and only the exact next delta can replace it", () => {
  const patch = { baseRevision: 0, components: { upsert: [{ id: "one" }] } };
  assert.equal(applyHotUpdate(archived, { kind: "unchanged", revision: 0, patch }), archived);
  const next = applyHotUpdate(archived, { kind: "patch", revision: 1, patch });
  assert.equal(next?.revision, 1);
  assert.equal(next?.model.components.length, 2);
  assert.equal(next?.archive.screens[0], archived.archive.screens[0]);
  assert.equal(applyHotUpdate(archived, { kind: "unchanged", revision: 1 }), undefined);
  assert.equal(applyHotUpdate(archived, { kind: "patch", revision: 2, patch }), undefined);
  assert.equal(
    applyHotUpdate(archived, { kind: "patch", revision: 1, patch: { baseRevision: 1 } }),
    undefined,
  );
});

test("a snapshot recovers all missing changes even when the server includes its latest delta", () => {
  const model = { schemaVersion: 1, files: [], components: [{ id: "one" }, { id: "two" }] };
  const nodes = [
    { id: "one", label: "/one" },
    { id: "two", label: "/two" },
  ];
  const next = applyHotUpdate(archived, {
    kind: "snapshot",
    revision: 2,
    model,
    graph: { nodes, edges: [{ source: "one", target: "two" }] },
    patch: { baseRevision: 1, components: { upsert: [model.components[1]] } },
    graphPatch: { screens: { upsert: [nodes[1]] } },
  });
  assert.equal(next?.model, model);
  assert.deepEqual(
    next?.archive.screens.map((s) => s.id),
    ["one", "two"],
  );
  assert.equal(next?.archive.links[0].source, "one");
  assert.equal(next?.archive.screenDiscovery, undefined);
  assert.equal(applyHotUpdate(archived, { kind: "snapshot", revision: 2, model }), undefined);
});
