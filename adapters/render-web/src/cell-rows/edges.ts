// A round notch cut into one edge of a box (Material `BottomAppBar`'s cradle, Flutter
// `BottomAppBar.notchMargin`), which CSS has no property for. Its meaning is plain geometry:
// - a circle of the cutout radius plus its margin, centred on the edge at the cutout centre
//   (a percentage is of the edge's length) and moved the offset out of the box;
// - at each side a fillet circle of the fillet radius, tangent to the edge inside the box
//   and to the cut circle from outside, so that the outline turns smoothly into the notch;
// - a fillet wider than the straight edge beside the notch shrinks until it fits.
// The reference writes that outline as a CSS Shapes 2 `shape()` of lines and true circular
// arcs that clips the box. Its lengths stay in the declared units; the browser resolves
// them on the element (CSS Values 4 typed arithmetic turns each into a number of pixels).
import type { Json } from "../cells.js";
import type { View } from "../fixturelib.js";
import {
  cssValue,
  div,
  row,
  smallLength,
  stage,
  target,
  type CellRow,
  type ReferenceCss,
  type Style,
} from "./kit.js";

const BOX = { width: 120, height: 60 };

/** A length of the element as a CSS number of pixels, or `fallback` when it is absent. */
function pixels(value: Json | undefined, view: View, fallback: string): string | undefined {
  if (value === undefined) return fallback;
  const text = cssValue(value, view);
  return text === undefined ? undefined : `(${text} / 1px)`;
}

/** The custom properties of the notch's numbers, each a CSS number of pixels. */
function notchNumbers(values: Record<string, Json>, view: View, length: number) {
  const center = values.edgeCutoutCenter;
  const c =
    center?.kind === "length" && center.unit === "percent"
      ? String((Number(center.value) / 100) * length)
      : pixels(center, view, String(length / 2));
  const parts = [
    pixels(values.edgeCutoutRadius, view, "0"),
    pixels(values.edgeCutoutMargin, view, "0"),
    pixels(values.edgeCutoutFilletRadius, view, "0"),
    pixels(values.edgeCutoutOffset, view, "0"),
  ];
  if (c === undefined || parts.some((part) => part === undefined)) return undefined;
  const [radius, margin, fillet, offset] = parts as string[];
  return [
    `--n-c: calc(${c})`,
    `--n-r: calc(max(${radius}, 0) + max(${margin}, 0))`,
    `--n-o: calc(${offset})`,
    `--n-room: min(var(--n-c), ${length} - var(--n-c))`,
    // The widest fillet whose tangent point on the edge stays on the edge.
    `--n-f: max(min(max(${fillet}, 0), var(--n-room) * var(--n-room) / (var(--n-r) - var(--n-o)) / 2 - (var(--n-r) + var(--n-o)) / 2), 0)`,
    // How far along the edge a fillet's centre lies from the cut circle's centre.
    `--n-d: sqrt(max(pow(var(--n-r) + var(--n-f), 2) - pow(var(--n-f) + var(--n-o), 2), 0))`,
    // The point where a fillet touches the cut circle, on the line between their centres.
    `--n-k: calc(var(--n-r) / (var(--n-r) + var(--n-f)))`,
    `--n-ta: calc(var(--n-d) * var(--n-k))`,
    `--n-tb: calc((var(--n-f) + var(--n-o)) * var(--n-k) - var(--n-o))`,
  ];
}

type Point = [along: string, depth: string];
/**
 * A number of pixels as a length on a grid of 1/1024 px (CSS Values 4 `round()`, which
 * rounds a half up). Chrome snaps the edges of a shape to a finer grid of its own, so the
 * pixels of a curve jump when a point crosses a snap by any amount; on the grid, two
 * computations of the same point draw the same pixels, and no point moves by 0.0005 px.
 */
const px = (number: string) => `round(nearest, calc((${number}) * 1px), calc(1px / 1024))`;

