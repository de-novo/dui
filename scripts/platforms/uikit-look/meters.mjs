// The gauge. SwiftUI has no labels to ask, so the places come from the pictures.
import { ACCESSORY, ACCESSORY_OPEN, accessoryGauges } from "../accessory-gauge.mjs";
import { round } from "../../../target/look-tools/look-facts.cjs";
import { text, tinted } from "./shared.mjs";

const end = ({ x, width }) => x + width;

/// The line of a text set in the size the host matched, as SwiftUI lays it out: half points.
const lineOf = (facts) => facts.case("button.filled-medium").parts.titleFrame.height;

/// The colors of the accessory gauges, and the fonts of the value in their rings.
function accessories(facts) {
  const at = "gauge.accessory-linear-capacity";
  // The tint of an app draws what is black or white without one.
  facts.add("gaugeMark", { light: "$label", dark: "$label", source: "measured", author: "accentColor" });
  const colors = { bare: ".bare", color: "$label", mark: "$gaugeMark", second: "$secondaryLabel", fill: tinted(facts, "gaugeThinFill", at, "filled", "color"), rest: facts.color("gaugeThinTrack", at, "track", "color") };
  // A name is always made smaller, to sizes that UIKit sets with wider letters.
  const name = { letterSpacing: facts.spacing[15] ?? 0 };
  return accessoryGauges(facts, colors, { open: { fontSize: 24, marginBottom: 2, fontWeight: 500 }, whole: { fontSize: 25.2, fontWeight: 500 }, name });
}

/// A gauge: in its default style the label is over the bar, its ends beside it, the value under it.
export function gauge(facts) {
  const id = "gauge";
  const [bare, full] = ["gauge.bare", id].map((one) => facts.probe(one, "track"));
  const [word, name, filled] = ["words.minimum", "words.label", "fill"].map((probe) => facts.probe(id, probe));
  // One digit does not tell its font: the name, which is a word, does.
  const { fontSize } = name;
  const line = lineOf(facts);
  const { height } = facts.frame(id);
  const above = round(bare.y - line);
  // The digit's own space at its right is as wide as at its left.
  const beside = Math.round(filled.x - end(word) - word.x);
  const label = (slot) => text(slot, slot, { fontSize });
  const plainly = (part) => ({ ...part, only: [`!${ACCESSORY}`] });
  return {
    source: "gauge",
    open: [
      { if: ["!has:value"], what: "The value is not known" },
      ...ACCESSORY_OPEN,
      { if: ["slot:marked-value-labels"], what: "The labels of marked values, which this style does not draw" },
    ],
    root: {
      name: "gauge",
      source: "measured",
      style: { direction: "column", alignItems: "center", width: "fill", color: "$label" },
      when: [{ if: ["variant:accessory-circular|accessory-circular-capacity"], style: { width: "auto" } }],
      parts: [
        ...accessories(facts),
        plainly(text("label", "label", { fontSize, lineHeight: line, marginBottom: above })),
        {
          name: "row",
          only: [`!${ACCESSORY}`],
          style: { alignItems: "center", width: "fill", gap: beside },
          when: [{ if: ["slot:minimum-label|maximum-label"], style: { height: line } }],
          parts: [
            label("minimum-label"),
            {
              name: "track",
              style: { position: "relative", grow: 1, height: full.height, borderRadius: full.height / 2, overflow: "hidden", background: facts.color("gaugeTrack", id, "track", "color") },
              parts: [{ name: "fill", only: ["has:value"], style: { height: full.height, borderRadius: full.height / 2, width: { times: "value", percent: 100 }, background: tinted(facts, "gaugeFill", id, "fill", "color") } }],
            },
            label("maximum-label"),
          ],
        },
        plainly(text("value-label", "value-label", { fontSize, lineHeight: line, marginTop: round(height - 3 * line - above) })),
      ],
    },
  };
}
