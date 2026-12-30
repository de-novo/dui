// The test value of a cell and the representative value of each property.
import { cellRow } from "../cell-rows/index.js";
import { ROOT_FONT_UNIT_EXAMPLES } from "../cell-rows/kit.js";
import type { Cell, Json } from "../cells.js";
import { bareLength, clipShapeCellValue } from "../clip-shape-values.js";
import { imageCellValue } from "../image-values.js";
import { LENGTH_EXAMPLES, color, keyword, length, number } from "../fixturelib.js";
import { positionCellValue } from "./replaced.js";

const DECORATION_LENGTH_PROPERTIES = new Set(["textDecorationThickness", "textUnderlineOffset"]);

function decorationLengthExample(unit: string): number {
  if (unit === "percent") return 10;
  if (unit === "rem" || unit === "em") return 0.125;
  if (unit === "pt") return 1.5;
  if (unit === "sp") return 1.5;
  if (["ch", "ex", "cap", "ic", "lh", "rlh", "rex", "rch", "rcap", "ric"].includes(unit))
    return 0.2;
  if (
    [
      "vw",
      "vh",
      "svw",
      "svh",
      "lvw",
      "lvh",
      "dvw",
      "dvh",
      "vmin",
      "vmax",
      "cqw",
      "cqh",
      "cqi",
      "cqb",
      "cqmin",
      "cqmax",
    ].includes(unit)
  ) {
    return 0.5;
  }
  return 2;
}

/** The test value of a cell of a keyword, a length, a clamp or a number. */
function keywordLengthValue(cell: Cell, value: NonNullable<Cell["value"]>): Json | undefined {
  if (value.kind === "keyword") return keyword(value.keyword);
  if (value.kind === "length") {
    const decoration = DECORATION_LENGTH_PROPERTIES.has(cell.property ?? "");
    const row = cellRow(cell.property ?? "");
    const own =
      row || cell.property === "lineSpacing"
        ? (row?.lengthAmount?.(value.unit) ?? ROOT_FONT_UNIT_EXAMPLES[value.unit])
        : undefined;
    return length(
      value.value ??
        own ??
        (decoration ? decorationLengthExample(value.unit) : (LENGTH_EXAMPLES[value.unit] ?? 24)),
      value.unit,
    );
  }
  if (value.kind === "clamp") {
    if (DECORATION_LENGTH_PROPERTIES.has(cell.property ?? "")) {
      return {
        kind: "clamp",
        min: bareLength(1),
        preferred: bareLength(2),
        max: bareLength(4),
      };
    }
    return {
      kind: "clamp",
      min: bareLength(12),
      preferred: bareLength(24),
      max: bareLength(40),
    };
  }
  if (value.kind === "number") {
    const amounts: Record<string, number> = {
      order: 2,
      grow: 1,
      shrink: 1,
      opacity: 0.5,
      fillOpacity: 0.5,
      strokeOpacity: 0.5,
      strokeMiterlimit: 6,
      fontWeight: 700,
      lineHeight: 1.4,
      zIndex: 2,
      gridColumnStart: 2,
      gridColumnEnd: -1,
      gridColumnSpan: 2,
      gridRowStart: 2,
      gridRowEnd: -1,
      gridRowSpan: 2,
    };
    const own = cellRow(cell.property ?? "")?.numbers?.[0];
    return number(own ?? amounts[cell.property ?? ""] ?? 2);
  }
  return undefined;
}

/** The test value of a cell of a colour, grid tracks, areas and lines, and transforms. */
function gridTransformValue(value: NonNullable<Cell["value"]>): Json | undefined {
  if (value.kind === "color") return color("#0080ff");
  if (value.kind === "tracks") {
    return { kind: "tracks", tracks: [bareLength(28), { fr: 1 }, "auto"] };
  }
  if (value.kind === "gridAreas") {
    return {
      kind: "gridAreas",
      rows: [
        [null, "rail"],
        ["foot", null],
      ],
    };
  }
  if (value.kind === "gridLine") {
    return { kind: "gridLine", name: "rail" };
  }
  if (value.kind === "track") {
    const tracks: Record<string, unknown[]> = {
      length: [bareLength(34), bareLength(18)],
      fr: [{ fr: 1 }, { fr: 2 }],
      auto: ["auto", bareLength(18)],
      "min-content": ["min-content", bareLength(18)],
      "max-content": ["max-content", bareLength(18)],
      minmax: [{ min: bareLength(16), max: { fr: 1 } }, bareLength(18)],
    };
    return { kind: "tracks", tracks: tracks[value.trackKind] };
  }
  if (value.kind === "transforms") {
    return {
      kind: "transforms",
      operations: [
        { translate: { x: bareLength(8), y: bareLength(4) } },
        { scale: { x: 1.2, y: 1.2 } },
        { rotate: { degrees: 8 } },
      ],
    };
  }
  if (value.kind === "transform") {
    const operations: Record<string, Json> = {
      translate: { translate: { x: bareLength(12), y: bareLength(7) } },
      scale: { scale: { x: 1.35, y: 0.75 } },
      rotate: { rotate: { degrees: 12 } },
    };
    return { kind: "transforms", operations: [operations[value.operation]] };
  }
  if (value.kind === "filters") {
    return {
      kind: "filters",
      operations: [
        { kind: "blur", radius: bareLength(3) },
        { kind: "brightness", amount: 1.4 },
      ],
    };
  }
  return undefined;
}

