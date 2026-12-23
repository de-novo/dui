// The clip shape values of the generated cells: one example of each basic shape. The cell
// derivation probes the model validator with them, and the generator writes them.
import type { Json } from "./cells.js";

/** The clip shape forms a cell can test, after the rounded inset of the plain cell. */
export const CLIP_SHAPE_FORMS = ["inset", "xywh", "rect", "circle", "ellipse", "polygon", "box"];

export function bareLength(value: number, unit = "px"): Json {
  return { value, unit };
}

function clipShapeCorners(radius: number): Json {
  const corner = { x: bareLength(radius), y: bareLength(radius) };
  return { topLeft: corner, topRight: corner, bottomRight: corner, bottomLeft: corner };
}

export function clip(shapeValue: Json, referenceBox?: string): Json {
  return {
    kind: "clipShape",
    clips: [{ shape: shapeValue, ...(referenceBox ? { referenceBox } : {}) }],
  };
}

export function clipShapeCellValue(shape: string): Json {
  const percent = (amount: number) => ({ value: amount, unit: "percent" });
  switch (shape) {
    case "insetRound":
      return clip({
        inset: {
          top: percent(12),
          right: percent(16),
          bottom: percent(12),
          left: percent(16),
          round: clipShapeCorners(6),
        },
      });
    case "inset":
      // The visually hidden pattern: every edge inset by half the reference box
      // collapses the visible region to nothing.
      return clip({
        inset: {
          top: percent(50),
          right: percent(50),
          bottom: percent(50),
          left: percent(50),
        },
      });
    case "xywh":
      return clip({
        xywh: {
          x: bareLength(8),
          y: bareLength(6),
          width: bareLength(40),
          height: bareLength(24),
          round: clipShapeCorners(4),
        },
      });
    case "rect":
      // The legacy visually hidden rectangle: zero offsets on every edge of an
      // absolutely positioned 1px box (CSS 2 §11.1.2).
      return clip({
        rect: {
          top: bareLength(0),
          right: bareLength(0),
          bottom: bareLength(0),
          left: bareLength(0),
        },
      });
    case "circle":
      return clip({
        circle: {
          radius: bareLength(18),
          center: {
            x: { alignment: 0.3 },
            y: { alignment: 0.6 },
          },
        },
      });
    case "ellipse":
      return clip({
        ellipse: { radiusX: bareLength(24), radiusY: bareLength(14) },
      });
    case "polygon":
      return clip({
        polygon: {
          fillRule: "nonzero",
          points: [
            { x: bareLength(0), y: bareLength(50) },
            { x: bareLength(40), y: bareLength(0) },
            { x: bareLength(80), y: bareLength(50) },
          ],
        },
      });
    case "box":
      return clip({ box: "paddingBox" });
    default:
      throw new Error(`unknown clip shape cell ${shape}`);
  }
}
