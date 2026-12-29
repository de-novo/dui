// The label of SwiftUI: a picture and its words, or one of them.
import { round, sized } from "../../../target/look-tools/look-facts.cjs";
import { iconInRow } from "./list-rows.mjs";
import { text } from "./shared.mjs";

export function iconLabel(facts) {
  const id = (size) => `icon-label-swiftui-${size}`;
  const [icon, words] = ["icon", "words"].map((name) => facts.probe(id("regular"), name));
  const { regular, entries } = sized((size) => ({ fontSize: facts.cell(`text-label-${size}`).font.pointSize }));
  const gap = round(words.x - words.bearing - icon.x - icon.width);
  return {
    source: "iconLabel",
    root: {
      name: "row",
      source: "measured",
      style: { alignItems: "center", gap, ...regular },
      // In a list or a table the words have the color of their row.
      when: [...entries, { if: ["!has:in-list", "!has:in-sidebar", "!has:in-row"], style: { color: "$label" } }],
      parts: [{ name: "icon", style: { alignItems: "center" }, slot: "icon", when: iconInRow(facts, gap) }, text("label", "label"), text("content", "content")],
    },
  };
}
