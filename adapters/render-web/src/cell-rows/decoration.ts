// Where a box paints itself, where the platforms differ from CSS: `decorationArea` (an Android
// view on its way to another size) is the rectangle on which the box paints its background,
// borders and round corners in place of its border box, while its content keeps its layout
// (source model, `decorationArea`). The reference draws that paint as an absolutely placed
// box at the rectangle, under the content, with percentages of the border box: an
// `inset(12% 16%)` of the scene's 100x60 box is the 68x45.6 rectangle at (16, 7.2).
import type { Json } from "../cells.js";
import type { View } from "../fixturelib.js";
import { cssValue, div, row, stage, target, type CellRow } from "./kit.js";

type Rectangle = { x: number; y: number; width: number; height: number };

const px = (values: Record<string, Json>, property: string): number => {
  const own = values[property];
  return own?.kind === "length" && own.unit === "px" ? Number(own.value) : 0;
};

/** The element's border box from its declared width and height. */
function borderBox(values: Record<string, Json>): [width: number, height: number] {
  const sizing = values.boxSizing;
  const frame =
    sizing?.kind === "keyword" && sizing.value === "border-box" ? 0 : 2 * px(values, "borderWidth");
  return [px(values, "width") + frame, px(values, "height") + frame];
}

/** The rectangle of one `inset()`, `xywh()` or `rect()` in a box of `width` by `height`. */
function rectangle(input: Json, width: number, height: number): Rectangle | undefined {
  if (input.kind !== "clipShape" || (input.clips ?? []).length !== 1) return undefined;
  const shape = input.clips[0].shape ?? {};
  const length = (part: Json | string | undefined, basis: number, auto: number) => {
    if (part === "auto") return auto;
    if (typeof part !== "object" || part === null) return Number.NaN;
    if (part.unit === "percent") return (Number(part.value) * basis) / 100;
    return part.unit === "px" ? Number(part.value) : Number.NaN;
  };
  if (shape.xywh) {
    const { x, y, width: w, height: h } = shape.xywh;
    return {
      x: length(x, width, 0),
      y: length(y, height, 0),
      width: length(w, width, 0),
      height: length(h, height, 0),
    };
  }
  const edges = shape.inset ?? shape.rect;
  if (!edges) return undefined;
  const [left, top] = [length(edges.left, width, 0), length(edges.top, height, 0)];
  // An inset is measured from the far edges, a `rect()` from the near ones.
  const right = shape.inset
    ? width - length(edges.right, width, 0)
    : length(edges.right, width, width);
  const bottom = shape.inset
    ? height - length(edges.bottom, height, 0)
    : length(edges.bottom, height, height);
  return { x: left, y: top, width: right - left, height: bottom - top };
}

const ownArea = (values: Record<string, Json>): Rectangle | undefined => {
  const own = values.decorationArea;
  return own ? rectangle(own, ...borderBox(values)) : undefined;
};

/** The box's own paint, at the rectangle, under its content. */
function paintBox(values: Record<string, Json>, view: View): string {
  const area = ownArea(values);
  if (!area || area.width <= 0 || area.height <= 0) return "";
  const border = px(values, "borderWidth");
  const css = (property: string) => {
    const own = values[property];
    return own ? cssValue(own, view) : undefined;
  };
  const style = [
    "position: absolute",
    "z-index: -1",
    "box-sizing: border-box",
    `left: ${area.x - border}px`,
    `top: ${area.y - border}px`,
    `width: ${area.width}px`,
    `height: ${area.height}px`,
    `background-color: ${css("background") ?? "transparent"}`,
    `border: ${border}px ${css("borderStyle") ?? "none"} ${css("borderColor") ?? "currentcolor"}`,
    `border-radius: ${css("borderRadius") ?? "0"}`,
  ];
  return `<div style="${style.join("; ")}"></div>`;
}

/** A framed box with round corners and a line of text, which keeps its place. */
const framedBox = () =>
  stage([
    target(
      div(
        {
          boxSizing: "border-box",
          width: "100px",
          height: "60px",
          background: "#d0d8f0",
          borderWidth: "4px",
          borderStyle: "solid",
          borderColor: "#2060d0",
          borderRadius: "8px",
        },
        "Ag",
      ),
    ),
  ]);

export function decorationRows(): Record<string, CellRow> {
  return {
    decorationArea: {
      ...row({
        value: {
          kind: "clipShape",
          clips: [
            {
              shape: {
                // Not the rectangle of the shared xywh() example, which differs only in
                // its round corners, and those the area does not have.
                xywh: {
                  x: { value: 20, unit: "px" },
                  y: { value: 10, unit: "px" },
                  width: { value: 50, unit: "px" },
                  height: { value: 30, unit: "px" },
                },
              },
            },
          ],
        },
        contrast: "none",
        scene: framedBox,
        // The box keeps its border widths, without their colour, and is the layer's
        // containing block and stacking context.
        css: (_input, _view, values) =>
          ownArea(values)
            ? ["position: relative", "z-index: 0", "background: none", "border-color: transparent"]
            : [],
        appendHtml: (_input, view, values) => paintBox(values, view),
      }),
      mapping: "construction of the box's own paint on a layer at the rectangle, under its content",
    },
  };
}
