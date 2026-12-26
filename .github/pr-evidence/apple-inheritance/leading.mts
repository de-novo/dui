// A diagnostic only. A font style mapping alone cannot certify the face or the ink.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import type { FactElement } from "../../../adapters/render-gpui/scripts/style-cases.mjs";
import { batch } from "../apple-metrics/batch.mts";
import { element, type Fact } from "../apple-metrics/inputs.mts";
import { declare, textNode } from "../../../adapters/render-gpui/scripts/picture-content.mjs";
import {
  read,
  sizes,
  family,
} from "../../../adapters/render-gpui/scripts/metric-lengths/flutter.mts";
import { ready, type Node } from "../../../adapters/render-gpui/scripts/metric-lengths/proof.mts";
import { BLUE, WHITE, rect, dp } from "../../../scripts/platforms/value-cases/given.mjs";

const [tool, out] = process.argv.slice(2);
const rows = [
  "view\tstyle\tvariant\tmodelLeading\tmetricFace\tsdkChangeVsOmission\tdifferentPixels\tsdkRGBA\tgpuiRGBA",
];
const names = [
  "title",
  "title2",
  "title3",
  "largeTitle",
  "body",
  "headline",
  "subheadline",
  "caption",
  "caption2",
  "callout",
  "footnote",
];
const choices = ["standard", "tight", "loose", "omitted"];
const hash = (b: Buffer) => createHash("sha256").update(b).digest("hex");
function differences(a: Buffer, b: Buffer) {
  assert.equal(a.length, b.length);
  let n = 0;
  if (!a.equals(b))
    for (let k = 0; k < a.length; k += 4) if (a.readUInt32LE(k) !== b.readUInt32LE(k)) n++;
  return n;
}

function input(w: number, h: number, style: string, variant: string) {
  const frame = (width: number, height: number): Fact => [
    "AppKit.NSView.frame",
    rect(0, 0, width, height),
  ];
  const base = { api: "SwiftUICore.Font." + style };
  const choice =
    variant === "omitted"
      ? base
      : {
          api: "SwiftUICore.Font.leading(_:)",
          args: { self: { value: base }, leading: { value: variant } },
        };
  const child = element("case.0", [
    frame(320, 180),
    ["AppKit.NSTextField.textColor", BLUE],
    ["SwiftUICore.View.font(_:)", choice],
  ]);
  child.style.push(declare("whiteSpace", { kind: "keyword", value: "pre-wrap" }));
  const contents: FactElement["children"] = child.children;
  const line = textNode("Harbour\nLights\nAt dawn", "case.0.text");
  assert.equal(line.kind, "text");
  contents.push({ ...line, kind: line.kind });
  return element(
    "case",
    [
      frame(w, h),
      ["QuartzCore.CALayer.backgroundColor", WHITE],
      ["AppKit.NSControl.font", { familyName: { value: family }, pointSize: dp(18) }],
    ],
    [child],
  );
}

for (const [w, h] of sizes)
  for (const scale of [1, 2]) {
    const view = w + "x" + h + "-" + scale,
      dir = join(out, "leading-" + view);
    fs.mkdirSync(dir);
    const trees: Record<string, Node> = {};
    const sdk = (key: string) => fs.readFileSync(join(dir, key + ".rgba"));
    const first = new Map<string, string>();
    for (let i = 0; i < 3; i++) {
      execFileSync(join(out, "leading"), [dir, String(w), String(h), String(scale)], {
        stdio: "inherit",
      });
      for (const style of names)
        for (const variant of choices) {
          const key = style + "-" + variant;
          assert.deepEqual(read(join(dir, key + ".json")), {
            style,
            variant,
            text: "Harbour\nLights\nAt dawn",
          });
          const digest = hash(sdk(key));
          if (!i) {
            first.set(key, digest);
            trees[key] = input(w, h, style, variant);
          }
          assert.equal(digest, first.get(key));
        }
    }
    const draw = batch(tool, dir, w, h, scale, "../apple-inheritance/Leading.swift");
    draw.render(trees);
    for (const style of names) {
      const omitted = sdk(style + "-omitted");
      for (const variant of choices) {
        const key = style + "-" + variant;
        const report = draw.report(key);
        ready(report);
        const face = report.fontUnits["case.0"];
        const leading = trees[key].children[0].style.find(
          (d) => d.property === "fontLeading",
        )?.value;
        const bytes = sdk(key),
          pixels = draw.png(key).pixels;
        assert.equal(bytes.length, w * h * scale * scale * 4);
        rows.push(
          [
            view,
            style,
            variant,
            JSON.stringify(leading) ?? "-",
            face?.unavailable ?? face?.family ?? "missing",
            differences(bytes, omitted),
            differences(bytes, pixels),
            first.get(key),
            hash(pixels),
          ].join("\t"),
        );
      }
    }
    fs.rmSync(dir, { recursive: true });
    console.log(view, first.size, "SwiftUI leading comparisons");
  }
fs.writeFileSync(join(out, "leading.tsv"), rows.join("\n") + "\n");
