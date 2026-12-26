import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";

const here = import.meta.dirname;
const sha = (b: Uint8Array) => createHash("sha256").update(b).digest("hex");
const table = (name: string) =>
  readFileSync(join(here, name + ".tsv"), "utf8")
    .trimEnd()
    .split("\n")
    .slice(1)
    .map((row) => row.split("\t"));
const sources = table("sources"),
  metrics = table("metrics"),
  effects = table("effects");
const views = ["390x844-1", "390x844-2", "1440x920-1", "1440x920-2"].flatMap((view) => [
  view + "-ltr",
  view + "-rtl",
]);
const sides = ["Left", "Right", "Top", "Bottom"];
const placements = ["start", "end", "over", "bottom"];
const edges = ["top", "bottom", "start-end", "all", "container"];
const allEdges = [...edges, "start", "end", "keyboard", "auto", "omitted"];
const words = [
  ...allEdges.map((k) => "safe-" + k),
  ...[...placements, "auto", "omitted"].map((k) => "place-" + k),
  ...sides.flatMap((side) => ["given", "other", "omitted"].map((k) => side + "-" + k)),
];
// Pinned output of the first draw with 23 pt on the target and 18 pt on the document.
const bases = {
  ch: 12.66796875,
  ex: 12.30859375,
  cap: 16.44140625,
  ic: 23,
  lh: 30,
  rch: 9.9140625,
  rex: 9.6328125,
  rcap: 12.8671875,
  ric: 18,
  rlh: 24,
};
function index(rows: string[][], n: number) {
  const map = new Map<string, string[]>();
  for (const row of rows) {
    const key = row.slice(0, n).join("/");
    assert.ok(!map.has(key), "duplicate " + key);
    map.set(key, row.slice(n));
  }
  return map;
}
const pairs = index(sources, 2);
function source(view: string, k: string) {
  const row = pairs.get(view + "/" + k);
  assert.ok(row, k);
  return row;
}
function checkEffects(rows: string[][]) {
  const actual = index(rows, 3);
  const seen = new Set<string>();
  for (const view of views) {
    function verify(key: string, cell: string) {
      const id = [view, key, "style." + cell].join("/");
      const row = actual.get(id);
      assert.ok(row, id);
      const [removed, alternate, paint, blank] = row;
      const ref = source(view, key);
      assert.equal(ref[0], "0");
      assert.equal(paint, ref[1]);
      assert.equal(blank, source(view, key.split("-")[0] + "-omitted")[1]);
      assert.notEqual(paint, blank);
      for (const m of [removed, alternate]) assert.ok(Number.isInteger(Number(m)) && Number(m) > 8);
      seen.add(id);
    }
    for (const edge of [...edges, ...(view.endsWith("ltr") ? ["start", "end"] : [])])
      verify("safe-" + edge, "safeAreaInsets=" + edge.replace("-", " "));
    for (const edge of ["top", "bottom"])
      for (const form of ["inherit", "token"]) verify("safe-" + edge, "safeAreaInsets=" + form);
    for (const place of placements) verify("place-" + place, "anchorPlacement=" + place);
    for (const side of sides)
      for (const mode of ["given", "other"])
        verify(side + "-" + mode, "placementMargin" + side + "=length:dp");
  }
  assert.equal(actual.size, seen.size);
  assert.equal(seen.size, 176);
}
function checkMetrics(rows: string[][]) {
  const actual = index(rows, 3);
  for (const view of views)
    for (const side of sides)
      for (const [mode, amount] of [
        ["given", 40],
        ["other", 60],
      ] as const) {
        const key = side + "-" + mode;
        const empty = source(view, side + "-omitted")[1],
          photo = source(view, key)[1];
        assert.notEqual(empty, photo);
        for (const [unit, base] of Object.entries(bases)) {
          const id = [view, key, unit].join("/");
          assert.deepEqual(
            actual.get(id),
            [String(amount), String(base), String(amount / base), photo, empty],
            id,
          );
        }
      }
  assert.equal(actual.size, 640);
}
test("complete direct comparisons and exact full-frame negatives", () => {
  const names = new Set<string>();
  assert.equal(pairs.size, 224);
  for (const view of views) {
    const [dims, scale, dir] = view.split("-");
    const [w, h] = dims.split("x").map(Number),
      s = Number(scale);
    const check = (key: string, signature: string) => {
      const file = view + "-" + key + ".png";
      const png = readPng(join(here, "captures", file));
      assert.deepEqual([png.width, png.height, png.channels], [w * s, h * s, 4]);
      assert.equal(sha(png.pixels), signature, file);
      names.add(file);
    };
    for (const k of words) {
      const [gap, sdk, gpui, measured, drawn] = source(view, k);
      check(k, sdk);
      const reversed = dir === "rtl" && (k === "safe-start" || k === "safe-end");
      if (reversed) {
        const opposite = source(view, k === "safe-start" ? "safe-end" : "safe-start");
        assert.notEqual(sdk, gpui);
        assert.equal(gpui, opposite[1]);
        assert.equal(drawn, opposite[3]);
        assert.notEqual(measured, drawn);
        assert.equal(Number(gap), 40 * (h - 60) * s * s);
      } else {
        assert.equal(gap, "0");
        assert.equal(sdk, gpui);
        assert.equal(measured, drawn);
      }
      if (reversed || ["place-start", "place-end", "safe-top", "safe-bottom"].includes(k))
        check(k + "-gpui", gpui);
      if (k === "Left-given" || k === "Left-other") check(k + "-ch", gpui);
    }
    for (const k of ["safe-auto", "safe-keyboard", "place-auto"])
      assert.equal(source(view, k)[1], source(view, k.split("-")[0] + "-omitted")[1]);
  }
  assert.deepEqual(readdirSync(join(here, "captures")).sort(), [...names].sort());
});
test("only visible controls pass with both alternates and omissions", () => checkEffects(effects));
test("both amounts use the correct local or root metric on each side", () => checkMetrics(metrics));
test("reject missing and repeated rows, changed units, swapped images and unproved effects", () => {
  assert.throws(() => checkMetrics(metrics.slice(1)));
  assert.throws(() => checkMetrics([...metrics, metrics[0]]));
  for (const col of [1, 2, 3, 4, 5, 6, 7]) {
    const modified = structuredClone(metrics);
    modified[0][col] = col === 6 ? modified[0][7] : "0";
    assert.throws(() => checkMetrics(modified));
  }
  for (const col of [1, 2, 3, 4, 5, 6]) {
    const modified = structuredClone(effects);
    modified[0][col] = col === 1 ? "safe-keyboard" : "0";
    assert.throws(() => checkEffects(modified));
  }
});
test("retain full bar failures for every tick transition", () => {
  const report = execFileSync(process.execPath, [join(here, "ticks.mts")]);
  assert.ok(report.equals(readFileSync(join(here, "ticks.tsv"))));
  assert.equal(table("ticks").length, 12);
});

