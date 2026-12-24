// Values of Core Animation layers that no browser has: copies of a layer, the outline of its
// shadow, the edges it smooths and how it reads a picture that is drawn smaller.
import { BLUE, GREEN, RED, WHITE, layer, matrix } from "./given.mjs";

const LAYER = "QuartzCore.CALayer";
const COPIES = "QuartzCore.CAReplicatorLayer";
const fill = (color) => [`${LAYER}.backgroundColor`, color];

/// A layer that repeats one block of `color`.
const copies = (color, facts, size = [160, 48]) => ({
  size,
  root: layer("CAReplicatorLayer", [0, 0, ...size], facts.map(([name, ...rest]) => [`${COPIES}.${name}`, ...rest]), {
    children: [layer("CALayer", [4, 4, 24, 16], [fill(color)])],
  }),
});

const COPY_CASES = {
  "copies-moved": copies(BLUE, [["instanceCount", 4], ["instanceTransform", matrix({ x: 32, y: 6 })]]),
  "copies-turned": copies(BLUE, [["instanceCount", 4], ["instanceTransform", matrix({ turn: 90 })]], [80, 80]),
  "copies-scaled": copies(BLUE, [["instanceCount", 3], ["instanceTransform", matrix({ scale: 0.5 })]], [80, 80]),
  "copies-coloured": copies(WHITE, [["instanceCount", 4], ["instanceTransform", matrix({ x: 32 })], ["instanceColor", RED]]),
  "copies-red": copies(WHITE, [["instanceCount", 4], ["instanceTransform", matrix({ x: 32 })], ["instanceRedOffset", -0.25]]),
  "copies-green": copies(WHITE, [["instanceCount", 4], ["instanceTransform", matrix({ x: 32 })], ["instanceGreenOffset", -0.25]]),
  "copies-blue": copies(WHITE, [["instanceCount", 4], ["instanceTransform", matrix({ x: 32 })], ["instanceBlueOffset", -0.25]]),
  "copies-fading": copies(BLUE, [["instanceCount", 4], ["instanceTransform", matrix({ x: 32 })], ["instanceAlphaOffset", -0.25]]),
};

const TRIANGLE = { data: "M0 0H48L24 32Z", fillType: "nonzero" };
/// The inner outline runs the other way around: a path of Core Graphics has no fill rule, and
/// the shadow of one is filled where it winds.
const RING = { data: "M-8 -8H56V40H-8ZM8 8V24H40V8Z", fillType: "nonzero" };
const shadow = (path) => ({
  size: [80, 64],
  root: layer("CALayer", [16, 12, 48, 32], [
    fill([0, 96, 224, 96]),
    [`${LAYER}.shadowColor`, [0, 0, 0, 255]],
    [`${LAYER}.shadowOpacity`, 0.6],
    [`${LAYER}.shadowRadius`, 3, "dp"],
    [`${LAYER}.shadowOffset`, { width: { value: 0, unit: "dp" }, height: { value: 8, unit: "dp" } }],
    [`${LAYER}.shadowPath`, path],
  ]),
});
const SHADOW_CASES = { "shadow-triangle": shadow(TRIANGLE), "shadow-ring": shadow(RING) };

/// A layer whose edges fall between the pixels at every scale that is compared.
const edges = (facts) => ({
  size: [48, 40],
  root: layer("CALayer", [6.25, 5.25, 32.5, 24.5], [fill(GREEN), ...facts.map(([name, value]) => [`${LAYER}.${name}`, value])]),
});
const mask = (...sides) => edges([["allowsEdgeAntialiasing", true], ["edgeAntialiasingMask", sides.map((side) => `layer${side}Edge`)]]);
const EDGE_CASES = {
  "edges-smooth": edges([["allowsEdgeAntialiasing", true]]),
  "edges-hard": edges([["allowsEdgeAntialiasing", false]]),
  "edges-none": mask(),
  "edges-left": mask("Left"),
  "edges-right": mask("Right"),
  // The layer's own top is `MinY`, which its mask calls the bottom.
  "edges-top": mask("Bottom"),
  "edges-bottom": mask("Top"),
};

/// A picture of narrow stripes in a layer of `side` points, half its pixels or a bit less: with
/// the half of them, `nearest` would have to choose between two pixels that are as near.
const small = (filter, bias, side = 45) => ({
  size: [64, 64],
  root: layer("CALayer", [8, 8, side, side], [
    [`${LAYER}.minificationFilter`, filter],
    ...(bias === undefined ? [] : [[`${LAYER}.minificationFilterBias`, bias]]),
  ], { picture: "stripes" }),
});
const SMALL_CASES = {
  "small-smooth": small("linear"),
  "small-pixelated": small("nearest", undefined, 44),
  "small-levels": small("trilinear"),
  "small-levels-sharper": small("trilinear", -1),
  "small-levels-softer": small("trilinear", 1),
};

/// Both sides draw these without glyphs, so every pixel counts.
export const layers = Object.fromEntries(
  Object.entries({ ...COPY_CASES, ...SHADOW_CASES, ...EDGE_CASES, ...SMALL_CASES }).map(([name, one]) => [name, { ...one, exact: true }]),
);
