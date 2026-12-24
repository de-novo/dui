// Typesetting with CSS properties of its own: ruby annotations (CSS Ruby 1), formulas
// (MathML Core), text fitted to its line (CSS Text 5) and drop caps (CSS Inline 3). The
// scenes are those of the pictures in `src/pictures.ts`.
import type { Json } from "../cells.js";
import { cellFont } from "../cell-fonts.js";
import type { SceneNode, View } from "../fixturelib.js";
import {
  cssValue,
  div,
  el,
  row,
  simple,
  span,
  stage,
  target,
  type CellRow,
  type Style,
} from "./kit.js";

/**
 * `text-fit`: the fit with the limit on the side the text changes to, which CSS takes as a
 * percentage of the font size; `1em` is that size. A limit CSS cannot write leaves the fit
 * without a declaration of this row.
 */
function textFitCss(values: Record<string, Json>, view: View): string[] {
  const fit = values.textFit;
  if (fit?.kind !== "keyword") return [];
  const word = String(fit.value);
  const limit = word.startsWith("grow") ? values.textFitMaximumSize : values.textFitMinimumSize;
  if (!limit || limit.kind === "keyword" || word.startsWith("grow-shrink"))
    return [`text-fit: ${word}`];
  if (limit.kind !== "length") return [];
  const share =
    limit.unit === "percent"
      ? cssValue(limit, view)
      : limit.unit === "em"
        ? `${Number(limit.value) * 100}%`
        : undefined;
  return share ? [`text-fit: ${word} ${share}`] : [];
}

/**
 * `initial-letter`: the size, and the sink when one is given. A size of `normal` has no
 * sink. A value CSS cannot write leaves the box without a declaration of this row.
 */
function initialLetterCss(values: Record<string, Json>): string[] {
  const size = values.initialLetterSize;
  if (!size || (size.kind === "keyword" && size.value === "normal"))
    return ["initial-letter: normal"];
  if (size.kind !== "number") return [];
  const sink = values.initialLetterSink;
  if (sink && sink.kind !== "number") return [];
  return [
    `initial-letter: ${[size.value, sink?.value].filter((part) => part !== undefined).join(" ")}`,
  ];
}

/** A paragraph whose `::first-letter` box, the cell's target, has the given style. */
function dropCap(style: Style): () => SceneNode {
  return () =>
    stage([
      {
        ...el(
          "p",
          { marginTop: "0px", width: "150px", fontSize: "12px", lineHeight: "15px" },
          `Hello ${Array(20).fill("aa").join(" ")}`,
        ),
        generatedBoxes: {
          firstLetter: target(el("dui:first-letter", { color: "#c02020", ...style })),
        },
      },
    ]);
}

export function typesettingRows(): Record<string, CellRow> {
  const annotated = () =>
    stage([
      div({ fontSize: "24px", lineHeight: "60px" }, [
        span({}, "xx"),
        target(
          el("ruby", { background: "#ddddff" }, [
            span({}, "ab"),
            el("rt", { fontSize: "12px" }, "long note"),
          ]),
        ),
        span({}, "yy"),
      ]),
    ]);
  // A formula in a face with a MATH table of its own (cell-math.ttf), whose superscript
  // shifts differ by 0.4em between normal and cramped, whatever fonts the machine has.
  // The parts carry what the user agent sheet of MathML Core declares for them.
  const part = { fontSize: "math", mathStyle: "compact" };
  const formula = (inner: "mfrac" | "msup") => () => ({
    ...stage([
      target(
        el("math", { fontSize: "28px", fontFamily: "DuiCellMath", mathDepth: 0 }, [
          el(inner, { fontSize: "math" }, [
            el("mn", inner === "mfrac" ? { ...part, mathDepth: "auto-add" } : {}, "1"),
            el("mn", { ...part, mathDepth: inner === "mfrac" ? "auto-add" : "add(1)" }, "2"),
          ]),
        ]),
      ),
    ]),
    fonts: [cellFont("cell-math.ttf", "DuiCellMath")],
  });
  const level = () => ({
    ...stage([
      el("math", { ...part, fontSize: "28px", fontFamily: "DuiCellMath", mathDepth: 0 }, [
        el("msup", { fontSize: "math" }, [el("mn", {}, "1"), target(el("mn", part, "2"))]),
      ]),
    ]),
    fonts: [cellFont("cell-math.ttf", "DuiCellMath")],
  });
  const fitted = (fit: string, wide: boolean) => () =>
    stage([
      target(
        div(
          wide
            ? { width: "150px", background: "#eeeeee", textFit: fit }
            : { width: "80px", background: "#ddddff", whiteSpace: "nowrap", textFit: fit },
          // The long line needs less than half its size to fit, so both limits hold it back.
          wide ? "short" : "a much longer line of text",
        ),
      ),
    ]);
  const fitCss = (_input: Json, view: View, values: Record<string, Json>) =>
    textFitCss(values, view);
  return {
    rubyPosition: simple("ruby-position", { value: "under", contrast: "over", scene: annotated }),
    rubyAlign: simple("ruby-align", { value: "start", contrast: "center", scene: annotated }),
    rubyOverhang: simple("ruby-overhang", {
      value: "none",
      contrast: "auto",
      // The annotated base stands alone, with no spaces beside it to overhang.
      keywordContrast: { spaces: "auto" },
      scene: annotated,
    }),
    // Compact formulas set the parts of a fraction one script level smaller.
    mathStyle: simple("math-style", {
      value: "normal",
      contrast: "compact",
      scene: formula("mfrac"),
    }),
    // Every level deeper is smaller by the scale of the font.
    mathDepth: simple("math-depth", {
      value: "add(2)",
      contrast: 0,
      scene: level,
    }),
    // Compact superscripts are raised by the font's cramped shift.
    mathShift: simple("math-shift", {
      value: "compact",
      contrast: "normal",
      scene: formula("msup"),
    }),
    // The first letter sinks into as many lines as its size, or as its sink when one is given.
    initialLetterSize: row(
      {
        value: 3,
        contrast: 2,
        numbers: [3, 2],
        keywordContrast: { normal: { kind: "number", value: 2 } },
        scene: dropCap({}),
        css: (_input, _view, values) => initialLetterCss(values),
      },
      "initial-letter",
    ),
    initialLetterSink: row(
      {
        value: 2,
        contrast: 1,
        numbers: [2, 1],
        scene: dropCap({ initialLetterSize: 3 }),
        css: (_input, _view, values) => initialLetterCss(values),
      },
      "initial-letter",
    ),
    textFit: row(
      { value: "grow", contrast: "none", scene: fitted("grow", true), css: fitCss },
      "text-fit",
    ),
    textFitMaximumSize: row(
      {
        value: "150%",
        contrast: "120%",
        lengthAmount: (unit) => (unit === "percent" ? 150 : unit === "em" ? 1.5 : undefined),
        lengthContrast: (amount) => amount * 0.8,
        scene: fitted("grow", true),
        css: fitCss,
      },
      "text-fit",
    ),
    textFitMinimumSize: row(
      {
        value: "80%",
        contrast: "50%",
        lengthAmount: (unit) => (unit === "percent" ? 80 : unit === "em" ? 0.8 : undefined),
        lengthContrast: (amount) => amount * 0.6,
        scene: fitted("shrink", false),
        css: fitCss,
      },
      "text-fit",
    ),
  };
}
