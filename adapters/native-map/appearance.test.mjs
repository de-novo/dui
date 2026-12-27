import assert from "node:assert/strict";
import test from "node:test";
import { tintAt } from "./app-tint.mjs";
import { appleImageRules } from "./apple-images.mjs";
import { appleSizeRules } from "./apple-sizes.mjs";
import { appleMaskRules } from "./apple-masks.mjs";
import { collectionActions } from "./collection-grids.mjs";
import { ACTIONS } from "./content-actions.mjs";

const like = (path, value, rest) => ({ path, value, ...rest });
const unused = () => assert.fail("unexpected observation");

test("a tint reset yields to the surrounding tint only for a lower-priority source", () => {
  const around = { said: "tint", colors: { label: {} } };
  assert.equal(tintAt("ios", { arguments: { accentColor: null } }, around), around);
  assert.equal(tintAt("ios", { arguments: { tint: null } }, around), undefined);
  const next = tintAt("ios", { arguments: { tint: "#abcdef" }, facts: [
    { path: "SwiftUICore.View.tint(_:)", value: "#010203" },
    { path: "SwiftUICore.View.tint(_:)", value: undefined },
  ] }, around);
  assert.equal(next.colors.tint.dark, "#010203");
  assert.equal(next.colors.label, around.colors.label);
});

test("failed geometry and non-axial gradients do not ask for size", () => {
  const rule = { size: "parent", types: { gradient: "gradient" } };
  const context = { rule, like: unused, around: unused };
  assert.throws(() => appleSizeRules.ratioFrame({ ...context, read: [{ value: { aspectRatio: 0 } }] }), /Without a ratio/);
  const value = { type: "gradient", arguments: { type: "radial" } };
  assert.throws(() => appleMaskRules.layerMask({ ...context, read: [{ value, platform: "iOS" }] }), /no straight gradient/);
});

test("cap dimensions are read in side order and an unscaled image needs none", () => {
  const calls = [];
  const rule = { size: "size", mode: "stretch", scaling: { near: "scale", fills: "fit", unscaled: ["center"] } };
  const context = { rule, like, read: [{ value: { top: 1, right: 2 } }], given: () => undefined,
    around: (key) => { calls.push(key); return { width: 10, height: 4 }; } };
  const read = (mode) => appleImageRules.capInsets({ ...context, near: () => mode }).gives[0].model.value;
  assert.equal(read("center").value, "none");
  assert.deepEqual(calls, []);
  assert.equal(read("fit").slice.right.value, 20);
  assert.deepEqual(calls, ["size", "size"]);
});

test("a framed item bypasses an invalid grid while an empty collection rejects it", () => {
  const view = { type: "Item", arguments: { frame: [1, 2] } };
  const layout = { type: "NSCollectionViewGridLayout", arguments: { minimumItemSize: [32, 16] } };
  const found = { style: [], children: [] };
  assert.equal(collectionActions.laidOut(found, layout, { given: {} }), false);
  found.children.push(view);
  assert.equal(collectionActions.laidOut(found, layout, { given: {} }), undefined);
  assert.equal(found.children[0], view);
  assert.deepEqual(found.style, []);
});

test("picture admission validates the whole list before recursively reading the first", () => {
  const found = { style: [], unresolved: [] };
  const view = { type: "Image" };
  assert.equal(ACTIONS.firstPicture(found, [view, {}], { read: unused }), false);
  const style = ["color", {}];
  const inner = { style: [["fontSize", 10], style], image: "icon", unresolved: ["width"] };
  ACTIONS.firstPicture(found, [null, view], { rule: { asIcon: true }, read: () => inner });
  assert.equal(found.style[0], style);
  assert.deepEqual(found.unresolved, ["width"]);
});

test("absent, null and explicitly undefined members survive the observation boundary", () => {
  for (const value of [undefined, null]) {
    assert.throws(() => appleSizeRules.buttonWidth({ rule: {}, read: [{ value }], like: unused }),
      { message: `The size ${value} of a button is not known` });
  }
  const rule = { size: "image", mode: "tile" };
  const context = { rule, like, given: () => undefined, around: () => ({ width: 8, height: 4 }) };
  const { gives } = appleImageRules.capInsets({ ...context, read: [{ value: { top: undefined, right: 2 } }] });
  const { value } = gives[0].model;
  assert.deepEqual(value.slice.right, { value: 25, unit: "percent" });
  assert.ok(Object.hasOwn(value, "repeat"));
  assert.equal(value.repeat, undefined);
});

test("an empty inner image does not inspect an unchosen style list", () => {
  const read = () => ({ get style() { return unused(); } });
  assert.equal(ACTIONS.image({}, { type: "Picture" }, { read }), false);
});

test("an Apple layer mask uses only alpha on a supported axis and retains explicit stops", () => {
  const rule = { size: "parent", types: { gradient: "gradient" } };
  const frame = { x: 0, y: 0, width: 32, height: 16 };
  const colors = [[200, 100, 10, 255], [2, 4, 8, 32]];
  const mask = (extra) => {
    const value = { type: "gradient", arguments: { frame, colors, ...extra } };
    const read = [{ value, platform: "iOS" }];
    return appleMaskRules.layerMask({ rule, like, read, around: () => ({ width: 32, height: 16 }) }).gives[0].model;
  };
  const layer = mask({});
  assert.equal(layer.property, "maskLayers");
  assert.deepEqual(layer.value.layers[0].paint.stops, [{ color: "#000000ff" }, { color: "#00000020" }]);
  const stops = mask({ locations: [0.25, 0.75] }).value.layers[0].paint.stops;
  assert.deepEqual(stops.map((stop) => stop.start.value), [25, 75]);
  for (const extra of [{ locations: [0.9, 0.1] }, { startPoint: { x: 0, y: 0 } }, { colors: [colors[0]] }]) {
    assert.throws(() => mask(extra), /gradient of the mask has no form/);
  }
});
