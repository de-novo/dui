// The reference CSS of the paint and strokes of vector shapes.
import type { Json } from "../cells.js";
import { type ReferenceCase, type View, lengthCss, push, scalarCss } from "./values.js";

function paintCss(value: Json | undefined, view: View): string | undefined {
  if (!value) return undefined;
  if (value.kind === "color") return String(value.css ?? value.value);
  if (value.kind === "keyword") return String(value.value);
  return scalarCss(value, view);
}

function dashArrayCss(value: Json | undefined, view: View): string | undefined {
  if (!value) return undefined;
  if (value.kind === "keyword") return String(value.value);
  if (value.kind !== "dashPattern") return undefined;
  const dashes = (value.dashes ?? []) as Json[];
  if (!dashes.length) return undefined;
  const parts = dashes.map((dash) => lengthCss(dash, view));
  return parts.join(" ");
}

/** The paint and strokes of vector shapes (SVG 2 §13). Tells whether the property is one of them. */
export function vectorPaintCss({ property, value, view, css, scalar }: ReferenceCase): boolean {
  switch (property) {
    case "fillPaint":
      push(css, "fill", paintCss(value, view));
      break;
    case "strokePaint":
      push(css, "stroke", paintCss(value, view));
      break;
    case "fillOpacity":
      push(css, "fill-opacity", scalar);
      break;
    case "strokeOpacity":
      push(css, "stroke-opacity", scalar);
      break;
    case "strokeWidth":
      push(css, "stroke-width", scalar);
      break;
    case "strokeLineCap":
      push(css, "stroke-linecap", scalar);
      break;
    case "strokeLineJoin":
      push(css, "stroke-linejoin", scalar);
      break;
    case "strokeMiterlimit":
      push(css, "stroke-miterlimit", scalar);
      break;
    case "strokeDashArray":
      push(css, "stroke-dasharray", dashArrayCss(value, view));
      break;
    case "strokeDashOffset":
      push(css, "stroke-dashoffset", scalar);
      break;
    default:
      return false;
  }
  return true;
}
