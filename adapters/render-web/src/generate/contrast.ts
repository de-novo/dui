// The contrast of a cell: a value that draws visibly unlike the tested one.
import { cellRow, type CellRow } from "../cell-rows/index.js";
import type { Json, PropertyAcceptance } from "../cells.js";
import { bareLength, clip, clipShapeCellValue } from "../clip-shape-values.js";
import { color, keyword, length, number } from "../fixturelib.js";
import { positionCellValue } from "./replaced.js";
import { IMPLICIT_GRID } from "./scenes.js";
import { representativeValue } from "./test-values.js";

/** Value kinds whose contrast the generic rules below derive from the tested amount. */
const DERIVED_CONTRAST_KINDS = new Set(["length", "clamp", "color"]);

/**
 * The contrast of a table row. Token and inherit cells resolve to the row's value, so they
 * contrast with the row's contrast; any other keyword contrasts with the row's value, which
 * the scene shows, unless it is that value. Narrow number ranges have their own pair.
 */
function rowContrast(row: CellRow, test: Json): Json | undefined {
  if (test.kind === "number" && row.numbers) return number(row.numbers[1]);
  if (test.kind === "length" && row.lengthContrast)
    return length(row.lengthContrast(Number(test.value)), String(test.unit));
  if (DERIVED_CONTRAST_KINDS.has(test.kind) || test.kind === "number") return undefined;
  const same = (left: Json, right: Json) => JSON.stringify(left) === JSON.stringify(right);
  if (test.kind === "token" || (test.kind === "keyword" && test.value === "inherit"))
    return row.contrast;
  const own = test.kind === "keyword" ? row.keywordContrast?.[String(test.value)] : undefined;
  if (own) return own;
  return same(test, row.value) ? row.contrast : row.value;
}

/** The contrast of a value of one property, a token, or a length. */
function propertyContrast(
  property: string,
  test: Json,
  accepted: PropertyAcceptance | undefined,
): Json | undefined {
  if (
    (IMPLICIT_GRID.has(property) ||
      property === "scrollbarWidth" ||
      property === "scrollbarColor" ||
      property === "scrollbarGutter") &&
    test.kind === "token"
  )
    return differentValue(property, test.resolved, accepted);
  if (property === "backgroundClip")
    return keyword(test.value === "content-box" ? "border-box" : "content-box");
  if (property === "overflowWrap" && test.kind === "token") return keyword("normal");
  if (property === "replacedContentFit" && test.kind === "token")
    return differentValue(property, test.resolved, accepted);
  if (
    property === "replacedContentPosition" &&
    (test.kind === "token" || (test.kind === "keyword" && test.value === "inherit"))
  )
    return positionCellValue("percentage");
  // The parent has the representative spacing, so an own value has to differ from that one.
  if (property === "lineSpacing" && test.kind === "keyword" && test.value === "inherit")
    return length(17);
  // Chrome draws a family of the name `none` or `auto`, which no font has, in its serif font.
  if (property === "fontFamily") return keyword("sans-serif");
  // `auto` and `none` both leave a largest size unlimited; a length limits the box.
  if (
    (property === "maxWidth" || property === "maxHeight") &&
    test.kind === "keyword" &&
    (test.value === "auto" || test.value === "none")
  )
    return length(30);
  if (property === "display")
    return keyword(test.kind === "keyword" && test.value === "none" ? "flex" : "none");
  if (property === "listStylePosition" && test.kind === "keyword" && test.value === "inherit")
    return keyword("outside");
  if (property === "listStyleType")
    return keyword(test.kind === "keyword" && test.value === "none" ? "square" : "none");
  if (property === "wordBreak" && test.kind === "token") return keyword("normal");
  // Without pages or regions, `avoid-page` and `avoid-region` break a column as `auto` does.
  if (
    property === "breakInside" &&
    test.kind === "keyword" &&
    (test.value === "avoid-page" || test.value === "avoid-region")
  )
    return keyword("avoid");
  // `keep-all` breaks Latin words as `normal` does; `break-all` splits the unbroken label.
  if (property === "wordBreak" && test.kind === "keyword" && test.value === "keep-all")
    return keyword("break-all");
  if (property === "wordBreak" && test.kind === "keyword" && test.value === "auto-phrase")
    return keyword("normal");
  // A token cell renders its resolved value, so the control must contrast with that
  // resolution instead of vacuously repeating the representative value.
  if (test.kind === "token") return differentValue(property, test.resolved, accepted);
  if (property === "gridColumnMinimum")
    return test.kind === "keyword" ? length(70) : keyword("single");
  // The letters of the test font change little below this size.
  if (property === "fontOpticalSize" && test.kind === "length") return length(400);
  if (test.kind === "length") return length(Number(test.value) + 13, test.unit);
  return undefined;
}

