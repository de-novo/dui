// The reference CSS of one declaration: each family of properties in its own function,
// and the rows of `src/cell-rows` for the rest.
import type { Json } from "../cells.js";
import { cellRow } from "../cell-rows/index.js";
import { colorPaintCss } from "./fills.js";
import {
  boxLayoutCss,
  flexCss,
  gapColumnCss,
  gridCss,
  spacingSizeCss,
  tableCss,
} from "./sizes-grid.js";
import { decorationCss, fontCss, fontFeatureCss, textFlowCss } from "./text.js";
import { transformShapeCss } from "./transforms-clips.js";
import {
  type ReferenceCase,
  type View,
  color,
  filtersText,
  keywordOf,
  length,
  push,
  pushColor,
  pushKeyword,
  pushLength,
  scalarCss,
} from "./values.js";
import { vectorPaintCss } from "./vector-paint.js";

/** Backdrop and filters, positions and stacking. Tells whether the property is one of them. */
export function positionEffectCss({
  property,
  value,
  view,
  css,
  scalar,
  keywordValue,
}: ReferenceCase): boolean {
  switch (property) {
    case "backdropBlur":
      if (value.kind === "filters") push(css, "backdrop-filter", filtersText(value, view));
      else if (scalar) push(css, "backdrop-filter", `blur(${scalar})`);
      break;
    case "filter":
      if (value.kind === "filters") push(css, "filter", filtersText(value, view));
      else pushKeyword(css, "filter", value);
      break;
    case "position":
      pushKeyword(css, "position", value);
      break;
    case "top":
    case "right":
    case "bottom":
    case "left":
      push(css, property, keywordValue ?? scalar);
      break;
    case "zIndex":
      if (value.kind === "number") push(css, "z-index", String(value.value));
      else pushKeyword(css, "z-index", value);
      break;
    default:
      return false;
  }
  return true;
}

/** Borders, outlines, dot fills and shadows. Tells whether the property is one of them. */
export function borderCss({ property, value, view, allValues, css }: ReferenceCase): boolean {
  switch (property) {
    case "borderRadius":
      pushLength(css, "border-radius", property, value, view);
      break;
    case "borderWidth":
      pushLength(css, "border-width", property, value, view);
      break;
    case "borderTopLeftRadius":
    case "borderTopRightRadius":
    case "borderBottomRightRadius":
    case "borderBottomLeftRadius":
    case "borderTopWidth":
    case "borderRightWidth":
    case "borderBottomWidth":
    case "borderLeftWidth": {
      const name = property.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
      pushLength(css, name, property, value, view);
      break;
    }
    case "borderStyle":
    case "borderTopStyle":
    case "borderRightStyle":
    case "borderBottomStyle":
    case "borderLeftStyle": {
      const name = property.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
      pushKeyword(css, name, value);
      break;
    }
    case "borderTopColor":
    case "borderRightColor":
    case "borderBottomColor":
    case "borderLeftColor": {
      const name = property.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
      pushColor(css, name, value);
      break;
    }
    case "outlineWidth":
      pushLength(css, "outline-width", property, value, view);
      break;
    case "outlineOffset":
      pushLength(css, "outline-offset", property, value, view);
      break;
    case "outlineStyle":
      pushKeyword(css, "outline-style", value);
      break;
    case "outlineColor":
      pushColor(css, "outline-color", value);
      break;
    case "dotRadius":
    case "dotColor":
    case "tileWidth":
    case "tileHeight": {
      // A tile size alone is a background-size without an image, which paints nothing.
      if (!allValues.dotRadius && !allValues.dotColor) break;
      const radius = scalarCss(allValues.dotRadius ?? length(1), view) ?? "1px";
      const dot = scalarCss(allValues.dotColor ?? color("#000000"), view) ?? "#000000";
      const width = scalarCss(allValues.tileWidth ?? length(8), view) ?? "8px";
      const height = scalarCss(allValues.tileHeight ?? length(8), view) ?? "8px";
      css.push(
        `background-image: radial-gradient(circle at center, ${dot} 0, ${dot} ${radius}, transparent ${radius}, transparent 100%)`,
        `background-size: ${width} ${height}`,
      );
      break;
    }
    case "boxShadow":
      if (value.kind === "keyword") push(css, "box-shadow", value.value);
      break;
    case "shadowX":
    case "shadowY":
    case "shadowBlur":
    case "shadowSpread":
    case "shadowColor": {
      if (!allValues.boxShadow) {
        const part = (entry: Json | undefined, fallback: string) =>
          scalarCss(entry, view) ?? fallback;
        push(
          css,
          "box-shadow",
          `${part(allValues.shadowX, "0px")} ${part(allValues.shadowY, "0px")} ${part(allValues.shadowBlur, "0px")} ${part(allValues.shadowSpread, "0px")} ${part(allValues.shadowColor, "#000000")}`,
        );
      }
      break;
    }
    default:
      return false;
  }
  return true;
}

