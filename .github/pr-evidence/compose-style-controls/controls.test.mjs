import assert from "node:assert/strict";
import test from "node:test";
import fs from "node:fs";
import { join } from "node:path";
import {
  controls,
  groups,
  allGroups,
  bindFrame,
  measured,
  rewrite,
  screens,
  complete,
  metric,
} from "./controls.mjs";
import {
  effect,
  restored,
  samePicture,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
const marker = groups(false)[0];
const style = (property, value, unit) => ({ property, value: { kind: "length", value, unit } });
function trees() {
  return marker.values.map((value) => ({
    id: "root",
    style: [style("fontSize", 20, "sp")],
    children: ["a", "b"].map((id) => ({
      id,
      style: [style(marker.property, value, "em"), style("listMarkerSize", 0.25, "em")],
    })),
  }));
}
test("all 39 Compose cases have complete light originals and visible independent SDK controls", () => {
  const native = join(import.meta.dirname, "native");
  const { cases } = JSON.parse(fs.readFileSync(join(native, "facts-0.json")));
  const all = allGroups();
  assert.deepEqual([...new Set(all.flatMap((g) => g.names))].sort(), Object.keys(cases).sort());
  for (const scale of [1, 2])
    for (const g of all) {
      const [base, alt, zero] = g.names.map((id) =>
        readPng(join(native, "pictures", id + "-light@" + scale + "x.png")),
      );
      effect(base, alt);
      effect(base, zero);
      effect(alt, zero);
    }
});
test("reject wrong count, conditional declarations, changed siblings, missing font and false reset", () => {
  const [root] = trees();
  assert.equal(controls(trees(), marker).children[0].style.length, 1);
  for (const mutate of [
    (t) => t[1].children.pop(),
    (t) => (t[1].children[0].style[0].when = {}),
    (t) => t[1].children[0].style.pop(),
    (t) => (t[0].style = []),
    (t) => (t[2].children[0].style[0].value.value = 1),
  ]) {
    const t = trees();
    mutate(t);
    assert.throws(() => controls(t, marker));
  }
  assert.throws(() => rewrite(root, marker, "auto", { width: 390, height: 844 }));
});
test("viewport units follow the requested dimensions and 0.25 em measures 5 logical pixels", () => {
  for (const [width, height] of screens) {
    const change = (form) =>
      rewrite(trees()[0], marker, "length:" + form, { width, height }).value.value;
    assert.equal(change("px"), 5);
    assert.equal(change("pt"), 3.75);
    assert.equal(change("rem"), 5 / 13);
    assert.equal(change("vw"), (5 / width) * 100);
    assert.equal(change("cqb"), (5 / height) * 100);
  }
});
test("a missing metric glyph, wrong family, wrong root or inconsistent second target fails", () => {
  const face = {
    family: "Droid Sans Fallback",
    size: 20,
    ...Object.fromEntries(metric.map((form) => [form.slice(7), 7])),
  };
  const report = { fontUnits: { a: face, b: { ...face }, root: { ...face, size: 13 } } };
  const check = () => measured(trees()[0], marker, report);
  check();
  for (const bad of [
    { unavailable: "missing metric glyph" },
    { family: "other" },
    { rch: 8 },
    { ex: 0 },
    { cap: 6 },
    { size: 15 },
  ]) {
    report.fontUnits.b = { ...face, ...bad };
    assert.throws(check);
  }
});
test("pixel and geometry changes, open gaps and invisible omissions fail independently", () => {
  const a = { width: 1, height: 1, channels: 4, pixels: Buffer.alloc(4) };
  assert.throws(() => effect(a, a));
  assert.throws(() => samePicture(a, { ...a, pixels: Buffer.alloc(4, 1) }));
  const r = {
    boxes: [{ id: "x" }],
    texts: [],
    fontUnits: {},
    open: [],
    unresolved: [],
    unrenderable: [],
  };
  for (const change of [
    { open: ["gap"] },
    { boxes: [{ id: "y" }] },
    { texts: ["y"] },
    { fontUnits: { a: 1 } },
  ])
    assert.throws(() => restored(r, { ...r, ...change }));
});
test("each result needs two widths and two scales exactly once", () => {
  const cell = "style.listMarkerSize=length:px";
  const rows = screens.flatMap(([width, height]) =>
    [1, 2].map((scale) => ({ width, height, scale, cell })),
  );
  assert.deepEqual(complete(rows), [cell]);
  assert.deepEqual(complete(rows.slice(1)), []);
  assert.throws(() => complete([...rows, rows[0]]));
});

test("only the selected declarations differ in the converted SDK trees", async () => {
  const { factTree } = await import("../../../adapters/render-gpui/scripts/style-cases.mjs");
  const raw = JSON.parse(fs.readFileSync(join(import.meta.dirname, "native/facts-0.json")));
  for (const g of allGroups())
    controls(
      g.names.map((n) => factTree("Compose")(raw.cases[n], "light")),
      g,
    );
});
test("one global cell across hosts and spaces within a multiword value", async () => {
  const { missing } = await import("./controls.mjs");
  const form = "style.scrollEdgeLine=start end",
    other = "style.scrollEdgeLine=start";
  assert.deepEqual(
    missing([form, form, other, other], {
      ["android-layouts " + form]: "shown in test",
      ["compose-styles " + form]: "same picture as the proven test",
      ["other " + other]: "unequal",
    }),
    [other],
  );
});
test("both marker widths and gaps are measurable from the SDK gutter", async () => {
  const { verifyMarkers } = await import("./markers.mjs");
  for (const g of allGroups().filter((g) => g.marker && !g.fixture))
    for (const scale of [1, 2]) {
      const p = g.names.map((id) =>
        readPng(join(import.meta.dirname, "native/pictures", id + "-light@" + scale + "x.png")),
      );
      verifyMarkers(g, p, null, scale);
      assert.throws(() => verifyMarkers(g, [p[0], p[0], p[2]], null, scale));
    }
});
test("a missing comparison, invisible omission or foreign cell cannot enter the handoff", async () => {
  const { coverage } = await import("./coverage.mjs");
  const web = JSON.parse(fs.readFileSync("rules/render/web.json"));
  const registry = JSON.parse(
    fs.readFileSync("adapters/render-gpui/fixtures/platform-verdicts.json"),
  );
  const check = (data) => coverage(data, web, registry);
  const failures = [];
  for (const [width, height] of screens)
    for (const scale of [1, 2])
      for (const { property, fixture, series } of allGroups())
        failures.push({
          width,
          height,
          scale,
          property,
          fixture,
          series,
          reason: "control unavailable",
        });
  const run = { rows: [], scores: [], failures };
  assert.deepEqual(check(run).cells, []);
  const trial = failures.shift();
  assert.throws(() => check(run), /unreported control/);
  const score = { ...trial, changes: [80, 20], hostChanges: [52, 30], omission: 8 };
  run.scores.push(score);
  assert.throws(() => check(run), /no effect/);
  score.omission = 10;
  run.rows.push({ ...trial, cell: "style.width=length:px", basis: 20, values: [5, 10] });
  assert.throws(() => check(run));
});
test("every equivalent marker form restores the original and alternate gutter lengths", () => {
  for (const [width, height] of screens)
    for (const form of marker.forms) {
      const results = trees()
        .slice(0, 2)
        .map((root) => rewrite(root, marker, form, { width, height }));
      assert.equal(results[0].basis, results[1].basis);
      assert.notDeepEqual(results[0].value, results[1].value);
      assert.equal(
        results[0].tree.children[0].style[0].value.kind,
        form === "clamp" ? "clamp" : "length",
      );
    }
});
test("never mix partial series or attach an unverified face to the frame", () => {
  const rows = screens.flatMap(([width, height]) =>
    [1, 2].map((scale) => ({
      width,
      height,
      scale,
      cell: "style.listMarkerSize=length:vw",
      series: scale === 1 ? "a" : "b",
    })),
  );
  assert.deepEqual(complete(rows), []);
  assert.throws(() => bindFrame(trees()[0]));
});
