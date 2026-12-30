// The line strut (Flutter `StrutStyle`): every line box of a block starts with a strut of
// the strut's font and line height, the least height of each line, or with `exact` its
// height. CSS starts every line box with a strut of the block's own font and line height
// (CSS 2.1 §10.8.1), so the reference gives the block the strut's font and line height and
// writes the text in a span of the text's own font. An `exact` strut gives that span a line
// height of 0, so only the strut sizes the lines.
import { cellFont } from "../cell-fonts.js";
import type { Json } from "../cells.js";
import type { View } from "../fixturelib.js";
import { cssValue, div, row, stage, target, type CellRow, type Style } from "./kit.js";

const STRUT = [
  "lineStrutFontFamily",
  "lineStrutFontSize",
  "lineStrutFontWeight",
  "lineStrutFontStyle",
  "lineStrutLineHeight",
];

const set = (value: Json | undefined): value is Json =>
  value !== undefined && !(value.kind === "keyword" && value.value === "auto");

function exact(values: Record<string, Json>): boolean {
  return values.lineStrutMode?.kind === "keyword" && values.lineStrutMode.value === "exact";
}

/** Whether the element's lines have a strut of their own. */
function active(values: Record<string, Json>): boolean {
  return exact(values) || STRUT.some((property) => set(values[property]));
}

/**
 * The strut's CSS line height, none to keep the block's own, or `false` where CSS has none:
 * `normal` takes the font's own leading, and a height in font sizes takes a leading in font
 * sizes added to it.
 */
function strutLineHeight(values: Record<string, Json>): string | undefined | false {
  const height = values.lineStrutLineHeight;
  if (!set(height)) return undefined;
  const leading = values.lineStrutLeading;
  const fontLeading = leading === undefined || leading.kind === "keyword";
  if (height.kind === "keyword") return fontLeading ? "normal" : false;
  if (height.kind !== "number" || fontLeading || leading.kind !== "number") return false;
  return String(Number(height.value) + Number(leading.value));
}

/** The share of the strut's leading above the text: its own, or else the text's. */
function leadingShare(values: Record<string, Json>): number | undefined {
  const own = values.lineStrutLeadingDistribution;
  const share = set(own) ? own : (values.leadingDistribution ?? { kind: "number", value: 0.5 });
  return share.kind === "number" ? Number(share.value) : undefined;
}

/**
 * How far the text moves down from where CSS, which shares the leading out evenly, puts it:
 * the part of the added line height above it past half, in pixels of a pixel strut font size.
 */
function textShift(values: Record<string, Json>): number | undefined {
  const share = leadingShare(values);
  if (share === undefined) return undefined;
  if (share === 0.5) return 0;
  // Flutter shares out what the line height adds to the font, and halves the leading
  // (`StrutStyle.leadingDistribution`). The scene's strut font is 1em high.
  const height = values.lineStrutLineHeight;
  if (height?.kind !== "number") return undefined;
  const size = set(values.lineStrutFontSize) ? values.lineStrutFontSize : values.fontSize;
  if (size?.kind !== "length" || size.unit !== "px") return undefined;
  return (share - 0.5) * (Number(height.value) - 1) * Number(size.value);
}

/**
 * Whether the strut's font size counts from the element's own font or line height, which
 * CSS `font-size` takes from the parent instead.
 */
function ownFontRelative(values: Record<string, Json>): boolean {
  const size = values.lineStrutFontSize;
  const relative = (length: Json | undefined) =>
    ["em", "ex", "ch", "cap", "ic", "lh", "percent"].includes(String(length?.unit));
  if (size?.kind === "clamp") return [size.min, size.preferred, size.max].some(relative);
  return size?.kind === "length" && relative(size);
}

/**
 * The block's CSS: the strut's font and line height, or nothing where CSS has none. A strut
 * font size that counts from the element's own font goes on an inner block instead
 * (`strutText`), whose parent the element is.
 */
function strutBlock(values: Record<string, Json>, view: View): string[] | undefined {
  const own = strutCss(values, view);
  return own && ownFontRelative(values) ? [] : own;
}

function strutCss(values: Record<string, Json>, view: View): string[] | undefined {
  if (!active(values)) return [];
  const height = strutLineHeight(values);
  if (height === false || textShift(values) === undefined) return undefined;
  const out: string[] = [];
  const write = (property: string, name: string) => {
    const value = values[property];
    const text = set(value) ? cssValue(value, view) : undefined;
    if (text !== undefined) out.push(`${name}: ${text}`);
  };
  write("lineStrutFontFamily", "font-family");
  write("lineStrutFontSize", "font-size");
  write("lineStrutFontWeight", "font-weight");
  write("lineStrutFontStyle", "font-style");
  if (height !== undefined) out.push(`line-height: ${height}`);
  return out;
}