/** The test value of a cell of filters, fill layers, clip shapes and scrollbar colours. */
function filterPaintValue(value: NonNullable<Cell["value"]>): Json | undefined {
  if (value.kind === "filter") {
    const operations: Record<string, Json> = {
      blur: { kind: "blur", radius: bareLength(4) },
      brightness: { kind: "brightness", amount: 1.6 },
      contrast: { kind: "contrast", amount: 0.4 },
      dropShadow: {
        kind: "dropShadow",
        x: bareLength(4),
        y: bareLength(3),
        blur: bareLength(2),
        color: "#d02020",
      },
      grayscale: { kind: "grayscale", amount: 1 },
      hueRotate: { kind: "hueRotate", degrees: 120 },
      invert: { kind: "invert", amount: 0.8 },
      opacity: { kind: "opacity", amount: 0.4 },
      saturate: { kind: "saturate", amount: 3 },
      sepia: { kind: "sepia", amount: 1 },
    };
    // A backdrop made see-through still lies on itself, and the shadow of an opaque one
    // lies under it: the opacity cell fades an inversion of it, and the shadow cell falls
    // from a half see-through one. Both show in either property.
    const before: Record<string, Json[]> = {
      opacity: [{ kind: "invert", amount: 1 }],
      dropShadow: [{ kind: "opacity", amount: 0.5 }],
    };
    return {
      kind: "filters",
      operations: [...(before[value.operation] ?? []), operations[value.operation]],
    };
  }
  if (value.kind === "fillLayers") {
    return {
      kind: "fillLayers",
      layers: [
        {
          paint: {
            kind: "linearGradient",
            angle: 90,
            stops: [{ color: "#0080ff" }, { color: "#00cc66" }],
          },
        },
      ],
    };
  }
  if (value.kind === "clipShape") return clipShapeCellValue(value.shape);
  if (value.kind === "image") return imageCellValue(value.form);
  if (value.kind === "scrollbarColor") {
    return {
      kind: "scrollbarColor",
      thumb: "#cc3300",
      track: "#2244cc",
    };
  }
  return undefined;
}

/** The test value of a cell of font settings, dashes, spacings, positions, text, inherit, tokens. */
function fontTokenValue(cell: Cell, value: NonNullable<Cell["value"]>): Json | undefined {
  if (value.kind === "fontFeatures") {
    return {
      kind: "fontFeatures",
      settings: [
        { tag: "kern", value: 0 },
        { tag: "tnum", value: 1 },
      ],
    };
  }
  if (value.kind === "fontVariationAxes") {
    return {
      kind: "fontVariationAxes",
      axes: [
        { tag: "opsz", value: 14, origin: "optical-sizing" },
        { tag: "wght", value: 650, origin: "font-matching" },
      ],
    };
  }
  if (value.kind === "dashPattern") {
    return {
      kind: "dashPattern",
      dashes: [
        { value: 12, unit: "px" },
        { value: 6, unit: "px" },
      ],
    };
  }
  if (value.kind === "borderSpacing") {
    return {
      kind: "borderSpacing",
      horizontal: { kind: "dimension", value: 8, unit: "px" },
      vertical: { kind: "dimension", value: 4, unit: "px" },
    };
  }
  if (value.kind === "position") return positionCellValue(value.form);
  if (value.kind === "textShadows") {
    const row = cellRow(cell.property ?? "")?.value;
    if (row?.kind === "textShadows") return row;
  }
  if (value.kind === "text") {
    // A property that takes quoted text tests the quoted value of its row.
    const row = cellRow(cell.property ?? "")?.value;
    if (row?.kind === "keyword" && String(row.value).startsWith('"')) return row;
    if (cell.property === "fontFamily") return keyword("DuiMissingFixtureFont, serif");
    // CSS Text Decoration 3 §3.1: a mark of the first character of a string.
    if (cell.property === "textEmphasisMark") return keyword('"*"');
    if (cell.property === "listStyleType") return keyword("square");
    return keyword("4px 4px 0 2px #0000ff, -3px -3px 0 #ff0000");
  }
  if (value.kind === "inherit") return keyword("inherit");
  if (value.kind === "token") {
    return {
      kind: "token",
      token: "src/Fixture.tsx#cellToken",
      resolved: representativeValue(cell.property ?? "width"),
    };
  }
  if (value.kind === "unresolved") {
    return {
      kind: "unresolved",
      text: `${cell.property}: unresolved fixture`,
      reason: "cell fixture",
    };
  }
  return undefined;
}

