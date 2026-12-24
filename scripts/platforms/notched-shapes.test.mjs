// The outline of a bottom bar around a floating button.
import assert from "node:assert/strict";
import { test } from "node:test";
import { convertCase } from "./surroundings-proofs.mjs";

const size = ["rendering.RenderBox.size", { width: { value: 400, unit: "dp" }, height: { value: 80, unit: "dp" } }];
const button = (value) => ["material.ScaffoldGeometry.floatingActionButtonArea", value];
const over = { left: 172, top: -28, right: 228, bottom: 28 };
const outline = (shape, around = [size, button(over)], more = []) => convertCase({ platform: "Flutter", facts: [["material.BottomAppBar.shape", shape], ...more], around })[0];
const segmentsOf = (result) => Object.fromEntries(result.style).boxShape.clips[0].shape.boxPath.segments;
const pointOf = ({ x, y }) => [x.value, y.value];
const distance = ([x, y], [toX, toY]) => Math.hypot(x - toX, y - toY);
const near = (one, other) => assert.ok(Math.abs(one - other) < 1e-3, `${one} is not ${other}`);

test("a round notch leaves the margin around the button and meets the circle in its direction", () => {
  for (const [area, inverted, center] of [[over, false, [200, 0]], [{ left: 172, top: 40, right: 228, bottom: 96 }, true, [200, 68]]]) {
    const segments = segmentsOf(outline({ type: "CircularNotchedRectangle", inverted }, [size, button(area)]));
    const curves = segments.filter(({ kind }) => kind === "quadratic");
    const arcs = segments.filter(({ kind }) => kind === "cubic").map(pointOf);
    const ends = [pointOf(curves[0]), arcs.at(-1)];
    assert.ok(arcs.some(([x, y]) => distance([x, y], [200, inverted ? 36 : 32]) < 1e-3));
    for (const end of ends) near(distance(end, center), 32);
    const control = [curves[0].x1.value, curves[0].y1.value];
    // The curve ends along the circle: at a right angle to the line to the center.
    near((control[0] - ends[0][0]) * (center[0] - ends[0][0]) + (control[1] - ends[0][1]) * (center[1] - ends[0][1]), 0);
    const before = segments[segments.indexOf(curves[0]) - 1];
    near(curves[1].x.value + before.x.value, 400);
  }
});

test("the margin of the app widens the notch, and a bar without a button is a rectangle", () => {
  const starts = (more) => segmentsOf(outline({ type: "CircularNotchedRectangle" }, undefined, more))[1].x.value;
  assert.equal(starts([]) - starts([["material.BottomAppBar.notchMargin", { value: 10, unit: "dp" }]]), 6);
  const away = outline({ type: "CircularNotchedRectangle" }, [size, button({ left: 172, top: -90, right: 228, bottom: -34 })]);
  assert.equal(segmentsOf(away).length, 5);
});

test("a shape for the bar loses the part of the button's shape that reaches into it", () => {
  const corners = (radius) => Object.fromEntries(["topLeft", "topRight", "bottomRight", "bottomLeft"].flatMap((name) => ["x", "y"].map((axis) => [`${name}.${axis}`, { value: radius, unit: "dp" }])));
  const host = { type: "RoundedRectangleBorder" };
  const cut = (guest) => segmentsOf(outline({ type: "AutomaticNotchedShape", host, guest }));
  const passes = (segments, points) => {
    const own = segments.filter(({ x }) => x).map(pointOf);
    for (const point of points) assert.ok(own.some((other) => distance(other, point) < 1e-3), `${point} is not in ${JSON.stringify(own)}`);
  };
  passes(cut({ type: "CircleBorder" }), [[168, 0], [200, 32], [232, 0]]);
  passes(cut({ type: "RoundedRectangleBorder", ...corners(8) }), [[168, 0], [168, 24], [176, 32], [224, 32], [232, 24], [232, 0]]);
  assert.ok(segmentsOf(outline({ type: "AutomaticNotchedShape", host }, [size])).every(({ kind }) => ["move", "line", "close"].includes(kind)));
});

test("a bar whose outline no rule knows is reported", () => {
  const reason = (...given) => outline(...given).open[0];
  assert.match(reason({ type: "MyShape" }), /code of the app/);
  assert.match(reason({ type: "CircularNotchedRectangle" }, [size]), /floatingActionButtonArea/);
  assert.match(reason({ type: "AutomaticNotchedShape", host: { type: "StarBorder" } }), /StarBorder/);
  assert.match(reason({ type: "AutomaticNotchedShape", host: { type: "RoundedRectangleBorder" }, guest: { type: "CircleBorder" } }, [size, button({ left: 172, top: 10, right: 228, bottom: 66 })]), /top edge/);
});
