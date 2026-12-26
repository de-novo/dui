// Text: spacing, painting of glyphs, line breaking, emphasis and the text box. Values and
// scenes follow the text pictures of `src/pictures.ts`, cut to the 160x100 cell page and to
// the fonts every capture machine has.
import type { Json } from "../cells.js";
import { scalarCss } from "../fixturelib.js";
import {
  div,
  el,
  row,
  SMALL_LENGTHS,
  simple,
  span,
  stage,
  target,
  type CellRow,
  type Style,
} from "./kit.js";

const px = (amount: number): Json => ({ value: amount, unit: "px" });

/** A line of large text in the middle of the page. */
const words =
  (style: Style = {}, text = "Ag jy Moon") =>
  () =>
    stage([
      target(div({ fontSize: "30px", lineHeight: "40px", background: "#eeeeee", ...style }, text)),
    ]);

/** Text that wraps at least once in a narrow box. */
const lines =
  (style: Style = {}, text = "some text on two lines") =>
  () =>
    stage([target(div({ width: "120px", background: "#eeeeee", ...style }, text))]);

const soft = "extra\u00adordinary docu\u00admentation";

type Shadow = [x: number, y: number, blur: number, color: string];
const shadows = (...layers: Shadow[]): Json => ({
  kind: "textShadows",
  layers: layers.map(([x, y, blur, color]) => ({ x: px(x), y: px(y), blur: px(blur), color })),
});

/** CSS Text Decoration 3 §4: CSS lists shadows front to back, the model back to front. */
function textShadowCss(input: Json, view: Parameters<CellRow["css"]>[1]): string[] {
  if (input.kind !== "textShadows")
    return input.kind === "keyword" ? [`text-shadow: ${input.value}`] : [];
  const layers = [...(input.layers as Json[])].reverse().map((layer) =>
    [layer.x, layer.y, layer.blur]
      .map((length: Json) => scalarCss({ kind: "length", ...length }, view))
      .concat(layer.color ? [String(layer.color)] : [])
      .join(" "),
  );
  return [`text-shadow: ${layers.join(", ") || "none"}`];
}

/** CSS Fonts 5 §font-size-adjust: an optional metric before the number. */
function fontSizeAdjustCss(adjust: Json | undefined, metric: Json | undefined): string[] {
  if (!adjust) return [];
  if (adjust.kind === "keyword" && adjust.value === "none") return ["font-size-adjust: none"];
  const amount = adjust.kind === "number" ? String(adjust.value) : String(adjust.value);
  const named = metric?.kind === "keyword" ? `${metric.value} ` : "";
  return [`font-size-adjust: ${named}${amount}`];
}

function spacingRows(): Record<string, CellRow> {
  return {
    wordSpacing: simple("word-spacing", {
      value: "8px",
      contrast: "2px",
      scene: lines({ width: "150px" }, "a bc def gh ij k"),
    }),
    textShadow: row(
      {
        value: shadows([3, 3, 0, "#ff0000"]),
        contrast: shadows([-2, -2, 0, "#00aa00"], [0, 4, 2, "#0000ff"]),
        scene: words({ color: "#0000aa" }),
        css: (input, view) => textShadowCss(input, view),
      },
      "text-shadow",
    ),
    textFillColor: simple("-webkit-text-fill-color", {
      value: "#cc0000",
      contrast: "#00aa00",
      scene: words(),
    }),
    textStrokeWidth: simple("-webkit-text-stroke-width", {
      value: "2px",
      contrast: "1px",
      scene: words({ textStrokeColor: "#ff0000" }),
    }),
    textStrokeColor: simple("-webkit-text-stroke-color", {
      value: "#ff0000",
      contrast: "#0000ff",
      scene: words({ textStrokeWidth: "2px" }),
    }),
    textMask: simple("-webkit-text-security", {
      value: "disc",
      contrast: "square",
      scene: words(),
    }),
    fontSizeAdjust: row(
      {
        value: 0.7,
        contrast: 0.4,
        numbers: [0.7, 0.4],
        scene: words(),
        css: (input, _view, values) => fontSizeAdjustCss(input, values.fontSizeAdjustMetric),
      },
      "font-size-adjust",
    ),
    fontSizeAdjustMetric: row(
      {
        value: "cap-height",
        contrast: "ex-height",
        scene: words({ fontSizeAdjust: 0.7 }),
        css: (input, _view, values) => fontSizeAdjustCss(values.fontSizeAdjust, input),
      },
      "font-size-adjust",
    ),
  };
}