/** The text in a span of its own font, under the strut the block's CSS starts lines with. */
function strutText(text: string, values: Record<string, Json>, view: View): string {
  const shift = textShift(values);
  if (!active(values) || strutCss(values, view) === undefined || shift === undefined) return text;
  const own = (property: string, fallback: string) =>
    (values[property] ? cssValue(values[property], view) : undefined) ?? fallback;
  const css = [
    `font-family: ${own("fontFamily", "initial")}`,
    `font-size: ${own("fontSize", "medium")}`,
    `font-weight: ${own("fontWeight", "normal")}`,
    `font-style: ${own("fontStyle", "normal")}`,
    `line-height: ${exact(values) ? "0" : own("lineHeight", "normal")}`,
    ...(shift ? ["position: relative", `top: ${shift}px`] : []),
  ];
  const span = `<span style="${css.join("; ")}">${text}</span>`;
  if (!ownFontRelative(values)) return span;
  return `<div style="${(strutCss(values, view) ?? []).join("; ")}">${span}</div>`;
}

/**
 * Lengths of a strut taller than the text's 15px lines in both views and every unit, and
 * shorter than the stage at its widest. Their contrast is half as long.
 */
function strutLength(unit: string): number {
  if (unit === "px" || unit === "dp" || unit === "sp") return 30;
  if (unit === "pt") return 22;
  if (unit === "em" || unit === "rem" || unit === "lh" || unit === "rlh" || unit === "ic")
    return 1.5;
  if (/^([sld]?v|cq)/.test(unit)) return 6;
  return 3;
}

/** One line of text, or two, in a 150px box of 12px text on 15px lines. */
const strutScene =
  (style: Style, text = "Strut text") =>
  () =>
    stage([
      target(
        div(
          { width: "150px", background: "#ddddff", fontSize: "12px", lineHeight: "15px", ...style },
          text,
        ),
      ),
    ]);

const strutRow = (spec: Omit<Parameters<typeof row>[0], "css">): CellRow => ({
  ...row(
    { ...spec, css: (_input, view, values) => strutBlock(values, view) ?? [] },
    "strut of the block's font and line height",
  ),
  textHtml: strutText,
  ownTextOnly: true,
});

export function strutRows(): Record<string, CellRow> {
  const sized = { lineStrutFontSize: "20px" };
  return {
    // A strut one font size tall: lines as tall as its font, or the text's where it is less.
    lineStrutFontSize: strutRow({
      value: "30px",
      contrast: "15px",
      lengthAmount: strutLength,
      lengthContrast: (amount) => amount / 2,
      keywordContrast: { auto: { kind: "length", value: 30, unit: "px" } },
      scene: strutScene({ lineStrutLineHeight: 1, lineStrutLeading: 0 }),
    }),
    lineStrutLineHeight: strutRow({
      value: 2,
      contrast: 1,
      numbers: [2, 1],
      keywordContrast: {
        auto: { kind: "number", value: 2 },
        normal: { kind: "number", value: 2 },
      },
      scene: strutScene({ ...sized, lineStrutLeading: 0 }),
    }),
    lineStrutLeading: strutRow({
      value: 1,
      contrast: 0,
      numbers: [1, 0],
      scene: strutScene({ ...sized, lineStrutLineHeight: 1 }),
    }),
    // A line height of two font sizes, whose second one is shared evenly or put below the text.
    lineStrutLeadingDistribution: strutRow({
      value: 0.5,
      contrast: 0,
      numbers: [0.5, 0],
      keywordContrast: { auto: { kind: "number", value: 0 } },
      scene: () => ({
        ...strutScene({
          ...sized,
          lineStrutFontFamily: '"DuiCellBoxes"',
          lineStrutLineHeight: 2,
          lineStrutLeading: 0,
        })(),
        fonts: [cellFont("cell-boxes.ttf", "DuiCellBoxes")],
      }),
    }),
    // A strut of the font's own line height: 1.5em in DuiCellMath (ascent 1.1em, descent
    // 0.4em), 1em in DuiCellBoxes, and the system's in system-ui.
    lineStrutFontFamily: strutRow({
      // A family the model writes as a quoted name.
      value: '"DuiCellMath"',
      contrast: '"DuiCellBoxes"',
      keywordContrast: { auto: '"DuiCellMath"' },
      scene: () => ({
        ...strutScene({ ...sized, lineStrutLineHeight: "normal" })(),
        fonts: [
          cellFont("cell-boxes.ttf", "DuiCellBoxes"),
          cellFont("cell-math.ttf", "DuiCellMath"),
        ],
      }),
    }),
    // A strut shorter than the text's own 30px lines: exactly its height, or at least it.
    lineStrutMode: strutRow({
      value: "exact",
      contrast: "minimum",
      scene: strutScene(
        {
          lineHeight: "30px",
          lineStrutFontSize: "14px",
          lineStrutLineHeight: 1,
          lineStrutLeading: 0,
        },
        "Two lines of some text in a box",
      ),
    }),
  };
}
