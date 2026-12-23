// Text fields. The words start where UIKit's `textRect(forBounds:)` puts them; the fill, the
// border, the corner and the magnifier come from the host's pictures.
import { magnifier } from "../shapes.mjs";
import { cornerAt, text, unmeasured } from "./shared.mjs";

/// The padding at each end that puts the words in UIKit's text rect, inside a border of
/// `border` points.
function padding(facts, id, border) {
  const { width } = facts.frame(id);
  const rect = facts.case(id).parts.textRect;
  return { paddingStart: rect.x - border, paddingEnd: width - rect.x - rect.width - border };
}

const words = [
  text("text", "text"),
  text("placeholder", "placeholder", { color: "$placeholderText" }),
  text("content", "content"),
];

/// A rounded-border field: a fill, a line one device pixel wide inside its edge, and a corner
/// from where that line's top row begins. The line is an inset spread shadow: a border width
/// is snapped to whole pixels, as CSS does, and UIKit draws half a point at any scale.
export function field(facts) {
  const border = facts.probe("text-field", "border");
  const width = border.height;
  return {
    source: "field",
    open: [{ if: ["focused"], what: "The focus ring and the text cursor" }],
    root: {
      name: "field",
      source: "measured",
      style: {
        alignItems: "center",
        width: "fill",
        height: facts.frame("text-field").height,
        ...padding(facts, "text-field", 0),
        borderRadius: cornerAt(border.x, width / 2),
        boxShadow: `inset 0px 0px 0px ${width}px ${facts.color("fieldBorder", "text-field", "border", "color")}`,
        background: facts.color("fieldFill", "text-field", "fill"),
        color: "$label",
      },
      when: [{ if: ["disabled"], style: { background: facts.color("fieldFillDisabled", "text-field-disabled", "fill") } }],
      parts: words,
    },
  };
}

/// A search field: a glass capsule with a 1-point edge, the magnifier where it was measured,
/// and the words where the text rect starts.
export function search(facts) {
  const id = "search-field";
  const { height } = facts.frame(id);
  const mark = facts.probe(id, "magnifier");
  facts.glyph("magnifier", magnifier(mark, "drawn"));
  return {
    source: "search",
    open: [
      { what: "The glass material: its blur, its shadow and the light along its edge; one measured fill and edge color are drawn" },
      {
        what: "The magnifier is our own drawing from plain geometry at the measured box and stroke; the symbol UIKit draws has its own curves",
      },
      unmeasured("The clear button"),
    ],
    root: {
      name: "field",
      source: "measured",
      style: {
        position: "relative",
        alignItems: "center",
        width: "fill",
        height,
        ...padding(facts, id, 1),
        borderRadius: height / 2,
        borderWidth: 1,
        borderStyle: "solid",
        borderColor: facts.color("searchEdge", id, "edge"),
        background: facts.color("searchFill", id, "fill"),
        color: "$label",
      },
      parts: [
        {
          name: "magnifier",
          glyph: "magnifier",
          style: {
            position: "absolute",
            left: mark.x - 1,
            top: mark.y - 1,
            width: mark.width,
            height: mark.height,
            color: facts.color("magnifier", id, "magnifier", "color", { light: facts.probe(id, "fill"), dark: facts.probe(id, "fill", "dark") }),
          },
        },
        ...words,
      ],
    },
  };
}
