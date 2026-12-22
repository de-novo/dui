// Pictures of `boxPath` clip shapes, CSS Shapes 2 `shape()`: paths whose coordinates are
// lengths and percentages of the box, so a percentage path stretches with the box.
import type { Json } from "./cells.js";
import type { PictureKit } from "./scroll-anchor-pictures.js";

const pct = (value: number) => ({ value, unit: "percent" });
const px = (value: number) => ({ value, unit: "px" });
const point = (x: Json, y: Json) => ({ x, y });

const clip = (segments: Json[], fillRule?: string): Json => ({
  kind: "clipShape",
  clips: [{ shape: { boxPath: { segments, ...(fillRule ? { fillRule } : {}) } } }],
});

const move = (x: Json, y: Json) => ({ kind: "move", ...point(x, y) });
const line = (x: Json, y: Json) => ({ kind: "line", ...point(x, y) });
const close = { kind: "close" };

const values: [string, Json][] = [
  [
    "box-path-triangle",
    clip([move(pct(50), pct(0)), line(pct(100), pct(100)), line(pct(0), pct(100)), close]),
  ],
  [
    "box-path-ellipse",
    clip([
      move(pct(50), pct(0)),
      {
        kind: "arc",
        rx: pct(50),
        ry: pct(50),
        rotation: 0,
        largeArc: false,
        sweep: true,
        ...point(pct(50), pct(100)),
      },
      {
        kind: "arc",
        rx: pct(50),
        ry: pct(50),
        rotation: 0,
        largeArc: false,
        sweep: true,
        ...point(pct(50), pct(0)),
      },
      close,
    ]),
  ],
  [
    "box-path-curves",
    clip([
      move(px(0), pct(100)),
      { kind: "quadratic", x1: pct(25), y1: px(0), ...point(pct(50), pct(50)) },
      {
        kind: "cubic",
        x1: pct(60),
        y1: pct(100),
        x2: pct(90),
        y2: px(0),
        ...point(pct(100), pct(100)),
      },
      close,
    ]),
  ],
  [
    "box-path-evenodd",
    clip(
      [
        move(pct(0), pct(0)),
        line(pct(100), pct(0)),
        line(pct(100), pct(100)),
        line(pct(0), pct(100)),
        close,
        move(pct(25), pct(25)),
        line(pct(75), pct(25)),
        line(pct(75), pct(75)),
        line(pct(25), pct(75)),
        close,
      ],
      "evenodd",
    ),
  ],
];

/** Each path clips a 160x90 box with text, so that every edge shows. */
export function boxPathPictures(kit: PictureKit): void {
  kit.pictures("clipShape", values, (style) => [
    kit.div({ width: "160px", height: "90px", background: "#4080ff", ...style }, "Ag Moon"),
  ]);
}
