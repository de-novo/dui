// The area of several lines of text, which UIKit draws without an edge of its own.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { selectable } from "./shared.mjs";

/// The words of a text view are Helvetica until the app gives a font; the editor of SwiftUI
/// starts with the text style of a body, whose lines are higher than its font makes them. The view
/// sets the letters of the system font wider, by a share of their size, and the editor does not.
export function textArea(facts) {
  const [view, editor] = ["text-area", "text-area.borderless"].map((id) => facts.case(id).parts);
  const { font, padding, inset } = view;
  const widths = [facts.case("text-area.body").parts, editor].map(({ lines: [line] }) => line);
  const wider = (widths[0].frame.width - widths[1].frame.width) / widths[0].text.length / editor.font.pointSize;
  const words = { whiteSpace: "pre-wrap", grow: 1, shrink: 1, minWidth: 0 };
  return {
    source: "textView",
    open: [{ if: ["focused"], what: "The text cursor, which blinks, and the handles at the ends of a selection" }],
    root: {
      name: "area",
      source: "measured",
      style: {
        alignItems: "start",
        width: "fill",
        paddingX: padding,
        paddingTop: inset.top,
        paddingBottom: inset.bottom,
        background: "$systemBackground",
        color: "$label",
        fontFamily: font.family,
        fontSize: font.pointSize,
        lineHeight: "normal",
        letterSpacing: 0,
        // TextKit adds the leading of a text style below the line.
        leadingDistribution: { kind: "number", value: 0 },
      },
      when: [
        { if: ["!variant:borderless", "styled:fontSize|fontFamily"], style: { letterSpacing: `${wider.toFixed(4)}em` } },
        { if: ["variant:borderless", "!styled:fontFamily"], style: { fontFamily: "system-ui" } },
        { if: ["variant:borderless", "!styled:fontSize"], style: { fontSize: editor.font.pointSize, lineHeight: round(editor.lines[0].frame.height), letterSpacing: 0 } },
      ],
      parts: [selectable(facts, { name: "text", style: words, slot: "text" }), { name: "content", style: words, slot: "content" }],
    },
  };
}
