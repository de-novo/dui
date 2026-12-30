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
 * percentage of the font size; `1em` is that size. Another length is that percentage by
 * typed arithmetic: `calc(100% * (length / 1em))` (CSS Values 4 §10.9). A limit CSS cannot
 * write leaves the fit without a declaration of this row.
 */
function textFitCss(values: Record<string, Json>, view: View): string[] {
  const fit = values.textFit;
  if (fit?.kind !== "keyword") return [];
  const word = String(fit.value);
  const limit = word.startsWith("grow") ? values.textFitMaximumSize : values.textFitMinimumSize;
  if (!limit || limit.kind === "keyword" || word.startsWith("grow-shrink"))
    return [`text-fit: ${word}`];
  if (limit.kind !== "length" && limit.kind !== "clamp") return [];
  const css = cssValue(limit, view);
  const share =
    limit.unit === "percent"
      ? css
      : limit.unit === "em"
        ? `${Number(limit.value) * 100}%`
        : css && `calc(100% * (${css} / 1em))`;
  return share ? [`text-fit: ${word} ${share}`] : [];
}

/**
 * Limits in units of the screen that stay apart from their contrast in both views (390 and
 * 1440 px wide). A shrinking limit holds the text back between the size that fits the line
 * (about 6 px) and the font size (20 px): 2 such units hold it in the narrow view and their
 * contrast in the wide one. A growing limit lies above the font size and below the size
 * that fills the line, and in the wide view, where a share of the width reaches past that size,
 * its contrast lies below it. Units of the screen not named keep their example.
 */
const SCREEN_SHRINK = 2;
const SCREEN_GROW: Record<string, number> = {
  ...Object.fromEntries(["vw", "svw", "lvw", "dvw", "cqw", "cqi"].map((unit) => [unit, 5.5])),
  vmax: 2.5,
  cqmax: 2.5,
  vmin: 6,
  cqmin: 6,
};

/**
 * A text-fit limit of `share` times the font size in `unit`, about: a glyph is about half
 * an em wide and its capital about 0.7 em high.
 */
function fitAmount(unit: string, share: number): number | undefined {
  if (/^([sld]?v|cq)/.test(unit)) return share < 1 ? SCREEN_SHRINK : SCREEN_GROW[unit];
  if (unit === "percent") return share * 100;
  if (["em", "rem", "ic", "ric", "lh", "rlh"].includes(unit)) return share;
  if (["ch", "ex", "rch", "rex"].includes(unit)) return share * 2;
  if (["cap", "rcap"].includes(unit)) return share * 1.4;
  if (["px", "dp", "sp"].includes(unit)) return share * 16;
  return unit === "pt" ? share * 12 : undefined;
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

// The two one-face families have the same normal glyphs. Only the caps
// family has smcp and c2sc. Use the other face to make synthesis observable.
function fontAlternates(): Record<string, CellRow> {
  const scene =
    (file: string, family: string, style: Style, text = "Ab 1e") =>
    () => ({
      ...stage([
        target(div({ fontFamily: family, fontSize: "30px", lineHeight: "40px", ...style }, text)),
      ]),
      fonts: [cellFont(file, family)],
    });
  const synthesis = (name: string, style: Style, text?: string) =>
    simple(name, {
      value: "none",
      contrast: "auto",
      scene: scene("cell-boxes.ttf", "DuiCellBoxes", style, text),
    });
  return {
    // This face has separate default, light and dark palettes in its CPAL table.
    fontPalette: simple("font-palette", {
      value: "dark",
      contrast: "normal",
      scene: scene("cell-palette.ttf", "DuiCellPalette", {}),
    }),
    fontVariantCaps: simple("font-variant-caps", {
      value: "small-caps",
      contrast: "normal",
      keywordContrast: {
        "all-small-caps": "normal",
        unicase: "normal",
      },
      scene: scene("cell-caps.ttf", "DuiCellCaps", {}),
    }),
    fontSynthesisSmallCaps: synthesis("font-synthesis-small-caps", {
      fontVariantCaps: "small-caps",
    }),
    // At 30px synthetic bold moves the edge less than one pixel.
    fontSynthesisWeight: synthesis(
      "font-synthesis-weight",
      { fontWeight: 700, fontSize: "90px", lineHeight: "96px" },
      "Ab",
    ),
    fontSynthesisStyle: synthesis("font-synthesis-style", { fontStyle: "italic" }),
  };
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
    ...fontAlternates(),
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
        lengthAmount: (unit) => fitAmount(unit, 1.5),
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
        lengthAmount: (unit) => fitAmount(unit, 0.8),
        lengthContrast: (amount) => amount * 0.6,
        scene: fitted("shrink", false),
        css: fitCss,
      },
      "text-fit",
    ),
  };
}