/** The contrast of a clamp, number, colour, font setting or grid value. */
function kindContrast(property: string, test: Json): Json | undefined {
  if (test.kind === "clamp") {
    return { kind: "clamp", min: bareLength(4), preferred: bareLength(9), max: bareLength(15) };
  }
  if (test.kind === "number" && (property === "fillOpacity" || property === "strokeOpacity")) {
    // Opacities clamp to [0, 1], so the contrast cannot simply add: it must stay inside
    // the range and still change the painted alpha.
    return number(Number(test.value) > 0.5 ? 0.25 : 1);
  }
  if (test.kind === "number") {
    const integer = new Set([
      "mathDepth",
      "order",
      "zIndex",
      "gridColumnStart",
      "gridColumnEnd",
      "gridColumnSpan",
      "gridRowStart",
      "gridRowEnd",
      "gridRowSpan",
      "columnCount",
      "maxLines",
    ]).has(property);
    return number(Number(test.value) + (integer ? 2 : 1.25));
  }
  if (test.kind === "color") return color("#ff00aa");
  if (test.kind === "fontFeatures") {
    return {
      kind: "fontFeatures",
      settings: [
        { tag: "kern", value: 1 },
        { tag: "liga", value: 0 },
      ],
    };
  }
  if (test.kind === "fontVariationAxes") {
    return {
      kind: "fontVariationAxes",
      axes: [
        { tag: "opsz", value: 30, origin: "optical-sizing" },
        { tag: "wght", value: 300, origin: "font-matching" },
      ],
    };
  }
  if (test.kind === "tracks") return { kind: "tracks", tracks: [bareLength(18), bareLength(22)] };
  if (test.kind === "gridAreas") {
    return {
      kind: "gridAreas",
      rows: [
        ["rail", null],
        [null, "foot"],
      ],
    };
  }
  if (test.kind === "gridLine") return { kind: "gridLine", name: "foot" };
  if (property === "gridTemplateAreas") {
    return {
      kind: "gridAreas",
      rows: [
        [null, "rail"],
        ["foot", null],
      ],
    };
  }
  return undefined;
}

/** The contrast of filters, transforms, shapes, layers and keywords. */
function shapeKeywordContrast(
  property: string,
  test: Json,
  accepted: PropertyAcceptance | undefined,
): Json | undefined {
  // Half an inversion changes every colour, and no test list holds it.
  if (test.kind === "filters")
    return { kind: "filters", operations: [{ kind: "invert", amount: 0.5 }] };
  if (test.kind === "transforms") {
    return { kind: "transforms", operations: [{ rotate: { degrees: -10 } }] };
  }
  if (test.kind === "clipShape") {
    // The control must visibly differ from every tested shape. A full inset(50%) hides
    // the target; a 2px inset keeps it visible for the cell that tests the hidden case.
    const hidden = clipShapeCellValue("inset");
    const testShape = test.clips?.[0]?.shape ?? {};
    if (testShape.inset) {
      const edges = [testShape.inset.top, testShape.inset.right];
      if (edges.every((edge) => edge?.unit === "percent" && edge?.value === 50)) {
        return clip({
          inset: {
            top: { value: 2, unit: "px" },
            right: { value: 2, unit: "px" },
            bottom: { value: 2, unit: "px" },
            left: { value: 2, unit: "px" },
          },
        });
      }
    }
    return hidden;
  }
  if (test.kind === "borderSpacing") {
    return {
      kind: "borderSpacing",
      horizontal: { kind: "dimension", value: 14, unit: "px" },
      vertical: { kind: "dimension", value: 10, unit: "px" },
    };
  }
  if (test.kind === "fillLayers") {
    return {
      kind: "fillLayers",
      layers: [{ paint: { kind: "solid", color: "#ff00aa" } }],
    };
  }
  if (test.kind === "scrollbarColor") {
    return {
      kind: "scrollbarColor",
      thumb: "#ff00aa",
      track: "#00aa66",
    };
  }
  if (test.kind === "position") {
    const percentageContrast =
      Number(test.x?.alignment) === 0.25 &&
      Number(test.y?.alignment) === 0.75 &&
      !test.x?.offset &&
      !test.y?.offset;
    return positionCellValue(percentageContrast ? "keyword" : "percentage");
  }
  if (test.kind === "keyword") {
    // A property of free text takes any word; the others have a list of their own.
    const words = accepted?.freeText ? ["none", "auto"] : (accepted?.keywords ?? []);
    const other = words.find((entry) => entry !== test.value && entry !== "inherit");
    if (other) return keyword(other);
    return property === "boxShadow" ? keyword("sans-serif") : representativeValue(property);
  }
  return undefined;
}

export function differentValue(
  property: string,
  test: Json,
  accepted: PropertyAcceptance | undefined,
): Json {
  const row = cellRow(property);
  const own = row ? rowContrast(row, test) : undefined;
  if (own) return own;
  return (
    propertyContrast(property, test, accepted) ??
    kindContrast(property, test) ??
    shapeKeywordContrast(property, test, accepted) ??
    representativeValue(property)
  );
}
