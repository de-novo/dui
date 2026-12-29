// The shared scene of each property, where its value visibly matters.
import { cellFont } from "../cell-fonts.js";
import { div, stage, target, type Style } from "../cell-rows/kit.js";
import { cellRow } from "../cell-rows/index.js";
import type { Json } from "../cells.js";
import { bareLength } from "../clip-shape-values.js";
import {
  boxScene,
  color,
  decl,
  flexChildScene,
  flexContainerScene,
  gridScene,
  keyword,
  length,
  listScene,
  multicolScene,
  number,
  overflowScene,
  positionScene,
  svgPaintScene,
  sceneChildren,
  tableScene,
  textScene,
  type SceneNode,
} from "../fixturelib.js";
import { replacedContentScene } from "./replaced.js";

export function findTarget(node: SceneNode): SceneNode | undefined {
  if (node.target) return node;
  for (const child of sceneChildren(node)) {
    const found = findTarget(child);
    if (found) return found;
  }
  return undefined;
}

export function findParentOfTarget(node: SceneNode): SceneNode | undefined {
  for (const child of sceneChildren(node)) {
    if (child.target) return node;
    const found = findParentOfTarget(child);
    if (found) return found;
  }
  return undefined;
}

// These properties do not inherit by default. Keep the child free of an earlier
// declaration so dropping its sole inherit measures exactly the default behavior.
const structuredParents: Record<string, Json> = {
  transform: {
    kind: "transforms",
    operations: [{ translate: { x: bareLength(12), y: bareLength(6) } }],
  },
  filter: { kind: "filters", operations: [{ kind: "invert", amount: 1 }] },
  fillLayers: {
    kind: "fillLayers",
    layers: [
      {
        paint: {
          kind: "linearGradient",
          angle: 90,
          stops: [{ color: "#15457b" }, { color: "#12ad92" }],
        },
      },
    ],
  },
  maskLayers: {
    kind: "fillLayers",
    layers: [
      {
        paint: {
          kind: "linearGradient",
          angle: 90,
          stops: [{ color: "#000000" }, { color: "#00000000" }],
        },
      },
    ],
  },
  gridAutoRows: { kind: "tracks", tracks: [bareLength(18), bareLength(32)] },
  gridAutoColumns: { kind: "tracks", tracks: [bareLength(22), bareLength(46)] },
  gridTemplateRows: { kind: "tracks", tracks: [bareLength(14), bareLength(38)] },
  gridTemplateColumns: { kind: "tracks", tracks: [bareLength(34), bareLength(52)] },
};

export function structuredInheritance(property: string): SceneNode | undefined {
  const value = structuredParents[property];
  if (!value) return undefined;
  const style: Style = { width: "96px", height: "64px", background: "#da532d" };
  const children: SceneNode[] = [];
  if (value.kind === "tracks") {
    // Only the child is a grid. Two stretched items reveal the inherited track
    // boundaries even when the omitted tracks would divide the space equally.
    const columns = property.endsWith("Columns");
    style.display = "grid";
    style.gridAutoFlow = columns ? "column" : "row";
    style[columns ? "gridTemplateRows" : "gridTemplateColumns"] = {
      kind: "tracks",
      tracks: [bareLength(columns ? 64 : 96)],
    };
    children.push(div({ background: "#15457b" }), div({ background: "#12ad92" }));
  }
  // Different widths give the child its own gradient origin and scale. Its
  // colored backing remains visible if the inherited layer is lost.
  const parent = { width: "128px", height: "80px", background: "#d4e1ef", [property]: value };
  return stage([div(parent, [target(div(style, children))])]);
}

