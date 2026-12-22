import { selectKeepScreenIds } from "./lib/pagesGraph.ts";
import assert from "node:assert/strict";
import test from "node:test";
import { bodyClip, hasBodyDetail, screenPlan, screenRecords } from "./lib/pagesScreens.ts";

const model = {
  screens: ["a", "b"].map((id) => ({ id, name: "duplicate", route: "/shared", component: id })),
  components: ["a", "b"].map((id) => ({
    id,
    root: { kind: "element", location: { file: id === "a" ? "app.tsx" : "browserless-dom.json" } },
  })),
};
const records = screenRecords(model);
const plan = screenPlan(records, [...records].reverse());
const state = {
  selected: 1,
  selection: { route: "/shared" },
  railWidth: 196,
  inspectorOpen: true,
  selectedBounds: [0, 0, 1440, 920],
  painted: 1,
};

test("aligns companion cards by ID, preserving separately selectable duplicate routes", () => {
  assert.deepEqual(
    plan.map((s) => [s.id, s.value, s.provenance]),
    [
      ["a", "+0", "static or unverified"],
      ["b", "+1", "browserless DOM, verification unknown"],
    ],
  );
  assert.throws(() => screenPlan(records, records.slice(1)));
  assert.throws(() =>
    screenPlan(
      records,
      records.map((s) => ({ ...s, route: "/wrong" })),
    ),
  );
  assert.throws(() =>
    screenPlan(
      records,
      records.map((s) => ({ ...s, component: "other" })),
    ),
  );
  assert.throws(() => screenRecords({ ...model, screens: [model.screens[0]!, model.screens[0]!] }));
  assert.throws(() => screenRecords({ ...model, components: [] }));
});

test("a painted sibling cannot cover a missing or failed selected frame", () => {
  for (const bad of [
    { selected: 0 },
    { selection: { route: "/wrong" } },
    { selection: { route: "/shared", error: "missing component" } },
    { selectedBounds: [-400, 0, 100, 100] },
    { selectedBounds: [0, 0, NaN, 42] },
  ])
    assert.throws(() => bodyClip({ ...state, ...bad }, plan[1]!, 1440, 920));
});

test("samples inside the selected card and excludes the rail, toolbar, inspector and mobile controls", () => {
  assert.deepEqual(bodyClip(state, plan[1]!, 1440, 920), {
    x: 266,
    y: 60,
    width: 816,
    height: 850,
    scale: 1,
  });
  assert.deepEqual(
    bodyClip(
      { ...state, inspectorOpen: false, selectedBounds: [35, 68, 320, 1700] },
      plan[1]!,
      390,
      844,
    ),
    { x: 41, y: 74, width: 308, height: 710, scale: 1 },
  );
  assert.throws(() => bodyClip(state, plan[1]!, 390, 844));
});

test("rejects blank and smooth gradient bodies despite colorful surrounding UI", () => {
  const pixels = new Uint8ClampedArray(64 * 64 * 4).fill(255);
  assert(!hasBodyDetail(pixels, 64));
  for (let i = 0; i < pixels.length; i += 4) pixels[i] = (i / 4) % 64;
  assert(!hasBodyDetail(pixels, 64));
  for (let y = 12; y < 40; y++) pixels[y * 64 * 4 + 40] = 255;
  assert(hasBodyDetail(pixels, 64));
});

test("per-screen diagnostics distinguish execution, limitations and fallback on a shared route", () => {
  const diagnostics = [
    { code: "layout-read-unknown", message: "a: executed, unverified" },
    { code: "execution-failed", message: "b: execution unavailable or failed, static fallback" },
  ];
  assert.deepEqual(
    screenRecords({ ...model, diagnostics }).map((s) => s.provenance),
    ["executed, unverified: layout-read-unknown", "static fallback"],
  );
  assert.equal(
    screenRecords({
      ...model,
      diagnostics: [{ code: "browserless-execution", message: "a: executed" }],
    })[0]?.provenance,
    "executed",
  );
});

test("the first line remains visible inside the rounded selection stroke", () => {
  const clip = bodyClip({ ...state, selectedBounds: [278, 220, 792, 506] }, plan[1]!, 1440, 920);
  // The first text line of a fitted card can end nine pixels below its top.
  assert(clip.y < 229);
  const corners = [
    [clip.x, clip.y],
    [clip.x + clip.width, clip.y + clip.height],
  ] as const;
  for (const [i, [x, y]] of corners.entries()) {
    const radius = Math.hypot(x - (i ? 1061 : 287), y - (i ? 717 : 229));
    assert(radius < 9 - 2 - 1, "rounded stroke or antialiasing inside sample");
  }
});

test("a blank rounded shell with a two-pixel selection stroke fails the body check", () => {
  const size = 96;
  const bounds = [300, 100, size, size];
  const clip = bodyClip({ ...state, selectedBounds: bounds }, plan[1]!, 1440, 920);
  assert.equal(clip.x - bounds[0]!, 6);
  const shell = new Uint8ClampedArray(size * size * 4).fill(255);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const dx = Math.max(0, 9 - Math.min(x + 0.5, size - x - 0.5));
      const dy = Math.max(0, 9 - Math.min(y + 0.5, size - y - 0.5));
      const distance = Math.hypot(dx, dy);
      // Include an extra antialiasing pixel on each side of the stroke.
      if (distance >= 6 && distance <= 10) shell[(y * size + x) * 4 + 1] = 0;
    }
  }
  assert(hasBodyDetail(shell, size), "the border alone would fool a full-frame sample");
  const body = new Uint8ClampedArray(clip.width * clip.height * 4);
  for (let row = 0; row < clip.height; row++) {
    const start = ((clip.y - bounds[1]! + row) * size + clip.x - bounds[0]!) * 4;
    body.set(shell.subarray(start, start + clip.width * 4), row * clip.width * 4);
  }
  assert(!hasBodyDetail(body, clip.width));
});

test("fallback reasons preserve exact screen identity", () => {
  const screens = model.screens.map((s, i) => ({
    ...s,
    id: i ? "route:/#overlay:info" : "route:/",
  }));
  for (const suffix of ["", " (proof-failed)", " (input-missing)"]) {
    const diagnostics = [
      {
        code: "execution-failed",
        message: screens[1]!.id + ": execution unavailable or failed, static fallback" + suffix,
      },
    ];
    const result = screenRecords({ ...model, screens, diagnostics });
    assert.equal(result[0]!.provenance, "static or unverified");
    assert.equal(result[1]!.provenance, "static fallback");
  }
});

import { assertGraphScreens } from "./lib/pagesScreens.ts";
test("a pruned graph must retain every exact screen ID including the root", () => {
  const screens = [{ id: "route:/" }, { id: "route:/apps" }];
  const nodes = screens.map((s) => ({ ...s, kind: "screen" }));
  assertGraphScreens({ nodes: [...nodes].reverse() }, screens, "project");
  assert.throws(() => assertGraphScreens({ nodes: nodes.slice(1) }, screens, "project"));
  assert.throws(() => assertGraphScreens({ nodes: [nodes[1], nodes[1]] }, screens, "project"));
  assert.throws(() =>
    assertGraphScreens(
      { nodes: [nodes[1], { kind: "screen", id: "other", label: "/" }] },
      screens,
      "project",
    ),
  );
});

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
