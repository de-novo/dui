import assert from "node:assert/strict";
import test from "node:test";
import { convertDrawing } from "./drawing.mjs";
import { cornerSegments, stampedSegments } from "./path-effects.mjs";

const move = (x, y) => ({ kind: "move", x, y });
const line = (x, y) => ({ kind: "line", x, y });
const close = { kind: "close" };
const bent = [move(0, 0), line(100, 0), line(100, 30)];
const stamp = [move(0, 0), line(12, 3), line(0, 6), close];
const starts = (segments) =>
  segments
    .filter(({ kind }) => kind === "move")
    .map(({ x, y }) => [Math.round(x * 100) / 100, Math.round(y * 100) / 100]);
const draw = (pathEffect, paint = {}) =>
  convertDrawing(
    [
      {
        platform: "Compose",
        path: "androidx.compose.ui.graphics.Canvas.drawPath",
        value: {
          path: { data: "M0 0 L100 0 L100 30" },
          paint: {
            color: "#ff0000",
            style: "stroke",
            strokeWidth: 2,
            pathEffect,
            ...paint,
          },
        },
      },
    ],
    { width: 120, height: 60 },
  ).commands[0];

test("a corner is cut a radius before it and after it, or halfway along a short line", () => {
  assert.deepEqual(cornerSegments(bent, 20), [
    move(0, 0),
    line(20, 0),
    line(80, 0),
    { kind: "quad", x1: 100, y1: 0, x: 100, y: 15 },
    line(100, 30),
  ]);
  const closed = cornerSegments([...bent, close], 5);
  assert.deepEqual(closed[0], move(5, 0));
  assert.deepEqual(closed.at(-1), close);
  assert.equal(closed.filter(({ kind }) => kind === "quad").length, 3);
});

test("a phase moves the stamps back along the line", () => {
  const first = (phase) =>
    starts(
      stampedSegments(bent, stamp, { advance: 20, phase, style: "translate" }),
    )[0][0];
  assert.deepEqual([0, 7, 27, -7].map(first), [0, 13, 13, 7]);
  const all = starts(
    stampedSegments(bent, stamp, { advance: 40, style: "translate" }),
  );
  assert.deepEqual(all, [
    [0, 0],
    [40, 0],
    [80, 0],
    [100, 20],
  ]);
});

test("a stamp turns about its origin, or bends along the line", () => {
  const rotated = stampedSegments(bent, stamp, {
    advance: 110,
    phase: 0,
    style: "rotate",
  });
  const [, tip] = rotated.slice(4);
  assert.ok(Math.hypot(tip.x - 97, tip.y - 22) < 1e-6);
  const morphed = stampedSegments(bent, stamp, {
    advance: 200,
    phase: -96,
    style: "morph",
  });
  // The tip is 12 along the line from 96, 8 past the corner, and 3 to its right side.
  assert.ok(morphed.some(({ x, y }) => Math.hypot(x - 97, y - 8) < 1e-6));
});

test("stamps are filled, a dash stays the stroke's own, and effects are chained", () => {
  const shape = { data: "M0 0 L12 3 L0 6 Z" };
  const stamped = { kind: "stamped", shape, advance: 20, style: "rotate" };
  assert.equal(draw(stamped).op, "fill");
  const dash = { kind: "dash", intervals: [6, 4], phase: 1 };
  const corner = { kind: "corner", radius: 10 };
  assert.deepEqual(draw(dash).stroke.dash, [6, 4]);
  const both = draw({ kind: "chain", outer: dash, inner: corner });
  assert.deepEqual(both.stroke.dash, [6, 4]);
  assert.ok(both.path.segments.some(({ kind }) => kind === "quad"));
  const cut = draw({ kind: "chain", outer: corner, inner: dash });
  assert.equal(cut.stroke.dash, undefined);
  assert.equal(starts(cut.path.segments).length, 14);
  assert.equal(draw({ kind: "wave" }).op, "unsupported");
});