/** The outline of the box with its notch, as `shape()` commands along and into the edge. */
function notchedShape(edge: string, along: number, depth: number): string {
  const place = ([a, b]: Point): string =>
    ({
      top: `${px(a)} ${px(b)}`,
      bottom: `${px(a)} ${px(`${depth} - ${b}`)}`,
      left: `${px(b)} ${px(a)}`,
      right: `${px(`${depth} - ${b}`)} ${px(a)}`,
    })[edge] ?? "";
  // Reflected outlines (bottom, left) turn the other way round.
  const turn = (sweep: "cw" | "ccw") =>
    edge === "bottom" || edge === "left" ? (sweep === "cw" ? "ccw" : "cw") : sweep;
  const arc = (to: Point, radius: string, sweep: "cw" | "ccw") =>
    `arc to ${place(to)} of ${px(radius)} ${turn(sweep)} small`;
  const f = "var(--n-f)";
  const r = "var(--n-r)";
  return `shape(${[
    `from ${place(["0", "0"])}`,
    `line to ${place(["var(--n-c) - var(--n-d)", "0"])}`,
    arc(["var(--n-c) - var(--n-ta)", "var(--n-tb)"], f, "cw"),
    // The cut circle in two halves, each less than a half turn, through its deepest point.
    arc(["var(--n-c)", "var(--n-r) - var(--n-o)"], r, "ccw"),
    arc(["var(--n-c) + var(--n-ta)", "var(--n-tb)"], r, "ccw"),
    arc(["var(--n-c) + var(--n-d)", "0"], f, "cw"),
    `line to ${place([String(along), "0"])}`,
    `line to ${place([String(along), String(depth)])}`,
    `line to ${place(["0", String(depth)])}`,
    "close",
  ].join(", ")})`;
}

/** A declared pixel size of the element. */
const declaredPx = (value: Json | undefined) =>
  value?.kind === "length" && value.unit === "px" ? Number(value.value) : undefined;

/**
 * The notch of the box's winning values, written once, by the row of its edge. The boxes of
 * these scenes are sized in pixels and have no border or corner radius. A box without a cut
 * circle gets the shape of the whole box, which clips nothing.
 */
const notchCss: ReferenceCss = (_value, view, values) => {
  const edge = values.edgeCutoutEdge;
  if (edge?.kind !== "keyword" || !["top", "right", "bottom", "left"].includes(String(edge.value)))
    return [];
  const width = declaredPx(values.width);
  const height = declaredPx(values.height);
  if (width === undefined || height === undefined) return [];
  const side = String(edge.value);
  const across = side === "top" || side === "bottom";
  const [along, depth] = across ? [width, height] : [height, width];
  const numbers = notchNumbers(values, view, along);
  if (!numbers) return [];
  return [...numbers, `clip-path: ${notchedShape(side, along, depth)}`];
};

/** The other rows' values are read by the edge's row. */
const none: ReferenceCss = () => [];

/** Lengths of about `px` CSS pixels in every unit, in both views. */
const about = (target: number) => (unit: string) =>
  unit === "percent" ? (target / BOX.width) * 100 : (smallLength(unit) * target) / 6;

const notched = (style: Style) => () =>
  stage([
    target(
      div({
        marginTop: "20px",
        marginStart: "20px",
        width: `${BOX.width}px`,
        height: `${BOX.height}px`,
        background: "#2050c0",
        edgeCutoutEdge: "top",
        edgeCutoutRadius: "14px",
        edgeCutoutMargin: "4px",
        edgeCutoutFilletRadius: "6px",
        ...style,
      }),
    ),
  ]);

const MAPPING = "notch of the cut circle and its fillets, as the box's border shape";

export function edgeRows(): Record<string, CellRow> {
  const length = (
    target: number,
    contrast: number,
    scene: () => ReturnType<ReturnType<typeof notched>>,
  ) => ({
    value: `${target}px`,
    contrast: `${target * contrast}px`,
    lengthAmount: about(target),
    lengthContrast: (amount: number) => amount * contrast,
    scene,
    css: none,
  });
  return {
    edgeCutoutEdge: row(
      {
        value: "top",
        contrast: "none",
        keywordContrast: { none: "top" },
        scene: notched({}),
        css: notchCss,
      },
      MAPPING,
    ),
    // A centre in a viewport or container unit is 25 to 94 pixels in the narrow and wide
    // views, so that the notch stays on the edge at its value and its contrast in both.
    edgeCutoutCenter: row(
      {
        ...length(40, 0.8, notched({})),
        lengthAmount: (unit) => (/^([sld]?v|cq)/.test(unit) ? 6.5 : about(40)(unit)),
      },
      MAPPING,
    ),
    edgeCutoutRadius: row(length(12, 2, notched({})), MAPPING),
    edgeCutoutMargin: row(length(6, 3, notched({})), MAPPING),
    edgeCutoutFilletRadius: row(length(6, 2.5, notched({ edgeCutoutCenter: "30px" })), MAPPING),
    // A cut circle of 30px, so that the shared clamp cell's 24px still cuts the edge.
    edgeCutoutOffset: row(length(6, 2, notched({ edgeCutoutRadius: "26px" })), MAPPING),
  };
}
