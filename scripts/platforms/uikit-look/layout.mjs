// SwiftUI containers of a few parts: the labeled value, the icon label, the menu picker, the
// control group and the split view. Their gaps and sizes come from where the host's pictures
// show ink: `segments` are the runs of ink along one row.
import { chevron, round } from "../../../target/look-tools/look-facts.cjs";
import { IN_BAR } from "./bars.mjs";
import { sharedGlass } from "../../../target/look-tools/look-facts.cjs";
import { roomInRow } from "./in-row.mjs";
import { placed, text, tinted, unmeasured } from "./shared.mjs";

const segments = (facts, id) => facts.probe(id, "segments");

/// The space between the first two runs of ink.
const gapOf = (facts, id) => {
  const [first, second] = segments(facts, id);
  return second[0] - first[0] - first[1];
};

export function labeledValue(facts) {
  return {
    source: "labeled",
    root: {
      name: "row",
      source: "measured",
      style: { alignItems: "center", gap: gapOf(facts, "labeled-value"), width: "fill", color: "$label" },
      parts: [text("label", "label", { grow: 1 }), text("content", "content", { color: "$secondaryLabel" })],
    },
  };
}

/// The column of the icons in the rows of a list, and the space after it.
export const LABEL_COLUMN = { width: 24, gap: 16 };

export function iconLabel(facts) {
  return {
    source: "iconLabel",
    open: [unmeasured("The box a system image gets as the icon")],
    root: {
      name: "row",
      source: "measured",
      style: { alignItems: "center", gap: gapOf(facts, "icon-label"), color: "$label" },
      when: [{ if: ["has:inRow", "slot:icon"], style: { gap: LABEL_COLUMN.gap } }],
      parts: [{ name: "icon", when: [{ if: ["has:inRow"], style: { width: LABEL_COLUMN.width, shrink: 0, justifyContent: "center", color: "$tint" } }, { if: ["has:inRow", "has:monochrome"], style: { color: "$secondaryLabel" } }], slot: "icon" }, text("label", "label"), text("content", "content")],
    },
  };
}

/// A menu picker: its text, then two arrows. In a row of a list it has no space around it, its
/// label stands at the start of the row, and its text is as gray as the value of a row. An inactive
/// window leaves its color as it is.
export function menuPicker(facts) {
  const id = "drop-down-list";
  const { labels: [title], pictures: [box] } = facts.case("list.inset-grouped.form").parts;
  const { width, height } = facts.frame(id);
  const marks = ["up", "down"].map((way) => [way, facts.probe(id, way)]);
  const words = facts.probe(id, "words.text");
  const [, up] = marks[0];
  // The arrows stand in the middle of their picture.
  const from = { x: up.x + (up.width - box.width) / 2, y: (height - box.height) / 2 };
  const arrows = marks.map(([way, mark]) => placed(facts, `picker-${way}`, mark, chevron(mark, way, "drawn"), from));
  return {
    source: "picker",
    open: [{ what: "The arrows are our own drawing from plain geometry at the measured box and stroke" }, unmeasured("The height at other text sizes")],
    root: {
      name: "button",
      source: "measured",
      style: { alignItems: "center", height, paddingStart: round(words.x - words.bearing), paddingEnd: round(width - from.x - box.width), gap: round(box.x - title.frame.x - title.frame.width), color: tinted(facts, "pickerText", id, "words.text", "color") },
      when: [
        { if: ["has:inRow"], style: { width: "fill", height: roomInRow(facts, id), paddingStart: 0, paddingEnd: 0, color: "$secondaryLabel" } },
        { if: ["disabled"], style: { color: "$tertiaryLabel" } },
      ],
      parts: [
        { ...text("label", "label", { grow: 1, color: "$label" }), only: ["has:inRow"] },
        { ...text("no-label", "label", { display: "none" }), only: ["!has:inRow"] },
        text("text", "text"),
        text("content", "content"),
        { name: "arrows", style: { position: "relative", width: box.width, height: box.height }, parts: arrows },
      ],
    },
  };
}

/// Buttons side by side: on one capsule of glass in a bar, or `apart`.
export function controlGroup(facts) {
  const { surface, space } = sharedGlass(facts);
  return {
    source: "group",
    hands: [`number:${IN_BAR}`],
    root: {
      name: "row",
      style: { alignItems: "center" },
      when: [{ if: ["variant:bar"], style: surface }],
      parts: [
        {
          name: "content",
          style: { alignItems: "center" },
          when: [
            { if: ["variant:bar"], style: { gap: space } },
            { if: ["variant:apart"], style: { gap: gapOf(facts, "button-group.apart.blocks") } },
          ],
          slot: "content",
        },
      ],
    },
  };
}