export function valueForCell(cell: Cell): Json {
  const value = cell.value;
  if (!value) throw new Error(`not a style cell: ${cell.id}`);
  const own =
    keywordLengthValue(cell, value) ??
    gridTransformValue(value) ??
    filterPaintValue(value) ??
    fontTokenValue(cell, value);
  if (own) return own;
  throw new Error("unsupported cell value");
}

/** Representative values of layout, flex, grid lines, text and fonts. */
function layoutTextValues(): Record<string, Json> {
  return {
    display: keyword("flex"),
    float: keyword("right"),
    clear: keyword("both"),
    gridColumnMinimum: length(30),
    order: number(2),
    overflowX: keyword("hidden"),
    direction: keyword("row"),
    alignItems: keyword("center"),
    justifyContent: keyword("spaceBetween"),
    justifyItems: keyword("center"),
    justifySelf: keyword("end"),
    alignSelf: keyword("end"),
    alignContent: keyword("spaceAround"),
    wrap: keyword("wrap"),
    grow: number(1),
    shrink: number(1),
    flexBasis: length(36),
    rowGap: length(8),
    columnGap: length(9),
    columnCount: number(2),
    columnWidth: length(80),
    columnFill: keyword("balance"),
    columnSpan: keyword("none"),
    breakInside: keyword("avoid"),
    gap: length(7),
    paddingTop: length(6),
    paddingBottom: length(7),
    paddingStart: length(8),
    paddingEnd: length(9),
    marginTop: length(5),
    marginBottom: length(6),
    marginStart: length(7),
    marginEnd: length(8),
    width: length(44),
    height: length(34),
    minWidth: length(38),
    maxWidth: length(90),
    minHeight: length(28),
    maxHeight: length(70),
    color: color("#cc0000"),
    background: color("#3366cc"),
    backgroundClip: keyword("padding-box"),
    borderColor: color("#008000"),
    opacity: number(0.5),
    zoom: number(2),
    fontFamily: keyword("serif"),
    fontSize: length(24),
    fontWeight: number(700),
    fontStyle: keyword("italic"),
    lineHeight: number(1.4),
    letterSpacing: length(2),
    textAlign: keyword("end"),
    textDecorationLine: keyword("underline"),
    textDecorationColor: color("#cc0000"),
    textDecorationStyle: keyword("double"),
    textDecorationThickness: length(2),
    textUnderlineOffset: length(3),
    textUnderlinePosition: keyword("under"),
    textDecorationSkipInk: keyword("none"),
    borderCollapse: keyword("collapse"),
    tableLayout: keyword("fixed"),
    borderSpacing: {
      kind: "borderSpacing",
      horizontal: { kind: "dimension", value: 8, unit: "px" },
      vertical: { kind: "dimension", value: 4, unit: "px" },
    },
    captionSide: keyword("bottom"),
    verticalAlign: keyword("top"),
    textTransform: keyword("uppercase"),
    whiteSpace: keyword("pre"),
    wordBreak: keyword("break-all"),
    overflowWrap: keyword("break-word"),
    backdropBlur: length(3),
    position: keyword("absolute"),
    top: length(9),
    right: length(8),
    bottom: length(7),
    left: length(6),
    zIndex: number(2),
  };
}

