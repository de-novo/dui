import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { model, render } from "./render.mts";
import { readPng, rgbaPixels } from "../../../adapters/render-gpui/scripts/png.mjs";
import { marks } from "../../../adapters/render-gpui/scripts/picture-diff.mjs";
import {
  ready,
  effect,
  type Node,
  type Report,
} from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import {
  family,
  read,
  sizes,
} from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import { withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import { body, controls, tree, checkObservation, edges, direct } from "./inputs.mts";

const [tool, out, mode] = process.argv.slice(2);
const capture = mode === "capture";
const home = join(capture ? out : import.meta.dirname, "captures");
const sha = (pixels: Buffer) => createHash("sha256").update(pixels).digest("hex");
const lines = ["view\tcase\tdifferentPixels\tsdkRGBA\tgpuiRGBA\tmaxChannelDelta"];
const effects = ["view\tcase\tsdkOmission\tgpuiOmission\tsdkAlternate\tgpuiAlternate"];
const observations: Record<string, unknown> = {};
const stored = capture ? {} : read(join(home, "observations.json"));
fs.mkdirSync(home, { recursive: true });
function picture(file: string, w: number, h: number) {
  const image = readPng(file);
  assert.deepEqual([image.width, image.height], [w, h]);
  return { width: w, height: h, pixels: rgbaPixels(image), channels: 4 };
}
function compare(width: number, height: number, scale: number) {
  const view = width + "x" + height + "-" + scale;
  const dir = join(out, view);
  fs.mkdirSync(dir, { recursive: true });
  const trees: Record<string, Node> = {};
  const font = capture ? read(join(dir, "font.json")) : stored[view + "-font"];
  assert.deepEqual(font, { family, points: [18, 23] });
  observations[view + "-font"] = font;
  const margins = capture
    ? fs.readFileSync(join(dir, "margins.tsv"), "utf8")
    : stored[view + "-margins"];
  const expected = ["Left", "Right", "Top", "Bottom"].flatMap((side) =>
    ["given", "other", "omitted"].map((variant, i) =>
      [side + "-" + variant, [40, 60, 0][i] + ".0", "false", "false"].join("\t"),
    ),
  );
  assert.equal(margins, expected.join("\n") + "\n");
  observations[view + "-margins"] = margins;
  for (const c of controls()) {
    const name = view + "-" + c.key;
    const fact = capture ? read(join(dir, c.key + ".json")) : stored[name];
    checkObservation(c, fact);
    observations[name] = fact;
    if (capture) fs.copyFileSync(join(dir, c.key + "-sdk.png"), join(home, name + ".png"));
    trees[c.key] = tree(width, height, c);
  }
  render(
    tool,
    dir,
    new Map(Object.entries(trees).map(([key, root]) => [key, model(root)])),
    width,
    height,
    scale,
  );
  const sdk = (key: string) =>
    picture(join(home, view + "-" + key + ".png"), width * scale, height * scale);
  const actual = (key: string) => picture(join(dir, key + ".png"), width * scale, height * scale);
  for (const { key } of controls()) {
    const report: Report = read(join(dir, key + ".png.json"));
    ready(report);
    assert.deepEqual(
      report.boxes.map((b) => [b.id, b.x, b.y, b.width, b.height]),
      [
        ["case", 0, 0, width, height],
        ["case.0", ...body],
      ],
    );
    assert.deepEqual(report.texts, []);
    const ref = sdk(key),
      gpui = actual(key);
    let mismatch = 0,
      worst = 0;
    if (!ref.pixels.equals(gpui.pixels)) {
      for (let i = 0; i < ref.pixels.length; i += 4) {
        if (ref.pixels.readUInt32LE(i) === gpui.pixels.readUInt32LE(i)) continue;
        mismatch++;
        for (let channel = 0; channel < 4; channel++)
          worst = Math.max(worst, Math.abs(ref.pixels[i + channel] - gpui.pixels[i + channel]));
      }
    }
    if (key === "blue-diagonal") {
      assert.equal(mismatch, 24 * scale);
      assert.equal(worst, 1);
    }
    if (key.startsWith("Offset-") || key === "white-steep") {
      // Both endpoints are fixed by SDK inputs. The only mismatches
      // must touch a diagonal of the arrow, never its body or interior.
      assert.equal(mismatch, 60 * scale);
      const center =
        (106 +
          (key === "Offset-given" || key === "white-steep"
            ? 14
            : key === "Offset-other"
              ? -18
              : 0)) *
        scale;
      for (let i = 0; i < ref.pixels.length; i += 4) {
        if (ref.pixels.readUInt32LE(i) === gpui.pixels.readUInt32LE(i)) continue;
        const x = ((i / 4) % ref.width) + 0.5,
          y = Math.floor(i / 4 / ref.width) + 0.5;
        assert.ok(y >= 46 * scale && y < 64 * scale);
        assert.ok(Math.abs(18 * Math.abs(x - center) - 15 * (y - 46 * scale)) <= 16.5);
      }
    }
    if (edges.some((edge) => key.startsWith(edge + "-"))) assert.equal(mismatch, 0, key);
    else if (/^(base|rise)-(given|other)$/.test(key)) assert.equal(mismatch, 0, key);
    else assert.ok(mismatch > 0, key);
    lines.push([view, key, mismatch, sha(ref.pixels), sha(gpui.pixels), worst].join("\t"));
  }
  for (const [prefix, cell] of [
    ...edges.map((edge) => [edge, direct]),
    ["Offset", direct],
    ["base", "style.popoverArrowWidth=length:dp"],
    ["rise", "style.popoverArrowHeight=length:dp"],
    ["Width", "style.popoverArrowWidth=length:dp"],
    ["Height", "style.popoverArrowHeight=length:dp"],
  ]) {
    const given = prefix + "-given",
      other = prefix + "-other",
      omitted = prefix + "-omitted";
    for (const key of [given, other]) {
      assert.deepEqual(withoutCell(trees[key], cell), trees[omitted]);
      const count = (image: typeof sdk, other: string) =>
        marks(image(key), image(other), 24).reduce((sum: number, n: number) => sum + n, 0);
      const alt = key === given ? other : given;
      const values = [
        count(sdk, omitted),
        count(actual, omitted),
        count(sdk, alt),
        count(actual, alt),
      ];
      effects.push([view, key, ...values].join("\t"));
      if (edges.some((side) => prefix === side)) assert.ok(values.every((n) => n > 8));
    }
    if (edges.some((side) => prefix === side)) {
      assert.deepEqual(
        withoutCell(trees[omitted], "style.popoverArrowEdge=" + prefix),
        trees["edge-omitted"],
      );
      effect(actual(omitted), actual("edge-omitted"));
    }
  }
  console.log(view, "compared", Object.keys(trees).length, "direct controls");
}
for (const [w, h] of sizes) for (const scale of [1, 2]) compare(w, h, scale);
if (capture)
  fs.writeFileSync(
    join(home, "observations.json"),
    "{\n" +
      Object.entries(observations)
        .map(([name, fact]) => "  " + JSON.stringify(name) + ": " + JSON.stringify(fact))
        .join(",\n") +
      "\n}\n",
  );
else assert.deepEqual(observations, stored);
fs.writeFileSync(join(out, "direct.tsv"), lines.join("\n") + "\n");

fs.writeFileSync(join(out, "effects.tsv"), effects.join("\n") + "\n");
