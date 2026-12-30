// Layout: containment, column breaks and rows of columns, orphans and widows
// (CSS Containment 2/3, CSS Fragmentation 3, CSS Multi-column 2). The scenes are those of the pictures in `src/pictures.ts`.
import type { Json } from "../cells.js";
import {
  cssValue,
  div,
  row,
  simple,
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
    ...interactiveRows(),
  };
}
