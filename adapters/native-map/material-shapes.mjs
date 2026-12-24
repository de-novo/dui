// The named shapes of Material 3 as `MaterialShapes.….toShape(startAngle)` lays them out, as shares of the
// box. rules/input/material-shapes.v1.json has the outlines that the library answers.
import { readFileSync } from "node:fs";
import { boundsOf, shifted, turned } from "./outline-moves.mjs";

const { shapes, centers } = JSON.parse(readFileSync(new URL("../../rules/input/material-shapes.v1.json", import.meta.url), "utf8"));

function segmentsOf([start, ...curves]) {
  const cubics = curves.map(([x1, y1, x2, y2, x, y]) => ({ kind: "cubic", x1, y1, x2, y2, x, y }));
  return [{ kind: "move", x: start[0], y: start[1] }, ...cubics, { kind: "close" }];
}

/** The outline of a named shape as shares of the box, or undefined. With an angle other than zero
 * the outline starts there: it turns around its center, and its bounds stay in the middle. */
export function namedOutline(name, startAngle = 0) {
  if (typeof name !== "string" || !Object.hasOwn(shapes, name) || !Number.isInteger(startAngle)) return;
  let segments = segmentsOf(shapes[name]);
  if (startAngle !== 0) {
    const [x, y] = centers[name];
    const [start] = segments;
    segments = turned(segments, startAngle - (Math.atan2(start.y - y, start.x - x) * 180) / Math.PI, { x, y });
    const { left, top, right, bottom } = boundsOf(segments, { handles: true });
    segments = shifted(segments, 0.5 - (left + right) / 2, 0.5 - (top + bottom) / 2);
  }
  return segments;
}
