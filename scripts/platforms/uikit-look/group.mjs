// A group box: a filled box with its label over the content, which stands in the middle.
import { round } from "../../../target/look-tools/look-facts.cjs";
import { cornerAt, text, unmeasured, WEIGHTS } from "./shared.mjs";

export function groupBox(facts) {
  const id = "group-box";
  const [word, corner] = [facts.probe(id, "words.label"), facts.probe(id, "corner")];
  const [under, alone] = [facts.probe(id, "content"), facts.probe("group-box.bare", "content")];
  const line = facts.case("button.filled-medium").parts.titleFrame.height;
  return {
    source: "groupBox",
    open: [unmeasured("The fill of a box inside another box")],
    root: {
      name: "box",
      source: "measured",
      style: { direction: "column", alignItems: "center", padding: alone.y, borderRadius: cornerAt(corner.x, corner.at.y), background: facts.color("groupFill", id, "fill"), color: "$label" },
      parts: [
        { name: "header", only: ["slot:label"], style: { width: "fill", marginBottom: round(under.y - alone.y - line) }, parts: [text("label", "label", { fontSize: word.fontSize, fontWeight: WEIGHTS[word.weight], lineHeight: line })] },
        { name: "content", style: { direction: "column" }, slot: "content" },
      ],
    },
  };
}
