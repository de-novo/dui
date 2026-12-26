// SDK measurements only verify the completed draw. The model consumes authored inputs.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import { render } from "../apple-arrows/render.mts";
import { overlay, safe, sides, settings, placements } from "./scenes.mts";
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
  type Report,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { readPng, writePng } from "../../../adapters/render-gpui/scripts/png.mjs";
import {
  cellUses,
  rewrittenModel,
  withoutCell,
} from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
const [tool, out] = process.argv.slice(2);
const current = process.argv[4] === "--current";
const captures = join(out, "captures");
fs.mkdirSync(captures);
const hash = (b: Uint8Array) => createHash("sha256").update(b).digest("hex");
type Model = ReturnType<typeof overlay>;
type View = { w: number; h: number; s: number; rtl: boolean; tag: string; dir: string };
const sources = ["view\tcase\tunequalPixels\tsdkSHA256\tgpuiSHA256\tsdkPanel\tgpuiPanel"];
const effects = ["view\tcase\tform\tomission\talternate\trgbaSHA256\tremovedSHA256"];
const metrics = ["view\tcase\tunit\tamount\tbasis\tvalue\trgbaSHA256\tremovedSHA256"];
const name = (word: string) => word.replace(" ", "-");
const labels = ["given", "other", "omitted"];
function scenes({ w, h, rtl }: View, swift: boolean) {
  const inputs = new Map<string, Model>();
  if (swift) {
    for (const word of settings) inputs.set("safe-" + name(word), safe(w, h, rtl, word));
  } else {
    for (const word of placements) inputs.set("place-" + word, overlay(w, h, rtl, word));
    for (const side of sides)
      for (const [i, n] of [40, 60, undefined].entries()) {
        const placement = ["Top", "Bottom"].includes(side) ? "right" : "bottom";
        inputs.set(side + "-" + labels[i], overlay(w, h, rtl, placement, side, n));
      }
  }
  return inputs;
}
function capture(view: View, swift: boolean, keys: string[]) {
  const { w, h, s, dir, rtl, tag } = view;
  const lang = rtl ? "rtl" : "ltr";
  for (let pass = 0; pass < 3; pass++) {
    execFileSync(
      join(out, swift ? "safe" : "overlay"),
      [dir, String(w), String(h), String(s), lang],
      { stdio: "inherit" },
    );
    for (const key of keys) {
      const prefix = join(dir, lang + "-" + key);
      const file = join(captures, tag + "-" + key + ".png");
      const bytes = fs.readFileSync(prefix + ".rgba");
      assert.equal(bytes.length, w * h * s * s * 4);
      if (!pass) writePng(file, w * s, h * s, bytes);
      assert.ok(bytes.equals(readPng(file).pixels), key);
      fs.unlinkSync(prefix + ".rgba");
      if (!swift) {
        assert.deepEqual(
          read(prefix + ".fonts"),
          [18, 23].map((pointSize) => ({ familyName: family, pointSize })),
        );
        const boxes = read(prefix + ".json");
        const frozen = join(dir, key + ".frames");
        if (!pass) fs.copyFileSync(prefix + ".json", frozen);
        assert.deepEqual(read(frozen), boxes);
      }
    }
  }
}
function inspect(view: View, key: string, swift: boolean) {
  const { w, h, s, tag, dir, rtl } = view;
  const report: Report = read(join(dir, key + ".png.json"));
  ready(report);
  assert.deepEqual(report.texts, []);
  const sdk = readPng(join(captures, tag + "-" + key + ".png")),
    draw = readPng(join(dir, key + ".png"));
  assert.deepEqual(
    [sdk.width, sdk.height, sdk.channels, draw.width, draw.height, draw.channels],
    [w * s, h * s, 4, w * s, h * s, 4],
  );
  let l = w * s,
    t = h * s,
    r = 0,
    b = 0,
    delta = 0,
    ink = 0;
  const a = Buffer.from(sdk.pixels),
    d = Buffer.from(draw.pixels);
  for (let i = 0; i < a.length; i += 4) {
    if (a.readUInt32LE(i) !== d.readUInt32LE(i)) delta++;
    if (swift && a[i + 2] === 224) {
      const x = (i / 4) % sdk.width,
        y = Math.floor(i / 4 / sdk.width);
      l = Math.min(l, x);
      t = Math.min(t, y);
      r = Math.max(r, x + 1);
      b = Math.max(b, y + 1);
      ink++;
    }
  }
  const boxes = swift
    ? { case: [0, 0, w, h], panel: [l / s, t / s, (r - l) / s, (b - t) / s] }
    : read(join(dir, key + ".frames"));
  if (swift) assert.ok(ink > 0 && ink === (r - l) * (b - t));
  const panel = report.boxes.find((o) => o.id === "panel")!;
  const frame = [panel.x, panel.y, panel.width, panel.height];
  const reversed = rtl && (key === "safe-start" || key === "safe-end");
  assert.deepEqual(report.boxes.map((o) => o.id).sort(), Object.keys(boxes).sort());
  for (const o of report.boxes)
    if (current || !reversed || o.id !== "panel")
      assert.deepEqual([o.x, o.y, o.width, o.height], boxes[o.id], tag + key);
  if (reversed) {
    if (current) {
      // The previous eight mismatches remain archived. The direction run
      // checks their replacements against omission and the opposite edge.
      samePicture(draw, sdk);
      return;
    }
    assert.ok(delta > 0);
    const opposite = key === "safe-start" ? "safe-end" : "safe-start";
    samePicture(draw, readPng(join(captures, tag + "-" + opposite + ".png")));
    fs.copyFileSync(join(dir, key + ".png"), join(captures, tag + "-" + key + "-gpui.png"));
  } else samePicture(draw, sdk);
  sources.push(
    [tag, key, delta, hash(a), hash(d), boxes.panel.join(","), frame.join(",")].join("\t"),
  );
}
function direct(view: View, inputs: Map<string, Model>, key: string, cell: string, other: string) {
  const { tag, dir } = view;
  const omit = key.split("-")[0] + "-omitted";
  const root = inputs.get(key)!.components[0].root;
  assert.ok(cellUses(root).has(cell), cell);
  assert.deepEqual(withoutCell(root, cell), inputs.get(omit)!.components[0].root);
  const get = (k: string) => readPng(join(dir, k + ".png"));
  const result = get(key),
    removed = get(omit);
  effects.push(
    [
      tag,
      key,
      cell,
      effect(result, removed),
      effect(result, get(other)),
      hash(result.pixels),
      hash(removed.pixels),
    ].join("\t"),
  );
  if (["place-start", "place-end", "safe-top", "safe-bottom"].includes(key))
    fs.copyFileSync(join(dir, key + ".png"), join(captures, tag + "-" + key + "-gpui.png"));
}
function safeForms(view: View, inputs: Map<string, Model>) {
  const { tag, w, h, s, dir } = view;
  const trial = new Map<string, Model>();
  const cases = ["top", "bottom"];
  for (const word of settings) {
    const key = "safe-" + name(word);
    if (["auto", "keyboard", "omitted"].includes(word)) {
      samePicture(readPng(join(dir, key + ".png")), readPng(join(dir, "safe-omitted.png")));
      continue;
    }
    if (view.rtl && (word === "start" || word === "end")) continue;
    direct(
      view,
      inputs,
      key,
      "style.safeAreaInsets=" + word,
      word === "top" ? "safe-bottom" : "safe-top",
    );
  }
  for (const word of cases)
    for (const form of ["token", "inherit"]) {
      const base = inputs.get("safe-" + word)!;
      assert.ok("environment" in base);
      const change = rewrittenModel(base, "style.safeAreaInsets=" + word, form, {
        width: w,
        height: h,
      })!;
      const input = change.model,
        root = input.components[0].root;
      assert.deepEqual(input.environment, base.environment);
      const cell = "style.safeAreaInsets=" + form;
      assert.ok(cellUses(root).has(cell));
      const removed = structuredClone(input);
      removed.components[0].root = withoutCell(root, cell);
      const omitted = inputs.get("safe-omitted")!.components[0].root;
      assert.deepEqual(
        withoutCell(removed.components[0].root, "style.safeAreaInsets=" + word),
        omitted,
      );
      trial.set(word + "-" + form, input);
      trial.set(word + "-" + form + "-removed", removed);
    }
  render(tool, dir, trial, w, h, s);
  for (const word of cases)
    for (const form of ["token", "inherit"]) {
      const key = word + "-" + form;
      compare(dir, key, "safe-" + word);
      compare(dir, key + "-removed", "safe-omitted");
      const get = (k: string) => readPng(join(dir, k + ".png"));
      const result = get(key),
        removed = get(key + "-removed");
      effects.push(
        [
          tag,
          "safe-" + word,
          "style.safeAreaInsets=" + form,
          effect(result, removed),
          effect(result, get("safe-" + (word === "top" ? "bottom" : "top"))),
          hash(result.pixels),
          hash(removed.pixels),
        ].join("\t"),
      );
    }
}
function compare(dir: string, key: string, ref: string) {
  restored(read(join(dir, ref + ".png.json")), read(join(dir, key + ".png.json")));
  samePicture(readPng(join(dir, ref + ".png")), readPng(join(dir, key + ".png")));
}
function margin(view: View, inputs: Map<string, Model>, side: string) {
  const { w, h, s, tag, dir } = view;
  const property = "placementMargin" + side;
  const trial = new Map<string, Model>();
  const list = [];
  for (const [i, v] of ["given", "other"].entries()) {
    const ref = side + "-" + v;
    const base = inputs.get(ref)!;
    direct(view, inputs, ref, "style." + property + "=length:dp", side + "-" + labels[1 - i]);
    const report = read(join(dir, ref + ".png.json"));
    for (const { tree, unit, value, basis, cell } of alternatives(
      base.components[0].root,
      property,
      report,
      family,
    )) {
      const key = ref + "-" + unit;
      assert.deepEqual(withoutCell(tree, cell), inputs.get(side + "-omitted")!.components[0].root);
      const input = structuredClone(base);
      input.components[0].root = tree;
      trial.set(key, input);
      list.push({ ref, key, unit, value, basis, amount: [40, 60][i] });
    }
  }
  render(tool, dir, trial, w, h, s);
  const removed = hash(readPng(join(dir, side + "-omitted.png")).pixels);
  for (const { ref, key, unit, value, basis, amount } of list) {
    compare(dir, key, ref);
    const image = hash(readPng(join(dir, key + ".png")).pixels);
    metrics.push([tag, ref, unit, amount, basis, value, image, removed].join("\t"));
    if (side === "Left" && unit === "ch")
      fs.copyFileSync(join(dir, key + ".png"), join(captures, tag + "-" + key + ".png"));
  }
}
function check(view: View, swift: boolean) {
  const { w, h, s, dir, tag } = view;
  fs.mkdirSync(dir);
  const inputs = scenes(view, swift);
  capture(view, swift, [...inputs.keys()]);
  render(tool, dir, inputs, w, h, s);
  for (const key of inputs.keys()) inspect(view, key, swift);
  if (swift) safeForms(view, inputs);
  else {
    samePicture(readPng(join(dir, "place-auto.png")), readPng(join(dir, "place-omitted.png")));
    for (const placement of ["start", "end", "over", "bottom"])
      direct(
        view,
        inputs,
        "place-" + placement,
        "style.anchorPlacement=" + placement,
        placement === "start" ? "place-end" : "place-start",
      );
    for (const side of sides) margin(view, inputs, side);
  }
  fs.rmSync(dir, { recursive: true });
  console.log(tag, swift ? "safe area" : "overlay", inputs.size, "SDK images x3");
}
for (const [w, h] of sizes)
  for (const s of [1, 2])
    for (const rtl of [false, true]) {
      const tag = w + "x" + h + "-" + s + "-" + (rtl ? "rtl" : "ltr");
      for (const swift of [true, false]) check({ w, h, s, rtl, tag, dir: join(out, tag) }, swift);
    }
for (const [name, rows] of Object.entries({ sources, effects, metrics }))
  fs.writeFileSync(join(out, name + ".tsv"), rows.join("\n") + "\n");
