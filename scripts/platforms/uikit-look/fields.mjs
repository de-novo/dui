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

/// The styles with a line of their own: one line, or a bezel with a second, lighter one inside it at the top and the left. A
/// field that is disabled has the line of the bezel.
function lined(facts) {
  const frame = (id, line, border) => ({ height: facts.frame(id).height, ...padding(facts, id, border), borderRadius: 0, background: "#00000000", boxShadow: line });
  // `lower` leaves the lower and the right side out.
  const ring = (color, lower = 0) => `inset ${lower}px ${lower}px 0px 1px ${color}`;
  const [line, off, bezel] = [["fieldLine", "text-field.line"], ["fieldLineOff", "text-field.line-disabled"], ["fieldBezel", "text-field.bezel"]].map(([token, id]) => facts.color(token, id, "border", "color"));
  const { textRect } = facts.case("text-field.bezel").parts;
  return [
    { if: ["variant:line"], style: frame("text-field.line", ring(line), 0) },
    { if: ["variant:line", "disabled"], style: { boxShadow: ring(off) } },
    // The words stand lower by the difference of the spaces above and under them.
    { if: ["variant:bezel"], style: { ...frame("text-field.bezel", `${ring(bezel)}, ${ring("$label/0.33", 1)}`, 0), paddingTop: round(2 * textRect.y + textRect.height - facts.frame("text-field.bezel").height) } },
  ];
}

/// Pictures of the application behind the words of a field without a border. The one for a disabled
/// field stands in for the other.
const grounds = [
  ["background-image", ["slot:background-image", "!disabled or !slot:disabled-background-image"]],
  ["disabled-background-image", ["disabled", "slot:disabled-background-image", "slot:background-image"]],
].map(([slot, only]) => ({ name: slot, only, style: { position: "absolute", left: 0, top: 0, right: 0, bottom: 0 }, slot }));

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
        position: "relative",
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
        ...lined(facts),
        // A picture stands at the very edge, and the words keep their space from it.
        { if: ["slot:leading-icon"], style: { paddingStart: 0 } },
        { if: ["slot:trailing-icon"], style: { paddingEnd: 0 } },
      ],
      parts: [
        ...grounds.map((part) => ({ ...part, only: [...part.only, "variant:borderless"] })),
        { name: "leading-icon", style: { position: "relative", marginEnd: round(icons.parts.textRect.x - start.x - start.width), color }, slot: "leading-icon" },
        { name: "words", style: { position: "relative", alignItems: "center", grow: 1, shrink: 1, minWidth: 0 }, parts: words(facts) },
        { name: "trailing-icon", style: { position: "relative", color }, slot: "trailing-icon" },
      ],
    },
  };
}
