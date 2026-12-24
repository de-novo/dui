// Layout: containment, column breaks and rows of columns, orphans and widows, and the shapes
// text wraps around (CSS Containment 2/3, CSS Fragmentation 3, CSS Multi-column 2,
// CSS Shapes 1). The scenes are those of the pictures in `src/pictures.ts`.
import type { Json } from "../cells.js";
import { clipShapeCss } from "../fixturelib.js";
import { clipShapeCellValue } from "../clip-shape-values.js";
import { imageShapeCss } from "./shape-images.js";
import {
  cssValue,
  div,
  row,
  simple,
  smallLength,
  span,
  stage,
  target,
  type CellRow,
  type Style,
} from "./kit.js";

const WORDS = "aa bb cc dd ee ff gg hh ii jj kk ll mm nn oo";

const blocks = (count: number) =>
  Array.from({ length: count }, (_, index) =>
    div({ height: "20px", background: index % 2 ? "#ccccff" : "#ffcccc", breakInside: "avoid" }),
  );

function containRows(): Record<string, CellRow> {
  const filled = (style: Style) => () =>
    stage([target(div({ width: "120px", background: "#ddddff", ...style }, "Ag jy"))]);
  // Size containment sizes a shrink-to-fit box from these lengths instead of its content.
  const sized = (style: Style) => () =>
    stage([
      target(
        div(
          { display: "inline-block", containment: "size", background: "#ddddff", ...style },
          "Ag",
        ),
      ),
    ]);
  return {
    containment: simple("contain", { value: "size", contrast: "none", scene: filled({}) }),
    containedIntrinsicWidth: simple("contain-intrinsic-width", {
      value: "60px",
      contrast: "20px",
      scene: sized({ height: "30px" }),
    }),
    containedIntrinsicHeight: simple("contain-intrinsic-height", {
      value: "60px",
      contrast: "20px",
      scene: sized({ width: "80px" }),
    }),
    // `hidden` skips the content and contains the size; `auto` on screen draws as `visible`.
    // `visible` first: the inherit cell's parent is the stage, which `hidden` would empty.
    contentVisibility: {
      ...simple("content-visibility", { value: "visible", contrast: "hidden", scene: filled({}) }),
      keywordContrast: { auto: { kind: "keyword", value: "hidden" } },
    },
  };
}

function columnRows(): Record<string, CellRow> {
  const breaks = (place: "before" | "after") => () =>
    stage([
      div(
        {
          columnCount: 3,
          columnGap: "10px",
          width: "150px",
          columnFill: "auto",
          height: "90px",
          background: "#eeeeee",
        },
        [
          ...blocks(place === "before" ? 1 : 2),
          target(div({ height: "20px", background: "#00aa00" })),
          ...blocks(place === "before" ? 4 : 3),
        ],
      ),
    ]);
  const rows = (style: Style) => () =>
    stage([
      target(
        div(
          {
            width: "150px",
            columnCount: 2,
            columnGap: "10px",
            columnFill: "auto",
            rowGap: "6px",
            background: "#eeeeee",
            ...style,
          },
          blocks(7),
        ),
      ),
    ]);
  return {
    breakBefore: simple("break-before", {
      value: "column",
      contrast: "auto",
      scene: breaks("before"),
    }),
    breakAfter: simple("break-after", {
      value: "column",
      contrast: "auto",
      scene: breaks("after"),
    }),
    // `auto` first: Chrome wraps the columns of a box whose parent has a column height.
    columnHeight: simple("column-height", { value: "auto", contrast: "40px", scene: rows({}) }),
    // With a column height, `auto` wraps the columns into rows as `wrap` does.
    columnWrap: simple("column-wrap", {
      value: "nowrap",
      contrast: "wrap",
      scene: rows({ columnHeight: "40px" }),
    }),
  };
}

function lineRows(): Record<string, CellRow> {
  // One line fits under the block in the first column; the paragraph's other lines follow.
  const orphans = () =>
    stage([
      div(
        {
          columnCount: 2,
          columnGap: "14px",
          width: "114px",
          columnFill: "auto",
          height: "96px",
          background: "#eeeeee",
        },
        [div({ height: "70px", background: "#ffcccc" }), target(div({}, "aa bb cc dd ee ff gg"))],
      ),
    ]);
  const widows = () =>
    stage([
      div(
        {
          columnCount: 2,
          columnGap: "14px",
          width: "150px",
          columnFill: "auto",
          height: "96px",
          background: "#eeeeee",
        },
        [target(div({}, WORDS))],
      ),
    ]);
  return {
    minimumLinesBeforeBreak: {
      ...simple("orphans", { value: 3, contrast: 1, scene: orphans }),
      numbers: [3, 1],
    },
    minimumLinesAfterBreak: {
      ...simple("widows", { value: 4, contrast: 1, scene: widows }),
      numbers: [4, 1],
    },
  };
}

