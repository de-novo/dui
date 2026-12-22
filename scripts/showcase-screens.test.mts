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
    { x: 45, y: 78, width: 300, height: 706, scale: 1 },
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
