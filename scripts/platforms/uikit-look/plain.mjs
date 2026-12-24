// The plainest controls: a label is a text in the font and the color that UIKit gives every view
// (`base` of the look), a link is one in the color of the app, and a divider is a line. Without one
// of its own, iOS would take those of Flutter, whose letters stand closer and whose line is thicker.
import { film, text } from "./shared.mjs";

export const textLabel = () => ({
  source: "label",
  root: { name: "text", style: { color: "$label" }, parts: [text("content", "content"), text("text", "text")] },
});

export const link = () => ({
  source: "swiftLink",
  root: { name: "text", style: { color: "$tint" }, parts: [text("content", "content"), text("label", "label")] },
});

/// A line one device pixel thick, which takes the length that it is offered. What the application
/// puts behind it shows through.
export function divider(facts) {
  const [level, upright] = ["divider", "divider.vertical"].map(facts.frame, facts);
  const line = film(facts, "dividerLine", ["black", "white"].map((ground) => ({ id: `divider.on-${ground}`, name: "line" })));
  return {
    source: "divider",
    root: {
      name: "line",
      source: "measured",
      style: { alignItems: "stretch", height: level.height, width: "fill" },
      when: [{ if: ["variant:vertical"], style: { width: upright.width, height: "fill" } }],
      parts: [{ name: "ink", style: { grow: 1, background: line } }],
    },
  };
}
