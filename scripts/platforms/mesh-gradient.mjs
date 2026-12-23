// SwiftUI's mesh gradient as a shading (`GraphicsContext.Shading.meshGradient`):
//   { kind: mesh, width, height, points: [{ x, y }], colors, smoothsColors, background,
//     colorSpace: device | perceptual }
// with the points in the space of the context, row by row. Apple documents the patches, not how
// a color runs inside one. Measured on macOS 26 (rules/controls/measured/swiftui-drawing.v1.json):
// between two rows and two columns every component runs linearly with the place, or, when the
// colors are smoothed (the default), along the cubic whose slope at a row or column is the
// mean of the two steps beside it, and zero where the steps turn and at the ends.
//
// Colors that run in straight rows and columns are strips: each strip mixes the colors
// along its two edges, two gradients that fade into one another and add up. A mesh with
// other points bends its patches in a way the measurements do not settle; it is reported.
import { color as hexColor } from "./paint-source.mjs";

/** The steps a smoothed run of colors is written in. */
const STEPS = 12;
const EPSILON = 1e-6;
const near = (a, b) => Math.abs(a - b) < EPSILON;

const components = (hex) =>
  [1, 3, 5, 7].map((at) => parseInt(hex.slice(at, at + 2), 16));

const hex = (parts) =>
  "#" +
  parts
    .map((part) =>
      Math.round(Math.min(255, Math.max(0, part)))
        .toString(16)
        .padStart(2, "0"),
    )
    .join("");

/** The slope at `at` of a smoothed run through `values`. */
function slope(values, at) {
  if (at === 0 || at === values.length - 1) return 0;
  const [before, after] = [
    values[at] - values[at - 1],
    values[at + 1] - values[at],
  ];
  return before * after <= 0 ? 0 : (before + after) / 2;
}

/** The value `t` of the way from `values[at]` to the next. */
function between(values, at, t, smooth) {
  const [a, b] = [values[at], values[at + 1]];
  if (!smooth) return a + t * (b - a);
  const rise = t * t * (3 - 2 * t);
  return (
    a +
    rise * (b - a) +
    t * (1 - t) * (1 - t) * slope(values, at) -
    t * t * (1 - t) * slope(values, at + 1)
  );
}

/** The places along an axis where the colors are written, each with its index and part. */
const places = (lines, smooth) => [
  ...lines.slice(0, -1).flatMap((_, at) =>
    Array.from({ length: smooth ? STEPS : 1 }, (_, step) => {
      const t = step / (smooth ? STEPS : 1);
      return { at, t, along: lines[at] + t * (lines[at + 1] - lines[at]) };
    }),
  ),
  { at: lines.length - 2, t: 1, along: lines.at(-1) },
];

/** The columns, rows and colors of a mesh, or the reason they are not drawn. */
function grid(mesh) {
  const { width, height, points = [], colors = [] } = mesh;
  if (!(width > 1 && height > 1) || points.length !== width * height)
    return "a mesh gradient needs a point for each of its rows and columns";
  const read = colors.map(hexColor);
  if (read.length !== points.length || read.some((c) => !c))
    return "a color of the mesh gradient was not recorded";
  if (mesh.colorSpace === "perceptual")
    return "a mesh gradient mixed in a perceptual space is not modeled";
  const [xs, ys] = [
    points.slice(0, width).map(({ x }) => x),
    Array.from({ length: height }, (_, row) => points[row * width].y),
  ];
  const straight = points.every(
    ({ x, y }, at) =>
      near(x, xs[at % width]) && near(y, ys[Math.floor(at / width)]),
  );
  const rising = [xs, ys].every((list) =>
    list.every((value, at) => at === 0 || value > list[at - 1]),
  );
  if (!straight || !rising)
    return "the patches of a mesh gradient with bent rows or columns are not modeled";
  return {
    xs,
    ys,
    rows: ys.map((_, row) =>
      read.slice(row * width, (row + 1) * width).map(components),
    ),
  };
}

/** The colors along one row of places, as gradient stops. */
function stopsAt({ xs, rows }, { at, t }, across, smooth) {
  const [left, right] = [xs[0], xs.at(-1)];
  return across.map((place) => ({
    offset: (place.along - left) / (right - left),
    color: hex(
      [0, 1, 2, 3].map((part) =>
        between(
          rows.map((row) =>
            between(
              row.map((color) => color[part]),
              place.at,
              place.t,
              smooth,
            ),
          ),
          at,
          t,
          smooth,
        ),
      ),
    ),
  }));
}

const gradient = (from, to, stops) => ({
  kind: "linearGradient",
  x0: from[0],
  y0: from[1],
  x1: to[0],
  y1: to[1],
  stops,
});

/** The strip between two rows of places: each edge's colors, fading toward the other edge. */
function strip(mesh, [top, bottom], across, smooth) {
  const [left, right] = [mesh.xs[0], mesh.xs.at(-1)];
  const segments = [
    { kind: "move", x: left, y: top.along },
    { kind: "line", x: right, y: top.along },
    { kind: "line", x: right, y: bottom.along },
    { kind: "line", x: left, y: bottom.along },
    { kind: "close" },
  ];
  const plain = { opacity: 1, blend: "source-over" };
  return [
    [top, bottom],
    [bottom, top],
  ].flatMap(([edge, other]) => [
    { op: "beginLayer", opacity: 1, blend: "lighter" },
    {
      op: "fill",
      path: { segments },
      fillRule: "nonzero",
      paint: {
        source: gradient(
          [left, 0],
          [right, 0],
          stopsAt(mesh, edge, across, smooth),
        ),
        ...plain,
      },
    },
    {
      op: "fill",
      fillRule: "nonzero",
      wholeDrawing: true,
      paint: {
        source: gradient(
          [0, edge.along],
          [0, other.along],
          [
            { offset: 0, color: "#000000ff" },
            { offset: 1, color: "#00000000" },
          ],
        ),
        ...plain,
        blend: "destination-in",
      },
    },
    { op: "endLayer" },
  ]);
}

/**
 * The commands that paint a mesh gradient in a shape. `shape(paint)` gives the commands of
 * the shape in a model paint.
 */
export function meshCommands(paint, shape, unsupported) {
  const mesh = grid(paint.shader);
  if (typeof mesh === "string") return [unsupported("paint", mesh)];
  const smooth = paint.shader.smoothsColors !== false;
  const [across, down] = [places(mesh.xs, smooth), places(mesh.ys, smooth)];
  const plain = { opacity: 1, blend: "source-over" };
  const flat = (color, blend) => ({
    source: { kind: "color", color },
    ...plain,
    blend,
  });
  const background = hexColor(paint.shader.background ?? [0, 0, 0, 0]);
  return [
    {
      op: "beginLayer",
      opacity: paint.alpha ?? 1,
      blend: paint.blend ?? "source-over",
    },
    ...down
      .slice(0, -1)
      .flatMap((row, at) => strip(mesh, [row, down[at + 1]], across, smooth)),
    ...(background && !background.endsWith("00")
      ? [
          {
            op: "fill",
            fillRule: "nonzero",
            wholeDrawing: true,
            paint: flat(background, "destination-over"),
          },
        ]
      : []),
    ...shape(flat("#000000ff", "destination-in")),
    { op: "endLayer" },
  ];
}
