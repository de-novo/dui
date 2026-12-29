// A group of radio buttons as SwiftUI lays it out for a picker: the label, and beside it the
// choices, one below the other or in a row.
import { radio } from "./choices.mjs";
import { round, sized } from "../../../target/look-tools/look-facts.cjs";
import { plain, text } from "./shared.mjs";

const ROW = "variant:horizontal";
/// SwiftUI answers no spacing. These follow from the places of the circles and the widths of the
/// titles, each of whole pixels of the screen.
const [AFTER_LABEL, AFTER_CHOICE] = [8, 8];
const AFTER_CIRCLE = { mini: 1, small: 4, regular: 5, large: 5, extraLarge: 5 };

const MEASURED = ["mini", "small", "regular", "large"];
/// The room of the label and of each title, which is as high as the circle between them.
const rooms = (facts, size) => facts.case(`radio-group-${MEASURED.includes(size) ? size : "large"}`).parts.labels.map(({ frame }) => frame);

export function radioGroup(facts) {
  const list = sized((size) => {
    const [label, first, , last] = rooms(facts, size);
    return { paddingTop: label.y, gap: round((last.y - first.y) / 2 - first.height) };
  });
  const label = sized((size) => ({ height: rooms(facts, size)[0].height }));
  const top = sized((size) => ({ marginTop: rooms(facts, size)[0].y }));
  const font = sized((size) => ({ fontSize: facts.cell(`radio-button-${size}`).font.pointSize }));
  return {
    source: "radioGroup",
    hands: ["size", "disabled"],
    plain: plain([...list.entries, ...label.entries, ...top.entries, ...font.entries]),
    open: [{ if: ["size:extra-large"], what: "The size, which the host has not measured; it is drawn as the large one" }],
    root: {
      name: "group",
      source: "measured",
      style: { alignItems: "start", color: "$label", whiteSpace: "nowrap", ...font.regular },
      when: font.entries,
      parts: [
        { ...text("caption", "caption"), only: ["slot:caption"], source: "measured", style: { alignItems: "center", marginEnd: AFTER_LABEL, ...label.regular, ...top.regular }, when: [...label.entries, ...top.entries] },
        {
          name: "choices",
          source: "measured",
          style: { direction: "column", alignItems: "start", ...list.regular },
          when: [...list.entries, { if: [ROW], style: { direction: "row", gap: AFTER_CHOICE } }],
          slot: "content",
        },
      ],
    },
  };
}

/// One choice: a radio button whose title SwiftUI draws, nearer to the circle than AppKit does.
export function radioItem(facts) {
  const look = radio(facts);
  const gap = sized((size) => ({ gap: AFTER_CIRCLE[size] }));
  const [circle, ...titles] = look.root.parts;
  // The circle is a view of its own and begins at the top.
  const atTop = { ...circle, when: [...circle.when, { if: ["size:mini"], style: { marginTop: 0 } }] };
  return { ...look, source: "radioGroup", root: { ...look.root, style: { ...look.root.style, ...gap.regular }, when: [...look.root.when, ...gap.entries], parts: [atTop, ...titles] } };
}
