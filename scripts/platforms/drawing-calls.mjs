// The drawing calls of SwiftUI, AppKit and UIKit that are proved by their pictures: every case
// is what a recorder writes for one call (drawing.mjs), and the host of its name draws the same
// call by itself. The host also draws the converted commands (drawing-replay.swift) and says how
// far the two pictures are apart. `node scripts/platforms/drawing-measures.mjs calls` runs them.
import { convertDrawing } from "./drawing.mjs";

export const SIZE = { width: 48, height: 32 };

const red = "#ff0000ff";
const blue = "#0000ffff";
const rect = (left, top, width, height) => ({ left, top, right: left + width, bottom: top + height });
const rects = (...list) => ({ segments: list.map((one) => ({ op: "addRect", rect: one })) });

const BOX = rects(rect(10, 6, 30, 20));
const RING = rects(rect(6, 4, 36, 24), rect(14, 10, 20, 12));
const BEND = {
  segments: [
    { op: "moveTo", x: 8, y: 26 },
    { op: "lineTo", x: 24, y: 8 },
    { op: "lineTo", x: 40, y: 26 },
  ],
};
const PLACE = rect(10.5, 6, 30, 20);
// Core Graphics covers a corner of a frame at half a pixel by less than the frame has there.
const WHOLE = rect(10, 6, 30, 20);
const STYLED = { cap: "round", join: "bevel", miter: 10, dash: { intervals: [6, 7], phase: 2 } };
const evenOdd = (path) => ({ ...path, fillType: "evenodd" });

const context = (name, value) => ({ platform: "macOS", path: `SwiftUICore.GraphicsContext.${name}`, value });
const filled = (path, paint) => context("fill(_:with:style:)", { path, paint });
const lined = (name, paint) => context(name, { path: BEND, paint: { color: red, miter: 10, ...paint } });
const filtered = (filter) => [context("addFilter(_:options:)", { filter }), filled(BOX, { color: "#993366ff" })];
const shaded = (shader) => [filled(BOX, { shader: { colors: [red, blue], ...shader } })];
const across = (...options) => shaded({ kind: "linear", from: { x: 18, y: 6 }, to: { x: 26, y: 10 }, options });
const middle = { x: 24, y: 14 };
const around = (...options) => shaded({ kind: "radial", center: middle, startRadius: 3, radius: 9, options });

const swiftUI = {
  fill: [filled(RING, { color: red })],
  "fill even odd": [filled(evenOdd(RING), { color: red })],
  "fill without antialiasing": [filled(rects(rect(10.4, 6.3, 20.3, 9.4)), { color: red, antialias: false })],
  "stroke by width": [lined("stroke(_:with:lineWidth:)", { strokeWidth: 3 })],
  "stroke by style": [lined("stroke(_:with:style:)", { strokeWidth: 4, ...STYLED })],
  "stroke with a miter": [lined("stroke(_:with:style:)", { strokeWidth: 4 })],
  rotate: [context("rotate(by:)", { angle: (20 * Math.PI) / 180 }), filled(BOX, { color: red })],
  blur: filtered({ kind: "blur", radius: 2 }),
  brightness: filtered({ kind: "brightness", amount: 0.2 }),
  invert: filtered({ kind: "colorInvert", amount: 0.75 }),
  contrast: filtered({ kind: "contrast", amount: 1.5 }),
  grayscale: filtered({ kind: "grayscale", amount: 0.5 }),
  "hue rotation": filtered({ kind: "hueRotation", angle: Math.PI / 2 }),
  saturation: filtered({ kind: "saturation", amount: 0.5 }),
  shadow: filtered({ kind: "shadow", color: blue, radius: 2, x: 4, y: 3 }),
  "linear gradient": across(),
  "linear gradient again": across("repeat"),
  "linear gradient mirrored": across("mirror"),
  "radial gradient": around(),
  "radial gradient again": around("repeat"),
  "conic gradient": shaded({ kind: "sweep", center: middle, angle: Math.PI / 3 }),
  // The recorder writes the color that the foreground style and the palette resolve to.
  foreground: [filled(BOX, { color: "#00cc00ff" })],
  palette: [filled(BOX, { color: blue })],
};

