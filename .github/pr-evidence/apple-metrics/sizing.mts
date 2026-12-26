// Reuse a four-edge capture only after the independent SDK measurement for
// that control matched it byte for byte. Solved boxes never enter the model.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import { join } from "node:path";
import { read, sizes } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import {
  ready,
  restored,
  samePicture,
  type Node,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { readPng, writePng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { batch } from "./batch.mts";
import { controls, tree, groups, type Inputs } from "./inputs.mts";

const [, , tool, out, reference] = process.argv;
const home = import.meta.dirname;
const stored = join(home, "sizing");
const evidence = reference ? join(out, "sizing") : stored;
if (reference) fs.mkdirSync(evidence);
type Sample = { inputs: Inputs; boxes: Record<string, number[]> };
const samples: Record<string, Sample> = reference ? {} : read(join(stored, "samples.json"));
const names = ["dimensions", "rtl-dimensions", "rtl-edges", "frame", "rtl-frame"];
const original = read(join(home, "captures", "samples.json"));
const sides = groups.alignment;

function verify(w: number, h: number, scale: number) {
  const size = w + "x" + h + "-" + scale;
  const dir = join(out, "sizing-" + size);
  fs.mkdirSync(dir);

  const draw = batch(tool, dir, w, h, scale);
  const trees: Record<string, Node> = {};
  const pictures: Record<string, string> = {};
  for (const name of names) {
    if (reference)
      execFileSync(reference, [dir, String(w), String(h), String(scale), "--sizing", name], {
        stdio: "inherit",
      });
    const physical = name.endsWith("frame");
    const keys = ["", ...sides.flatMap((_, i) => ["-" + i + "-zero", "-" + i + "-other"])];
    for (const suffix of keys) {
      const key = name + suffix,
        id = size + "-" + key;
      if (reference) samples[id] = read(join(dir, key + ".json"));
      const { inputs, boxes } = samples[id];
      assert.equal(!!inputs.rtl, name.startsWith("rtl"));
      assert.equal(!!inputs.physical, physical);
      const control = size + "-alignment" + suffix;
      if (!physical) assert.deepEqual(boxes, original[control].boxes);
      else assert.deepEqual(boxes["case.0"], inputs.physical);
      const file = physical
        ? join(evidence, size + "-" + name + ".png")
        : join(home, "captures", control + ".png");
      if (reference) {
        const raw = join(dir, key + ".rgba");
        const bytes = fs.readFileSync(raw);
        assert.equal(bytes.length, w * h * scale * scale * 4);
        if (physical && !suffix) writePng(file, w * scale, h * scale, bytes);
        else assert.ok(bytes.equals(readPng(file).pixels), id);
        fs.unlinkSync(raw);
      }
      pictures[key] = file;
      trees[key] = tree(inputs, w, h, name.endsWith("dimensions"));
    }
    for (const [i, side] of sides.entries()) {
      const property = name.startsWith("rtl") ? sides[[0, 3, 2, 1][i]] : side;
      const prefix = name + "-" + i;
      trees[prefix + "-omit"] = controls(
        trees[name],
        trees[prefix + "-zero"],
        trees[prefix + "-other"],
        property,
        [4, 6, 2, 8][i],
      );
    }
  }
  draw.render(trees);
  for (const [key, file] of Object.entries(pictures)) {
    const report = draw.report(key);
    ready(report);
    assert.equal(report.boxes.length, 2);
    for (const { id, x, y, width, height } of report.boxes)
      assert.deepEqual(
        [x, y, width, height],
        samples[size + "-" + key].boxes[id],
        size + "-" + key,
      );
    samePicture(draw.png(key), readPng(file));
    if (key.endsWith("-zero")) {
      const omitted = key.replace(/zero$/, "omit");
      restored(report, draw.report(omitted));
      samePicture(draw.png(key), draw.png(omitted));
    }
  }
  if (reference) fs.copyFileSync(join(dir, "dimensions.png"), join(evidence, size + "-after.png"));
  samePicture(draw.png("dimensions"), readPng(join(evidence, size + "-after.png")));
  console.log(size, "45 SDK sizing controls and 20 omissions matched");
}
for (const [w, h] of sizes) for (const scale of [1, 2]) verify(w, h, scale);
assert.equal(Object.keys(samples).length, 180);
if (reference)
  fs.writeFileSync(
    join(evidence, "samples.json"),
    "{\n" +
      Object.entries(samples)
        .map(([id, row]) => "  " + JSON.stringify(id) + ": " + JSON.stringify(row))
        .join(",\n") +
      "\n}\n",
  );