const FLEX_CONTAINER = new Set([
  "direction",
  "alignItems",
  "justifyContent",
  "justifyItems",
  "alignContent",
  "wrap",
  "rowGap",
  "columnGap",
  "gap",
]);
const FLEX_CHILD = new Set(["order", "grow", "shrink", "flexBasis", "alignSelf"]);
export const IMPLICIT_GRID = new Set(["gridAutoFlow", "gridAutoColumns", "gridAutoRows"]);
const GRID_CONTAINER = new Set([
  "gridColumnMinimum",
  "gridTemplateColumns",
  "gridTemplateRows",
  "gridTemplateAreas",
]);
export const GRID_CHILD = new Set([
  "gridColumnStart",
  "gridColumnEnd",
  "gridColumnSpan",
  "gridRowStart",
  "gridRowEnd",
  "gridRowSpan",
  "justifySelf",
]);
const OVERFLOW = new Set(["overflowX", "overflowY"]);
const POSITION = new Set(["position", "top", "right", "bottom", "left", "zIndex"]);
const DECORATION_DETAIL_PROPERTIES = new Set([
  "textDecorationColor",
  "textDecorationStyle",
  "textDecorationThickness",
  "textUnderlineOffset",
  "textUnderlinePosition",
  "textDecorationSkipInk",
]);

const TEXT = new Set([
  "fontFamily",
  "fontSize",
  "fontWeight",
  "fontStyle",
  "lineHeight",
  "letterSpacing",
  "textAlign",
  "textDecorationLine",
  "textDecorationColor",
  "textDecorationStyle",
  "textDecorationThickness",
  "textUnderlineOffset",
  "textUnderlinePosition",
  "textDecorationSkipInk",
  "textTransform",
  "whiteSpace",
  "fontOpticalSize",
  "fontFeatures",
  "fontVariationAxes",
  "lineSpacing",
]);
const TABLE = new Set(["borderCollapse", "tableLayout", "borderSpacing"]);
const TABLE_CELL = new Set(["verticalAlign"]);
const MULTICOL_CONTAINER = new Set(["columnCount", "columnWidth", "columnFill"]);
const MULTICOL_CHILD = new Set(["columnSpan", "breakInside"]);

/**
 * A small box between two words of a line 40px high, in the box test font, whose ascent
 * and descent at 20px are 18px and 2px.
 */
function inlineBoxScene(): SceneNode {
  const word = (id: string, text: string): SceneNode => ({ id, tag: "span", text });
  return {
    id: "root",
    tag: "div",
    style: [
      decl("width", length(160)),
      decl("height", length(100)),
      decl("color", color("#111111")),
    ],
    fonts: [cellFont("cell-boxes.ttf", "DuiCellBoxes")],
    children: [
      {
        id: "line",
        tag: "div",
        style: [
          decl("fontFamily", keyword("DuiCellBoxes")),
          decl("fontSize", length(20)),
          decl("lineHeight", length(40)),
          decl("background", color("#eeeeee")),
        ],
        children: [
          word("before", "Ag "),
          {
            id: "target",
            tag: "div",
            target: true,
            style: [
              decl("display", keyword("inline-block")),
              decl("width", length(20)),
              decl("height", length(10)),
              decl("background", color("#4080ff")),
            ],
          },
          word("after", " jy"),
        ],
      },
    ],
  };
}

/**
 * A grid of three pixel lanes whose items differ in length along them, so stacking each in
 * the lane that ends first differs from rows or columns across the lanes.
 */
function laneGridScene(down: boolean): SceneNode {
  const lengths = [30, 50, 20, 40, 25];
  const colors = ["#ff0000", "#0000ff", "#008000", "#aa00aa", "#aa5500"];
  const lanes = { kind: "tracks", tracks: [0, 1, 2].map(() => bareLength(down ? 40 : 20)) };
  return {
    id: "root",
    tag: "div",
    style: [decl("width", length(160)), decl("height", length(100))],
    children: [
      {
        id: "grid",
        tag: "div",
        target: true,
        style: [
          decl("display", keyword("grid")),
          decl("width", length(150)),
          decl(down ? "gridTemplateColumns" : "gridTemplateRows", lanes),
          decl("columnGap", length(down ? 10 : 8)),
          decl("rowGap", length(6)),
          decl("paddingTop", length(4)),
          decl("paddingStart", length(3)),
          decl("background", color("#eeeeee")),
        ],
        children: lengths.map((size, index) => ({
          id: `item${index}`,
          tag: "div",
          style: [
            decl(down ? "height" : "width", length(size)),
            decl("background", color(colors[index])),
          ],
        })),
      },
    ],
  };
}

/**
 * A table with room left over and two columns whose cells ask for blocks of different widths
 * and grow by different shares, the widest block of a column in another row than its share.
 */