const INK = { color: "#ff000080" };
const LINE = { color: blue, strokeWidth: 4, miter: 10 };
const uikit = (path, value) => ({ platform: "iOS", path: `UIKit.${path}`, value });
const ground = uikit("UIRectFill(_:)", { rect: rect(0, 0, 48, 32), paint: { color: "#cccc66ff" } });
const multiply = { blend: "multiply" };
const uiKit = {
  fill: uikit("UIBezierPath.fill()", { path: RING, paint: INK }),
  "fill even odd": uikit("UIBezierPath.fill()", { path: evenOdd(RING), paint: INK }),
  "fill multiplied": uikit("UIBezierPath.fill(with:alpha:)", { path: RING, paint: { ...INK, ...multiply, alpha: 0.5 } }),
  stroke: uikit("UIBezierPath.stroke()", { path: BEND, paint: LINE }),
  "stroke by style": uikit("UIBezierPath.stroke()", { path: BEND, paint: { ...LINE, ...STYLED } }),
  "stroke multiplied": uikit("UIBezierPath.stroke(with:alpha:)", { path: BEND, paint: { ...LINE, ...multiply, alpha: 0.5 } }),
  rectangle: uikit("UIGraphicsRendererContext.fill(_:)", { rect: PLACE, paint: INK }),
  "rectangle multiplied": uikit("UIGraphicsRendererContext.fill(_:blendMode:)", { rect: PLACE, paint: { ...INK, ...multiply } }),
  frame: uikit("UIGraphicsRendererContext.stroke(_:)", { rect: WHOLE, paint: { color: blue } }),
  "frame multiplied": uikit("UIGraphicsRendererContext.stroke(_:blendMode:)", { rect: WHOLE, paint: { color: blue, ...multiply } }),
};

const appkit = (path, value) => ({ platform: "macOS", path: `AppKit.${path}`, value });
const both = rects(rect(6, 4, 20, 16), rect(16, 10, 20, 16));
const appKit = {
  fill: appkit("CoreFoundation.CGRect.fill(using:)", { rect: PLACE, paint: INK }),
  "fill multiplied": appkit("CoreFoundation.CGRect.fill(using:)", { rect: PLACE, paint: { ...INK, ...multiply } }),
  frame: appkit("CoreFoundation.CGRect.frame(withWidth:using:)", { rect: WHOLE, width: 1, paint: INK }),
  "frame by width": appkit("CoreFoundation.CGRect.frame(withWidth:using:)", { rect: WHOLE, width: 3, paint: { ...INK, ...multiply } }),
  "fill of rectangles": appkit("Swift.Sequence.fill(using:)", { path: both, paint: INK }),
};

// Operators that, on the web canvas, also change what the shape does not cover.
const OPERATORS = ["copy", "clear", "source-in", "source-out", "destination-in", "destination-atop"];
const GREEN = "#00ff0080";
for (const blend of OPERATORS) {
  swiftUI[blend] = [filled(rects(rect(0, 0, 48, 32)), { color: GREEN }), filled(RING, { ...INK, blend })];
  uiKit[blend] = uikit("UIBezierPath.fill(with:alpha:)", { path: RING, paint: { ...INK, blend, alpha: 0.5 } });
}
swiftUI["stroke copy"] = [filled(BOX, { color: GREEN }), lined("stroke(_:with:lineWidth:)", { ...INK, strokeWidth: 3, blend: "copy" })];

const named = (host, cases, facts) => Object.entries(cases).map(([name, one]) => [`${host} ${name}`, facts(one)]);
/** The facts of every case, by its host and name. */
export const CASES = {
  mac: Object.fromEntries([
    ...named("swiftui", swiftUI, (facts) => facts),
    ...named("appkit", appKit, (fact) => [ground, fact]),
  ]),
  uikit: Object.fromEntries(named("uikit", uiKit, (fact) => [ground, fact])),
};

/** The drawings that the converter makes of a host's cases. */
export const drawings = (host) =>
  Object.fromEntries(Object.entries(CASES[host]).map(([name, facts]) => [name, convertDrawing(facts, SIZE)]));
