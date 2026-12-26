// Revisit the original failures independently. Fixed dimensions must now match exactly.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import { join } from "node:path";
import { dp, GREEN, WHITE } from "../../../scripts/platforms/value-cases/given.mjs";
import { read, sizes } from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import { ready } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { withoutCell } from "../../../adapters/render-gpui/scripts/platform-proofs.mjs";
import { readPng, writePng } from "../../../adapters/render-gpui/scripts/png.mjs";
import { element, tree, type Fact } from "./inputs.mts";
import { batch } from "./batch.mts";

const [, , tool, out, host, swiftui] = process.argv;
const view = (name: string, value: object): Fact => ["SwiftUICore.View." + name, value];
const frame = (w: number, h: number) =>
  view("frame(width:height:alignment:)", { width: dp(w), height: dp(h) });
const background = (color: number[]) =>
  view("background(_:ignoresSafeAreaEdges:)", { "style.color": { value: color } });
const shape = (name: string, args: object) => ({ value: { api: "SwiftUICore." + name, args } });
const clip = (shape: object) => view("clipShape(_:style:)", { shape });
function corner(width: number, height: number, minimum: number) {
  const style = shape("Edge.Corner.Style.concentric(minimum:)", { minimum: dp(minimum) });
  const tile = element("case.0.0", [
    frame(48, 32),
    background(GREEN),
    clip(shape("ConcentricRectangle.init(corners:isUniform:)", { corners: style })),
  ]);
  const parent = element(
    "case.0",
    [
      view("padding(_:)", { length: dp(20) }),
      frame(88, 72),
      clip(shape("RoundedRectangle.init(cornerRadius:style:)", { cornerRadius: dp(24) })),
    ],
    [tile],
  );
  const font = view("font(_:)", {
    api: "SwiftUICore.Font.system(size:weight:design:)",
    args: { size: dp(18) },
  });
  return element("case", [frame(width, height), background(WHITE), font], [parent]);
}
const rows = ["viewport\tcase\tunequalPixels\tsdkInkBounds\tgpuiFrame"];
const stored = join(import.meta.dirname, "exceptions");
const evidence = host ? join(out, "exceptions") : stored;
if (host) fs.mkdirSync(evidence);
for (const [width, height] of sizes)
  for (const scale of [1, 2]) {
    const size = [width + "x" + height, scale].join("-");
    const dir = join(out, "negative-" + size);
    fs.mkdirSync(dir);
    const file = join(evidence, size + "-dimensions.json");
    if (host) {
      const args = [dir, String(width), String(height), String(scale)];
      execFileSync(host, [...args, "--dimensions"], { stdio: "inherit" });
      execFileSync(swiftui, args, { stdio: "inherit" });
      fs.copyFileSync(join(dir, "dimensions.json"), file);
    }
    const dimensions = read(file);
    const base = corner(width, height, 6);
    const trees = {
      dimensions: tree(dimensions.inputs, width, height, true),
      "corners-given": base,
      "corners-zero": corner(width, height, 0),
      "corners-other": corner(width, height, 12),
      "corners-omitted": withoutCell(base, "style.concentricCornerMinimum=length:dp"),
    };
    const draw = batch(tool, dir, width, height, scale);
    draw.render(trees);
    for (const key of Object.keys(trees)) {
      const report = draw.report(key);
      ready(report);
      const isSize = key === "dimensions";

      const box = report.boxes.find((b) => b.id === (isSize ? "case.0" : "case.0.0"));
      assert.ok(box);
      const actual = [box.x, box.y, box.width, box.height];
      const sdk = join(evidence, size + "-" + key + ".png");
      if (host) {
        const path = join(dir, key + ".rgba");
        const bytes = fs.readFileSync(path);
        assert.equal(bytes.length, width * height * scale * scale * 4);
        writePng(sdk, width * scale, height * scale, bytes);
        fs.unlinkSync(path);
      }
      const native = readPng(sdk),
        gpui = draw.png(key);
      for (const p of [native, gpui])
        assert.deepEqual([p.width, p.height, p.channels], [width * scale, height * scale, 4]);
      let different = 0;
      let left = native.width,
        top = native.height,
        right = 0,
        bottom = 0;
      for (let i = 0; i < native.pixels.length; i += 4) {
        const rgba = native.pixels.readUInt32LE(i);
        if (rgba !== gpui.pixels.readUInt32LE(i)) different++;
        if (rgba === 0xffffffff) continue;
        const x = (i / 4) % native.width,
          y = Math.floor(i / 4 / native.width);
        left = Math.min(left, x);
        top = Math.min(top, y);
        right = Math.max(right, x + 1);
        bottom = Math.max(bottom, y + 1);
      }
      const expected = [left, top, right - left, bottom - top].map((n) => n / scale);
      if (isSize) {
        assert.deepEqual(expected, dimensions.boxes["case.0"]);
        assert.deepEqual(actual, expected);
        assert.equal(different, 0);
      } else assert.deepEqual(expected, [20, 20, 48, 32]);
      rows.push([size, key, different, expected, actual].join("\t"));
    }
    console.log(rows.slice(-5).join("\n"));
  }
fs.writeFileSync(join(out, "exceptions.tsv"), rows.join("\n") + "\n");
