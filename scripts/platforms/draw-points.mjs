// Points drawn by a point mode (Compose `DrawScope.drawPoints`, `Canvas.drawPoints` and
// `drawRawPoints`; Flutter `Canvas.drawPoints` and `drawRawPoints`). Both document the
// same three modes, ignoring the paint's style:
//   points   each point alone: a circle of the stroke width's diameter when the cap is
//            round, else an axis-aligned square with sides of the stroke width, filled;
//   lines    each pair of points a line segment, an odd last point ignored, stroked;
//   polygon  the whole sequence one line, stroked.
// The recorder writes { mode: points|lines|polygon, points: [{ x, y }] or [x, y, ...],
// paint }. A width of 0 is a hairline of one device pixel and is reported.

/** The points of a recorded list: objects or a flat list of coordinates. */
function pointsOf(list) {
  if (!Array.isArray(list)) return [];
  if (list.every((p) => typeof p === "number")) {
    const out = [];
    for (let k = 0; k + 1 < list.length; k += 2)
      out.push({ x: list[k], y: list[k + 1] });
    return out;
  }
  return list.filter((p) => Number.isFinite(p?.x) && Number.isFinite(p?.y));
}

/** A circle of `radius` around a point, as a closed arc. */
const dot = ({ x, y }, radius) => [
  {
    kind: "arc",
    cx: x,
    cy: y,
    rx: radius,
    ry: radius,
    rotation: 0,
    start: 0,
    end: 2 * Math.PI,
    counterclockwise: false,
  },
  { kind: "close" },
];

/** An axis-aligned square with sides `side` around a point. */
const square = ({ x, y }, side) => {
  const h = side / 2;
  return [
    { kind: "move", x: x - h, y: y - h },
    { kind: "line", x: x + h, y: y - h },
    { kind: "line", x: x + h, y: y + h },
    { kind: "line", x: x - h, y: y + h },
    { kind: "close" },
  ];
};

/**
 * The commands that draw the points. `painted(path, paint, fillRule, forceStroke)` is the
 * drawing converter's own.
 */
export function pointCommands(v, { painted, unsupported }) {
  const paint = v.paint ?? {};
  const width = paint.strokeWidth ?? 0;
  if (!(width > 0))
    return [
      unsupported("drawPoints", "a hairline point (width 0) is not modeled"),
    ];
  const points = pointsOf(v.points);
  if (!points.length) return [];
  const mode = v.mode ?? "points";
  if (mode === "points") {
    const segments = points.flatMap((p) =>
      (paint.cap ?? "butt") === "round" ? dot(p, width / 2) : square(p, width),
    );
    return painted({ segments }, { ...paint, style: "fill" });
  }
  if (mode === "lines") {
    const segments = [];
    for (let k = 0; k + 1 < points.length; k += 2)
      segments.push(
        { kind: "move", ...points[k] },
        { kind: "line", ...points[k + 1] },
      );
    return segments.length
      ? painted({ segments }, { ...paint, style: "stroke" }, "nonzero", true)
      : [];
  }
  if (mode === "polygon") {
    const [first, ...rest] = points;
    const segments = [
      { kind: "move", ...first },
      ...rest.map((p) => ({ kind: "line", ...p })),
    ];
    return painted(
      { segments },
      { ...paint, style: "stroke" },
      "nonzero",
      true,
    );
  }
  return [unsupported("drawPoints", `the point mode ${mode} is not modeled`)];
}
