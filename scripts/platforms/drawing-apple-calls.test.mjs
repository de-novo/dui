// Text that an application of Apple's platforms draws piece by piece, and pictures it draws into:
// scripts/platforms/drawing-measures.mjs records that UIKit and SwiftUI draw the same pixels from
// the facts as by themselves; here they become commands.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { bitmapAsset, bitmapPixels } from "./bitmap-pictures.mjs";
import { convertDrawing } from "./drawing.mjs";

const measured = (name) => JSON.parse(readFileSync(new URL(`../../rules/controls/measured/${name}-drawing.v1.json`, import.meta.url), "utf8")).measured;
const draw = (path, value, platform = "iOS") => convertDrawing([{ platform, path, value }], { width: 200, height: 120 }).commands;
const GLYPHS = "UIKit.NSLayoutManager.drawGlyphs(forGlyphRange:at:)";
const RENDERER = "SwiftUICore.View.textRenderer(_:)";

test("the glyphs of TextKit stand where the layout manager has them", () => {
  const { rows } = measured("textkit");
  for (const { name, off, value } of rows) {
    assert.equal(off, 0, name);
    const commands = draw(GLYPHS, value);
    const { boxes, runs, pictures, lines } = value;
    assert.deepEqual(commands.map(({ op }) => op), [...boxes.map(() => "fill"), ...runs.map(() => "text"), ...pictures.map(() => "image"), ...lines.map(() => "fill")], name);
    assert.deepEqual(commands.filter(({ op }) => op === "text").map(({ text, x, y }) => ({ text, x, y })), runs.map(({ text, x, y }) => ({ text, x, y })), name);
    assert.ok(commands.slice(0, boxes.length).every(({ paint }) => paint.antialias === false), "a background ends at whole pixels");
  }
  const changes = Object.fromEntries(rows.map((row) => [row.name, row.changes]));
  for (const name of ["setDrawsOutsideLineFragment", "setExtraLineFragmentRect"]) assert.equal(changes[name], 0, `${name} draws nothing else`);
  for (const name of ["setLocation", "setLineFragmentRect", "setNotShownAttribute", "setGlyphs", "setAttachmentSize", "showCGGlyphs"]) assert.ok(changes[name] > 0, name);
  assert.match(draw(GLYPHS, {})[0].reason, /The places of the glyphs were not recorded/i);
});

test("a text renderer draws the runs that it is given", () => {
  const { rows, displayPadding } = measured("text-renderer");
  for (const platform of ["iOS", "macOS"])
    for (const { name, off, facts } of rows) {
      assert.equal(off, 0, name);
      const commands = draw(RENDERER, { facts: facts.map((fact) => ({ platform, ...fact })) }, platform);
      assert.ok(!commands.some(({ op }) => op === "unsupported"), JSON.stringify(commands.find(({ op }) => op === "unsupported")));
      assert.deepEqual(commands.filter(({ op }) => op === "text").map(({ text }) => text), ["Some words", "and more ", "here"], name);
    }
  const [first, ...others] = displayPadding.map(({ padding: _padding, ...ink }) => ink);
  for (const ink of others) assert.deepEqual(ink, first, "the padding changes nothing that shows");
  assert.match(draw(RENDERER, {})[0].reason, /the calls inside it were not recorded/);
});

test("a picture that the application makes has the pixels of its context", () => {
  const facts = [{ platform: "iOS", path: "UIKit.UIRectFill(_:)", value: { rect: { left: 5.3, top: 10.3, right: 36.3, bottom: 11.7 }, paint: { color: "#0000ff80" } } }];
  for (const { name, scale, size: [width, height], off } of measured("images").rows) {
    assert.equal(off, 0, name);
    const [{ op, image }] = draw("UIKit.UIImage.draw(at:)", { point: { x: 0, y: 0 }, drawing: { facts, width, height, pixelsPerUnit: scale } });
    assert.deepEqual([op, image.kind, image.pixelsPerUnit, image.drawing.commands.length], ["image", "drawing", scale, 2], name);
  }
  assert.match(draw("UIKit.UIImage.draw(at:)", { point: { x: 0, y: 0 } })[0].reason, /the picture was not recorded/);
});

const near = (one, other, most, name) => assert.ok(one.every((value, index) => Math.abs(value - other[index]) <= most), `${name}: ${one}, not ${other}`);

test("the bytes of a bitmap are the pixels that AppKit draws", () => {
  const { bitmaps, opensEncapsulatedPostScript } = measured("pictures");
  for (const { name, bitmap, shown } of bitmaps) {
    const pixels = bitmapPixels(bitmap);
    if (name === "calibrated") {
      assert.match(pixels, /need its profile/);
      continue;
    }
    const multiplied = [...pixels].map((value, index) => (index % 4 === 3 ? value : (value * pixels[index - (index % 4) + 3]) / 255));
    near(multiplied, shown, 1, name);
    const { asset, bytes } = bitmapAsset(bitmap);
    assert.match(asset, /^asset-[0-9a-f]{64}\.png$/);
    assert.equal(bytes.toString("latin1", 1, 4), "PNG");
  }
  assert.equal(bitmapPixels({ ...bitmaps[0].bitmap, data: "" }), "the bytes of the bitmap were not recorded");
  assert.equal(opensEncapsulatedPostScript, false, "macOS 26 opens no EPS file, so none is drawn");
});

const linear = (value) => (value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4);
const encoded = (value) => (value <= 0.0031308 ? value * 12.92 : 1.055 * value ** (1 / 2.4) - 0.055);

test("a gray layer keeps the light of its colors", () => {
  const { colors, ...formats } = measured("pictures").contentsFormats;
  const fill = { platform: "iOS", path: "UIKit.UIRectFill(_:)", value: { rect: { left: 0, top: 0, right: 9, bottom: 9 }, paint: { color: "#ff0000" } } };
  const commandsIn = (format) => convertDrawing([{ platform: "iOS", path: `QuartzCore.CALayerContentsFormat.${format}` }, fill], { width: 9, height: 9 }).commands;
  const [{ filters: [{ values }], filterColorSpace }, ...others] = commandsIn("gray8Uint");
  assert.deepEqual([filterColorSpace, others.map(({ op }) => op)], ["srgb-linear", ["fill", "endLayer"]]);
  colors.forEach(([red, green, blue, alpha], index) => {
    const light = [red, green, blue].reduce((sum, value, channel) => sum + linear(value) * values[channel], 0);
    near([encoded(light) * alpha * 255], formats.gray8Uint[index], 1, colors[index].join());
    for (const format of ["RGBA8Uint", "RGBA16Float"]) near([red, green, blue].map((value) => value * alpha * 255), formats[format][index], 1, format);
  });
  for (const format of ["RGBA8Uint", "RGBA16Float"]) assert.deepEqual(commandsIn(format).map(({ op }) => op), ["fill"]);
});
