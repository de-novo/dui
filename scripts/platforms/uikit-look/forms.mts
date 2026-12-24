// A form in columns (`FormStyle.columns`), which SwiftUI draws on an iPhone as on a Mac: rows under
// each other without cards, in the middle of the width, with the titles of the fields at the end of a
// column of their own. A title stands on the line of the words of its field, or at its lower edge.
import { round } from "../look-facts.mjs";
import type { Facts, Look } from "./look-types.mts";

const at = (example: string) => `form.${example}`;

/// The room between two rows: the height of the form without its boxes.
function rowGap(facts: Facts): number {
  const heights = facts.case(at("blocks")).slots.content.map(({ box: [, height] }) => height);
  return round(facts.frame(at("blocks")).height - heights.reduce((sum, height) => sum + height, 0));
}

export function form(facts: Facts): Look {
  // SwiftUI leaves the same room between the columns as between the rows.
  const gap = rowGap(facts);
  return {
    source: "form",
    open: [{ what: "The room between two rows of texts, which SwiftUI makes smaller by what their fonts leave around the letters; the room between two boxes is drawn" }],
    root: {
      name: "form",
      source: "measured",
      style: { display: "grid", width: "fill", justifyContent: "center", alignItems: "baseline", rowGap: gap, columnGap: gap, gridTemplateColumns: { kind: "tracks", tracks: ["auto"] }, color: "$label" },
      when: [{ if: ["has:titled"], style: { gridTemplateColumns: { kind: "tracks", tracks: ["auto", "auto"] } } }],
      parts: [
        {
          name: "row",
          repeat: "slot:content",
          style: { minWidth: 0 },
          when: [{ if: ["has:titled", "!odd"], style: { justifySelf: "end" } }],
          parts: [{ name: "item", slot: "item" }],
        },
      ],
    },
  };
}