/** Representative values of dots, shadows, borders, outlines, grid tracks and clips. */
function boxGridValues(): Record<string, Json> {
  return {
    dotRadius: length(2),
    dotColor: color("#ff0000"),
    tileWidth: length(12),
    tileHeight: length(10),
    shadowX: length(4),
    shadowY: length(5),
    shadowBlur: length(3),
    shadowSpread: length(1),
    shadowColor: color("#0000ff"),
    boxShadow: keyword("4px 4px 0 #0000ff"),
    borderTopLeftRadius: length(7),
    borderTopRightRadius: length(8),
    borderBottomRightRadius: length(9),
    borderBottomLeftRadius: length(10),
    borderStyle: keyword("dashed"),
    borderTopWidth: length(4),
    borderTopColor: color("#ff0000"),
    borderTopStyle: keyword("dashed"),
    borderRightWidth: length(5),
    borderRightColor: color("#00aa00"),
    borderRightStyle: keyword("dotted"),
    borderBottomWidth: length(6),
    borderBottomColor: color("#0000ff"),
    borderBottomStyle: keyword("double"),
    borderLeftWidth: length(3),
    borderLeftColor: color("#aa00aa"),
    borderLeftStyle: keyword("groove"),
    borderRadius: length(8),
    borderWidth: length(4),
    outlineWidth: length(4),
    outlineStyle: keyword("dashed"),
    outlineColor: color("#ff0000"),
    outlineOffset: length(3),
    overflowY: keyword("hidden"),
    writingDirection: keyword("rtl"),
    boxSizing: keyword("border-box"),
    gridTemplateColumns: { kind: "tracks", tracks: [bareLength(30), { fr: 1 }] },
    gridTemplateRows: { kind: "tracks", tracks: [bareLength(22), { fr: 1 }] },
    gridTemplateAreas: {
      kind: "gridAreas",
      rows: [
        [null, "rail"],
        ["foot", null],
      ],
    },
    gridAutoFlow: keyword("column"),
    gridAutoColumns: { kind: "tracks", tracks: [bareLength(32), bareLength(40)] },
    gridAutoRows: { kind: "tracks", tracks: [bareLength(24), bareLength(18)] },
    gridColumnStart: number(2),
    gridColumnEnd: number(-1),
    gridColumnSpan: number(2),
    gridRowStart: number(2),
    gridRowEnd: number(-1),
    gridRowSpan: number(2),
    transform: {
      kind: "transforms",
      operations: [{ translate: { x: bareLength(8), y: bareLength(5) } }],
    },
    clipShape: clipShapeCellValue("insetRound"),
  };
}

/** Representative values of vector paint and the rest, down to scrollbars. */
function vectorScrollValues(): Record<string, Json> {
  return {
    fillPaint: color("#112233"),
    fillOpacity: number(0.5),
    strokePaint: color("#112233"),
    strokeWidth: length(4),
    strokeLineCap: keyword("round"),
    strokeLineJoin: keyword("round"),
    strokeMiterlimit: number(8),
    strokeDashArray: {
      kind: "dashPattern",
      dashes: [
        { value: 10, unit: "px" },
        { value: 5, unit: "px" },
      ],
    },
    strokeDashOffset: length(3),
    strokeOpacity: number(0.5),
    transformOriginX: length(20, "percent"),
    transformOriginY: length(30, "percent"),
    isolation: keyword("isolate"),
    fontOpticalSize: length(22),
    fontFeatures: {
      kind: "fontFeatures",
      settings: [
        { tag: "kern", value: 0 },
        { tag: "tnum", value: 1 },
      ],
    },
    fontVariationAxes: {
      kind: "fontVariationAxes",
      axes: [
        { tag: "opsz", value: 14, origin: "optical-sizing" },
        { tag: "wght", value: 650, origin: "font-matching" },
      ],
    },
    lineSpacing: length(4),
    aspectRatio: number(1.5),
    appearance: keyword("none"),
    containerType: keyword("inline-size"),
    colorScheme: keyword("dark"),
    visibility: keyword("hidden"),
    tabSize: number(4),
    listStyleType: keyword("square"),
    listStylePosition: keyword("inside"),
    inlineTruncation: keyword("ellipsis"),
    maxLines: number(2),
    blockEllipsis: keyword("ellipsis"),
    textIndent: length(12),
    lineBreakStrategy: keyword("balance"),
    fieldSizing: keyword("content"),
    replacedContentFit: keyword("cover"),
    replacedContentPosition: positionCellValue("keyword"),
    fillLayers: {
      kind: "fillLayers",
      layers: [{ paint: { kind: "solid", color: "#3366cc" } }],
    },
    scrollbarWidth: keyword("thin"),
    scrollbarGutter: keyword("stable"),
    scrollbarColor: { kind: "scrollbarColor", thumb: "#cc3300", track: "#2244cc" },
  };
}

export function representativeValue(property: string): Json {
  const values: Record<string, Json> = {
    ...layoutTextValues(),
    ...boxGridValues(),
    ...vectorScrollValues(),
  };
  const value = values[property] ?? cellRow(property)?.value;
  if (!value) throw new Error(`missing representative value for ${property}`);
  return value;
}