function growTableScene(): SceneNode {
  const cell = (id: string, block: number, fill: string, grow?: number): SceneNode => ({
    id,
    tag: "td",
    style: [
      decl("borderWidth", length(2)),
      decl("borderStyle", keyword("solid")),
      decl("borderColor", color("#0000ff")),
      decl("paddingStart", length(0)),
      decl("paddingEnd", length(0)),
      decl("background", color("#eeeeee")),
      ...(grow === undefined ? [] : [decl("grow", number(grow))]),
    ],
    children: [
      {
        id: `${id}block`,
        tag: "div",
        style: [
          decl("width", length(block)),
          decl("height", length(16)),
          decl("background", color(fill)),
        ],
      },
    ],
  });
  const spacing = { kind: "dimension", value: 4, unit: "px" };
  return {
    id: "root",
    tag: "div",
    style: [decl("width", length(160)), decl("height", length(100))],
    children: [
      {
        id: "table",
        tag: "table",
        target: true,
        style: [
          decl("width", length(160)),
          decl("borderSpacing", { kind: "borderSpacing", horizontal: spacing, vertical: spacing }),
        ],
        children: [
          {
            id: "first",
            tag: "tr",
            children: [cell("a", 30, "#ff0000", 1), cell("b", 20, "#008000", 3)],
          },
          {
            id: "second",
            tag: "tr",
            children: [cell("c", 10, "#aa00aa"), cell("d", 30, "#aa5500")],
          },
        ],
      },
    ],
  };
}

/** The scene of a table row, or of a flex, grid, overflow or scrollbar property. */
function rowLayoutScene(property: string, test?: Json): SceneNode | undefined {
  if (
    property === "gridAutoFlow" &&
    test?.kind === "keyword" &&
    (test.value === "row-lanes" || test.value === "column-lanes")
  )
    return laneGridScene(test.value === "row-lanes");
  // Alignments of a box in a line of text, not of a table cell.
  if (
    property === "verticalAlign" &&
    test?.kind === "keyword" &&
    (test.value === "text-middle" || test.value === "line-middle")
  )
    return inlineBoxScene();
  const row = cellRow(property);
  if (test?.kind === "length" && test.unit === "percent" && row?.percentScene)
    return row.percentScene.scene();
  if (row) return row.scene();
  if (FLEX_CONTAINER.has(property)) return flexContainerScene();
  if (FLEX_CHILD.has(property)) return flexChildScene();
  // With no explicit tracks, auto-placement creates tracks along the flow axis.
  if (IMPLICIT_GRID.has(property))
    return gridScene(
      property === "gridAutoColumns" ? [decl("gridAutoFlow", keyword("column"))] : [],
    );
  if (GRID_CONTAINER.has(property)) return gridScene();
  if (GRID_CHILD.has(property)) return gridScene([], true);
  if (OVERFLOW.has(property)) return overflowScene();
  if (property === "scrollbarWidth" || property === "scrollbarColor") {
    // An overflowing scroll container: thickness and color changes move or recolor the
    // painted scroll indicators and resize the visible content box.
    return {
      id: "root",
      tag: "div",
      style: [
        decl("width", length(160)),
        decl("height", length(100)),
        decl("background", color("#ffffff")),
      ],
      children: [
        {
          id: "target",
          tag: "div",
          target: true,
          style: [
            decl("width", length(70)),
            decl("height", length(60)),
            decl("background", color("#dddddd")),
            decl("overflowX", keyword("scroll")),
            decl("overflowY", keyword("scroll")),
          ],
          children: [
            {
              id: "wide",
              tag: "div",
              style: [
                decl("width", length(130)),
                decl("height", length(110)),
                decl("background", color("#0080ff")),
              ],
            },
          ],
        },
      ],
    };
  }
  return undefined;
}

