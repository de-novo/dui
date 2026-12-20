import assert from "node:assert/strict";
import { test } from "node:test";
import { decodeOverview, splitRedirectedFrom } from "../src/data/overview.ts";

const entry = { path: "/", width: 375, status: "verified", image: "entry.png" };
const graph = {
  nodes: [{ kind: "screen", id: "home", label: "/" }],
  edges: [],
  overview: [entry],
};

test("screen counts include every reported cell once and retain the entry thumbnail", () => {
  const {
    screens: [screen],
  } = decodeOverview({
    ...graph,
    cells: [
      entry,
      {
        ...entry,
        state: "empty",
        scenario: "Empty",
        status: "unverified",
        reason: "assert-failed",
      },
    ],
  });
  assert.equal(screen.cells.length, 2);
  assert.equal(screen.entries?.length, 1);
  assert.equal(screen.entries?.[0].image, "entry.png");
  assert.equal(screen.cells[1].scenario, "Empty");
});

test("legacy maps without a full report retain their captured cells", () => {
  const {
    screens: [screen],
  } = decodeOverview(graph);
  assert.equal(screen.cells.length, 1);
  assert.equal(screen.cells[0].status, "verified");
  assert.throws(() => decodeOverview({ ...graph, cells: null }));
});

test("screen discovery origins and link evidence remain non-replay-verified", () => {
  const decoded = decodeOverview({
    nodes: [
      {
        kind: "screen",
        id: "route:/?q=demo",
        label: "/?q=demo",
        discoveredFrom: { kind: "entry" },
      },
      {
        kind: "screen",
        id: "route:/",
        label: "/",
        discoveredFrom: {
          kind: "anchor",
          from: "/?q=demo",
          selector: "header a[href]",
        },
      },
    ],
    edges: [
      {
        kind: "linksTo",
        source: "route:/?q=demo",
        target: "route:/",
        observedWidths: [375, 1280],
        origin: "anchor",
        selector: "header a[href]",
      },
    ],
    overview: [
      { path: "/?q=demo", width: 1280, status: "verified", image: "graph.png" },
      { path: "/", width: 1280, status: "unverified", reason: "not-rendered" },
    ],
  });
  assert.deepEqual(decoded.screens[0].discoveredFrom, { kind: "entry" });
  assert.deepEqual(decoded.screens[1].discoveredFrom, {
    kind: "anchor",
    from: "/?q=demo",
    selector: "header a[href]",
  });
  assert.equal(decoded.screens[1].cells[0].image, undefined);
  assert.equal(decoded.screens[1].cells[0].reason, "not-rendered");
  assert.deepEqual(decoded.links[0], {
    source: "route:/?q=demo",
    target: "route:/",
    observedWidths: [375, 1280],
    origin: "anchor",
    provenance: "extracted",
    selector: "header a[href]",
    replayVerified: false,
  });
});

test("tsx source-model archive screens keep component, name, location and discovery", () => {
  const decoded = decodeOverview({
    nodes: [
      {
        kind: "screen",
        id: "route:/",
        label: "/",
        name: "Orders",
        component: "src/Orders.tsx#Orders",
        location: { file: "src/App.tsx", line: 10, column: 9 },
      },
    ],
    edges: [],
    overview: [],
    sourceModel: "source-model.json",
    screenDiscovery: { kind: "tsx-source", limitations: ["Runtime-only navigation is unknown."] },
  });
  assert.equal(decoded.sourceModel, "source-model.json");
  assert.equal(decoded.screenDiscovery?.kind, "tsx-source");
  assert.equal(decoded.screens[0].component, "src/Orders.tsx#Orders");
  assert.equal(decoded.screens[0].name, "Orders");
  assert.deepEqual(decoded.screens[0].sourceLocation, {
    file: "src/App.tsx",
    line: 10,
    column: 9,
  });
});

test("declared redirect edges label their target screen instead of becoming cards", () => {
  const decoded = decodeOverview({
    nodes: [{ kind: "screen", id: "route:/dashboard", label: "/dashboard" }],
    edges: [
      {
        kind: "redirectsTo",
        source: "redirect:/legacy",
        from: "/legacy",
        target: "route:/dashboard",
      },
      { kind: "redirectsTo", source: "redirect:/", from: "/", target: "route:/dashboard" },
      { kind: "redirectsTo", source: "redirect:/loop", from: "/loop", reason: "cycle" },
    ],
    overview: [],
  });
  assert.equal(decoded.screens.length, 1);
  assert.deepEqual(decoded.screens[0].redirectedFrom, [{ route: "/" }, { route: "/legacy" }]);
  assert.equal(decoded.links.length, 0);
});

test("redirect edges carry the model evidence that labels observed and declared badges", () => {
  const decoded = decodeOverview({
    nodes: [{ kind: "screen", id: "route:/dashboard", label: "/dashboard" }],
    edges: [
      {
        kind: "redirectsTo",
        source: "redirect:/",
        from: "/",
        target: "route:/dashboard",
        evidence: "observed-all-states",
      },
      {
        kind: "redirectsTo",
        source: "redirect:/legacy",
        from: "/legacy",
        target: "route:/dashboard",
        evidence: "router-redirect-field",
      },
    ],
    overview: [],
  });
  const entries = decoded.screens[0].redirectedFrom ?? [];
  assert.deepEqual(entries, [
    { route: "/", evidence: "observed-all-states" },
    { route: "/legacy", evidence: "router-redirect-field" },
  ]);
  assert.deepEqual(splitRedirectedFrom(entries), { declared: ["/legacy"], observed: ["/"] });
});

test("prerendered instances of a shared component use their own paths as titles", () => {
  const paths = ["/en/catalog", "/ko/catalog", "/about"];
  const nodes = paths.map((label) => ({
    kind: "screen",
    id: "route:" + label,
    label,
    name: "Page",
    component: "Page",
  }));
  const archive = { nodes, edges: [], overview: [] };
  const { screens } = decodeOverview({
    ...archive,
    screenDiscovery: {
      routeStates: { evidence: "prerendered", rows: paths.slice(0, 2).map((path) => ({ path })) },
    },
  });
  assert.deepEqual(
    screens.map((screen) => screen.name),
    ["/en/catalog", "/ko/catalog", "Page"],
  );
  assert(screens.every((screen) => screen.component === "Page"));
  assert(decodeOverview(archive).screens.every((screen) => screen.name === "Page"));
});
