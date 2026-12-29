import assert from "node:assert/strict";
import { test } from "node:test";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { properties, settings } from "./placement.mts";

const home = import.meta.dirname;
const read = (name: string) => readFileSync(join(home, name), "utf8");
const table = (name: string) =>
  read(name + ".tsv")
    .trimEnd()
    .split("\n")
    .slice(1)
    .map((line) => line.split("\t"));
const views = ["390x844-1", "390x844-2", "1440x920-1", "1440x920-2"];
const groups = ["alignment", "dimensions", "rtl-edges", "rtl-dimensions", "frame", "rtl-frame"];
const sides = ["opticalInsetTop", "opticalInsetStart", "opticalInsetBottom", "opticalInsetEnd"];
const digest = (file: string) =>
  createHash("sha256")
    .update(readPng(join(home, file + ".png")).pixels)
    .digest("hex");
function score(rows: string[][]) {
  const expected = new Set<string>();
  for (const view of views)
    for (const group of ["placement", ...groups])
      for (const property of group === "placement" ? properties : sides)
        for (const variant of ["given", "other"])
          expected.add([view, group, property, variant].join("/"));
  let effective = 0;
  for (const [view, group, p, v, amount, omit, alt, hash, removed] of rows) {
    assert.ok(expected.delete([view, group, p, v].join("/")), "unexpected or repeated case");
    if (group.endsWith("frame")) {
      assert.deepEqual([omit, alt, removed], ["0", "0", hash]);
    } else {
      assert.notEqual(hash, removed);
      for (const n of [omit, alt]) assert.ok(Number.isSafeInteger(Number(n)) && Number(n) > 8);
      effective++;
    }
    const other = v === "other";
    if (group === "placement") {
      const property = properties.find((name) => name === p);
      assert.ok(property);
      const n = settings[property][other ? 1 : 0];
      const value =
        property === "edgeConstraint" ? JSON.stringify("left = " + n + ", top = " + (n + 8)) : n;
      assert.equal(JSON.parse(amount), value);
      const stem = "captures/" + view + "-" + p + "-";
      assert.equal(hash, digest(stem + v));
      assert.equal(removed, digest(stem + "omitted"));
    } else {
      const i = (group.startsWith("rtl") ? [0, 3, 2, 1] : [0, 1, 2, 3])[sides.indexOf(p)];
      assert.equal(JSON.parse(amount), [4, 6, 2, 8][i] * (other ? 2 : 1));
      const stem = "../apple-metrics/captures/" + view + "-alignment";
      const physical = "../apple-metrics/sizing/" + view + "-" + group;
      assert.equal(
        hash,
        digest(group.endsWith("frame") ? physical : stem + (other ? "-" + i + "-other" : "")),
      );
      assert.equal(removed, digest(group.endsWith("frame") ? physical : stem + "-" + i + "-zero"));
    }
  }
  assert.equal(expected.size, 0);
  assert.equal(effective, 168);
}

test("inherited amounts and child removals recover the right full SDK images", () => {
  const rows = table("scores");
  assert.equal(rows.length, 232);
  score(rows);
  for (const [i, bad] of [
    [0, "390x844-3"],
    [1, "frame"],
    [2, "placementMarginTop"],
    [4, "999"],
    [5, "8"],
    [6, "0"],
    [7, "other view"],
  ] as const) {
    const changed = rows[0].slice();
    changed[i] = bad;
    assert.throws(() => score([changed, ...rows.slice(1)]));
  }
  assert.throws(() => score([rows[0], rows[0]]), /repeated/);
});

test("no margin observation had a container or a known direction", () => {
  const evidence = JSON.parse(read("../apple-arrows/captures/observations.json"));
  for (const view of views) {
    const expected = ["Left", "Right", "Top", "Bottom"].flatMap((side) =>
      ["given", "other", "omitted"].map((kind, i) =>
        [side + "-" + kind, [40, 60, 0][i] + ".0", "false", "false"].join("\t"),
      ),
    );
    assert.equal(evidence[view + "-margins"], expected.join("\n") + "\n");
  }
});

test("no SwiftUI leading comparison has a matching picture or verified metric face", () => {
  const expected = new Set<string>();
  for (const view of views)
    for (const name of [
      "body",
      "callout",
      "caption",
      "caption2",
      "footnote",
      "headline",
      "subheadline",
      "title",
      "title2",
      "title3",
      "largeTitle",
    ])
      for (const variant of ["standard", "tight", "loose", "omitted"])
        expected.add([view, name, variant].join("/"));
  for (const [view, name, variant, leading, face, visible, delta, sdk, draw] of table("leading")) {
    assert.ok(expected.delete([view, name, variant].join("/")));
    assert.equal(JSON.parse(leading).unit, "dp");
    assert.equal(face, "missing face");
    assert.equal(
      Number(visible) > 0,
      variant === "tight" || (variant === "loose" && !["footnote", "subheadline"].includes(name)),
    );
    assert.ok(Number(delta) > 0);
    assert.notEqual(sdk, draw);
  }
  assert.equal(expected.size, 0);
});