/** The scene of a gutter, position, text, table, column or vector paint property. */
function gutterPaintScene(property: string, test?: Json): SceneNode | undefined {
  if (property === "scrollbarGutter") {
    // A scroll container whose content never overflows: only a stable gutter reserves
    // inline space, and the bright child's width and offset show it.
    return {
      id: "root",
      tag: "div",
      style: [
        decl("width", length(160)),
        decl("height", length(100)),
        decl("background", color("#ffffff")),
      ],
      children: [
        {
          id: "target",
          tag: "div",
          target: true,
          style: [
            decl("width", length(80)),
            decl("height", length(60)),
            decl("background", color("#dddddd")),
            decl("overflowX", keyword("auto")),
            decl("overflowY", keyword("auto")),
          ],
          children: [
            {
              id: "fill",
              tag: "div",
              style: [
                decl("width", length(100, "percent")),
                decl("height", length(20)),
                decl("background", color("#0080ff")),
              ],
            },
          ],
        },
      ],
    };
  }
  if (POSITION.has(property)) return positionScene();
  // At 20px Arial distinguishes the automatic two-pixel line from its own one-pixel line.
  if (
    property === "textDecorationThickness" &&
    test?.kind === "keyword" &&
    ["auto", "from-font"].includes(test.value)
  ) {
    return textScene(
      [decl("fontFamily", keyword("Arial")), decl("textDecorationLine", keyword("underline"))],
      "HILL",
    );
  }
  if (DECORATION_DETAIL_PROPERTIES.has(property)) {
    return textScene([decl("textDecorationLine", keyword("underline"))]);
  }
  // A font with an optical size axis and known font-relative lengths (cell-optical.ttf).
  if (property === "fontOpticalSize")
    return {
      ...textScene([decl("fontFamily", keyword("DuiCellOptical")), decl("lineHeight", length(30))]),
      fonts: [cellFont("cell-optical.ttf", "DuiCellOptical")],
    };
  if (TEXT.has(property)) return textScene();
  if (property === "tableLayout" && test?.kind === "keyword" && test.value === "grow")
    return growTableScene();
  if (property === "tableLayout") {
    const scene = tableScene();
    const table = scene.children?.[0];
    table?.style?.push(decl("width", length(120)));
    const other = table?.children?.[0]?.children?.[1];
    if (other) {
      other.text = "LongUnbrokenAutomaticContent";
      other.style = (other.style ?? []).filter((entry) => entry.property !== "width");
    }
    return scene;
  }
  if (TABLE.has(property)) return tableScene();
  if (TABLE_CELL.has(property)) return tableScene([], true);
  if (property === "columnFill") return multicolScene(false, [decl("columnCount", number(2))]);
  if (MULTICOL_CONTAINER.has(property)) return multicolScene();
  if (property === "breakInside") return multicolScene(true, [], true);
  if (MULTICOL_CHILD.has(property)) return multicolScene(true);
  if (property === "backgroundClip")
    return boxScene({
      // Both the padding and the area behind the border must be visible.
      targetStyle: [
        decl("borderWidth", length(6)),
        decl("borderColor", color("#00000000")),
        decl("paddingTop", length(8)),
        decl("paddingStart", length(8)),
      ],
    });
  if (property === "fillPaint" || property === "fillOpacity") return svgPaintScene("fill");
  if (property === "strokePaint" || property === "strokeWidth" || property === "strokeOpacity")
    return svgPaintScene("stroke");
  if (property === "strokeLineCap") return svgPaintScene("cap");
  if (property === "strokeLineJoin" || property === "strokeMiterlimit")
    return svgPaintScene("join");
  if (property === "strokeDashArray" || property === "strokeDashOffset")
    return svgPaintScene("dash");
  return undefined;
}

