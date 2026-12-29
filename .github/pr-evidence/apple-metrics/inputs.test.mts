// Portable checks for the archived captures. A live replay separately checks
// the renderer and obtains new measurements for both faces and all units.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { read, sizes } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import {
  effect,
  units,
  samePicture,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { readPng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { controls, groups, tree } from "./inputs.mts";

const dir = import.meta.dirname;
const samples = read(join(dir, "captures", "samples.json"));
const rows = (file: string) =>
  readFileSync(join(dir, file), "utf8")
    .trimEnd()
    .split("\n")
    .slice(1)
    .map((line) => line.split("\t"));
const images = rows("images.tsv"),
  scores = rows("scores.tsv");
const viewports = sizes.flatMap(([w, h]) =>
  [1, 2].map((scale) => ({ w, h, scale, size: w + "x" + h + "-" + scale })),
);

test("each measured viewport has a full set of independent SDK pictures and renderer hashes", () => {
  const expected = new Set<string>();
  for (const { w, h, scale, size } of viewports) {
    for (const [group, properties] of Object.entries(groups)) {
      for (const key of [
        group,
        ...properties.flatMap((_, i) => [group + "-" + i + "-zero", group + "-" + i + "-other"]),
      ]) {
        const id = size + "-" + key;
        expected.add(id);
        const picture = readPng(join(dir, "captures", id + ".png"));
        assert.deepEqual(
          [picture.width, picture.height, picture.channels],
          [w * scale, h * scale, 4],
        );
        const hash = createHash("sha256").update(picture.pixels).digest("hex");
        assert.deepEqual(
          images.filter(([v, s]) => v === size && s === key),
          [[size, key, hash, hash]],
        );
      }
    }
  }
  assert.equal(expected.size, 56);
  assert.equal(images.length, expected.size);
  assert.deepEqual(new Set(Object.keys(samples)), expected);
});

test("all six controls change one nonzero dp declaration and restore ten distinct unit cells", () => {
  assert.equal(scores.length, 240);
  for (const { w, h, size } of viewports)
    for (const [group, properties] of Object.entries(groups)) {
      const id = size + "-" + group;
      const base = tree(samples[id].inputs, w, h);
      const amounts = group === "alignment" ? [4, 6, 2, 8] : [32, 6];
      const picture = (name: string) => readPng(join(dir, "captures", name + ".png"));
      const original = picture(id);
      for (const [i, property] of properties.entries()) {
        const prefix = id + "-" + i + "-";
        const zero = tree(samples[prefix + "zero"].inputs, w, h);
        const other = tree(samples[prefix + "other"].inputs, w, h);
        controls(base, zero, other, property, amounts[i]);
        const omission = effect(original, picture(prefix + "zero"));
        const difference = effect(original, picture(prefix + "other"));
        const selected = scores.filter(([v, p]) => v === size && p === property);
        assert.deepEqual(
          selected.map((r) => r[2]),
          units,
        );
        for (const row of selected) {
          const [basis, value, alternate, removed, changed] = row.slice(3).map(Number);
          assert.ok(Number.isFinite(basis) && basis > 0);
          assert.equal(value, amounts[i] / basis);
          assert.equal(alternate, (amounts[i] * 2) / basis);
          assert.deepEqual([removed, changed], [omission, difference]);
        }
      }
    }
});

test("a second changed axis or a nonzero omission invalidates the control", () => {
  const input = (suffix: string) => tree(samples["390x844-1-copies" + suffix].inputs, 390, 844);
  const base = input(""),
    zero = input("-0-zero"),
    other = input("-0-other");
  assert.throws(() => controls(base, base, other, "repeatedCopyOffsetX", 32));
  const changed = structuredClone(samples["390x844-1-copies-0-other"].inputs);
  changed.copies.step[1]++;
  assert.throws(() => controls(base, zero, tree(changed, 390, 844), "repeatedCopyOffsetX", 32));
});

test("the frozen fixed-dimension failure and the corrected frame remain distinguishable", () => {
  const after = rows("after.tsv");
  const before = rows("exceptions.tsv");
  for (const { size, scale } of viewports) {
    const sdk = readPng(join(dir, "exceptions", size + "-dimensions.png"));
    const old = readPng(join(dir, "before", size + "-dimensions-before.png"));
    let unequal = 0;
    for (let i = 0; i < sdk.pixels.length; i += 4)
      if (old.pixels.readUInt32LE(i) !== sdk.pixels.readUInt32LE(i)) unequal++;
    assert.equal(unequal, 1556 * scale * scale);
    assert.deepEqual(
      before.find(([v, k]) => v === size && k === "dimensions"),
      [size, "dimensions", String(unequal), "26,36,110,70", "26,36,96,64"],
    );
    assert.deepEqual(
      after.find(([v, k]) => v === size && k === "dimensions"),
      [size, "dimensions", "0", "26,36,110,70", "26,36,110,70"],
    );
    samePicture(sdk, readPng(join(dir, "sizing", size + "-after.png")));
    samePicture(sdk, readPng(join(dir, "captures", size + "-alignment.png")));
  }
  const rest = (rows: string[][]) => rows.filter(([, k]) => k !== "dimensions");
  assert.deepEqual(rest(before), rest(after));
});
