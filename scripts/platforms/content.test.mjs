import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import Ajv2020 from "ajv/dist/2020.js";
import { readContent } from "../../adapters/native-map/content-host.mts";
import { contentRule } from "../../adapters/native-map/content.mts";
import { controlTree } from "../../adapters/native-map/controls.mts";
import { prepare } from "../../adapters/native-map/widgets.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const schema = read("schemas/source-model.v1.schema.json");
const ajv = new Ajv2020({ strict: false });
ajv.addSchema(schema);
const isNode = ajv.getSchema(schema.$id + "#/$defs/node");
const location = { file: "a", line: 1, column: 1, start: 0, end: 20 };
const tree = (platform, type, args, more = {}) => {
  const node = controlTree({ platform, type, arguments: args, location, ...more }, convertElement);
  assert.ok(isNode(node), ajv.errorsText(isNode.errors));
  return node;
};
const styles = (node) => Object.fromEntries((node.style ?? []).map(({ property, value }) => [property, value.value]));
const texts = (node) => (node.kind === "text" ? [node.parts[0].value] : (node.children ?? []).flatMap(texts));

test("a callback without a result keeps its argument name through the tool boundary", () => {
  const widget = { platform: "ios", type: "UIKit.UIAlertAction", arguments: { title: undefined } };
  const prepared = prepare(widget);
  const content = readContent({ ...widget, arguments: prepared.arguments }, "class", prepared.class);
  assert.deepEqual(content.uncalled, ["title"]);
  assert.deepEqual(content.unresolved, ["title"]);
});

// Compare complete models with the pre-migration reader. The short proof form omits
// source locations and unresolved declarations.
test("the inherited appearance reaches a button through its named and positional labels", () => {
  const modifiers = [{ name: "environment", arguments: { _: "\\.appearsActive", value: false } }];
  const expected = {
    kind: "element", id: "root", tag: "SwiftUI.Button", location,
    control: { kind: "button", look: "appkit", variant: "bordered-prominent", state: ["inactive"], slots: { label: ["root.0"] } },
    children: [{ kind: "text", id: "root.0", parts: [{ kind: "literal", value: "Go" }], location }],
  };
  for (const label of [{ _: "Go" }, { label: "Go" }]) {
    assert.deepEqual(tree("macos", "SwiftUI.Button", { ...label, buttonStyle: "borderedProminent" }, { modifiers }), expected);
  }
});

test("a missing carousel callback retains its diagnostic and source", () => {
  const tag = "HorizontalCenteredHeroCarousel";
  assert.deepEqual(tree("compose", tag, {}), {
    kind: "element", id: "root", tag, location,
    control: { kind: "carousel", look: "compose", variant: "centered-hero" },
    unresolvedStyle: [{
      syntax: "inline", text: tag, location,
      reason: "What the code in content of HorizontalCenteredHeroCarousel returns for its items is not known",
    }],
  });
});

test("a mirrored vector follows the reading direction", () => {
  assert.equal(
    styles(tree("compose", "Icon", { imageVector: "Icons.AutoMirrored.Filled.ArrowBack" })).contentMirroring,
    "rtl",
  );
});

test("a plain icon name on a control becomes the icon in its slot", () => {
  const label = tree("ios", "Label", { _: "Favorites", systemImage: "heart.fill" });
  assert.deepEqual(label.control.slots, { icon: ["root.0"], label: ["root.1"] });
  assert.deepEqual(label.children[0].symbol, { set: "sf-symbols", name: "heart.fill" });
  assert.deepEqual(texts(label), ["Favorites"]);
});

test("an SF Symbol keeps its variable value and is asked from the system", () => {
  const wifi = tree("ios", "SwiftUI.Image", { systemName: "wifi", variableValue: 0.4 });
  assert.deepEqual(wifi.symbol, { set: "sf-symbols", name: "wifi" });
  assert.equal(styles(wifi).symbolVariableValue, 0.4);
  assert.deepEqual(tree("macos", "AppKit.NSImageView", { image: { type: "NSImage", arguments: { systemSymbolName: "gear" } } }).symbol, {
    set: "sf-symbols",
    name: "gear",
  });
});

test("an emitter layer becomes a particle system", () => {
  const cell = {
    type: "CAEmitterCell",
    arguments: { birthRate: 20, lifetime: 2, velocity: 50, emissionLongitude: -Math.PI / 2, emissionRange: Math.PI / 2, color: [255, 0, 0, 255], alphaSpeed: -0.5, contents: { width: 12, height: 6 }, contentsScale: 2 },
  };
  const node = tree("ios", "QuartzCore.CAEmitterLayer", {
    emitterCells: [cell], emitterPosition: [100, 10], emitterShape: "circle", emitterSize: [30, 0], birthRate: 2, seed: 7,
  });
  // "birthRate: a multiplier applied to the cell-defined birth rate"; the circle has the
  // radius `emitterSize.width`.
  assert.deepEqual(node.particles, {
    x: 100, y: 10, shape: "ellipse", width: 60, height: 60, seed: 7,
    cells: [{ rate: 40, lifetime: 2, speed: 50, spin: 0, scale: 1, width: 6, height: 3, color: [1, 0, 0, 1], direction: -90, cone: 90, colorSpeed: [0, 0, 0, -0.5] }],
  });
  // Without the file of the picture a particle is a box of its color.
  assert.deepEqual(node.unresolvedStyle.map(({ reason }) => reason), ["The argument contents of QuartzCore.CAEmitterLayer is not converted"]);
});

