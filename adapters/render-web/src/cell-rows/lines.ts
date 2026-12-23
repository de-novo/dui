// Native text rules that CSS has no property for, each proved against a CSS construction of
// its own that draws the platform's documented meaning: the room a box keeps for lines, bounds
// on the line height, where the leading goes, spacing after paragraphs, glyphs stretched or
// leaned, a strikethrough of its own color and style, a box as wide as its longest line and
// the distance of the first and last baselines from the box edges.
import type { Json } from "../cells.js";
import type { View } from "../fixturelib.js";
import {
  cssValue,
  div,
  row,
  SMALL_LENGTHS,
  stage,
  target,
  type CellRow,
  type RowSpec,
  type Style,
} from "./kit.js";

const para = (style: Style, text: string) => () =>
  stage([
    target(
      div(
        { width: "150px", background: "#ddddff", fontSize: "16px", lineHeight: "20px", ...style },
        text,
      ),
    ),
  ]);

const none = () => [];
const number = (value: Json | undefined) => (value?.kind === "number" ? Number(value.value) : 0);
const length = (value: Json | undefined, view: View) =>
  value && ["length", "clamp", "lengthExpression"].includes(value.kind)
    ? cssValue(value, view)
    : undefined;

/** A row drawn on the element's text, with no CSS on the box but what `box` gives. */
const onText = (
  spec: Omit<RowSpec, "css">,
  textHtml: NonNullable<CellRow["textHtml"]>,
  box: RowSpec["css"] = none,
): CellRow => ({ ...row({ ...spec, css: box }), textHtml, ownTextOnly: true });

/** `NSParagraphStyle` minimum and maximum line height: the line height between them. */
function lineBoundsCss(values: Record<string, Json>, view: View): string[] {
  const height = length(values.lineHeight, view);
  if (!height) return [];
  const least = length(values.minLineBoxHeight, view);
  const most = length(values.maxLineBoxHeight, view);
  if (least && most) return [`line-height: clamp(${least}, ${height}, ${most})`];
  if (least) return [`line-height: max(${least}, ${height})`];
  if (most) return [`line-height: min(${height}, ${most})`];
  return [];
}

/** The strikethrough of the text as a decoration of its own, the element keeping the rest. */
function lineThroughBox(values: Record<string, Json>): string[] {
  const lines = String(values.textDecorationLine?.value ?? "none").split(" ");
  if (!lines.includes("line-through")) return [];
  const rest = lines.filter((line) => line !== "line-through").join(" ") || "none";
  return [`text-decoration-line: ${rest}`];
}

function lineThroughText(text: string, values: Record<string, Json>, view: View): string {
  const lines = String(values.textDecorationLine?.value ?? "none").split(" ");
  if (!lines.includes("line-through")) return text;
  const own = values.lineThroughColor;
  const color =
    own && !(own.kind === "keyword" && own.value === "auto")
      ? (cssValue(own, view) ?? "currentcolor")
      : values.textDecorationColor
        ? (cssValue(values.textDecorationColor, view) ?? "currentcolor")
        : "currentcolor";
  const shape = values.lineThroughStyle?.value;
  const lineStyle =
    shape && shape !== "auto"
      ? String(shape)
      : String(values.textDecorationStyle?.value ?? "solid");
  return `<span style="text-decoration-line: line-through; text-decoration-color: ${color}; text-decoration-style: ${lineStyle}">${text}</span>`;
}

function boxRows(): Record<string, CellRow> {
  return {
    // Android `minLines`: the content box is at least that many line heights tall.
    minLines: row({
      value: 3,
      contrast: 1,
      numbers: [3, 1],
      scene: para({}, "one line"),
      css: (_input, _view, values) => {
        const lines = number(values.minLines);
        return lines > 0 ? [`min-height: calc(${lines} * 1lh)`] : [];
      },
    }),
    // The lines stand 1px apart, so any least height draws them further apart.
    minLineBoxHeight: row({
      ownTextOnly: true,
      value: "10px",
      contrast: "5px",
      ...SMALL_LENGTHS,
      scene: para({ lineHeight: "1px" }, "two lines of text that wrap"),
      css: (_input, view, values) => lineBoundsCss(values, view),
    }),
    // The lines stand 60px apart, so any small greatest height draws them closer.
    maxLineBoxHeight: row({
      ownTextOnly: true,
      value: "10px",
      contrast: "5px",
      ...SMALL_LENGTHS,
      scene: para({ lineHeight: "60px" }, "two lines of text"),
      css: (_input, view, values) => lineBoundsCss(values, view),
    }),
    // Flutter `TextWidthBasis.longestLine`: lines ending at forced breaks set the width.
    textWidthBasis: row({
      ownTextOnly: true,
      value: "longest-line",
      contrast: "available",
      scene: () =>
        stage([
          target(
            div(
              { background: "#ddddff", fontSize: "16px", whiteSpace: "pre" },
              "short\na longer line",
            ),
          ),
        ]),
      css: (input) =>
        input.kind === "keyword" && input.value === "longest-line"
          ? ["width: max-content"]
          : ["width: auto"],
    }),
  };
}

