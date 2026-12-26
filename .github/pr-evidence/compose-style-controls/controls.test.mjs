import assert from "node:assert/strict";
import test from "node:test";
import fs from "node:fs";
import { join } from "node:path";
import { controls, groups, measured, rewrite, screens, complete, metric } from "./controls.mjs";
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
test("all 28 Compose cases have complete light originals and visible independent SDK controls", () => {
  const native = join(import.meta.dirname, "native");
  const { cases } = JSON.parse(fs.readFileSync(join(native, "facts-0.json")));
  const all = [...groups(true), ...groups(false)];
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
  for (const g of [...groups(false), ...groups(true)])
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
