// The label of SwiftUI: a picture and its words, or one of them.
import { round, sized } from "./facts.mjs";
import { text } from "./shared.mjs";

export function iconLabel(facts) {
  const id = (size) => `icon-label-swiftui-${size}`;
  const [icon, words] = ["icon", "words"].map((name) => facts.probe(id("regular"), name));
  const { regular, entries } = sized((size) => ({ fontSize: facts.cell(`text-label-${size}`).font.pointSize }));
  return {
    source: "iconLabel",
    root: {
      name: "row",
      source: "measured",
      style: { alignItems: "center", gap: round(words.x - words.bearing - icon.x - icon.width), color: "$label", ...regular },
      when: entries,
      parts: [{ name: "icon", slot: "icon" }, text("label", "label"), text("content", "content")],
    },
  };
}