function glyphRows(): Record<string, CellRow> {
  return {
    // Android `textScaleX`: glyphs and advances stretch from the start of the text.
    glyphScaleX: onText(
      { value: 1.5, contrast: 1, numbers: [1.5, 1], scene: para({}, "Ag scale") },
      (text, values) => {
        const scale = number(values.glyphScaleX);
        if (!scale || scale === 1) return text;
        return `<span style="display: inline-block; white-space: nowrap; transform-origin: 0 0; transform: scaleX(${scale})">${text}</span>`;
      },
    ),
    // `NSAttributedString` obliqueness: glyphs lean by that much per unit of height about
    // their baseline, the bottom of a box trimmed to the alphabetic baseline.
    glyphSkewX: onText(
      { value: 0.3, contrast: 0, numbers: [0.3, 0], scene: para({}, "Ag lean") },
      (text, values) => {
        const skew = number(values.glyphSkewX);
        if (!skew) return text;
        return `<span style="display: inline-block; text-box: trim-end text alphabetic; transform-origin: 0 100%; transform: skewX(${-Math.atan(skew)}rad)">${text}</span>`;
      },
    ),
    // Flutter `TextLeadingDistribution`: all of the leading above the glyphs (1) or below
    // them (0). The glyphs, trimmed to their text edges, stand at the end or the start of a
    // box one line height tall.
    leadingDistribution: onText(
      { value: 1, contrast: 0, numbers: [1, 0], scene: para({ lineHeight: "40px" }, "Ag") },
      (text, values) => {
        const share = values.leadingDistribution;
        if (share?.kind !== "number" || share.value === 0.5) return text;
        return `<span style="display: block; text-box: trim-both text text">${text}</span>`;
      },
      (_input, _view, values) => {
        const share = values.leadingDistribution;
        if (share?.kind !== "number" || ![0, 1].includes(Number(share.value))) return [];
        const end = share.value === 1 ? "flex-end" : "flex-start";
        return [
          "display: flex",
          "flex-direction: column",
          `justify-content: ${end}`,
          "height: 1lh",
        ];
      },
    ),
    // `NSParagraphStyle.paragraphSpacing`: room after each line that ends a paragraph.
    paragraphSpacing: onText(
      {
        value: "10px",
        contrast: "0px",
        scene: para({ whiteSpace: "pre" }, "line one\nline two"),
      },
      (text, values, view) => {
        const room = length(values.paragraphSpacing, view);
        if (!room) return text;
        return text.split("\n").join(`<span style="display: block; height: ${room}"></span>`);
      },
    ),
  };
}

function decorationRows(): Record<string, CellRow> {
  const struck = para(
    { textDecorationLine: "underline line-through", textDecorationColor: "#0000ff" },
    "Struck text",
  );
  const box = (_input: Json, _view: View, values: Record<string, Json>) => lineThroughBox(values);
  return {
    lineThroughColor: onText(
      { value: "#ff0000", contrast: "auto", scene: struck },
      lineThroughText,
      box,
    ),
    lineThroughStyle: onText(
      { value: "wavy", contrast: "solid", scene: struck },
      lineThroughText,
      box,
    ),
  };
}

function baselineRows(): Record<string, CellRow> {
  // Tiny glyphs, so that the offsets of every unit lie past their own baseline.
  const tiny = para({ fontSize: "4px", lineHeight: "normal" }, "Ag");
  return {
    // Android `firstBaselineToTopHeight`: an empty strut whose bottom is the first baseline.
    firstBaselineOffset: onText(
      { value: "20px", contrast: "none", scene: tiny },
      (text, values, view) => {
        const offset = length(values.firstBaselineOffset, view);
        return offset
          ? `<span style="display: inline-block; height: ${offset}"></span>${text}`
          : text;
      },
      (_input, view, values) =>
        length(values.firstBaselineOffset, view) ? ["padding-top: 0px"] : [],
    ),
    // Android `lastBaselineToBottomHeight`: a strut reaching that far below the last baseline.
    lastBaselineOffset: onText(
      { value: "20px", contrast: "none", scene: tiny },
      (text, values, view) => {
        const offset = length(values.lastBaselineOffset, view);
        return offset
          ? `${text}<span style="display: inline-block; height: ${offset}; vertical-align: calc(-1 * ${offset})"></span>`
          : text;
      },
      (_input, view, values) =>
        length(values.lastBaselineOffset, view) ? ["padding-bottom: 0px"] : [],
    ),
  };
}

export function lineRows(): Record<string, CellRow> {
  return { ...boxRows(), ...glyphRows(), ...decorationRows(), ...baselineRows() };
}
