// Text fields. The words start where UIKit's `textRect(forBounds:)` puts them; the fill, the
// border and the corner come from the host's pictures.
import { round } from "../look-facts.mjs";
import { cornerAt, selectable, text, tinted, unmeasured } from "./shared.mjs";

/// The padding at each end that puts the words in UIKit's text rect, inside a border of
/// `border` points.
function padding(facts, id, border) {
  const { width } = facts.frame(id);
  const rect = facts.case(id).parts.textRect;
  return { paddingStart: rect.x - border, paddingEnd: width - rect.x - rect.width - border };
}

const words = (facts) => [
  selectable(facts, text("text", "text")),
  text("placeholder", "placeholder", { color: "$placeholderText" }),
  text("content", "content"),
];

/// A rounded-border field: a fill, a line one device pixel wide inside its edge, and a corner
/// from where that line's top row begins. The line is an inset spread shadow: a border width
/// is snapped to whole pixels, as CSS does, and UIKit draws half a point at any scale.
export function field(facts) {
  const border = facts.probe("text-field", "border");
  const width = border.height;
  const icons = facts.case("text-field.icons");
  const [start] = icons.parts.pictures;
  const color = tinted(facts, "fieldIcon", "text-field.icons", "icon");
  return {
    source: "field",
    open: [
      { if: ["focused"], what: "The focus ring, the text cursor and the handles at the ends of a selection" },
      unmeasured("The space between a picture and the words without a border", "variant:borderless", "slot:leading-icon"),
    ],
    root: {
      name: "field",
      source: "measured",
      style: {
        alignItems: "center",
        width: "fill",
        height: facts.frame("text-field").height,
        fontSize: facts.case("text-field").parts.font.pointSize,
        ...padding(facts, "text-field", 0),
        borderRadius: cornerAt(border.x, width / 2),
        boxShadow: `inset 0px 0px 0px ${width}px ${facts.color("fieldBorder", "text-field", "border", "color")}`,
        background: facts.color("fieldFill", "text-field", "fill"),
        color: "$label",
      },
      when: [
        { if: ["disabled"], style: { background: facts.color("fieldFillDisabled", "text-field-disabled", "fill") } },
        { if: ["variant:borderless"], style: { height: facts.frame("text-field.borderless").height, ...padding(facts, "text-field.borderless", 0), borderRadius: 0, boxShadow: "none", background: "#00000000" } },
        // A picture stands at the very edge, and the words keep their space from it.
        { if: ["slot:leading-icon"], style: { paddingStart: 0 } },
        { if: ["slot:trailing-icon"], style: { paddingEnd: 0 } },
      ],
      parts: [
        { name: "leading-icon", style: { marginEnd: round(icons.parts.textRect.x - start.x - start.width), color }, slot: "leading-icon" },
        { name: "words", style: { alignItems: "center", grow: 1, shrink: 1, minWidth: 0 }, parts: words(facts) },
        { name: "trailing-icon", style: { color }, slot: "trailing-icon" },
      ],
    },
  };
}