function breakingRows(): Record<string, CellRow> {
  const hyphenated =
    (style: Style = {}) =>
    () =>
      stage([
        target(
          el(
            "div",
            { width: "104px", background: "#eeeeee", contentLanguage: '"en"', ...style },
            soft,
          ),
        ),
      ]);
  return {
    // `none` first, so that `auto` is set against it: the soft hyphens break the words under
    // `auto` as well, also where Chrome has no hyphenation dictionary (Linux without the
    // downloaded component), so the cell checks the same on every machine. The text's
    // language is the model's `contentLanguage`, which both Chrome and dui hyphenate by.
    hyphenation: simple("hyphens", { value: "none", contrast: "manual", scene: hyphenated() }),
    hyphenationCharacter: simple("hyphenate-character", {
      value: '"="',
      contrast: '"~~"',
      scene: hyphenated({ hyphenation: "manual" }),
    }),
    lineBreakStrictness: simple("line-break", {
      value: "anywhere",
      contrast: "auto",
      scene: lines({ width: "70px" }, "abcdefghijklmnopq"),
    }),
    // CSS Text 3 §2.1: case mapping follows the content language, and `i` maps to a dotted
    // capital in Turkish.
    contentLanguage: simple("-webkit-locale", {
      value: '"tr"',
      contrast: '"en"',
      scene: words({ textTransform: "uppercase" }, "iki ii"),
    }),
    // `center` first: `end` and `right` align a left-to-right last line alike.
    textAlignLast: simple("text-align-last", {
      value: "center",
      contrast: "end",
      scene: lines({ width: "150px" }),
    }),
    textJustify: simple("text-justify", {
      value: "none",
      contrast: "inter-character",
      scene: lines({ width: "150px", textAlign: "justify" }, "some text which fills three lines"),
    }),
    textAutospace: simple("text-autospace", {
      value: "no-autospace",
      contrast: "normal",
      scene: words({ fontSize: "24px" }, "国abc国12国"),
    }),
    writingMode: simple("writing-mode", {
      value: "vertical-rl",
      contrast: "horizontal-tb",
      // Latin text lies sideways in vertical-rl too, so sideways-rl draws it the same.
      keywordContrast: { "sideways-rl": "horizontal-tb" },
      scene: () =>
        stage([
          target(
            div({ height: "90px", background: "#eeeeee" }, [
              div({ background: "#ddddff", paddingTop: "6px", paddingStart: "10px" }, "Ab cd"),
              div({ background: "#ffdddd", width: "30px" }, "xy"),
            ]),
          ),
        ]),
    }),
    verticalGlyphOrientation: simple("text-orientation", {
      value: "upright",
      contrast: "sideways",
      scene: words({ writingMode: "vertical-rl", height: "90px" }, "Ab 12"),
    }),
    combinedUprightText: simple("text-combine-upright", {
      value: "all",
      contrast: "none",
      scene: () =>
        stage([
          div({ writingMode: "vertical-rl", height: "90px", background: "#ddddff" }, [
            span({}, "ab"),
            target(span({ background: "#ffdddd" }, "12")),
            span({}, "cd"),
          ]),
        ]),
    }),
    bidiMode: simple("unicode-bidi", {
      value: "bidi-override",
      contrast: "normal",
      // The span is the whole run, so isolating it as well changes nothing here.
      keywordContrast: { "isolate-override": "normal" },
      scene: () =>
        stage([
          div({}, [
            span({}, "1 car "),
            target(span({ writingDirection: "rtl", background: "#ddddff" }, "abc 12 def")),
          ]),
        ]),
    }),
  };
}

