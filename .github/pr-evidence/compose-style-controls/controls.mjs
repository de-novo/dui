// The source, alternate and zero are different layoutlib runs of the same
// composable. Removing the changed field must leave identical trees.
import assert from "node:assert/strict";
import {
  sameLength,
  cellForm,
  cellUses,
  withoutCell,
} from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import { units } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
export const screens = [
  [390, 844],
  [1440, 920],
];
const absolute =
  "px dp sp pt rem vw vh svw svh lvw lvh dvw dvh vmin vmax cqw cqh cqi cqb cqmin cqmax".split(" ");
export const metric = units.map((u) => "length:" + u);
export function groups(fixture) {
  const tag = fixture ? "fixture_" : "";
  return ["Gap", "Size", "Start", "Top", "End", "Bottom"].map((side) => {
    const marker = ["Gap", "Size"].includes(side);
    const prefix = "style." + (marker ? "bullets_" : "text_background_") + tag;
    return {
      series: fixture ? "fixture" : "device",
      marker,
      fixture,
      property: (marker ? "listMarker" : "textBackgroundSpread") + side,
      names: [
        prefix + (marker ? "default" : "border"),
        prefix + (marker ? "" : "more_") + side.toLowerCase(),
        prefix + "zero_" + side.toLowerCase(),
      ],
      values: marker ? [0.25, 0.5, 0] : [["Start", "End"].includes(side) ? 3 : 2, 7, 0],
      count: marker ? 2 : 1,
      unit: marker ? "em" : "dp",
      size: marker ? 20 : 16,
      forms: fixture ? metric : marker ? [...absolute.map((u) => "length:" + u), "clamp"] : [],
    };
  });
}
export function targets(root, group) {
  const found = [],
    seen = new Set();
  function visit(n, size) {
    if (n.kind === "text") return;
    assert.ok(!seen.has(n.id) && !n.unresolvedStyle?.length, "duplicate node or unresolved style");
    seen.add(n.id);
    const declarations = (p) => (n.style ?? []).filter((d) => d.property === p);
    const sizes = declarations("fontSize");
    if (sizes.length) {
      const [d] = sizes;
      assert.ok(
        sizes.length === 1 &&
          !d.when &&
          d.value.kind === "length" &&
          ["sp", "dp", "px"].includes(d.value.unit),
        "ambiguous font size",
      );
      size = d.value.value;
    }
    const ds = declarations(group.property);
    if (ds.length) {
      assert.ok(ds.length === 1 && !ds[0].when, "ambiguous property");
      assert.equal(size, group.size, "unexpected inherited font size");
      found.push({ node: n, d: ds[0] });
    }
    for (const child of n.children ?? []) visit(child, size);
  }
  visit(root);
  assert.equal(found.length, group.count, "declaration count");
  return found;
}
export function controls(roots, g) {
  const cell = "style." + g.property + "=length:" + g.unit;
  assert.equal(roots.length, 3);
  const omit = withoutCell(roots[0], cell);
  for (const [i, root] of roots.entries()) {
    for (const { d } of targets(root, g))
      assert.deepEqual(d.value, { kind: "length", unit: g.unit, value: g.values[i] });
    assert.ok(cellUses(root).has(cell));
    assert.deepEqual(withoutCell(root, cell), omit, "another declaration changed");
  }
  assert.ok(!cellUses(omit).has(cell));
  return omit;
}
export function measured(root, g, report) {
  const own = targets(root, g).map(({ node }) => report.fontUnits[node.id]);
  const doc = report.fontUnits[root.id];
  for (const [r, size] of [[doc, 13], ...own.map((r) => [r, g.size])]) {
    assert.ok(r && !r.unavailable, r?.unavailable ?? "missing measured units");
    assert.equal(r.family, "Droid Sans Fallback");
    assert.equal(r.size, size);
    for (const u of units) assert.ok(Number.isFinite(r[u]) && r[u] > 0, "invalid " + u);
  }
  for (const r of own) {
    assert.deepEqual(r, own[0], "inconsistent target measures");
    for (const u of ["ch", "ex", "cap", "ic", "lh"])
      assert.equal(r["r" + u], doc[u], "wrong root " + u);
  }
  return own[0];
}
export function rewrite(root, g, form, screen, metrics) {
  const tree = structuredClone(root);
  let value;
  for (const { d } of targets(tree, g)) {
    const pixels = d.value.value * (g.marker ? g.size : 1);
    assert.ok(Number.isFinite(pixels) && pixels > 0);
    if (metric.includes(form)) {
      const unit = form.slice(7);
      value = { kind: "length", unit, value: pixels / metrics[unit] };
    } else
      value = sameLength({ kind: "length", value: pixels, unit: "px" }, form, {
        fontSize: g.size,
        rootFontSize: 13,
        screen,
      });
    assert.ok(value && cellForm(value) === form, "unsupported conversion");
    if (value.kind === "length") assert.ok(Number.isFinite(value.value) && value.value > 0);
    d.value = value;
  }
  const cell = "style." + g.property + "=" + form;
  assert.ok(cellUses(tree).has(cell));
  assert.deepEqual(
    withoutCell(tree, cell),
    withoutCell(root, "style." + g.property + "=length:" + g.unit),
  );
  // Check the inverse in logical pixels independently of sameLength.
  const unit = form === "clamp" ? "px" : form.slice(7);
  const basis = unitPixels(unit, screen, metrics);
  const expected = targets(root, g)[0].d.value.value * (g.marker ? g.size : 1);
  if (form === "clamp") {
    for (const k of ["min", "preferred", "max"])
      assert.deepEqual(value[k], { unit: "px", value: expected });
  } else
    assert.ok(
      Math.abs(value.value * basis - expected) <= Number.EPSILON * expected * 2,
      "wrong unit basis",
    );
  return { tree, cell, value, basis };
}
export function complete(rows) {
  const seen = new Map();
  for (const row of rows) {
    const { cell, width, height, scale } = row;
    const trial = JSON.stringify([cell, row.series]);
    assert.ok(screens.some(([w, h]) => w === width && h === height) && [1, 2].includes(scale));
    const key = width + "@" + scale;
    if (!seen.has(trial)) seen.set(trial, new Set());
    assert.ok(!seen.get(trial).has(key), "duplicate result");
    seen.get(trial).add(key);
  }
  return [
    ...new Set(
      [...seen].filter(([, passes]) => passes.size === 4).map(([key]) => JSON.parse(key)[0]),
    ),
  ].sort();
}

