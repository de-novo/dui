// How wide a text counts, where the platforms differ from CSS:
// - `letterSpacingEdges: trim` (Android) leaves out the letter spacing after the last letter
//   of a line, so a line of n letters has n - 1 spacings. The reference writes the last
//   letter of each line with no letter spacing, which CSS adds after every letter it spaces
//   (CSS Text 3 §8.2). Its scenes are one line of a cell font without kerning, so a span
//   boundary changes no advance.
// - `textWidthRounding` (AppKit) rounds the width a text takes up to a whole px or a pixel of
//   the screen, which the captures have one of per px. The reference gives the text that
//   width from the font's table: boxes 0.6em wide at a declared size, so 4 letters at
//   15.1px are 36.24px wide and take 37px.
// - `glyphAdvanceRounding: device-pixel` (Android with font hinting) rounds the advance of
//   each glyph to a pixel of the screen, one per px in the captures. The reference sets each
//   letter in an inline block of its rounded advance from the font's table: boxes 0.6em wide
//   at 15.8px advance 9.48px and take 9px, so 8 letters end 3.84px sooner.
import { cellFont } from "../cell-fonts.js";
import type { Json } from "../cells.js";
import { div, row, stage, target, type CellRow, type ReferenceCss } from "./kit.js";

const none: ReferenceCss = () => [];

/** The last character of an escaped text, an entity counted as one. */
const LAST = /(&#?\w+;|[\s\S])$/;

/** Each line's last letter without letter spacing, where the edges are trimmed. */
function trimmedText(text: string, values: Record<string, Json>): string {
  const edges = values.letterSpacingEdges;
  if (edges?.kind !== "keyword" || edges.value !== "trim") return text;
  return text
    .split("\n")
    .map((line) => line.replace(LAST, '<span style="letter-spacing: 0">$1</span>'))
    .join("\n");
}

/**
 * A box as wide as its one line, aligned to the end of the page, in boxes 0.6em wide: the
 * trimmed spacing shows as a narrower box and as its text further to the end.
 */
const spacedBox = () => ({
  ...stage([
    div({ textAlign: "end", fontFamily: "DuiCellBoxes" }, [
      target(div({ display: "inline-block", background: "#d0d8f0", letterSpacing: "6px" }, "Trim")),
    ]),
  ]),
  fonts: [cellFont("cell-boxes.ttf", "DuiCellBoxes")],
});

/** The text in an inline block of its width rounded up to a whole px, from the font's table. */
function roundedText(text: string, values: Record<string, Json>): string {
  const rounding = values.textWidthRounding;
  const size = values.fontSize;
  if (rounding?.kind !== "keyword" || rounding.value === "none") return text;
  if (size?.kind !== "length" || size.unit !== "px" || /[^!-~]/.test(text)) return text;
  const width = Math.ceil(text.length * 0.6 * Number(size.value) - 1e-3);
  return `<span style="display: inline-block; inline-size: ${width}px">${text}</span>`;
}

/** A box as wide as its text of 4 boxes at 15.1px, 36.24px. */
/** The text is 36.24px wide: the box after it fits into the line, but not after 37px. */
const sizedBox = () => ({
  ...stage([
    div({ width: "76.6px", fontSize: "15.1px", fontFamily: "DuiCellBoxes" }, [
      target(div({ display: "inline-block", background: "#d0d8f0" }, "Size")),
      div({ display: "inline-block", width: "40px", height: "12px", background: "#2050c0" }),
    ]),
  ]),
  fonts: [cellFont("cell-boxes.ttf", "DuiCellBoxes")],
});

/** Each letter in an inline block of its advance from the font's table, rounded. */
function roundedGlyphs(text: string, values: Record<string, Json>): string {
  const rounding = values.glyphAdvanceRounding;
  const size = values.fontSize;
  if (rounding?.kind !== "keyword" || rounding.value === "none") return text;
  if (size?.kind !== "length" || size.unit !== "px" || /[^!-~]/.test(text)) return text;
  const width = Math.round(0.6 * Number(size.value));
  return [...text]
    .map(
      (letter) => `<span style="display: inline-block; inline-size: ${width}px">${letter}</span>`,
    )
    .join("");
}

/** A line of 8 boxes at 15.8px, each 9.48px wide. */
const glyphLine = () => ({
  ...stage([
    target(div({ fontFamily: "DuiCellBoxes", fontSize: "15.8px", color: "#2060d0" }, "Rounding")),
  ]),
  fonts: [cellFont("cell-boxes.ttf", "DuiCellBoxes")],
});

export function textWidthRows(): Record<string, CellRow> {
  return {
    letterSpacingEdges: {
      ...row(
        {
          value: "trim",
          contrast: "keep",
          keywordContrast: { keep: "trim" },
          scene: spacedBox,
          css: none,
        },
        "construction of a block of the text with an end margin of minus the letter spacing",
      ),
      textHtml: (text, values) => trimmedText(text, values),
      ownTextOnly: true,
    },
    glyphAdvanceRounding: {
      ...row(
        {
          value: "device-pixel",
          contrast: "none",
          // At one device pixel per px, a whole px rounds as a device pixel does.
          keywordContrast: { none: "device-pixel", whole: "none" },
          scene: glyphLine,
          css: none,
        },
        "construction of a span per letter whose letter spacing adds what rounding its advance adds",
      ),
      textHtml: (text, values) => roundedGlyphs(text, values),
      ownTextOnly: true,
    },
    textWidthRounding: {
      ...row(
        {
          value: "whole",
          contrast: "none",
          // At one device pixel per px, a device pixel rounds as a whole px does.
          keywordContrast: { none: "whole", "device-pixel": "none" },
          scene: sizedBox,
          css: none,
        },
        "construction of an inline block of the text at its measured width rounded up",
      ),
      textHtml: (text, values) => roundedText(text, values),
      ownTextOnly: true,
    },
  };
}
