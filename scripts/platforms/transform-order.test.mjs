// The model applies the first transform of a list first (source model, `transform`). The platforms
// write theirs in different orders, so a list is right when it puts a point where the platform does.
import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";
import { pointAt } from "./play-motion.mts";

const from = { syntax: "inline", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const BOX = { width: 100, height: 100 };

function placed(facts, point, box = BOX) {
  const element = convertElement(facts.map(([input, value, unit]) => ({ platform: input.split("/")[0], path: input.slice(input.indexOf("/") + 1), value, ...(unit ? { unit } : {}), from })));
  assert.deepEqual(element.unresolvedStyle ?? [], [], facts[0][0]);
  const { operations } = element.style.find(({ property }) => property === "transform").value;
  return pointAt(operations, point, box).map((value) => Math.round(value * 1e6) / 1e6 || 0);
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

// Where an ImageRenderer of macOS 26.5 draws the middles of marks at a tenth of each side of a
// view in the middle of 240 points, from the top left mark clockwise.
const TURNS = [
  [[120, 80], { y: 1 }, {}, [[70.41, 76.9], [149.23, 94.54], [149.23, 145.46], [70.41, 163.1]]],
  [[120, 80], { y: 1 }, { anchorZ: 30 }, [[59.97, 85.75], [132.03, 97.9], [132.03, 142.1], [59.97, 154.25]]],
  [[120, 80], { y: 1 }, { perspective: 0.5 }, [[77.79, 83.28], [152.5, 91.64]]],
  [[120, 80], { y: 1 }, { perspective: 0.5, anchor: [0, 0.5] }, [[68.89, 89], [124.12, 95.18]]],
  [[120, 80], { x: 1, y: 2, z: 3 }, { anchorZ: 10, perspective: 0.7, anchor: [0, 0] }, [[61.49, 93.16], [122.6, 134.38], [100.81, 186.72], [29.5, 150.1]]],
  [[60, 160], { y: 1 }, {}, [[99.61, 49.16], [136.74, 61.62]]],
];
const MARKS = [[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.1, 0.9]];

test("a SwiftUI view turned in depth is seen from its longer side", () => {
  for (const [[width, height], axis, { anchorZ = 0, perspective = 1, anchor = [0.5, 0.5] }, marks] of TURNS) {
    const turn = { "angle.degrees": { value: 40 }, anchorZ: px(anchorZ), perspective: { value: perspective } };
    for (const [name, value] of Object.entries(axis)) turn[`axis.${name}`] = { value };
    const start = [120 - width / 2 + anchor[0] * width, 120 - height / 2 + anchor[1] * height];
    for (const [index, mark] of marks.entries()) {
      const point = MARKS[index].map((part, side) => (part - anchor[side]) * [width, height][side]);
      const found = placed([["iOS/SwiftUICore.View.rotation3DEffect(_:axis:anchor:anchorZ:perspective:)", turn]], point, { width, height });
      const away = Math.hypot(...found.map((at, side) => at + start[side] - mark[side]));
      assert.ok(away < 0.6, `${JSON.stringify([axis, anchorZ, perspective])} mark ${index} is ${away} away from ${mark}`);
    }
  }
});