// Host names never multiply the number of supported cells. Keep spaces in
// compound values by removing only the first field of each record.
export function missing(cells, records) {
  const known = new Set();
  for (const [key, finding] of Object.entries(records)) {
    const at = key.indexOf(" ");
    assert.ok(at > 0 && at + 1 < key.length, "invalid host key");
    if (finding.startsWith("shown in ") || finding.startsWith("same picture as the proven "))
      known.add(key.slice(at + 1));
  }
  return [...new Set(cells)].filter((cell) => !known.has(cell)).sort();
}

export function unitPixels(unit, { width, height }, metrics) {
  if (["dp", "sp", "px"].includes(unit)) return 1;
  if (unit === "rem") return 13;
  if (unit === "pt") return 4 / 3;
  if (metric.includes("length:" + unit)) return metrics[unit];
  if (unit.endsWith("min")) return Math.min(width, height) / 100;
  if (unit.endsWith("max")) return Math.max(width, height) / 100;
  if (unit.endsWith("w") || unit === "cqi") return width / 100;
  if (unit.endsWith("h") || unit === "cqb") return height / 100;
  assert.fail("unknown unit " + unit);
}

// Keep the original failures visible. Each additional series must prove
// both of its own amounts at all four sizes, without borrowing a pass.
export function allGroups() {
  const device = groups(false),
    fixture = groups(true);
  return [
    ...device,
    ...fixture,
    {
      ...device[1],
      series: "diameter",
      names: ["style.bullets_six", "style.bullets_twelve", "style.bullets_zero_size"],
      values: [0.3, 0.6, 0],
    },
    ...fixture
      .filter((g) => !g.marker)
      .map((g) => ({
        ...g,
        series: "word",
        size: 20,
        values: [g.values[0], 5, 0],
        names: g.names.map((n) => n.replace("fixture_", "word_")),
      })),
  ];
}

// The comparator's anonymous outer frame has no font of its own. A second
// draw explicitly binds that empty frame to the single fixture face. Never
// change the captured subtree, or use the probe until its pixels, boxes and
// text have been checked against the untouched original.
export function bindFrame(root) {
  const tree = structuredClone(root);
  const families = [];
  function visit(n) {
    for (const d of n.style ?? []) if (d.property === "fontFamily") families.push(d);
    n.children?.forEach(visit);
  }
  visit(tree);
  assert.equal(families.length, 1);
  assert.deepEqual(families[0].value, { kind: "keyword", value: "Droid Sans Fallback" });
  assert.equal(tree.id, "root");
  assert.ok(!tree.style.some((d) => d.property === "fontSize" || d.property === "fontFamily"));
  const from = tree.style[0].from;
  tree.style.push(
    { property: "fontFamily", value: families[0].value, from },
    { property: "fontSize", value: { kind: "length", value: 13, unit: "px" }, from },
  );
  return tree;
}
