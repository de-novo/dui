// Pictures of the line strut (Flutter `StrutStyle`): every line box starts with a strut of its
// own font and line height, the least height of each line, or its exact height. The exact strut
// here reaches the point halfway up the glyphs, the most that CSS can draw as well: a span with
// a line height of 0 still puts that point on the line.
import type { Json } from "./cells.js";
import type { PictureKit } from "./scroll-anchor-pictures.js";

const even = { lineStrutLeading: 0, lineStrutLeadingDistribution: 0.5 };
const georgia: Json = { kind: "keyword", value: '"Georgia"' };

const cases: [name: string, style: Record<string, Json | string | number>][] = [
  ["taller", { lineStrutFontSize: "30px", lineStrutLineHeight: 1, ...even }],
  ["shorter", { lineStrutFontSize: "6px", lineStrutLineHeight: 1, ...even }],
  [
    "leading",
    {
      lineStrutFontSize: "20px",
      lineStrutLineHeight: 1.2,
      lineStrutLeading: 0.5,
      lineStrutLeadingDistribution: 0.5,
    },
  ],
  ["normal", { lineStrutFontSize: "28px", lineStrutLineHeight: "normal" }],
  [
    "family",
    { lineStrutFontFamily: georgia, lineStrutFontSize: "26px", lineStrutLineHeight: "normal" },
  ],
  ["exact", { lineStrutFontSize: "14px", lineStrutLineHeight: 1, ...even, lineStrutMode: "exact" }],
  ["exact-own", { lineHeight: "30px", lineStrutMode: "exact" }],
];

/** Two lines of text in a 150px box, under each strut. */
export function lineStrutPictures(kit: PictureKit): void {
  for (const [name, style] of cases)
    kit.pictures(
      "lineStrutMode",
      [[name, style.lineStrutMode ?? "minimum"]],
      (mode) => [
        kit.div(
          { width: "150px", background: "#ddddff", ...style, ...mode },
          "Two lines of some text",
        ),
      ],
      false,
    );
}
