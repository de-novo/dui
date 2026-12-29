// Fresh offscreen SDK and GPUI comparisons. Never use host output to build a model.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import { inflateRawSync } from "node:zlib";
import { inputs, leading, lengths, variants } from "./scenes.mts";
import { readPng, writePng } from "../../../adapters/render-gpui/scripts/png.mjs";
import {
  family,
  read,
  sizes,
} from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import {
  ready,
  restored,
  effect,
  samePicture,
  units,
  type Report,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { cellUses, withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
const [tool, out] = process.argv.slice(2);
const archive = join(out, "captures");
fs.mkdirSync(archive, { recursive: true });
const sha = (a: Uint8Array) => createHash("sha256").update(a).digest("hex");
type View = { tag: string; w: number; h: number; s: number; dir: string };
const load = (dir: string, k: string) => readPng(join(dir, k + ".png"));
const report = (dir: string, k: string): Report => read(join(dir, k + ".png.json"));
const sources = ["view\tcase\tunequalPixels\tbaselineYs\tsdkSHA256\tgpuiSHA256"];
const scores = ["view\tcase\tunit\tbasis\tamount\tremoved\treplaced\tgpuiSHA256\tomittedSHA256"];
const glasses = ["glass-red", "glass-blue", "glass-plain", "glass-omitted"];

function capture({ tag, w, h, s, dir }: View, name: string, keys: string[]) {
  for (let pass = 0; pass < 3; pass++) {
    execFileSync(join(out, name), [dir, String(w), String(h), String(s)], { stdio: "inherit" });
    for (const key of keys) {
      const raw = inflateRawSync(fs.readFileSync(join(dir, key + ".deflate")));
      assert.equal(raw.length, w * h * s * s * 4);
      const file = join(archive, tag + "-" + key + ".png");
      if (!pass) writePng(file, w * s, h * s, raw);
      assert.ok(raw.equals(readPng(file).pixels), key);
    }
  }
}
function render({ dir, w, h, s }: View, models: ReturnType<typeof inputs>) {
  const files: string[] = [];
  for (const [key, m] of models) {
    const path = join(dir, key);
    fs.writeFileSync(path + ".model", JSON.stringify(m));
    files.push([path + ".model", path + ".png", w, h, s, 1].join("\t"));
  }
  const list = join(dir, "draw.tsv");
  fs.writeFileSync(list, files.join("\n") + "\n");
  execFileSync(tool, [list], {
    stdio: "inherit",
    env: {
      ...process.env,
      DUI_DRAW_FONTS: "adapters/render-gpui/fonts",
      DUI_DRAW_FONT_UNITS: "1",
      DUI_DRAW_BOXES: "1",
    },
  });
}

function direct({ dir, tag }: View, keys: string[]) {
  for (const k of glasses)
    samePicture(load(archive, tag + "-" + k), load(archive, tag + "-glass-omitted"));
  for (const key of [...keys, ...glasses]) {
    const sdk = load(archive, tag + "-" + key);
    if (glasses.includes(key)) {
      sources.push([tag, key, "-", "-", sha(sdk.pixels), "-"].join("\t"));
      continue;
    }
    const got = load(dir, key);
    const actual = report(dir, key);
    ready(actual);
    assert.deepEqual([got.width, got.height, got.channels], [sdk.width, sdk.height, 4]);
    const a = Buffer.from(sdk.pixels),
      b = Buffer.from(got.pixels);
    let diff = 0;
    for (let i = 0; i < a.length; i += 4) if (a.readUInt32LE(i) !== b.readUInt32LE(i)) diff++;
    const facts = read(join(dir, key + ".json"));
    sources.push([tag, key, diff, facts.baselines?.join(",") ?? "-", sha(a), sha(b)].join("\t"));
    fs.copyFileSync(join(dir, key + ".png"), join(archive, tag + "-" + key + "-gpui.png"));
    if (key.startsWith("lines-")) {
      const label = actual.boxes.find((b) => b.id === "label");
      assert.ok(label && "textLines" in label && Array.isArray(label.textLines));
      assert.deepEqual(
        label.textLines.map((line) => line.baseline),
        facts.baselines,
      );
      samePicture(sdk, got);
    } else {
      const frames = actual.boxes
        .filter((b) => b.id.startsWith("row."))
        .map((b) => [b.x - 32, b.y - 40, b.width, b.height]);
      assert.deepEqual(frames, facts.frames);
      if (key === "rows-omitted") samePicture(sdk, got);
      else assert.ok(diff > 0, "review previously failed stripe comparison");
    }
  }
}

function metrics(view: View, models: ReturnType<typeof inputs>) {
  const { dir, tag } = view;
  const omitted = models.get("lines-omitted")!;
  const off = load(dir, "lines-omitted");
  const reference = report(dir, "lines-omitted");
  const local = reference.fontUnits.label,
    root = reference.fontUnits.case;
  assert.ok(local && root && !("unavailable" in local) && !("unavailable" in root));
  assert.deepEqual([local.family, local.size, root.family, root.size], [family, 23, family, 18]);
  const first = read(join(dir, "lines-omitted.json"));
  assert.equal(first.leading, 0);
  assert.equal(first.baselines.length, 3);
  for (const choice of ["given", "other"]) {
    const ink = load(dir, "rows-" + choice);
    effect(ink, load(dir, "rows-omitted"));
    effect(ink, load(dir, choice === "given" ? "rows-other" : "rows-given"));
  }
  assert.notEqual(local.ic, root.ic);
  const trial: ReturnType<typeof inputs> = new Map();
  for (const i of [0, 1]) {
    const k = "lines-" + variants[i],
      n = lengths[i]!;
    const baseline = read(join(dir, k + ".json"));
    assert.equal(baseline.face, "DroidSansFallback");
    assert.equal(baseline.size, 23);
    assert.deepEqual(
      baseline.baselines,
      first.baselines.map((y: number, j: number) => y + j * n),
    );
    const original = report(dir, k);
    assert.deepEqual(original.fontUnits, reference.fontUnits);
    for (const unit of units) {
      const basis = local[unit];
      assert.ok(basis > 0 && Number.isFinite(basis));
      if (unit.startsWith("r"))
        assert.equal(basis, root[unit.slice(1) as "ch" | "ex" | "cap" | "ic" | "lh"]);
      const copy = structuredClone(models.get(k)!);
      const node = copy.components[0].root;
      const writes = node.children[0].style.filter((d) => d.property === "fontLeading");
      assert.equal(writes.length, 1);
      assert.deepEqual(writes[0].value, { kind: "length", unit: "dp", value: n });
      writes[0].value = { kind: "length", unit, value: n / basis };
      const form = leading.replace(":dp", ":" + unit);
      assert.ok(cellUses(node).has(form));
      assert.deepEqual(withoutCell(node, form), omitted.components[0].root);
      trial.set(k + "-" + unit, copy);
    }
  }
  assert.equal(trial.size, 20);
  // A root-relative amount computed with the local face must not restore the picture.
  const wrong = structuredClone(trial.get("lines-other-ric")!);
  const target = wrong.components[0].root.children[0].style.find(
    (d) => d.property === "fontLeading",
  );
  assert.ok(target && target.value.unit === "ric");
  target.value.value = lengths[1]! / local.ic;
  trial.set("wrong-face", wrong);
  render(view, trial);
  ready(report(dir, "wrong-face"));
  effect(load(dir, "wrong-face"), load(dir, "lines-other"));
  for (const i of [0, 1]) {
    const k = "lines-" + variants[i],
      other = load(dir, "lines-" + variants[1 - i]);
    for (const unit of units) {
      const key = k + "-" + unit,
        picture = load(dir, key);
      restored(report(dir, k), report(dir, key));
      samePicture(load(dir, k), picture);
      scores.push(
        [
          tag,
          k,
          unit,
          local[unit],
          lengths[i]! / local[unit],
          effect(picture, off),
          effect(picture, other),
          sha(picture.pixels),
          sha(off.pixels),
        ].join("\t"),
      );
    }
  }
}
for (const [w, h] of sizes)
  for (const s of [1, 2]) {
    const tag = w + "x" + h + "-" + s,
      dir = join(out, tag);
    const view = { tag, dir, w, h, s },
      models = inputs(w, h);
    fs.mkdirSync(dir, { recursive: true });
    capture(view, "lines", [...models.keys()]);
    capture(view, "glass", glasses);
    render(view, models);
    direct(view, [...models.keys()]);
    metrics(view, models);
    console.log(tag, sources.length - 1, scores.length - 1);
  }
for (const [name, rows] of Object.entries({ sources, scores }))
  fs.writeFileSync(join(out, name + ".tsv"), rows.join("\n") + "\n");
