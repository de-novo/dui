// The model applies the first transform of a list first (source model, `transform`). The platforms
// write theirs in different orders, so a list is right when it puts a point where the platform does.
import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "./convert.mjs";
import { pointAt } from "./play-motion.mjs";

const from = { syntax: "inline", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const BOX = { width: 100, height: 100 };

function placed(facts, point) {
  const element = convertElement(facts.map(([input, value, unit]) => ({ platform: input.split("/")[0], path: input.slice(input.indexOf("/") + 1), value, ...(unit ? { unit } : {}), from })));
  assert.deepEqual(element.unresolvedStyle ?? [], [], facts[0][0]);
  const { operations } = element.style.find(({ property }) => property === "transform").value;
  return pointAt(operations, point, BOX).map((value) => Math.round(value * 1e6) / 1e6 || 0);
}

const LAYER = "Compose/androidx.compose.ui.graphics.GraphicsLayerScope.";
const px = (value) => ({ value, unit: "dp" });

// A box that is twice as large, turned by a quarter and then moved by 10 to the right: the
// point (1, 0) goes to (2, 0), (0, 2) and (10, 2).
const VIEWS = {
  "an Android view": [["Android/R.attr.translationX", 10, "dp"], ["Android/R.attr.rotation", 90], ["Android/R.attr.scaleX", 2], ["Android/R.attr.scaleY", 2]],
  "a Compose layer": [[LAYER + "translationX", 10, "px"], [LAYER + "rotationZ", 90], [LAYER + "scaleX", 2], [LAYER + "scaleY", 2]],
  "React Native, the last one first": [["ReactNative/ViewStyle.transform", [{ translateX: px(10) }, { rotate: { value: 90, unit: "deg" } }, { scale: 2 }]]],
  "Qt, the first one first": [["Qt/Item.transform", [{ type: "Scale", xScale: 2, yScale: 2 }, { type: "Rotation", angle: 90 }, { type: "Translate", x: 10 }]]],
  "a WinUI CompositeTransform": [["WinUI/UIElement.RenderTransform", { type: "CompositeTransform", ScaleX: 2, ScaleY: 2, Rotation: 90, TranslateX: 10 }]],
  "WinUI properties": [["WinUI/UIElement.Translation", { x: 10, y: 0, z: 0 }], ["WinUI/UIElement.Rotation", 90], ["WinUI/UIElement.Scale", { x: 2, y: 2, z: 2 }]],
  "SwiftUI, each around those before": [["iOS/SwiftUICore.View.scaleEffect(_:anchor:)", { scale: { value: 2 } }], ["iOS/SwiftUICore.View.rotationEffect(_:anchor:)", { "angle.degrees": { value: 90 } }], ["iOS/SwiftUICore.View.offset(x:y:)", { x: px(10), y: px(0) }]],
  "Compose modifiers, each around those after": [["Compose/androidx.compose.foundation.layout.OffsetKt.absoluteOffset", { x: px(10), y: px(0) }], ["Compose/androidx.compose.ui.draw.RotateKt.rotate", { degrees: { value: 90 } }], ["Compose/androidx.compose.ui.draw.ScaleKt.scale", { scale: { value: 2 } }]],
};

for (const [name, facts] of Object.entries(VIEWS)) test(`${name} scales, turns and then moves`, () => assert.deepEqual(placed(facts, [1, 0]), [10, 2]));

test("a pivot of WinUI and Qt stays where it is", () => {
  const pivot = [5, 7];
  assert.deepEqual(placed([["WinUI/UIElement.RenderTransform", { type: "RotateTransform", Angle: 90, CenterX: 5, CenterY: 7 }]], pivot), pivot);
  assert.deepEqual(placed([["WinUI/UIElement.CenterPoint", { x: 5, y: 7, z: 0 }], ["WinUI/UIElement.Scale", { x: 2, y: 2, z: 1 }]], pivot), pivot);
  assert.deepEqual(placed([["Qt/Item.transform", [{ type: "Scale", origin: { x: 5, y: 7 }, xScale: 2, yScale: 3 }]]], pivot), pivot);
});

test("a view that turns away is seen from the eye after its turn", () => {
  // The camera of a view is 8 inches of 72 points away; half a box of 100 turned by 60° ends
  // 25 from the axis and 43.3 behind the screen.
  const [, y] = placed([["Android/R.attr.rotationX", 60]], [0, -50]);
  assert.ok(Math.abs(y + 25 / (1 + (50 * Math.sin(Math.PI / 3)) / 576)) < 1e-5, y);
});
