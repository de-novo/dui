// Only source facts enter a model. The SDK pictures and measured geometry are oracles.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import { batch } from "../apple-metrics/batch.mts";
import { controls, groups, scene, setting, transfer } from "./controls.mts";
import { layers, modes } from "./layers.mts";
import { panel, minimums } from "./panels.mts";
import {
  family,
  read,
  sizes,
} from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import {
  alternatives,
  effect,
  ready,
  restored,
  samePicture,
  type Node,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import { readPng, writePng } from "../../../adapters/render-gpui/scripts/png.mjs";
const [tool, out] = process.argv.slice(2);
const archive = join(out, "captures");
fs.mkdirSync(archive);
const digest = (b: Uint8Array) => createHash("sha256").update(b).digest("hex");
const forms = [
  "view\tgroup\tproperty\tform\tvariant\tvalue\tbasis\tomission\talternate\trgbaSHA256\tremovedSHA256",
];
const diagnostics = ["view\tcase\tunequalPixels\tsdkSHA256\tgpuiSHA256"];
const observations: Record<string, Record<string, number[]>> = {};
const variants = ["given", "other"] as const;
const corner = "concentricCornerMinimum";
type Draw = ReturnType<typeof batch>;
type Trees = Record<string, Node>;
type Picture = ReturnType<typeof readPng>;

function capture(
  host: string,
  dir: string,
  view: string,
  w: number,
  h: number,
  s: number,
  keys: string[],
) {
  const refs: Record<string, string> = {};
  for (let repeat = 0; repeat < 3; repeat++) {
    execFileSync(join(out, host), [dir, String(w), String(h), String(s)], { stdio: "inherit" });
    for (const key of keys) {
      const tag = view + "-" + key,
        file = join(archive, tag + ".png");
      const path = join(dir, key + ".rgba"),
        bytes = fs.readFileSync(path);
      assert.equal(bytes.length, w * h * s * s * 4);
      if (!repeat) writePng(file, w * s, h * s, bytes);
      assert.ok(bytes.equals(readPng(file).pixels), tag);
      if (host === "controls") {
        const boxes = read(join(dir, key + ".json"));
        if (!repeat) observations[tag] = boxes;
        assert.deepEqual(boxes, observations[tag]);
      }
      fs.unlinkSync(path);
      refs[key] = file;
    }
  }
  return (key: string) => readPng(refs[key]);
}
function checkBoxes(draw: Draw, key: string, boxes: Record<string, number[]>) {
  const report = draw.report(key);
  ready(report);
  assert.deepEqual(report.texts, []);
  assert.deepEqual(report.boxes.map((b) => b.id).sort(), Object.keys(boxes).sort());
  for (const { id, x, y, width, height } of report.boxes)
    assert.deepEqual([x, y, width, height], boxes[id], key + " " + id);
}
function diagnostic(view: string, key: string, a: Picture, b: Picture) {
  assert.deepEqual([a.width, a.height, a.channels], [b.width, b.height, 4]);
  let delta = 0;
  for (let i = 0; i < a.pixels.length; i += 4) {
    if (
      a.pixels[i] !== b.pixels[i] ||
      a.pixels[i + 1] !== b.pixels[i + 1] ||
      a.pixels[i + 2] !== b.pixels[i + 2] ||
      a.pixels[i + 3] !== b.pixels[i + 3]
    )
      delta++;
  }
  diagnostics.push([view, key, delta, digest(a.pixels), digest(b.pixels)].join("\t"));
  return delta;
}
function pair(
  draw: Draw,
  view: string,
  group: string,
  p: string,
  variant: (typeof variants)[number],
  form: string,
  value: unknown,
  basis: number,
) {
  const key = group + "-" + variant,
    name = key + "-" + form,
    omitted = group + "-omitted";
  const other = group + (variant === "given" ? "-other" : "-given");
  const result = draw.png(name),
    removed = draw.png(name + "-removed");
  restored(draw.report(key), draw.report(name));
  restored(draw.report(omitted), draw.report(name + "-removed"));
  samePicture(result, draw.png(key));
  samePicture(removed, draw.png(omitted));
  forms.push(
    [
      view,
      group,
      p,
      form,
      variant,
      JSON.stringify(value),
      basis,
      effect(result, removed),
      effect(result, draw.png(other)),
      digest(result.pixels),
      digest(removed.pixels),
    ].join("\t"),
  );
  if (
    (["sizes", "depth"].includes(group) && form === "inherit") ||
    (group === "tiles" && form === "length:ch")
  )
    fs.copyFileSync(
      join(out, view, name + ".png"),
      join(archive, view + "-" + name.replace(":", "-") + ".png"),
    );
}
function appkit(dir: string, view: string, w: number, h: number, s: number) {
  const draw = batch(tool, dir, w, h, s, "../apple-proof/Controls.swift");
  const trees: Trees = {};
  for (const g of groups)
    for (const [i, v] of [...variants, "omitted"].entries()) trees[g + "-" + v] = scene(g, w, h, i);
  const keys = Object.keys(trees);
  const sdk = capture("controls", dir, view, w, h, s, keys);
  for (const g of groups)
    for (const v of variants) {
      const key = g + "-" + v;
      const { root, removed } = transfer(trees[key], trees[g + "-omitted"], controls[g], "target");
      trees[key + "-inherit"] = root;
      trees[key + "-inherit-removed"] = removed;
      if (g === "sizes") {
        const fixed = structuredClone(trees[key]);
        const item = fixed.children[1];
        item.style.push(...item.children[0].style);
        trees[key + "-fixed"] = fixed;
      }
    }
  draw.render(trees);
  for (const key of keys) {
    checkBoxes(draw, key, observations[view + "-" + key]);
    samePicture(sdk(key), draw.png(key));
  }
  for (const g of groups)
    for (const [i, v] of variants.entries()) {
      pair(draw, view, g, controls[g], v, "inherit", setting(g, i).value.value, 1);
      if (g === "sizes") {
        const name = g + "-" + v + "-fixed";
        ready(draw.report(name));
        assert.ok(diagnostic(view, name, sdk(g + "-" + v), draw.png(name)) > 0);
      }
    }
}
function surfaces(dir: string, view: string, w: number, h: number, s: number) {
  const draw = batch(tool, dir, w, h, s, "../apple-proof/Surfaces.swift");
  const trees: Trees = {};
  for (const [name, n] of Object.entries(minimums))
    for (const solid of [true, false]) {
      const key = (solid ? "solid-" : "tiles-") + name;
      trees[key] = panel(w, h, solid, n);
    }
  const keys = Object.keys(trees);
  const sdk = capture("surfaces", dir, view, w, h, s, [
    ...keys,
    "glass-narrow",
    "glass-wide",
    "glass-omitted",
  ]);
  samePicture(sdk("glass-narrow"), sdk("glass-wide"));
  samePicture(sdk("glass-narrow"), sdk("glass-omitted"));
  draw.render(trees);
  for (const key of keys) {
    ready(draw.report(key));
    const delta = diagnostic(view, key, sdk(key), draw.png(key));
    if ((key.startsWith("tiles-") && !key.endsWith("-zero")) || key.endsWith("-omitted"))
      assert.equal(delta, 0, key);
    else assert.ok(delta > 0, key);
  }
  for (const v of variants) {
    const key = "tiles-" + v,
      base = trees[key],
      omitted = trees["tiles-omitted"];
    const trial: Trees = {};
    assert.deepEqual(withoutCell(base, "style." + corner + "=length:dp"), omitted);
    const { root, removed } = transfer(base, omitted, corner, "case.0.0");
    trial[key + "-inherit"] = root;
    trial[key + "-inherit-removed"] = removed;
    const list = alternatives(base, corner, draw.report(key), family);
    for (const { tree, unit, cell } of list) {
      const name = key + "-length:" + unit;
      trial[name] = tree;
      trial[name + "-removed"] = withoutCell(tree, cell);
      assert.deepEqual(trial[name + "-removed"], omitted);
    }
    draw.render(trial);
    pair(draw, view, "tiles", corner, v, "inherit", minimums[v], 1);
    for (const { unit, value, basis } of list)
      pair(draw, view, "tiles", corner, v, "length:" + unit, value, basis);
  }
}
const blends = ["view\tmode\tomission\talternate\trgbaSHA256\tremovedSHA256"];
function composite(dir: string, view: string, w: number, h: number, s: number) {
  const draw = batch(tool, dir, w, h, s, "../apple-proof/Layers.swift");
  const sdk = capture("layers", dir, view, w, h, s, modes);
  const trees = layers(w, h);
  draw.render(trees);
  const hashes = new Set<string>();
  for (const mode of modes) {
    checkBoxes(draw, mode, {
      case: [0, 0, w, h],
      group: [20, 20, 160, 120],
      blue: [32, 36, 80, 72],
      green: [80, 56, 56, 40],
      source: [64, 44, 100, 80],
      orange: [72, 52, 56, 40],
      pink: [104, 68, 56, 48],
      last: [36, 84, 130, 4],
    });
    const actual = draw.png(mode);
    samePicture(sdk(mode), actual);
    if (mode === "omitted" || mode === "normal") {
      samePicture(sdk("omitted"), actual);
      continue;
    }
    const other = mode === "xor" ? "source" : "xor",
      removed = draw.png("omitted");
    const sha = digest(actual.pixels);
    assert.ok(!hashes.has(sha), mode);
    hashes.add(sha);
    blends.push(
      [
        view,
        mode,
        effect(actual, removed),
        effect(actual, draw.png(other)),
        sha,
        digest(removed.pixels),
      ].join("\t"),
    );
    if (["plus-darker", "xor"].includes(mode))
      fs.copyFileSync(join(dir, mode + ".png"), join(archive, view + "-" + mode + "-gpui.png"));
  }
}
for (const [w, h] of sizes)
  for (const s of [1, 2]) {
    const view = w + "x" + h + "-" + s,
      dir = join(out, view);
    fs.mkdirSync(dir);
    composite(dir, view, w, h, s);
    console.log(view, "Core Graphics verified");
    appkit(dir, view, w, h, s);
    console.log(view, "AppKit verified");
    surfaces(dir, view, w, h, s);
    console.log(view, "SwiftUI verified");
    fs.rmSync(dir, { recursive: true });
  }
fs.writeFileSync(join(archive, "boxes.json"), JSON.stringify(observations, null, 2) + "\n");
fs.writeFileSync(join(out, "forms.tsv"), forms.join("\n") + "\n");
fs.writeFileSync(join(out, "diagnostics.tsv"), diagnostics.join("\n") + "\n");
fs.writeFileSync(join(out, "blends.tsv"), blends.join("\n") + "\n");