test("a particle has the picture, the depth and the cells of its emitter", () => {
  const cell = (more) => ({ type: "CAEmitterCell", arguments: { birthRate: 2, lifetime: 1, velocity: 40, contents: { asset: "spark.png", width: 16, height: 8 }, ...more } });
  const inner = cell({ contentsRect: [0.5, 0, 0.5, 1], magnificationFilter: "nearest", minificationFilter: "trilinear" });
  const layer = {
    emitterPosition: [100, 10], emitterShape: "cuboid", emitterSize: [30, 20], emitterDepth: 10, emitterZPosition: 5, emitterMode: "points",
    renderMode: "additive", preservesDepth: true, birthRate: 3, velocity: 2, lifetime: 0.5, scale: 4, spin: 3,
    emitterCells: [cell({ emissionLatitude: Math.PI / 4, zAcceleration: 7, spin: Math.PI, minificationFilterBias: 1, emitterCells: [inner] })],
  };
  const { particles, unresolvedStyle } = tree("ios", "QuartzCore.CAEmitterLayer", layer);
  assert.equal(unresolvedStyle, undefined);
  const { cells: [outer], ...system } = particles;
  assert.deepEqual(system, { x: 100, y: 10, z: 5, shape: "box", width: 30, height: 20, depth: 10, on: "corners", additive: true, facesViewer: true, seed: 0 });
  assert.deepEqual([outer.elevation, outer.accelerationZ, outer.rate, outer.spin, outer.scale], [-45, 7, 6, 540, 4]);
  assert.deepEqual(outer.picture, { image: { kind: "asset", asset: "spark.png" } });
  // The layer's speed and lifetime reach the inner cell, its birth rate and scale do not.
  const [{ rate, lifetime, speed, scale, picture }] = outer.cells;
  assert.deepEqual([rate, lifetime, speed, scale], [2, 0.5, 80, 1]);
  assert.deepEqual(picture, { image: { kind: "asset", asset: "spark.png" }, part: [0.5, 0, 0.5, 1], pixels: [16, 8], enlarged: "none", reduced: "medium" });
  // On macOS a layer's y axis points up unless it says otherwise.
  const reasons = (more) => (tree("macos", "QuartzCore.CAEmitterLayer", { ...layer, ...more }).unresolvedStyle ?? []).length;
  assert.deepEqual([reasons({}), reasons({ yAxis: "down" })], [1, 0]);
});

test("the selected item of a control is marked", () => {
  const apple = tree("ios", "UIKit.UISegmentedControl", { items: ["A", "B"], selectedSegmentIndex: 1 });
  assert.deepEqual(apple.children.map(({ control }) => [control.kind, control.look, control.state]), [["segment", "uikit", undefined], ["segment", "uikit", ["selected"]]]);
});

test("macOS image rules name the system symbol set", () => {
  assert.equal(contentRule("macos", "Image", "systemName").rule.symbol, "sf-symbols");
  assert.equal(contentRule("macos", "SwiftUICore.Image", "systemName").rule.symbol, "sf-symbols");
});

test("the orientation of a picture is the turn that brings its stored pixels upright", () => {
  // UIImage.Orientation.right: the pixels match the display after a turn by 90 degrees
  // clockwise. leftMirrored is Exif 5, a transpose: the turn to the right, then mirrored.
  const shown = (orientation) => {
    const image = { type: "UIKit.UIImage", arguments: { cgImage: "a.png", scale: 1, orientation } };
    const node = tree("ios", "UIKit.UIImageView", { image });
    assert.equal(node.unresolvedStyle, undefined);
    return styles(node).imageOrientation;
  };
  assert.deepEqual(["up", "right", "down", "left"].map(shown), ["none", "rotate-90", "rotate-180", "rotate-270"]);
  assert.deepEqual(["upMirrored", "leftMirrored"].map(shown), ["flip", "flip-rotate-90"]);
  // Two pixels to a point halve the size, for which the model has no property.
  const image = { type: "UIKit.UIImage", arguments: { cgImage: "a.png", scale: 2 } };
  assert.equal(tree("ios", "UIKit.UIImageView", { image }).unresolvedStyle.length, 1);
});