/** Isolation, appearance, visibility, lists, truncation and aspect ratio. Tells whether the property is one of them. */
export function contentCss({
  property,
  value,
  allValues,
  css,
  scalar,
  keywordValue,
}: ReferenceCase): boolean {
  switch (property) {
    case "isolation":
      pushKeyword(css, "isolation", value);
      break;
    case "appearance":
      pushKeyword(css, "appearance", value);
      break;
    case "visibility":
      pushKeyword(css, "visibility", value);
      break;
    case "tabSize":
      push(css, "tab-size", scalar);
      break;
    case "listStyleType":
      pushKeyword(css, "list-style-type", value);
      break;
    case "listStylePosition":
      pushKeyword(css, "list-style-position", value);
      break;
    case "inlineTruncation":
      pushKeyword(css, "text-overflow", value);
      break;
    case "textIndent":
      push(css, "text-indent", scalar);
      break;
    case "lineBreakStrategy":
      // Native break selection lives in `text-wrap-style`; the model's `greedy`
      // is the initial `auto`. It still emits so a non-winning declaration
      // earlier in the reference cascade cannot leak through.
      if (keywordValue)
        push(css, "text-wrap-style", keywordValue === "greedy" ? "auto" : keywordValue);
      break;
    case "fieldSizing":
      pushKeyword(css, "field-sizing", value);
      break;
    case "maxLines": {
      // The legacy clamp spans several longhands, so a later `none` cannot undo an earlier
      // number declaration by itself; draw from the element's winning value only.
      const winner = allValues.maxLines ?? value;
      const ellipsis = allValues.blockEllipsis;
      if (winner.kind === "number" && ellipsis && keywordOf(ellipsis) !== "ellipsis") {
        // CSS Overflow 4 `line-clamp` without an ellipsis: the box ends after that many
        // lines and the rest is not drawn.
        push(css, "overflow-y", "clip");
        push(css, "max-height", `calc(${winner.value} * 1lh)`);
      } else if (winner.kind === "number") {
        const inline = keywordOf(allValues.display) === "inline-block";
        push(css, "display", inline ? "-webkit-inline-box" : "-webkit-box");
        push(css, "-webkit-box-orient", "vertical");
        push(css, "-webkit-line-clamp", String(winner.value));
      }
      break;
    }
    case "blockEllipsis":
      // The legacy clamp always draws its ellipsis.
      break;
    case "aspectRatio":
      if (value.kind === "number") push(css, "aspect-ratio", String(value.value));
      else pushKeyword(css, "aspect-ratio", value);
      break;
    default:
      return false;
  }
  return true;
}

/**
 * Independent browser-native rendering of one neutral declaration. This is the oracle the
 * adapter is compared with; custom neutral concepts are expanded explicitly instead of
 * reusing adapter code.
 */
export function referenceCssFor(
  property: string,
  value: Json,
  view: View,
  allValues: Record<string, Json> = {},
  tag = "div",
): string[] {
  const css: string[] = [];
  const entry: ReferenceCase = {
    property,
    value,
    view,
    allValues,
    tag,
    css,
    scalar: scalarCss(value, view),
    keywordValue: keywordOf(value),
  };
  const families = [
    vectorPaintCss,
    boxLayoutCss,
    flexCss,
    gapColumnCss,
    spacingSizeCss,
    colorPaintCss,
    fontCss,
    decorationCss,
    tableCss,
    textFlowCss,
    fontFeatureCss,
    positionEffectCss,
    borderCss,
    gridCss,
    transformShapeCss,
    contentCss,
  ];
  if (!families.some((family) => family(entry)))
    css.push(...(cellRow(property)?.css(value, view, allValues, tag) ?? []));
  return css;
}