/** The scene of display, margins, breaking, lists and line clamps. */
function boxTextScene(property: string, test?: Json): SceneNode | undefined {
  if (property === "display") return boxScene({ child: true });
  if (property.startsWith("margin")) {
    return boxScene({ parentStyle: [decl("overflowY", keyword("hidden"))], child: true });
  }
  if (property === "overflowWrap") return textScene([], "UnbrokenIdentifier");
  if (property === "tabSize") {
    // Tab characters only move under preserved whitespace, so the scene needs both.
    return textScene([decl("whiteSpace", keyword("pre"))], "A\tB\nCC\tD");
  }
  // Japanese phrases: six characters fill a line, so `normal` breaks inside 中野 while
  // `auto-phrase` breaks before it (CSS Text 4 §5.2).
  if (property === "wordBreak" && test?.kind === "keyword" && test.value === "auto-phrase")
    return {
      ...textScene(
        [decl("contentLanguage", keyword('"ja"')), decl("fontFamily", keyword("DuiCellPhrase"))],
        "私の名前は中野です",
      ),
      fonts: [cellFont("cell-phrase.ttf", "DuiCellPhrase")],
    };
  if (property === "wordBreak") return textScene([], "LongUnbrokenLabel");
  if (property === "inlineTruncation") {
    return textScene(
      [
        decl("width", length(72)),
        decl("overflowX", keyword("hidden")),
        decl("whiteSpace", keyword("nowrap")),
      ],
      "Inline truncation fixture text",
    );
  }
  if (property === "listStyleType" || property === "listStylePosition") return listScene();
  // Line clamping needs a block container, clipped block-axis overflow and enough text
  // to wrap past the clamp point at 120px. The container is a clamp-ready block too
  // (`blockEllipsis` is inherited from it), so an `inherit` cell's parent value lands on a
  // block container the legacy clamp can draw.
  if (property === "maxLines" || property === "blockEllipsis") {
    const scene = textScene(
      [
        decl("display", keyword("block")),
        decl("overflowY", keyword("hidden")),
        ...(property === "blockEllipsis" ? [decl("maxLines", number(1))] : []),
      ],
      "Ag jy Moon lines wrap past the clamp point",
    );
    scene.style = [
      ...(scene.style ?? []),
      decl("display", keyword("block")),
      ...(property === "maxLines" ? [decl("blockEllipsis", keyword("ellipsis"))] : []),
    ];
    return scene;
  }
  return undefined;
}

/** The scene of direction, sizing, transforms, outlines and replaced content. */
function directionBoxScene(property: string): SceneNode | undefined {
  if (property === "writingDirection") {
    return textScene([decl("paddingStart", length(12)), decl("textAlign", keyword("start"))]);
  }
  if (property === "boxSizing") {
    return boxScene({
      targetStyle: [decl("paddingStart", length(10)), decl("borderWidth", length(5))],
    });
  }
  // The backdrop is stripes of two colours, and the target lets most of it through: a
  // blur shows at the stripes' edges, and a filter of the colours on all of it.
  if (property === "backdropBlur") {
    const stripe = (color: string, start: number, end: number) => ({
      color,
      start: bareLength(start),
      end: bareLength(end),
    });
    return boxScene({
      parentStyle: [
        decl("fillLayers", {
          kind: "fillLayers",
          layers: [
            {
              paint: {
                kind: "linearGradient",
                angle: 90,
                repeating: true,
                stops: [stripe("#d04020", 0, 12), stripe("#2060d0", 12, 24)],
              },
            },
          ],
        }),
      ],
      targetStyle: [decl("background", color("#ffffff33"))],
      child: true,
    });
  }
  if (
    property === "isolation" ||
    property === "transform" ||
    property === "transformOriginX" ||
    property === "transformOriginY"
  ) {
    return boxScene({ child: true });
  }
  // Outlines draw outside the border edge (CSS Basic User Interface 4 §3.1), so the
  // target needs slack on every side inside the clipped stage. Width, color and offset
  // cells are invisible without a line style, which the scene therefore carries; style
  // cells rely on the initial medium thickness both renderers share.
  if (property === "outlineWidth" || property === "outlineColor" || property === "outlineOffset") {
    return boxScene({
      parentStyle: [decl("paddingTop", length(28)), decl("paddingStart", length(28))],
      targetStyle: [decl("outlineStyle", keyword("solid"))],
    });
  }
  if (property === "outlineStyle") {
    return boxScene({
      parentStyle: [decl("paddingTop", length(28)), decl("paddingStart", length(28))],
    });
  }
  if (property === "replacedContentFit") return replacedContentScene();
  // Positions are only visible when the concrete object differs from the content box.
  // `contain` leaves vertical free space for the landscape source and horizontal free
  // space for the portrait source, so the pair covers both axes.
  if (property === "replacedContentPosition") return replacedContentScene("contain");
  return undefined;
}

export function sceneFor(property: string, test?: Json): SceneNode {
  return (
    rowLayoutScene(property, test) ??
    gutterPaintScene(property, test) ??
    boxTextScene(property, test) ??
    directionBoxScene(property) ??
    boxScene({ child: true })
  );
}
