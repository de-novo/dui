// Each trial gives the parent one value and the children only "inherit".
// Remove just the child declarations, leaving the parent in place.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import { batch } from "../apple-metrics/batch.mts";
import { tree, controls, groups, model } from "../apple-metrics/inputs.mts";
import {
  ready,
  restored,
  effect,
  samePicture,
  type Node,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { read, sizes } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import {
  cellUses,
  rewrittenModel,
  withoutCell,
} from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import { readPng, writePng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { placement, properties, settings, variants } from "./placement.mts";

const [tool, out] = process.argv.slice(2);
const archive = join(import.meta.dirname, "../apple-metrics");
const originals = read(join(archive, "captures/samples.json"));
const sizing = read(join(archive, "sizing/samples.json"));
const scores = [
  "view\tgroup\tproperty\tvariant\tvalue\tomission\talternate\trgbaSHA256\tremovedSHA256",
];
const samples: Record<string, unknown> = {};
const captures = join(out, "captures");
fs.mkdirSync(captures);
const digest = (b: Uint8Array) => createHash("sha256").update(b).digest("hex");
type Test = { property: string; given: string; other: string; omitted: string; cell: string };
type Trees = Record<string, Node>;
const modes = ["alignment", "dimensions", "rtl-edges", "rtl-dimensions", "frame", "rtl-frame"];

function cases(group: string, width: number, height: number, view: string) {
  const trees: Trees = {},
    tests: Test[] = [];
  if (group === "placement") {
    for (const property of properties) {
      for (const [i, variant] of variants.entries())
        trees[property + "-" + variant] = placement(width, height, property, i);
      tests.push({
        property,
        given: property + "-given",
        other: property + "-other",
        omitted: property + "-omitted",
        cell: "style." + property + "=" + (property === "edgeConstraint" ? "text" : "number"),
      });
    }
  } else {
    const original = group === "alignment" ? originals : sizing;
    const base = original[view + "-" + group].inputs;
    const make = (k: string) =>
      tree(original[view + "-" + k].inputs, width, height, group.endsWith("dimensions"));
    trees[group] = make(group);
    for (const [i, side] of groups.alignment.entries()) {
      const property = group.startsWith("rtl") ? groups.alignment[[0, 3, 2, 1][i]] : side;
      const prefix = group + "-" + i,
        other = prefix + "-other",
        omitted = prefix + "-zero";
      trees[other] = make(other);
      trees[omitted] = controls(
        trees[group],
        make(omitted),
        trees[other],
        property,
        base.alignment.insets[i],
      );
      tests.push({
        property,
        given: group,
        other,
        omitted,
        cell: "style." + property + "=length:dp",
      });
    }
  }
  return { trees, tests };
}

function capture(
  group: string,
  dir: string,
  w: number,
  h: number,
  s: number,
  view: string,
  keys: string[],
) {
  const place = group === "placement",
    physical = group.endsWith("frame");
  const args = [dir, String(w), String(h), String(s)];
  if (!place) args.push("--sizing", group);
  const refs = new Map<string, { boxes: Record<string, number[]>; file: string }>();
  for (let repeat = 0; repeat < 3; repeat++) {
    execFileSync(join(out, place ? "placement" : "alignment"), args, { stdio: "inherit" });
    for (const key of keys) {
      const sample = read(join(dir, key + ".json"));
      const tag = view + "-" + key;
      const raw = join(dir, key + ".rgba");
      const bytes = fs.readFileSync(raw);
      assert.equal(bytes.length, w * h * s * s * 4);
      const file = place
        ? join(captures, tag + ".png")
        : physical
          ? join(archive, "sizing", view + "-" + group + ".png")
          : join(archive, "captures", view + "-alignment" + key.slice(group.length) + ".png");
      if (place) {
        const property = properties.find((p) => key.startsWith(p + "-"));
        assert.ok(property);
        const index = variants.findIndex((v) => key === property + "-" + v);
        assert.ok(index >= 0);
        const priority = settings[property][index];
        assert.deepEqual(
          sample.priority,
          property === "edgeConstraint" ? [] : [priority, priority],
        );
        if (!repeat) {
          samples[tag] = sample;
          writePng(file, w * s, h * s, bytes);
        }
        assert.deepEqual(sample, samples[tag]);
      } else assert.deepEqual(sample, (group === "alignment" ? originals : sizing)[tag]);
      assert.ok(bytes.equals(readPng(file).pixels), tag);
      refs.set(key, { boxes: sample.boxes, file });
      fs.unlinkSync(raw);
    }
  }
  return refs;
}

function inherit(test: Test, trees: Trees, width: number, height: number) {
  const { property, cell, omitted } = test;
  const inherited = "style." + property + "=inherit";
  const values = [];
  for (const variant of ["given", "other"] as const) {
    const base = trees[test[variant]];
    assert.deepEqual(withoutCell(base, cell), trees[omitted]);
    const change = rewrittenModel(model(base), cell, "inherit", { width, height });
    assert.ok(change);
    const root = change.model.components[0].root;
    const from = root.style.filter((d) => d.property === property);
    assert.equal(from.length, base.children.length);
    for (const d of from) assert.deepEqual(d.value, change.original);
    root.style = [...root.style.filter((d) => d.property !== property), from[0]];
    for (const child of root.children) assert.ok(cellUses(child).has(inherited));
    const removed = withoutCell(root, inherited);
    assert.deepEqual(withoutCell(removed, cell), trees[omitted]);
    const name = property + "-" + variant + "-inherit";
    trees[name] = root;
    trees[name + "-removed"] = removed;
    values.push(change.original.value);
  }
  assert.notDeepEqual(values[0], values[1]);
  return values;
}

function verify(group: string, w: number, h: number, s: number) {
  const view = w + "x" + h + "-" + s,
    dir = join(out, view + "-" + group);
  fs.mkdirSync(dir);
  const { trees, tests } = cases(group, w, h, view);
  const refs = capture(group, dir, w, h, s, view, Object.keys(trees));
  const values = tests.map((test) => inherit(test, trees, w, h));
  const draw = batch(
    tool,
    dir,
    w,
    h,
    s,
    group === "placement" ? "../apple-inheritance/Placement.swift" : "reference.swift",
  );
  draw.render(trees);
  for (const [key, { boxes, file }] of refs) {
    const report = draw.report(key);
    ready(report);
    assert.deepEqual(report.texts, []);
    assert.equal(report.boxes.length, Object.keys(boxes).length);
    for (const { id, x, y, width, height } of report.boxes)
      assert.deepEqual([x, y, width, height], boxes[id], view + " " + key + " " + id);
    samePicture(draw.png(key), readPng(file));
  }
  for (const [i, test] of tests.entries()) {
    for (const [j, variant] of (["given", "other"] as const).entries()) {
      const key = test[variant],
        name = test.property + "-" + variant + "-inherit";
      const other = variant === "given" ? test.other : test.given;
      const original = draw.png(key),
        omitted = draw.png(test.omitted),
        alternate = draw.png(other);
      const inherited = draw.png(name),
        removed = draw.png(name + "-removed");
      restored(draw.report(key), draw.report(name));
      restored(draw.report(test.omitted), draw.report(name + "-removed"));
      samePicture(original, inherited);
      samePicture(omitted, removed);
      const physical = group.endsWith("frame");
      if (physical) {
        samePicture(inherited, removed);
        samePicture(inherited, alternate);
      }
      scores.push(
        [
          view,
          group,
          test.property,
          variant,
          JSON.stringify(values[i][j]),
          physical ? 0 : effect(inherited, removed),
          physical ? 0 : effect(inherited, alternate),
          digest(inherited.pixels),
          digest(removed.pixels),
        ].join("\t"),
      );
      if (group === "placement" && test.property === "contentResistanceX") {
        fs.copyFileSync(
          join(dir, name + ".png"),
          join(captures, view + "-inherit-" + variant + ".png"),
        );
        if (!j)
          fs.copyFileSync(join(dir, name + "-removed.png"), join(captures, view + "-removed.png"));
      }
    }
  }
  fs.rmSync(dir, { recursive: true });
  console.log(
    view,
    group,
    refs.size,
    "SDK pictures x3 and",
    tests.length * 2,
    "inheritance and removal pairs verified",
  );
}
for (const [w, h] of sizes)
  for (const scale of [1, 2])
    for (const group of ["placement", ...modes]) verify(group, w, h, scale);
fs.writeFileSync(join(out, "scores.tsv"), scores.join("\n") + "\n");
fs.writeFileSync(
  join(captures, "boxes.json"),
  "{\n" +
    Object.entries(samples)
      .map(([name, row]) => "  " + JSON.stringify(name) + ": " + JSON.stringify(row))
      .join(",\n") +
    "\n}\n",
);