function shapeRows(): Record<string, CellRow> {
  const wrapped = (style: Style) => () =>
    stage([
      div({ width: "150px", fontSize: "14px", lineHeight: "16px" }, [
        target(div({ float: "left", width: "70px", height: "70px", ...style })),
        span({}, `${WORDS} ${WORDS}`),
      ]),
    ]);
  return {
    wrapShape: row(
      {
        value: clipShapeCellValue("circle"),
        contrast: clipShapeCellValue("inset"),
        scene: wrapped({}),
        css: (input, view) => {
          if (input.kind === "keyword") return [`shape-outside: ${input.value}`];
          if (input.kind === "image") {
            const image = imageShapeCss(input);
            return image ? [`shape-outside: ${image}`] : [];
          }
          const shape = clipShapeCss(input, view);
          return shape ? [`shape-outside: ${shape}`] : [];
        },
      },
      "shape-outside",
    ),
    wrapShapeMargin: simple("shape-margin", {
      value: "12px",
      contrast: "2px",
      // Small margins: a wide one pushes every line past the float alike.
      lengthAmount: (unit) => (unit === "percent" ? 4 : smallLength(unit)),
      lengthContrast: (amount) => amount * 2,
      scene: wrapped({ wrapShape: clipShapeCellValue("circle") as Json }),
    }),
    // CSS Shapes 1 §6.2: the alpha a pixel of the image needs to be in the float area. A
    // ramp from opaque to clear ends the area earlier for a higher threshold.
    wrapShapeImageThreshold: simple("shape-image-threshold", {
      value: 0.6,
      contrast: 0.3,
      numbers: [0.6, 0.3],
      scene: wrapped({ wrapShape: RAMP }),
    }),
  };
}

/** A gradient from opaque at the start of the box to clear at its end. */
const RAMP: Json = {
  kind: "image",
  paint: {
    kind: "linearGradient",
    angle: 90,
    stops: [
      { color: "#000000", start: { value: 0, unit: "percent" } },
      { color: "#00000000", start: { value: 100, unit: "percent" } },
    ],
  },
};

// Margins dropped at a block container's edges (CSS Box 4 `margin-trim`) and the least
// number of lines of a balanced flex row (CSS Flexbox 2 `flex-line-count`).
function edgeRows(): Record<string, CellRow> {
  const trimmed = () =>
    stage([
      target(
        div({ display: "flow-root", width: "120px", background: "#ddddff" }, [
          div({ height: "20px", marginTop: "16px", marginBottom: "24px", background: "#d04020" }),
        ]),
      ),
    ]);
  // Five 40px items in 150px: two lines at least, balanced as three and two.
  const balanced = () =>
    stage([
      target(
        div(
          { display: "flex", wrap: "balance", width: "150px", background: "#ddddff" },
          Array.from({ length: 5 }, (_, index) =>
            div({ width: "40px", height: "16px", background: index % 2 ? "#2060d0" : "#d04020" }),
          ),
        ),
      ),
    ]);
  return {
    marginTrim: simple("margin-trim", {
      value: "block-start block-end",
      contrast: "none",
      keywordContrast: { none: "block-start" },
      scene: trimmed,
    }),
    balancedLineCount: simple("flex-line-count", {
      value: 3,
      contrast: 2,
      numbers: [3, 2],
      scene: balanced,
    }),
  };
}

/**
 * Lengths of a frame larger than the 20px box and smaller than the 100px page in both views
 * and every unit: 48px in absolute and font units, a fraction of the views' sides otherwise.
 */
function interactiveLength(unit: string): number {
  if (unit === "px" || unit === "dp" || unit === "sp" || unit === "q") return 48;
  if (unit === "pt") return 36;
  if (unit === "cm") return 1.2;
  if (unit === "mm") return 12;
  if (unit === "in") return 0.5;
  if (unit === "pc") return 3;
  // About half a font size each.
  if (/^r?(ex|ch)$/.test(unit)) return 5;
  // The views are 390 and 1440 wide and 844 and 920 tall.
  if (/^([sld]?v|cq)(h|b|max)$/.test(unit)) return 5;
  if (/^([sld]?v|cq)/.test(unit)) return 6;
  return 2.4;
}

// The frame a control takes part in layout with (Flutter `MaterialTapTargetSize.padded`,
// Compose `minimumInteractiveComponentSize`): at least the size on each side, the control
// centered in it at its own size. A block of a fixed width in flow keeps its place at the
// start of the frame, so the reference writes the frame as block margins of half the room.
function interactiveRows(): Record<string, CellRow> {
  const box = 20;
  const control = () =>
    stage([
      target(div({ width: `${box}px`, height: `${box}px`, background: "#d04020" })),
      div({ height: "10px", background: "#2060d0" }),
    ]);
  const height = (values: Record<string, Json>) =>
    values.height?.kind === "length" && values.height.unit === "px"
      ? Number(values.height.value)
      : 0;
  return {
    minInteractiveSize: row({
      value: "48px",
      contrast: "0px",
      lengthAmount: interactiveLength,
      lengthContrast: (amount) => amount / 2,
      scene: control,
      css: (_input, view, values) => {
        const size = values.minInteractiveSize
          ? cssValue(values.minInteractiveSize, view)
          : undefined;
        if (size === undefined) return [];
        return [`margin-block: max(0px, calc((${size} - ${height(values)}px) / 2))`];
      },
      mapping: "construction of a centering flex frame of at least the size around the control",
    }),
  };
}

export function layoutRows(): Record<string, CellRow> {
  return {
    ...containRows(),
    ...columnRows(),
    ...lineRows(),
    ...shapeRows(),
    ...edgeRows(),
    ...interactiveRows(),
  };
}
