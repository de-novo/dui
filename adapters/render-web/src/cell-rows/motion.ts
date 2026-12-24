// Motion paths: the path a box is placed on, the place along it, the box's turn, the point of
// the box on the path and where a path without its own start begins (CSS Motion Path 1). The
// scenes are those of the pictures in `src/pictures.ts`.
import type { Json } from "../cells.js";
import { clipShapeCss, type View } from "../fixturelib.js";
import { bareLength, clip, clipShapeCellValue } from "../clip-shape-values.js";
import {
  cssValue,
  div,
  row,
  SMALL_LENGTHS,
  stage,
  target,
  type CellRow,
  type Style,
} from "./kit.js";

/** A path of straight segments, as the model writes one. */
const lines = (points: [number, number][]): Json =>
  clip({
    path: {
      segments: points.map(([x, y], index) => ({ kind: index ? "line" : "move", x, y })),
    },
  });

// Level, so that a box placed on it is not turned and its edges stay on whole pixels.
const LEVEL = lines([
  [10, 50],
  [150, 50],
]);
// Rising, so that `auto` turns the box and `fixed` does not.
const RISING = lines([
  [20, 80],
  [140, 20],
]);
// A circle without a centre starts at the offset position.
const AROUND = clip({ circle: { radius: bareLength(30) } });

/** `offset-path`: the model's straight-segment paths as SVG path data, other shapes as CSS. */
function pathCss(input: Json, view: View): string | undefined {
  if (input.kind === "keyword") return String(input.value);
  const segments = input.clips?.[0]?.shape?.path?.segments as Json[] | undefined;
  if (!segments) return clipShapeCss(input, view);
  const data = segments.map(({ kind, x, y }) => `${kind === "move" ? "M" : "L"}${x} ${y}`);
  return `path("${data.join(" ")}")`;
}

/** `offset-rotate` from its mode and angle: `fixed` is the angle alone. */
function rotateCss(values: Record<string, Json>): string[] {
  const mode = values.offsetRotateMode?.value ?? "auto";
  const angle = Number(values.offsetRotateAngle?.value ?? 0);
  return [`offset-rotate: ${mode === "fixed" ? "" : `${mode} `}${angle}deg`];
}

/**
 * `offset-anchor` or `offset-position` from both axes. An unset axis takes the property's
 * initial keyword; one keyword for both axes is written as is. Otherwise an `auto` anchor
 * axis is the transform origin's, here the centre, and a `normal` position axis the centre.
 */
function pointCss(css: string, property: string, initial: string) {
  return (_input: Json, view: View, values: Record<string, Json>): string[] => {
    const set = [values[`${property}X`], values[`${property}Y`]];
    const words = set.map((axis) => (axis ? (axis.kind === "keyword" ? axis.value : "") : initial));
    if (words[0] && words[0] === words[1]) return [`${css}: ${words[0]}`];
    if (css === "offset-position" && words.includes("auto")) return [];
    const parts = set.map((axis, index) => (words[index] ? "50%" : cssValue(axis, view)));
    return parts.every(Boolean) ? [`${css}: ${parts.join(" ")}`] : [];
  };
}

export function motionRows(): Record<string, CellRow> {
  const along = (style: Style) => () =>
    stage([
      target(
        div(
          {
            position: "absolute",
            top: "0px",
            left: "0px",
            width: "40px",
            height: "20px",
            background: "#ff8000",
            ...style,
          },
          [div({ width: "10px", height: "20px", background: "#0000ff" })],
        ),
      ),
    ]);
  const level = { offsetPath: LEVEL, offsetRotateMode: "fixed" };
  const anchor = pointCss("offset-anchor", "offsetAnchor", "auto");
  const position = pointCss("offset-position", "offsetPosition", "normal");
  return {
    offsetPath: row(
      {
        value: clipShapeCellValue("circle"),
        contrast: "none",
        scene: along({ offsetDistance: "20%", offsetRotateMode: "fixed" }),
        css: (input, view) => {
          const path = pathCss(input, view);
          return path ? [`offset-path: ${path}`] : [];
        },
      },
      "offset-path",
    ),
    offsetDistance: row(
      {
        value: "40px",
        contrast: "90px",
        scene: along(level),
        css: (input, view) => {
          const distance = cssValue(input, view);
          return distance ? [`offset-distance: ${distance}`] : [];
        },
      },
      "offset-distance",
    ),
    offsetRotateMode: row(
      {
        value: "fixed",
        contrast: "auto",
        scene: along({ offsetPath: RISING, offsetDistance: "50%" }),
        css: (_input, _view, values) => rotateCss(values),
      },
      "offset-rotate",
    ),
    offsetRotateAngle: row(
      {
        value: 30,
        contrast: 0,
        numbers: [30, 0],
        scene: along({ offsetPath: LEVEL, offsetDistance: "50%", offsetRotateMode: "fixed" }),
        css: (_input, _view, values) => rotateCss(values),
      },
      "offset-rotate",
    ),
    offsetAnchorX: row(
      {
        value: "0%",
        contrast: "100%",
        // Small lengths: the shared ones put the box's point past the stage at 1440px wide.
        ...SMALL_LENGTHS,
        scene: along({ ...level, offsetDistance: "50%" }),
        css: anchor,
      },
      "offset-anchor",
    ),
    offsetAnchorY: row(
      {
        value: "0%",
        contrast: "100%",
        ...SMALL_LENGTHS,
        scene: along({ ...level, offsetDistance: "50%" }),
        css: anchor,
      },
      "offset-anchor",
    ),
    offsetPositionX: row(
      {
        value: "0%",
        contrast: "100%",
        scene: along({ offsetPath: AROUND, offsetRotateMode: "fixed" }),
        css: position,
      },
      "offset-position",
    ),
    offsetPositionY: row(
      {
        value: "0%",
        contrast: "100%",
        scene: along({ offsetPath: AROUND, offsetRotateMode: "fixed" }),
        css: position,
      },
      "offset-position",
    ),
  };
}
