import { div, simple, stage, target, type CellRow, type Style } from "./kit.js";

/** A line of large text in the middle of the page. */
const words =
  (style: Style = {}, text = "Ag jy Moon") =>
  () =>
    stage([
      target(div({ fontSize: "30px", lineHeight: "40px", background: "#eeeeee", ...style }, text)),
    ]);

export function textRows(): Record<string, CellRow> {
  return {
    // CSS Text 3 §2.1: case mapping follows the content language, and `i` maps to a dotted
    // capital in Turkish.
    contentLanguage: simple("-webkit-locale", {
      value: '"tr"',
      contrast: '"en"',
      scene: words({ textTransform: "uppercase" }, "iki ii"),
    }),
  };
}
