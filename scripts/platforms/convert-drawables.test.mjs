// Drawables whose paint does not fill the box of the view: rings and inset drawables.
// Expected values follow `GradientDrawable` and `InsetDrawable` of Android.
import assert from "node:assert/strict";
import test from "node:test";
import { convertAndroid, NOTHING } from "../../adapters/native-map/android-kinds.mjs";

const dp = (value) => ({ value, unit: "dp" });
const percent = (value) => ({ value, unit: "percent" });
const red = [255, 0, 0, 255];
const blue = [0, 0, 255, 255];
const shape = (more) => ({ drawable: "shape", solid: red, ...more });
const ring = (more) => shape({ shape: "ring", useLevel: false, ...more });
const inset = (child, more) => ({ drawable: "inset", child, ...more });

/// What each property of the background becomes; one that stays as it is has no key.
function background(value, width) {
  const siblings = () => width && { value: width, unit: "dp" };
  const all = {};
  for (const aspect of ["color", "fill", "corner", "outline", "stroke"]) {
    const made = convertAndroid("androidDrawable", value, undefined, { aspect, corner: "topLeft", siblings });
    if (made === undefined) return;
    if (made !== NOTHING) all[aspect] = made.value ?? made.layers ?? made.clips[0].shape;
  }
  return all;
}
/// The radii of the circles a path runs along, in the order of its arcs.
const radii = ({ boxPath }) => [
  ...new Set(boxPath.segments.filter(({ kind }) => kind === "arc").map(({ rx }) => rx.value)),
];

test("a ring is a path around the middle of the box", () => {
  const given = background(ring({ innerRadius: dp(20), thickness: dp(4) }));
  assert.equal(given.color, "#ff0000ff");
  assert.deepEqual(radii(given.outline), [24, 20]);
  assert.equal(given.outline.boxPath.fillRule, "evenodd");
  assert.deepEqual(given.outline.boxPath.segments[0], {
    kind: "move",
    x: { sum: [percent(50), dp(24)] },
    y: percent(50),
  });
  // Without lengths the radii are the width over 3 and over 9, so the width has to be known.
  assert.deepEqual(radii(background(ring(), 90).outline), [40, 30]);
  assert.deepEqual(radii(background(ring({ innerRadiusRatio: 4, thickness: dp(5) }), 80).outline), [25, 20]);
  assert.equal(background(ring()), undefined);
  assert.equal(background(ring({ innerRadiusRatio: 0 }), 90), undefined);
});

test("a ring follows the level of its drawable unless it says otherwise", () => {
  assert.deepEqual(background(ring({ useLevel: undefined }), 90), { color: "#00000000" });
  const half = background(ring({ useLevel: true, level: 7500 }), 90).outline.boxPath.segments;
  assert.equal(half.length, 6);
  assert.deepEqual([half[2].x, half[2].y, half[2].largeArc], [
    percent(50),
    { sum: [percent(50), dp(-40)] },
    true,
  ]);
});

test("the stroke of a ring lies on both of its edges", () => {
  const { color, outline, stroke } = background(ring({ stroke: { width: dp(3), color: blue } }), 93);
  assert.equal(color, "#ff0000ff");
  // The bounds lose half the stroke on each side, which leaves 90dp for radii of 30 and 40.
  assert.deepEqual(radii(outline), [41.5, 28.5]);
  assert.equal(stroke, "inset 0px 0px 0px 3px #0000ffff");
  assert.equal(background(ring({ useLevel: true, level: 5000, stroke: { width: dp(3), color: blue } }), 93), undefined);
});

test("an inset drawable paints a smaller box than its view", () => {
  const button = background(
    inset(shape({ corners: { radius: dp(8) }, stroke: { width: dp(2), color: blue } }), {
      insetTop: dp(6),
      insetBottom: dp(6),
    }),
  );
  assert.equal(button.stroke, "inset 0px 0px 0px 2px #0000ffff");
  const { round, ...sides } = button.outline.inset;
  assert.deepEqual(sides, { top: dp(6), right: { value: 0, unit: "px" }, bottom: dp(6), left: { value: 0, unit: "px" } });
  assert.deepEqual(round.topLeft, { x: dp(9), y: dp(9) });
  // One side can say something else than `inset`, and a fraction counts from its own side.
  const oval = background(inset(shape({ shape: "oval" }), { inset: dp(4), insetLeft: percent(10) }));
  assert.deepEqual(oval.outline.ellipse.radiusX, { sum: [percent(45), dp(-2)] });
  assert.deepEqual(oval.outline.ellipse.center.y, { alignment: 0.5 });
  const nested = background(inset(inset({ drawable: "color", color: red }, { inset: dp(2) }), { inset: dp(3) }));
  assert.deepEqual(nested.outline.inset.left, dp(5));
  assert.equal(background(inset(inset(red, { inset: percent(10) }), { inset: dp(3) })), undefined);
});

test("a picture and a gradient fill what the insets leave", () => {
  const image = { drawable: "image", path: "res/drawable/hero.png" };
  const [layer] = background(inset(image, { inset: dp(4) })).fill;
  assert.deepEqual(layer.size, {
    kind: "explicit",
    width: { sum: [percent(100), dp(-8)] },
    height: { sum: [percent(100), dp(-8)] },
  });
  assert.deepEqual(layer.position.x, { alignment: 0, offset: dp(4) });
  assert.equal(background(inset({ ...image, tileMode: "repeat" }, { inset: dp(4) })), undefined);
  const over = convertAndroid("androidDrawable", inset(red, { inset: dp(4) }), undefined, { aspect: "foreground" });
  assert.equal(over.layers[0].paint.kind, "solid");
  assert.deepEqual(over.layers[0].position.y, { alignment: 0, offset: dp(4) });
});
