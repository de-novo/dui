// The reference CSS of layout: display, flex, gaps and columns, spacing and sizes, tables
// and grids.
import type { Json } from "../cells.js";
import {
  type ReferenceCase,
  type View,
  borderSpacingCss,
  keywordOf,
  lengthCss,
  push,
  pushKeyword,
  pushLength,
  pushNumber,
  scalarCss,
  startEndSide,
} from "./values.js";

function sizeCss(value: Json | undefined, view: View): string | undefined {
  const keywordValue = keywordOf(value);
  if (keywordValue === "auto") return "auto";
  if (keywordValue === "fill") return "100%";
  if (keywordValue === "fit") return "fit-content";
  return scalarCss(value, view);
}

function gridAreasCss(value: Json | undefined): string | null {
  if (!value) return null;
  if (value.kind === "keyword" && value.value === "none") return "none";
  if (value.kind !== "gridAreas" || !Array.isArray(value.rows) || !value.rows.length) return null;
  return (value.rows as (string | null)[][])
    .map((row) => `"${row.map((cell) => cell ?? ".").join(" ")}"`)
    .join(" ");
}

function gridLineCss(value: Json | undefined): string | null {
  if (!value) return null;
  if (value.kind === "number") return String(value.value);
  if (value.kind !== "gridLine" || typeof value.name !== "string") return null;
  const index = typeof value.index === "number" ? value.index : undefined;
  if (value.span) return index !== undefined ? `span ${index} ${value.name}` : `span ${value.name}`;
  return index !== undefined ? `${index} ${value.name}` : value.name;
}

function isDefiniteGridLine(value: Json | undefined): boolean {
  return value?.kind === "number" || (value?.kind === "gridLine" && !value.span);
}

function trackCss(track: Json | string, view: View): string {
  if (typeof track === "string") return track;
  if (track.fr !== undefined) return `${track.fr}fr`;
  if (track.min !== undefined)
    return `minmax(${trackCss(track.min, view)}, ${trackCss(track.max, view)})`;
  return lengthCss(track, view);
}

/** How a box is laid out: display, overflow, floats and scrollbars. Tells whether the property is one of them. */
export function boxLayoutCss({ property, value, css, scalar }: ReferenceCase): boolean {
  switch (property) {
    case "display":
    case "overflowX":
      push(css, property === "overflowX" ? "overflow-x" : property, scalar);
      break;
    case "float":
      pushKeyword(css, "float", value);
      break;
    case "clear":
      pushKeyword(css, "clear", value);
      break;
    case "overflowY":
      push(css, "overflow-y", scalar);
      break;
    case "scrollbarWidth":
      pushKeyword(css, "scrollbar-width", value);
      break;
    case "scrollbarGutter":
      pushKeyword(css, "scrollbar-gutter", value);
      break;
    case "scrollbarColor": {
      if (value?.kind === "scrollbarColor") {
        push(
          css,
          "scrollbar-color",
          `${String(value.thumbCss ?? value.thumb)} ${String(value.trackCss ?? value.track)}`,
        );
      } else {
        pushKeyword(css, "scrollbar-color", value);
      }
      break;
    }
    default:
      return false;
  }
  return true;
}

/** Flex direction, alignment and the flexing of items. Tells whether the property is one of them. */
export function flexCss({ property, value, css, scalar, keywordValue }: ReferenceCase): boolean {
  switch (property) {
    case "direction":
      if (
        keywordValue === "row" ||
        keywordValue === "column" ||
        keywordValue === "row-reverse" ||
        keywordValue === "column-reverse"
      ) {
        css.push("display: flex", `flex-direction: ${keywordValue}`);
      } else if (keywordValue === "overlay") {
        css.push("display: grid");
      }
      break;
    case "alignItems": {
      const mapped =
        keywordValue === "start"
          ? "flex-start"
          : keywordValue === "end"
            ? "flex-end"
            : keywordValue;
      push(css, "align-items", mapped);
      break;
    }
    case "justifyContent": {
      const mapped = keywordValue
        ?.replace(/^start$/, "flex-start")
        .replace(/^end$/, "flex-end")
        .replace(/([a-z])([A-Z])/g, "$1-$2")
        .toLowerCase();
      push(css, "justify-content", mapped);
      break;
    }
    case "justifyItems":
    case "justifySelf":
    case "alignSelf":
    case "alignContent": {
      const flexEdges = property === "alignSelf" || property === "alignContent";
      const mapped = keywordValue
        ?.replace(/^start$/, flexEdges ? "flex-start" : "start")
        .replace(/^end$/, flexEdges ? "flex-end" : "end")
        .replace(/([a-z])([A-Z])/g, "$1-$2")
        .toLowerCase();
      const cssProperty = property.replace(/([a-z])([A-Z])/g, "$1-$2").toLowerCase();
      push(css, cssProperty, mapped);
      break;
    }
    case "wrap":
      // CSS Flexbox 2 writes the direction and the balancing as two words.
      push(css, "flex-wrap", scalar === "balance-reverse" ? "wrap-reverse balance" : scalar);
      break;
    case "grow":
      pushNumber(css, "flex-grow", value);
      break;
    case "shrink":
      pushNumber(css, "flex-shrink", value);
      break;
    case "order":
      pushNumber(css, "order", value);
      break;
    case "flexBasis":
      push(css, "flex-basis", scalar);
      break;
    case "gridColumnMinimum": {
      const minimum = keywordValue === "single" ? "0px" : scalar;
      if (minimum)
        css.push(
          `grid-template-columns: repeat(${keywordValue === "single" ? "1" : "auto-fit"}, minmax(${minimum}, 1fr))`,
        );
      break;
    }
    default:
      return false;
  }
  return true;
}

