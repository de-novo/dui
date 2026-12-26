// Run the real SDK first, or replay its lossless captures on a second machine.
// Never substitute an SDK frame for a model input.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import {
  family,
  read,
  sizes,
  wrongFace,
} from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import {
  alternatives,
  effect,
  ready,
  restored,
  samePicture,
  units,
  type Node,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { readPng, writePng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { groups, controls, tree, type Inputs, type Group } from "./inputs.mts";

import { batch } from "./batch.mts";
const [, , tool, out, reference] = process.argv;
const scores = ["viewport\tproperty\tunit\tbasis\tvalue\talternate\tomissionMarks\talternateMarks"];
type Sample = { inputs: Inputs; boxes: Record<string, number[]> };
const samples: Record<string, Sample> = {};
const digest = (b: Uint8Array) => createHash("sha256").update(b).digest("hex");
const images = ["viewport\tscene\tsdkRGBA\tgpuiRGBA"];
const stored = join(import.meta.dirname, "captures");
const evidence = reference ? join(out, "captures") : stored;
const recorded: Record<string, Sample> = reference ? {} : read(join(stored, "samples.json"));
if (reference) fs.mkdirSync(evidence);

function check(
  dir: string,
  size: string,
  width: number,
  height: number,
  scale: number,
  group: Group,
) {
  const draw = batch(tool, dir, width, height, scale);
  const trees: Record<string, Node> = {};
  const properties = groups[group];
  const scenes = [
    group,
    ...properties.flatMap((_, i) => [group + "-" + i + "-zero", group + "-" + i + "-other"]),
  ];
  for (const scene of scenes) {
    const id = size + "-" + scene;
    if (reference) {
      const path = join(dir, scene + ".rgba");
      const rgba = fs.readFileSync(path);
      assert.equal(rgba.length, width * height * scale * scale * 4);
      writePng(join(evidence, id + ".png"), width * scale, height * scale, rgba);
      fs.unlinkSync(path);
    }
    const sample: Sample = reference ? read(join(dir, scene + ".json")) : recorded[id];
    assert.ok(sample && Object.hasOwn(sample.inputs, group));
    samples[id] = sample;
    trees[scene] = tree(sample.inputs, width, height);
  }
  const root = trees[group];
  const inputs = samples[size + "-" + group].inputs;
  const amounts = "alignment" in inputs ? inputs.alignment.insets : inputs.copies.step;
  assert.deepEqual(inputs.rootFont, { familyName: family, pointSize: 18 });
  assert.deepEqual(inputs.localFont, { familyName: family, pointSize: 23 });
  for (const [i, property] of properties.entries()) {
    const name = group + "-" + i;
    trees[name + "-omit"] = controls(
      root,
      trees[name + "-zero"],
      trees[name + "-other"],
      property,
      amounts[i],
    );
  }
  draw.render({
    ...trees,
    [group + "-missing"]: wrongFace(root, "Absent metric proof face"),
    [group + "-latin"]: wrongFace(root, "Roboto Mono"),
  });
  const base = draw.png(group);
  const given = draw.report(group);
  assert.deepEqual([base.width, base.height], [width * scale, height * scale]);
  for (const scene of scenes) {
    const id = size + "-" + scene;
    const report = draw.report(scene);
    ready(report);
    const boxes = Object.fromEntries(
      report.boxes.map(({ id, x, y, width, height }) => [id, [x, y, width, height]]),
    );
    assert.equal(Object.keys(boxes).length, report.boxes.length);
    assert.deepEqual(boxes, samples[id].boxes, id);
    assert.deepEqual(report.fontUnits, given.fontUnits);
    const native = readPng(join(evidence, id + ".png"));
    const rendered = draw.png(scene);
    samePicture(native, rendered);
    images.push([size, scene, digest(native.pixels), digest(rendered.pixels)].join("\t"));
  }
  for (const [negative, reason] of [
    ["missing", "missing face"],
    ["latin", "missing metric glyph"],
  ]) {
    const report = draw.report(group + "-" + negative);
    ready(report);
    assert.equal(report.fontUnits["case.0"].unavailable, reason);
    for (const property of properties)
      assert.throws(
        () => alternatives(root, property, report, family),
        /unverified face or glyphs/,
      );
  }
  for (const [i, property] of properties.entries()) {
    const name = group + "-" + i;
    const zero = name + "-zero",
      omit = name + "-omit",
      other = name + "-other";
    restored(draw.report(zero), draw.report(omit));
    samePicture(draw.png(zero), draw.png(omit));
    const changed = draw.png(other);
    const omission = effect(base, draw.png(omit)),
      difference = effect(base, changed);
    const direct = draw.report(other);
    assert.notDeepEqual(given.boxes, direct.boxes);
    assert.notDeepEqual(given.boxes, draw.report(omit).boxes);
    const same = alternatives(root, property, given, family);
    const alternate = alternatives(trees[other], property, direct, family);
    const variants: Record<string, Node> = {};
    for (const a of same) variants[name + "-" + a.unit] = a.tree;
    for (const a of alternate) variants[other + "-" + a.unit] = a.tree;
    draw.render(variants);
    for (const [j, { unit, basis, value }] of same.entries()) {
      assert.equal(unit, alternate[j].unit);
      assert.notEqual(value, alternate[j].value);
      for (const [key, original] of [
        [name, group],
        [other, other],
      ]) {
        restored(draw.report(original), draw.report(key + "-" + unit));
        samePicture(draw.png(original), draw.png(key + "-" + unit));
      }
      scores.push(
        [size, property, unit, basis, value, alternate[j].value, omission, difference].join("\t"),
      );
    }
  }
  console.log(size, group, properties.length * units.length, "metric cells restored twice");
}

for (const [width, height] of sizes)
  for (const scale of [1, 2]) {
    const size = width + "x" + height + "-" + scale;
    const dir = join(out, size);
    fs.mkdirSync(dir);
    if (reference)
      execFileSync(reference, [dir, String(width), String(height), String(scale)], {
        stdio: "inherit",
      });
    for (const group of ["alignment", "copies"] as const)
      check(dir, size, width, height, scale, group);
  }
assert.equal(scores.length - 1, 240);
assert.equal(images.length - 1, 56);
if (reference)
  fs.writeFileSync(
    join(evidence, "samples.json"),
    "{\n" +
      Object.entries(samples)
        .map(([id, row]) => "  " + JSON.stringify(id) + ": " + JSON.stringify(row))
        .join(",\n") +
      "\n}\n",
  );
else assert.deepEqual(samples, recorded);
for (const [name, rows] of Object.entries({ images, scores }))
  fs.writeFileSync(join(out, name + ".tsv"), rows.join("\n") + "\n");
