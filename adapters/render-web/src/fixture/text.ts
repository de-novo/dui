// The reference CSS of text: fonts, line heights, decoration and the flow of text.
import type { Json } from "../cells.js";
import {
  CELL_FONT_LENGTHS,
  CELL_FONT_METRICS,
  type ReferenceCase,
  type View,
  keywordOf,
  lengthCss,
  push,
  pushColor,
  pushKeyword,
  pushLength,
  pushNumber,
  scalarCss,
} from "./values.js";

/**
 * The optical size of a length as a number the reference writes in `font-variation-settings`.
 * Font units are stated from the element's test font and declared font size, `lh` from its
 * declared line height, and a percentage is of the font size. Root, viewport and absolute
 * units are left to the browser as `calc(length / 1px)`, which resolves them alike on the
 * element and on its parent. A clamp is the clamp of its three lengths.
 */
function opticalSizeNumber(value: Json, values: Record<string, Json>, view: View): string {
  if (value.kind === "clamp")
    return `clamp(${[value.min, value.preferred, value.max].map((length) => opticalSizeNumber({ kind: "length", ...length }, values, view)).join(", ")})`;
  const px = (property: string) => {
    const own = values[property];
    if (own?.kind !== "length" || own.unit !== "px")
      throw new Error(`optical size references need a pixel ${property}`);
    return Number(own.value);
  };
  const amount = Number(value.value);
  const unit = String(value.unit);
  const font = CELL_FONT_LENGTHS[String(keywordOf(values.fontFamily))];
  if (font?.[unit] !== undefined) return String(amount * font[unit] * px("fontSize"));
  if (["em", "ex", "ch", "cap", "ic"].includes(unit))
    throw new Error("optical size references need a test font of known lengths");
  if (unit === "lh") return String(amount * px("lineHeight"));
  if (unit === "percent") return String((amount / 100) * px("fontSize"));
  return `calc(${lengthCss(value, view)} / 1px)`;
}

/**
 * Android `PlaceholderSpan` alignments of a box without lines of its own, whose baseline is
 * its bottom edge. `text-middle`: its middle at the middle of the ascent and descent of the
 * text's font, raised from the baseline by half their difference. `line-middle`: its middle
 * at that of a line as high as the line height, which the box does not reach past.
 */
function middleAlignCss(keyword: string, values: Record<string, Json>): string[] {
  const px = (property: string) =>
    values[property]?.kind === "length" && values[property].unit === "px"
      ? Number(values[property].value)
      : Number.NaN;
  const height = px("height");
  if (keyword === "line-middle")
    return ["vertical-align: top", `margin-top: ${(px("lineHeight") - height) / 2}px`];
  const metrics = CELL_FONT_METRICS[String(keywordOf(values.fontFamily))];
  if (!metrics) return [];
  const size = px("fontSize");
  const raise = ((metrics.ascent - metrics.descent) * size) / 2 - height / 2;
  return [`vertical-align: ${raise}px`];
}

/** The family the reference gives a test font, so it draws with a face of its own. */
export const referenceFamily = (family: string) => `${family}Reference`;

/**
 * An element's own text, already escaped, with its `lineSpacing` between two lines only: "the
 * distance in points between the bottom of one line fragment and the top of the next" (Apple,
 * NSParagraphStyle.lineSpacing). Every word is a box with that space above it, and the block
 * takes it back above the first line. A taller `line-height` cannot write it: Chrome rounds the
 * half above a line down to a whole pixel, which moves the first line.
 */
export function spacedLines(text: string, values: Record<string, Json>, view: View): string {
  const value = values.lineSpacing;
  // A percentage counts from the font size, but in a margin from the width.
  const spacing =
    value?.kind === "length" && value.unit === "percent"
      ? `${Number(value.value) / 100}em`
      : scalarCss(value, view);
  if (!spacing) return text;
  const words = text
    .trim()
    .split(/\s+/)
    .map((word) => `<span style="display: inline-block; margin-top: ${spacing}">${word}</span>`);
  return `<div style="margin-top: calc(-1 * ${spacing})">${words.join(" ")}</div>`;
}

