// Pictures of lengths that add two units (docs/en/source-model.md, Length sums): one box for
// each place of a style value that may hold such a length.
import type { Json } from "./cells.js";

type Style = Record<string, Json | string | number>;

/** `amount` of `unit` and `px` pixels. */
const sum = (amount: number, px: number, unit = "percent"): Json => ({
  sum: [
    { value: amount, unit },
    { value: px, unit: "px" },
  ],
});
const em = (amount: number, px: number): Json => sum(amount, px, "em");
const px = (value: number): Json => ({ value, unit: "px" });
const box = { width: "150px", height: "90px", background: "#dddddd" };
const solid = { ...box, background: "#2255cc" };

const stops = [
  { color: "#ff0000", start: sum(10, 10) },
  { color: "#00aa00", start: sum(50, -10), end: sum(50, 10) },
  { color: "#0000ff", start: sum(100, -20) },
];
const layer = (paint: Json, extra: Json = {}): Json => ({
  kind: "fillLayers",
  layers: [{ paint, ...extra }],
});
const plain = {
  kind: "linearGradient",
  angle: 90,
  stops: [{ color: "#ff8800" }, { color: "#0044ff" }],
};
const once = { repeat: { x: "noRepeat", y: "noRepeat" } };
const clip = (shape: Json): Json => ({ kind: "clipShape", clips: [{ shape }] });
const corners = (x: Json, y: Json): Json => ({
  topLeft: { x, y },
  topRight: { x, y },
  bottomRight: { x, y },
  bottomLeft: { x, y },
});
const center = {
  x: { alignment: 0, offset: sum(50, 12) },
  y: { alignment: 1, offset: sum(-50, -6) },
};

/** The style property a sum is in, the name of its picture, and the box that shows it. */
export const lengthSumPictures: [property: string, name: string, style: Style][] = [
  [
    "fillLayers",
    "size-of-two-units",
    {
      ...box,
      fillLayers: layer(plain, {
        size: { kind: "explicit", width: sum(50, 10), height: sum(50, -12) },
        ...once,
      }),
    },
  ],
  [
    "fillLayers",
    "position-of-two-units",
    {
      ...box,
      fillLayers: layer(plain, {
        size: { kind: "explicit", width: px(40), height: px(30) },
        position: {
          // A percentage of the free space is the alignment itself.
          x: { alignment: 0.2, offset: sum(1, 5, "rem") },
          y: { alignment: 1, offset: sum(-1, 4, "rem") },
        },
        ...once,
      }),
    },
  ],
  [
    "fillLayers",
    "stops-of-two-units",
    { ...box, fillLayers: layer({ kind: "linearGradient", angle: 90, stops }) },
  ],
  [
    "fillLayers",
    "radius-of-two-units",
    {
      ...box,
      fillLayers: layer({
        kind: "radialGradient",
        shape: "ellipse",
        center,
        extent: "farthestCorner",
        // Chrome takes no calculation with a percentage here.
        radius: { x: sum(2, 20, "rem"), y: sum(1, 10, "rem") },
        stops,
      }),
    },
  ],
  [
    "clipShape",
    "inset-of-two-units",
    {
      ...solid,
      clipShape: clip({
        inset: {
          top: sum(10, 5),
          right: sum(20, -5),
          bottom: sum(10, 3),
          left: sum(5, 12),
          round: corners(sum(10, 6), sum(20, 2)),
        },
      }),
    },
  ],
  [
    "clipShape",
    "circle-of-two-units",
    { ...solid, clipShape: clip({ circle: { radius: sum(20, 10), center } }) },
  ],
  [
    "clipShape",
    "ellipse-of-two-units",
    {
      ...solid,
      clipShape: clip({ ellipse: { radiusX: sum(20, 25), radiusY: sum(40, -4), center } }),
    },
  ],
  [
    "clipShape",
    "polygon-of-two-units",
    {
      ...solid,
      clipShape: clip({
        polygon: {
          points: [
            { x: sum(50, -10), y: px(0) },
            { x: sum(100, -8), y: sum(50, 6) },
            { x: sum(0, 9), y: sum(100, -7) },
          ],
        },
      }),
    },
  ],
  [
    "filter",
    "blur-of-two-units",
    {
      ...solid,
      filter: { kind: "filters", operations: [{ kind: "blur", radius: em(0.1, 1) }] },
    },
  ],
];

const tracks = (...list: Json[]): Json => ({ kind: "tracks", tracks: list });

/** The style of a grid with four items, one track of which adds two units. */
export const trackSumPictures: [property: string, name: string, style: Style][] = [
  [
    "gridTemplateColumns",
    "sum-in-a-wide-grid",
    { width: "190px", gridTemplateColumns: tracks(sum(50, -24), { fr: 1 }) },
  ],
  [
    "gridTemplateColumns",
    "sum-in-a-grid-as-wide-as-its-items",
    { float: "left", gridTemplateColumns: tracks(sum(50, 12), px(44)) },
  ],
  [
    "gridTemplateColumns",
    "sum-as-the-least-width",
    { width: "190px", gridTemplateColumns: tracks({ min: sum(20, 9), max: { fr: 1 } }, px(90)) },
  ],
  [
    "gridTemplateRows",
    "sum-in-a-high-grid",
    { width: "190px", height: "120px", gridTemplateRows: tracks(sum(50, -14), { fr: 1 }) },
  ],
  [
    "gridTemplateRows",
    "sum-in-a-grid-as-high-as-its-items",
    { width: "190px", gridTemplateRows: tracks(sum(50, 7), px(20)) },
  ],
];
