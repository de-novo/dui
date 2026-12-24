// The plainest controls: a label is a text in the font and the color that UIKit gives every view
// (`base` of the look). Without one of its own, iOS would take the label of Flutter, whose letters
// stand closer.
import { text } from "./shared.mjs";

export const textLabel = () => ({
  source: "label",
  root: { name: "text", style: { color: "$label" }, parts: [text("content", "content"), text("text", "text")] },
});