function directions(stage: string, rows: string[][]) {
  const trials = index(rows, 3);
  assert.equal(trials.size, 64);
  for (const view of views)
    for (const edge of ["start", "end"]) {
      const old = source(view, "safe-" + edge);
      const [, , draw, measured, previous] = old;
      const actual = stage === "before" ? draw : old[1];
      const frame = stage === "before" ? previous : measured;
      const file = join(here, stage, view + "-" + edge + ".png");
      assert.equal(sha(readPng(file).pixels), actual);
      for (const mode of ["explicit", "implicit", "inherit", "override"]) {
        const result = trials.get([view, edge, mode].join("/"));
        assert.ok(result);
        assert.deepEqual(result.slice(0, 4), [
          frame,
          old[1],
          actual,
          source(view, "safe-omitted")[1],
        ]);
        assert.equal(result.length, 6);
        for (const marks of result.slice(4))
          assert.ok(Number.isSafeInteger(Number(marks)) && Number(marks) > 8);
      }
    }
}
test("before and after agree with their own frames and images for every direction cascade", () => {
  for (const stage of ["before", "after"]) directions(stage, table(stage));
  assert.throws(() => directions("after", table("before")));
  const changed = table("after");
  changed[0][2] = "override";
  assert.throws(() => directions("after", changed));
});
