// Run from the repo root. The two SDK executables and expand_controls live in out.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { inflateRawSync } from "node:zlib";
import { join } from "node:path";
import { render } from "../apple-arrows/render.mts";
import { readPng, writePng } from "../../../adapters/render-gpui/scripts/png.mjs";
import {
  family,
  read,
  sizes,
} from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import {
  alternatives,
  ready,
  restored,
  samePicture,
  effect,
  type Report,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import {
  cellUses,
  rewrittenModel,
  withoutCell,
} from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import { cell, property, scene, variants } from "./scenes.mts";
import { controls, sizes as controlSizes } from "./controls.mts";

const [tool, out] = process.argv.slice(2);
const archive = join(out, "captures");
fs.mkdirSync(archive, { recursive: true });
const hash = (b: Uint8Array) => createHash("sha256").update(b).digest("hex");
const sources = ["view\tcase\tsdkSHA256\tgpuiSHA256\tdifferentPixels\tsdkSide\tmodelSide\tissues"];
const boxes = ["view\tcase\tsdkSide\tmodelSide\tmodelOuterWidth\tmodelBoxYOffset"];
const forms = [
  "view\tcase\tform\tbasis\tvalue\tomissionMarks\treplacementMarks\tgpuiSHA256\tremovedSHA256",
];
type Model = ReturnType<typeof scene>;
type View = { dir: string; tag: string; w: number; h: number; s: number };
const pixels = (dir: string, k: string) => readPng(join(dir, k + ".png"));
const report = (dir: string, k: string): Report => read(join(dir, k + ".png.json"));
const controlKeys = [
  ...controlSizes.map((k) => "button-" + k),
  "scroll-omitted",
  "scroll-center",
  "scroll-end",
  ...["ltr", "rtl"].flatMap((d) =>
    ["start", "center", "end", "bottom", "omitted"].map((a) => d + "-" + a),
  ),
];

function capture({ dir, tag, w, h, s }: View, host: string, keys: string[]) {
  for (let pass = 0; pass < 3; pass++) {
    execFileSync(join(out, host), [dir, String(w), String(h), String(s)], { stdio: "inherit" });
    for (const key of keys) {
      const prefix = join(dir, key);
      const raw = inflateRawSync(fs.readFileSync(prefix + ".deflate"));
      assert.equal(raw.length, w * h * s * s * 4);
      const file = join(archive, tag + "-" + key + ".png");
      if (!pass) writePng(file, w * s, h * s, raw);
      assert.ok(raw.equals(readPng(file).pixels), key + " changes across SDK draws");
      fs.unlinkSync(prefix + ".deflate");
      if (key.startsWith("check-")) {
        const facts = read(prefix + ".json");
        assert.equal(facts.size, key.slice(6));
        assert.equal(facts.height, facts.width);
      }
    }
  }
}

function compare({ dir, tag }: View, key: string, drawn: boolean) {
  const sdk = pixels(archive, tag + "-" + key);
  const row: (string | number)[] = [tag, key, hash(sdk.pixels)];
  if (!drawn) {
    sources.push([...row, "-", "-", "-", "-", "SDK only"].join("\t"));
    return;
  }
  const gpui = pixels(dir, key),
    r = report(dir, key);
  assert.equal(r.error, undefined);
  assert.deepEqual([gpui.width, gpui.height, gpui.channels], [sdk.width, sdk.height, 4]);
  assert.deepEqual(r.unresolved, []);
  const a = Buffer.from(sdk.pixels),
    b = Buffer.from(gpui.pixels);
  let diff = 0;
  for (let i = 0; i < a.length; i += 4) if (a.readUInt32LE(i) !== b.readUInt32LE(i)) diff++;
  const side = key.startsWith("check-") ? read(join(dir, key + ".json")).height : "-";
  const height = key.startsWith("check-")
    ? r.boxes.find((box) => box.id === "case.0/0-box")?.height
    : "-";
  assert.ok(height !== undefined);
  if (side !== "-") {
    const box = r.boxes.find((b) => b.id === "case.0/0-box");
    const outer = r.boxes.find((b) => b.id === "case.0");
    assert.ok(box && outer);
    assert.deepEqual(
      [outer.x, outer.y, outer.height, box.x, box.width, height],
      [32, 40, side, 32, side, side],
    );
    // Keep the failed outer-width and mini offset controls alongside the matched sides.
    boxes.push([tag, key, side, height, outer.width, box.y - outer.y].join("\t"));
  }
  const issues = [...r.open, ...r.unrenderable];
  sources.push([...row, hash(b), diff, side, height, JSON.stringify(issues)].join("\t"));
  if (key.startsWith("tiles-")) {
    ready(r);
    samePicture(sdk, gpui);
  }
  fs.copyFileSync(join(dir, key + ".png"), join(archive, tag + "-" + key + "-gpui.png"));
}
function expand({ dir }: View, inputs: ReturnType<typeof controls>) {
  const pairs: string[] = [];
  for (const [key, input] of inputs) {
    const file = join(dir, key);
    fs.writeFileSync(file + ".source", JSON.stringify(input));
    pairs.push(file + ".source", file + ".expanded");
  }
  execFileSync(join(out, "expand"), pairs, { stdio: "inherit" });
  const expanded = new Map<string, Model>();
  for (const key of inputs.keys()) expanded.set(key, read(join(dir, key + ".expanded")));
  return expanded;
}

function variations(view: View, inputs: Map<string, Model>, label: string) {
  const { dir, tag, w, h, s } = view;
  const base = inputs.get(label)!,
    omitted = inputs.get("tiles-omitted")!;
  const root = base.components[0].root,
    ref = report(dir, label);
  const trial = new Map<string, Model>();
  const checks = new Map<string, [number | string, number | string]>();
  function add(
    form: string,
    input: Model,
    basis: number | string = "-",
    value: number | string = "-",
  ) {
    const key = label + "-" + form.replace(":", "-");
    const node = input.components[0].root;
    assert.ok(cellUses(node).has(cell + form));
    const removed = structuredClone(input);
    removed.components[0].root = withoutCell(node, cell + form);
    if (form === "inherit" || form === "token") trial.set(key + "-removed", removed);
    else assert.deepEqual(removed, omitted);
    trial.set(key, input);
    checks.set(form, [basis, value]);
  }
  for (const metric of alternatives(root, property, ref, family)) {
    const copy = structuredClone(base);
    copy.components[0].root = metric.tree;
    add("length:" + metric.unit, copy, metric.basis, metric.value);
  }
  const units =
    "px dp sp pt em rem vw vh svw svh lvw lvh dvw dvh vmin vmax cqw cqh cqi cqb cqmin cqmax";
  for (const form of [...units.split(" ").map((u) => "length:" + u), "clamp", "inherit", "token"]) {
    const change = rewrittenModel(base, cell + "length:dp", form, { width: w, height: h });
    assert.ok(change, form);
    add(form, change.model);
  }
  render(tool, dir, trial, w, h, s);
  for (const [form, [basis, value]] of checks) {
    const key = label + "-" + form.replace(":", "-");
    const removed = trial.has(key + "-removed") ? key + "-removed" : "tiles-omitted";
    const result = pixels(dir, key),
      off = pixels(dir, removed);
    restored(ref, report(dir, key));
    samePicture(result, pixels(dir, label));
    restored(report(dir, "tiles-omitted"), report(dir, removed));
    samePicture(off, pixels(dir, "tiles-omitted"));
    const other = pixels(dir, label === "tiles-given" ? "tiles-other" : "tiles-given");
    forms.push(
      [
        tag,
        label,
        form,
        basis,
        value,
        effect(result, off),
        effect(result, other),
        hash(result.pixels),
        hash(off.pixels),
      ].join("\t"),
    );
  }
}

function run(view: View) {
  const { dir, w, h, s } = view;
  fs.mkdirSync(dir, { recursive: true });
  const clips = new Map<string, Model>();
  for (const family of ["tiles", "solid"])
    for (const [name, n] of Object.entries(variants))
      clips.set(family + "-" + name, scene(w, h, family === "solid", n));
  const keys = [...clips.keys()].filter((k) => !k.endsWith("-zero"));
  capture(view, "references", [...keys, ...controlKeys]);
  render(tool, dir, clips, w, h, s);
  for (const key of keys) compare(view, key, true);
  for (const key of controlKeys) compare(view, key, false);
  for (const name of ["tiles", "solid"])
    samePicture(pixels(dir, name + "-zero"), pixels(dir, name + "-omitted"));
  {
    const inputs = controls(w, h);
    capture(view, "controls", [...inputs.keys()]);
    const direct = [...inputs.keys()];
    for (const size of ["small", "large"])
      for (const form of ["token", "inherit"]) {
        const base = inputs.get("check-" + size)!;
        const changed = rewrittenModel(base, "style.controlSize=" + size, form, {
          width: w,
          height: h,
        });
        assert.ok(changed);
        assert.ok(cellUses(changed.model.components[0].root).has("style.controlSize=" + form));
        inputs.set("check-" + size + "-" + form, changed.model);
      }
    render(tool, dir, expand(view, inputs), w, h, s);
    for (const key of direct) compare(view, key, true);
    for (const size of ["small", "large"])
      for (const form of ["token", "inherit"]) {
        const key = "check-" + size;
        const alt = key + "-" + form;
        assert.deepEqual(report(dir, alt).boxes, report(dir, key).boxes);
        samePicture(pixels(dir, alt), pixels(dir, key));
        effect(pixels(dir, alt), pixels(dir, "check-omitted"));
      }
  }
  for (const label of ["tiles-given", "tiles-other"]) variations(view, clips, label);
  console.log(view.tag, sources.length - 1, forms.length - 1);
}
for (const [w, h] of sizes)
  for (const s of [1, 2]) {
    const tag = w + "x" + h + "-" + s;
    run({ dir: join(out, tag), tag, w, h, s });
  }
for (const [key, rows] of Object.entries({ sources, forms, boxes }))
  fs.writeFileSync(join(out, key + ".tsv"), rows.join("\n") + "\n");