/** Fonts, line heights and letter spacing. Tells whether the property is one of them. */
export function fontCss({ property, value, view, css }: ReferenceCase): boolean {
  switch (property) {
    case "fontFamily":
      if (value.kind === "keyword") push(css, "font-family", value.value);
      break;
    case "fontSize":
      pushLength(css, "font-size", property, value, view);
      break;
    case "fontWeight":
      pushNumber(css, "font-weight", value);
      break;
    case "fontStyle":
      pushKeyword(css, "font-style", value);
      break;
    case "lineHeight":
      if (value.kind === "number") push(css, "line-height", String(value.value));
      else pushLength(css, "line-height", property, value, view);
      break;
    case "lineSpacing":
      // `spacedLines` writes the spacing. Its negative margin stays inside this box.
      push(css, "display", "flow-root");
      break;
    case "letterSpacing":
      pushLength(css, "letter-spacing", property, value, view);
      break;
    default:
      return false;
  }
  return true;
}

/** Alignment and decoration lines of text. Tells whether the property is one of them. */
export function decorationCss({ property, value, view, css }: ReferenceCase): boolean {
  switch (property) {
    case "textAlign":
      pushKeyword(css, "text-align", value);
      break;
    case "textDecoration":
      pushKeyword(css, "text-decoration", value);
      break;
    case "textDecorationLine":
      pushKeyword(css, "text-decoration-line", value);
      break;
    case "textDecorationColor":
      pushColor(css, "text-decoration-color", value);
      break;
    case "textDecorationStyle":
      pushKeyword(css, "text-decoration-style", value);
      break;
    case "textDecorationThickness":
      pushLength(css, "text-decoration-thickness", property, value, view);
      break;
    case "textUnderlineOffset":
      pushLength(css, "text-underline-offset", property, value, view);
      break;
    case "textUnderlinePosition":
      pushKeyword(css, "text-underline-position", value);
      break;
    case "textDecorationSkipInk":
      pushKeyword(css, "text-decoration-skip-ink", value);
      break;
    default:
      return false;
  }
  return true;
}

/** Vertical alignment, case, wrapping and breaking of text. Tells whether the property is one of them. */
export function textFlowCss({ property, value, allValues, css }: ReferenceCase): boolean {
  switch (property) {
    case "verticalAlign":
      if (keywordOf(value) === "baseline-middle")
        push(css, "vertical-align", "-webkit-baseline-middle");
      else if (keywordOf(value) === "text-middle" || keywordOf(value) === "line-middle")
        css.push(...middleAlignCss(String(keywordOf(value)), allValues));
      else pushKeyword(css, "vertical-align", value);
      break;
    case "textTransform":
      pushKeyword(css, "text-transform", value);
      break;
    case "overflowWrap":
      pushKeyword(css, "overflow-wrap", value);
      break;
    case "whiteSpace":
      pushKeyword(css, "white-space", value);
      break;
    case "wordBreak":
      pushKeyword(css, "word-break", value);
      break;
    default:
      return false;
  }
  return true;
}

/** Font features, variation axes and the optical size. Tells whether the property is one of them. */
export function fontFeatureCss({
  property,
  value,
  view,
  allValues,
  css,
  keywordValue,
}: ReferenceCase): boolean {
  switch (property) {
    case "fontFeatures": {
      if (value.kind !== "fontFeatures" || !Array.isArray(value.settings)) break;
      const list = value.settings
        .filter(
          (setting: Json) =>
            typeof setting?.tag === "string" &&
            setting.tag.length === 4 &&
            typeof setting?.value === "number",
        )
        .map((setting: Json) => `"${setting.tag}" ${setting.value}`);
      if (list.length) css.push(`font-feature-settings: ${list.join(", ")}`);
      break;
    }
    case "fontVariationAxes": {
      if (value.kind !== "fontVariationAxes" || !Array.isArray(value.axes)) break;
      const axes = value.axes.filter(
        (axis: Json) =>
          typeof axis?.tag === "string" && axis.tag.length === 4 && typeof axis?.value === "number",
      );
      if (axes.length) {
        css.push(
          `font-variation-settings: ${axes.map((axis: Json) => `"${axis.tag}" ${axis.value}`).join(", ")}`,
        );
      }
      if (!axes.some((axis: Json) => axis.tag === "opsz")) {
        // Without an opsz entry the model proves optical sizing off; the browser
        // default would otherwise instantiate opsz at the font size on its own.
        css.push("font-optical-sizing: none");
      }
      break;
    }
    case "fontOpticalSize":
      // `auto` sizes by the font size, with no optical size of an earlier declaration.
      if (keywordValue === "auto")
        css.push("font-optical-sizing: auto", "font-variation-settings: normal");
      else if (value.kind === "length" || value.kind === "clamp")
        css.push(
          "font-optical-sizing: none",
          `font-variation-settings: "opsz" ${opticalSizeNumber(value, allValues, view)}`,
        );
      break;
    default:
      return false;
  }
  return true;
}
