// The area of several lines of text. AppKit's text view has no edge of its own: a scroll view
// around it draws one where the app asks for it.
import { selectable } from "../../../target/look-tools/look-facts.cjs";

/// The words of the text view are Helvetica until the app gives a font, as AppKit answers it.
export function textArea(facts) {
  const { font, padding } = facts.case("text-area").parts;
  const [mine, theirs] = ["text-area", "text-area.borderless"].map((id) => ({ line: facts.case(id).parts.lines[0].height, top: facts.case(id).scenes.light.ink.y }));
  // A line that is lower takes its words up by half of that; SwiftUI has them higher still.
  const up = theirs.top - mine.top - (theirs.line - mine.line) / 2;
  const words = { whiteSpace: "pre-wrap", grow: 1, shrink: 1, minWidth: 0 };
  return {
    source: "textView",
    open: [{ if: ["focused"], what: "The text cursor, which blinks" }],
    root: {
      name: "area",
      source: "measured",
      style: { alignItems: "start", width: "fill", paddingX: padding, background: "$textBackground", color: "$text", fontFamily: font.family, fontSize: font.pointSize },
      // SwiftUI leaves out the room that AppKit adds between lines of Helvetica.
      when: [{ if: ["variant:borderless", "!styled:fontSize|fontFamily"], style: { lineHeight: theirs.line, marginTop: up } }],
      parts: [
        selectable({ name: "text", style: words, slot: "text" }),
        { name: "content", style: words, slot: "content" },
      ],
    },
  };
}
