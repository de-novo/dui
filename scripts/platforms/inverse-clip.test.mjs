import assert from "node:assert/strict";
import test from "node:test";
import {
  inverseClipCommands,
  placeInverseClips,
  windingBound,
} from "./inverse-clip.mjs";

const polygon = (...points) => ({
  segments: [
    ...points.map(([x, y], at) => ({ kind: at ? "line" : "move", x, y })),
    { kind: "close" },
  ],
});

/** How often a path of lines winds around a point (a ray to the right, y down). */
function winding(path, [px, py]) {
  let wind = 0;
  let start;
  let last;
  const edge = ([x0, y0], [x1, y1]) => {
    if (
      y0 <= py &&
      y1 > py &&
      (x1 - x0) * (py - y0) - (px - x0) * (y1 - y0) > 0
    )
      wind += 1;
    if (
      y0 > py &&
      y1 <= py &&
      (x1 - x0) * (py - y0) - (px - x0) * (y1 - y0) < 0
    )
      wind -= 1;
  };
  for (const s of path.segments) {
    if (s.kind === "move") {
      if (last && start) edge(last, start);
      start = last = [s.x, s.y];
    } else if (s.kind === "line") {
      edge(last, [s.x, s.y]);
      last = [s.x, s.y];
    } else if (s.kind === "close") {
      edge(last, start);
      last = start;
    }
  }
  if (last && start) edge(last, start);
  return wind;
}

const inside = (clips, point) =>
  clips.every((clip) => {
    const w = winding(clip.path, point);
    return clip.fillRule === "evenodd" ? w % 2 !== 0 : w !== 0;
  });

test("an inverse clip keeps exactly where the path winds 0 times", () => {
  // A square wound twice in its middle: (40, 40) is wound twice, (20, 20) once.
  const twice = {
    segments: [
      ...polygon([10, 10], [70, 10], [70, 70], [10, 70]).segments,
      ...polygon([30, 30], [50, 30], [50, 50], [30, 50]).segments,
    ],
  };
  const clips = placeInverseClips(
    inverseClipCommands(
      { kind: "path", path: twice, fillRule: "nonzero" },
      () => undefined,
    ),
    { width: 100, height: 100 },
  );
  assert.ok(clips.every((clip) => clip.op === "clip" && !clip.inverse));
  assert.equal(inside(clips, [5, 5]), true);
  assert.equal(inside(clips, [95, 50]), true);
  assert.equal(inside(clips, [20, 20]), false);
  assert.equal(inside(clips, [40, 40]), false);
  const evenodd = placeInverseClips(
    inverseClipCommands(
      { kind: "path", path: twice, fillRule: "evenodd" },
      () => undefined,
    ),
    { width: 100, height: 100 },
  );
  assert.equal(evenodd.length, 1);
  assert.equal(inside(evenodd, [40, 40]), true);
  assert.equal(inside(evenodd, [20, 20]), false);
});

test("the rectangle covers the drawing in the space of the clip", () => {
  const clips = placeInverseClips(
    [
      { op: "transform", matrix: [2, 0, 0, 2, 50, 0] },
      {
        op: "clip",
        path: polygon([0, 0], [10, 0], [10, 10]),
        fillRule: "evenodd",
        inverse: true,
      },
    ],
    { width: 100, height: 100 },
  );
  // The drawing's corner (100, 100) is (25, 50) under the transform.
  assert.equal(inside(clips.slice(1), [24, 49]), true);
  assert.equal(
    placeInverseClips(
      [
        { op: "transform", matrix: [0, 0, 0, 0, 0, 0] },
        {
          op: "clip",
          path: polygon([0, 0], [1, 0], [1, 1]),
          fillRule: "nonzero",
          inverse: true,
        },
      ],
      { width: 10, height: 10 },
    )[1].op,
    "unsupported",
  );
});

test("the outside of a union is both outsides, and other combinations are reported", () => {
  const square = {
    kind: "path",
    path: polygon([0, 0], [1, 0], [1, 1], [0, 1]),
    fillRule: "nonzero",
  };
  const report = (name, reason) => ({ op: "unsupported", name, reason });
  assert.equal(
    inverseClipCommands(
      { kind: "combine", operation: "union", first: square, second: square },
      report,
    ).length,
    2,
  );
  assert.equal(
    inverseClipCommands(
      { kind: "combine", operation: "xor", first: square, second: square },
      report,
    )[0].op,
    "unsupported",
  );
  assert.equal(windingBound(square.path), 5);
});