function emphasisRows(): Record<string, CellRow> {
  const marked = (style: Style = {}) => words({ lineHeight: "56px", ...style }, "Agj xy");
  return {
    textEmphasisMark: simple("text-emphasis-style", {
      value: "filled dot",
      contrast: "open triangle",
      scene: marked(),
    }),
    textEmphasisColor: simple("text-emphasis-color", {
      value: "#ff0000",
      contrast: "#0000ff",
      scene: marked({ textEmphasisMark: "filled circle" }),
    }),
    textEmphasisPosition: simple("text-emphasis-position", {
      value: "under right",
      contrast: "over right",
      // Left and right place the marks only in vertical text.
      keywordContrast: { "under left": "over right" },
      scene: marked({ textEmphasisMark: "filled circle" }),
    }),
    textBoxTrim: simple("text-box-trim", {
      value: "both",
      contrast: "none",
      words: { start: "trim-start", end: "trim-end", both: "trim-both" },
      // The padding keeps a parent's trim from reaching the target's lines.
      scene: words({ lineHeight: "60px", background: "#ddddff", paddingTop: "2px" }, "Agx jy"),
    }),
    textBoxEdge: simple("text-box-edge", {
      value: "cap alphabetic",
      contrast: "text text",
      scene: words({ lineHeight: "60px", background: "#ddddff", textBoxTrim: "both" }, "Agx jy"),
    }),
    // `first` first: an inline block's `auto` baseline is its last.
    baselineSource: simple("baseline-source", {
      value: "first",
      contrast: "last",
      scene: () =>
        stage([
          div({ background: "#eeeeee" }, [
            span({}, "A "),
            target(
              el(
                "span",
                { display: "inline-block", width: "50px", background: "#ddddff" },
                "one two",
              ),
            ),
            span({}, " B"),
          ]),
        ]),
    }),
  };
}

// One CSS longhand takes two logical edges. A single CSS length would
// shorten both ends, so the reference spells out the untouched zero edge.
function insetRow(): CellRow {
  return row({
    ...SMALL_LENGTHS,
    // At 390px the shared 0.5vw example moves fewer than two pixels.
    // Keep even the smallest effect distinct under the picture comparison.
    lengthAmount: (unit) => (/^([sld]?v|cq)/.test(unit) ? 1.5 : SMALL_LENGTHS.lengthAmount(unit)),
    value: "16px",
    contrast: "0px",
    scene: words(
      {
        fontSize: "24px",
        lineHeight: "48px",
        paddingStart: "16px",
        paddingEnd: "16px",
        whiteSpace: "nowrap",
        textDecorationLine: "underline",
        textDecorationColor: "#bd1427",
        textDecorationThickness: "6px",
        textDecorationSkipInk: "none",
        textUnderlineOffset: "6px",
      },
      "Morning",
    ),
    css(_input, view, values) {
      if (
        values.textDecorationInsetStart?.value === "auto" &&
        values.textDecorationInsetEnd?.value === "auto"
      )
        return ["text-decoration-inset: auto"];
      const edge = (v: Json | undefined) => (v ? scalarCss(v, view) : "0px");
      const start = edge(values.textDecorationInsetStart);
      const end = edge(values.textDecorationInsetEnd);
      return start && end ? [`text-decoration-inset: ${start} ${end}`] : [];
    },
    mapping:
      "adapter combines the logical start and end lengths as text-decoration-inset, with auto applying to both edges",
  });
}

export function textRows(): Record<string, CellRow> {
  return {
    ...spacingRows(),
    ...breakingRows(),
    ...emphasisRows(),
    textDecorationInsetStart: insetRow(),
    textDecorationInsetEnd: insetRow(),
  };
}
