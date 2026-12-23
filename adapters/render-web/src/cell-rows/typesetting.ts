// Typesetting with CSS properties of its own: ruby annotations (CSS Ruby 1), formulas
// (MathML Core) and text fitted to its line (CSS Text 5). The scenes are those of the
// pictures in `src/pictures.ts`.
import type { Json } from "../cells.js";
import type { View } from "../fixturelib.js";
import { cssValue, div, el, row, simple, span, stage, target, type CellRow } from "./kit.js";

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
  const formula = (inner: string) => () =>
    stage([
      target(
        el("math", { fontSize: "28px" }, [
          el(inner, {}, [el("mi", {}, "x"), el(inner === "mfrac" ? "mi" : "mn", {}, "2")]),
        ]),
      ),
    ]);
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
    rubyOverhang: simple("ruby-overhang", { value: "none", contrast: "auto", scene: annotated }),
    // Compact formulas set the parts of a fraction one script level smaller.
    mathStyle: simple("math-style", {
      value: "normal",
      contrast: "compact",
      scene: formula("mfrac"),
    }),
    // Compact superscripts are raised by the font's cramped shift.
    mathShift: simple("math-shift", {
      value: "compact",
      contrast: "normal",
      scene: formula("msup"),
    }),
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