/** Gaps, columns and breaks. Tells whether the property is one of them. */
export function gapColumnCss({ property, value, view, css, scalar }: ReferenceCase): boolean {
  switch (property) {
    case "rowGap":
      pushLength(css, "row-gap", property, value, view);
      break;
    case "columnGap":
      pushLength(css, "column-gap", property, value, view);
      break;
    case "gap":
      pushLength(css, "gap", property, value, view);
      break;
    case "columnCount":
      push(css, "column-count", scalar);
      break;
    case "columnWidth":
      push(css, "column-width", scalar);
      break;
    case "columnFill":
      pushKeyword(css, "column-fill", value);
      break;
    case "columnSpan":
      pushKeyword(css, "column-span", value);
      break;
    case "breakInside":
      pushKeyword(css, "break-inside", value);
      break;
    default:
      return false;
  }
  return true;
}

/** Padding, margins and sizes. Tells whether the property is one of them. */
export function spacingSizeCss({
  property,
  value,
  view,
  allValues,
  css,
  scalar,
  keywordValue,
}: ReferenceCase): boolean {
  switch (property) {
    case "paddingTop":
      pushLength(css, "padding-top", property, value, view);
      break;
    case "paddingBottom":
      pushLength(css, "padding-bottom", property, value, view);
      break;
    case "paddingStart":
      pushLength(css, startEndSide("padding", true, allValues), property, value, view);
      break;
    case "paddingEnd":
      pushLength(css, startEndSide("padding", false, allValues), property, value, view);
      break;
    case "marginTop":
    case "marginBottom":
      push(css, property === "marginTop" ? "margin-top" : "margin-bottom", keywordValue ?? scalar);
      break;
    case "marginStart":
    case "marginEnd":
      push(
        css,
        startEndSide("margin", property === "marginStart", allValues),
        keywordValue ?? scalar,
      );
      break;
    case "width":
    case "height":
    case "minWidth":
    case "maxWidth":
    case "minHeight":
    case "maxHeight": {
      const name = property.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
      // A largest size of `auto` sets no limit, as `none` does.
      const unlimited = property.startsWith("max") && keywordValue === "auto";
      push(css, name, unlimited ? "none" : sizeCss(value, view));
      break;
    }
    default:
      return false;
  }
  return true;
}

/** Table layout and border spacing. Tells whether the property is one of them. */
export function tableCss({ property, value, view, css, keywordValue }: ReferenceCase): boolean {
  switch (property) {
    case "borderCollapse":
      pushKeyword(css, "border-collapse", value);
      break;
    case "tableLayout":
      // `grow` writes its column widths on the cells (growTableNode).
      if (keywordValue === "grow") push(css, "table-layout", "auto");
      else pushKeyword(css, "table-layout", value);
      break;
    case "borderSpacing":
      push(css, "border-spacing", borderSpacingCss(value, view));
      break;
    default:
      return false;
  }
  return true;
}

/** Writing direction, box sizing and grid placement. Tells whether the property is one of them. */
export function gridCss({
  property,
  value,
  view,
  allValues,
  css,
  keywordValue,
}: ReferenceCase): boolean {
  switch (property) {
    case "writingDirection":
      pushKeyword(css, "direction", value);
      break;
    case "boxSizing":
      pushKeyword(css, "box-sizing", value);
      break;
    case "gridAutoFlow":
      if (keywordValue === "row" || keywordValue === "column")
        push(css, "grid-auto-flow", keywordValue);
      break;
    case "gridTemplateColumns":
    case "gridTemplateRows":
    case "gridAutoColumns":
    case "gridAutoRows": {
      if (value.kind === "tracks" && value.tracks.length) {
        const name = property.replace(/[A-Z]/g, (letter) => "-" + letter.toLowerCase());
        push(
          css,
          name,
          value.tracks.map((track: Json | string) => trackCss(track, view)).join(" "),
        );
      }
      break;
    }
    case "gridTemplateAreas": {
      const areas = gridAreasCss(value);
      if (areas) push(css, "grid-template-areas", areas);
      break;
    }
    case "gridColumnStart":
    case "gridRowStart": {
      const name = property === "gridColumnStart" ? "grid-column-start" : "grid-row-start";
      const line = gridLineCss(value);
      if (line) push(css, name, line);
      else pushKeyword(css, name, value);
      break;
    }
    case "gridColumnEnd":
    case "gridRowEnd": {
      const name = property === "gridColumnEnd" ? "grid-column-end" : "grid-row-end";
      const line = gridLineCss(value);
      if (line) push(css, name, line);
      else pushKeyword(css, name, value);
      break;
    }
    case "gridColumnSpan":
    case "gridRowSpan": {
      const column = property === "gridColumnSpan";
      const start = column ? allValues.gridColumnStart : allValues.gridRowStart;
      const end = column ? allValues.gridColumnEnd : allValues.gridRowEnd;
      if (value.kind === "number") {
        if (isDefiniteGridLine(end) && !isDefiniteGridLine(start) && start === undefined) {
          push(css, column ? "grid-column-start" : "grid-row-start", `span ${value.value}`);
        } else if (!isDefiniteGridLine(end) && end === undefined) {
          push(css, column ? "grid-column-end" : "grid-row-end", `span ${value.value}`);
        }
      }
      break;
    }
    default:
      return false;
  }
  return true;
}
