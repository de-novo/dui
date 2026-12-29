import assert from "node:assert/strict";
import { test } from "node:test";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
  effect,
  samePicture,
  units,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { groups, controls, setting, scene, transfer } from "./controls.mts";
import { modes } from "./layers.mts";
const views = ["390x844-1", "390x844-2", "1440x920-1", "1440x920-2"];
const table = (name: string) =>
  readFileSync(join(import.meta.dirname, name + ".tsv"), "utf8")
    .trimEnd()
    .split("\n")
    .slice(1)
    .map((v) => v.split("\t"));
const picture = (view: string, name: string) =>
  readPng(join(import.meta.dirname, "captures", view + "-" + name + ".png"));
const hash = (bytes: Uint8Array) => createHash("sha256").update(bytes).digest("hex");
function observed(view: string, name: string, omitted: string, alternate: string) {
  const sdk = picture(view, name),
    zero = picture(view, omitted),
    other = picture(view, alternate);
  const [width, height, s] = view.split(/[x-]/).map(Number);
  assert.deepEqual([sdk.width, sdk.height, sdk.channels], [width * s, height * s, 4]);
  return [
    String(effect(sdk, zero)),
    String(effect(sdk, other)),
    hash(sdk.pixels),
    hash(zero.pixels),
  ];
}
function confirm(rows: string[][], key: string[], values: string[]) {
  const found = rows.filter((row) => key.every((item, i) => item === row[i]));
  assert.equal(found.length, 1, key.join("/"));
  assert.deepEqual(found[0].slice(key.length), values);
}
test("each direct control and both intervention counts reference the right SDK images", () => {
  const rows = table("forms"),
    blends = table("blends");
  assert.equal(rows.length, 136);
  assert.equal(blends.length, 48);
  for (const view of views) {
    for (const [i, v] of ["given", "other"].entries()) {
      const other = i ? "given" : "other";
      for (const group of groups) {
        const key = group + "-" + v;
        const measurements = observed(view, key, group + "-omitted", group + "-" + other);
        confirm(
          rows,
          [view, group, controls[group], "inherit", v],
          [JSON.stringify(setting(group, i).value.value), "1", ...measurements],
        );
        if (group === "sizes" || group === "depth")
          samePicture(picture(view, key), picture(view, key + "-inherit"));
      }
      const measures = observed(view, "tiles-" + v, "tiles-omitted", "tiles-" + other);
      const base = i ? 88 : 40;
      for (const form of ["inherit", ...units.map((unit) => "length:" + unit)]) {
        const key = [view, "tiles", "concentricCornerMinimum", form, v];
        const match = rows.find((row) => key.every((item, j) => row[j] === item));
        assert.ok(match);
        const basis = Number(match[6]);
        assert.ok(Number.isFinite(basis) && basis > 0);
        if (form === "inherit") assert.equal(basis, 1);
        confirm(rows, key, [String(base / basis), String(basis), ...measures]);
      }
      samePicture(picture(view, "tiles-" + v), picture(view, "tiles-" + v + "-length-ch"));
    }
    samePicture(picture(view, "normal"), picture(view, "omitted"));
    for (const mode of modes.slice(2)) {
      confirm(
        blends,
        [view, mode],
        observed(view, mode, "omitted", mode === "xor" ? "source" : "xor"),
      );
      if (mode === "xor" || mode === "plus-darker")
        samePicture(picture(view, mode), picture(view, mode + "-gpui"));
    }
  }
});
test("fixed sibling sizes, solid curves, zero minima and glass remain outside proof", () => {
  const rows = table("diagnostics");
  assert.equal(rows.length, 40);
  for (const view of views) {
    samePicture(picture(view, "glass-omitted"), picture(view, "glass-wide"));
    samePicture(picture(view, "glass-omitted"), picture(view, "glass-narrow"));
    for (const name of [
      "sizes-given-fixed",
      "sizes-other-fixed",
      "solid-given",
      "solid-other",
      "solid-zero",
      "tiles-zero",
    ]) {
      const row = rows.find((r) => r[0] === view && r[1] === name);
      assert.ok(row && Number(row[2]) > 0 && row[3] !== row[4]);
      assert.equal(row[3], hash(picture(view, name.replace("-fixed", "")).pixels));
    }
  }
});
test("reject changing a peer, duplicate contributors and the wrong target", () => {
  const base = scene("edges", 390, 844, 0);
  const omitted = scene("edges", 390, 844, 2);
  assert.throws(() => transfer(base, omitted, "edgeConstraint", "anchor"));
  const copy = structuredClone(base);
  copy.children[1].style.push(setting("edges", 1));
  assert.throws(() => transfer(copy, omitted, "edgeConstraint", "target"));
  omitted.children[0].style.pop();
  assert.throws(() => transfer(base, omitted, "edgeConstraint", "target"));
});
