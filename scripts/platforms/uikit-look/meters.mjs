// Controls that show a number, a color or a page: the gauge, the color well and the page dots.
// SwiftUI and the color well have no labels to ask, so the places come from the pictures.
import { ACCESSORY, ACCESSORY_OPEN, accessoryGauges } from "../accessory-gauge.mjs";
import { round } from "../look-facts.mjs";
import { seen, text, tinted, unmeasured } from "./shared.mjs";

const end = ({ x, width }) => x + width;

/// The line of a text set in the size the host matched, as SwiftUI lays it out: half points.
const lineOf = (facts) => facts.case("button.filled-medium").parts.titleFrame.height;

/// The colors of the accessory gauges, and the fonts of the value in their rings.
function accessories(facts) {
  const at = "gauge.accessory-linear-capacity";
  const colors = { color: "$label", second: "$secondaryLabel", fill: tinted(facts, "gaugeThinFill", at, "filled", "color"), rest: facts.color("gaugeThinTrack", at, "track", "color") };
  return accessoryGauges(facts, colors, { open: { fontSize: 24.3, lineHeight: 30, marginBottom: 1, fontWeight: 500 }, whole: { fontSize: 25.2, lineHeight: 31, fontWeight: 500 } });
}

/// A gauge: in its default style the label is over the bar, its ends beside it, the value under it.
export function gauge(facts) {
  const id = "gauge";
  const [bare, full] = ["gauge.bare", id].map((one) => facts.probe(one, "track"));
  const [word, filled] = [facts.probe(id, "words.minimum"), facts.probe(id, "fill")];
  const line = lineOf(facts);
  const { height } = facts.frame(id);
  const above = round(bare.y - line);
  // The digit's own space at its right is as wide as at its left.
  const beside = Math.round(filled.x - end(word) - word.x);
  const label = (name) => text(name, name, { fontSize: word.fontSize });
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
        plainly(text("label", "label", { fontSize: word.fontSize, lineHeight: line, marginBottom: above })),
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
        plainly(text("value-label", "value-label", { fontSize: word.fontSize, lineHeight: line, marginTop: round(height - 3 * line - above) })),
      ],
    },
  };
}

/// The see-through black or white that turns the window into the seen color.
function veil(facts, token, id, name) {
  const [light, dark] = ["light", "dark"].map((scheme) => {
    const [window, color] = [facts.system.window[scheme], seen(facts, id, name, scheme).color].map((hex) => parseInt(hex.slice(1, 3), 16));
    const share = color < window ? (window - color) / window : (color - window) / (255 - window);
    return (color < window ? "#000000" : "#ffffff") + Math.round(share * 255).toString(16).padStart(2, "0");
  });
  facts.add(token, { light, dark, source: "measured" });
  return `$${token}`;
}

/// A color well: a capsule of the chosen color with a rim that darkens what is under it.
export function colorButton(facts) {
  const id = "color-button";
  const { width, height } = facts.frame(id);
  const [shape, inside] = [facts.probe(id, "shape"), facts.probe(id, "color")];
  const word = facts.probe("color-button.label", "words.label");
  const capsule = (box) => ({ position: "absolute", left: round(box.x), top: round(box.y), width: box.width, height: box.height, borderRadius: box.height / 2 });
  return {
    source: "colorWell",
    open: [{ what: "The color of a well that is off, which UIKit draws like one that is on" }, unmeasured("A color that is partly clear")],
    root: {
      name: "row",
      source: "catalyst",
      style: { alignItems: "center", color: "$label" },
      when: [{ if: ["slot:label"], style: { width: "fill" } }],
      parts: [
        text("label", "label", { fontSize: word.fontSize, grow: 1, shrink: 1, minWidth: 0 }),
        {
          name: "well",
          style: { position: "relative", width, height, shrink: 0 },
          parts: [
            { name: "color", style: { ...capsule(shape), background: { author: "accentColor", else: seen(facts, "color-button.empty", "color").color } } },
            { name: "rim", style: { ...capsule({ x: 0, y: 0, width, height }), boxShadow: `inset 0px 0px 0px ${inside.y}px ${veil(facts, "colorWellRim", id, "rim")}` } },
          ],
        },
      ],
    },
  };
}

/// The dots of a page control. The dot of a page that counts down is a longer capsule, which
/// fills from one dot to its whole length.
export function pageIndicator(facts) {
  const id = "page-indicator";
  const window = facts.case(id).given.background;
  const { width, height } = facts.frame(id);
  const [first, second, third] = [0, 1, 2].map((place) => facts.probe(id, `dot.${place}`));
  const [long, after] = [0, 1].map((place) => facts.probe("page-indicator.progress", `dot.${place}`));
  const size = long.height;
  const pitch = round(second.x - first.x);
  const wide = round(after.x - long.x - pitch + size);
  if (window !== "#000000" || third.x - second.x !== pitch) throw new Error("the page dots are not measured on black at one distance");
  const share = Math.round(parseInt(first.color.slice(1, 3), 16)).toString(16).padStart(2, "0");
  facts.add("pageDot", { light: `#ffffff${share}`, dark: `#ffffff${share}`, source: "measured" });
  facts.add("pageDotCurrent", { light: second.color, dark: second.color, source: "measured" });
  return {
    source: "pageControl",
    defaults: { index: 0 },
    open: [{ if: ["!has:count"], what: "The number of pages is not known" }],
    root: {
      name: "dots",
      source: "measured",
      style: { alignItems: "center", justifyContent: "center", height, paddingX: round((width - 3 * pitch) / 2) },
      parts: [
        {
          name: "dot",
          repeat: "count",
          style: { width: size, height: size, marginX: round((pitch - size) / 2), borderRadius: size / 2, background: "$pageDot" },
          when: [
            { if: ["current", "!has:progress"], style: { background: "$pageDotCurrent" } },
            { if: ["current", "has:progress"], style: { width: wide } },
          ],
          parts: [
            { name: "progress", only: ["current", "has:progress"], style: { height: size, borderRadius: size / 2, width: { times: "progress", dp: round(wide - size), plus: size }, background: "$pageDotCurrent" } },
          ],
        },
      ],
    },
  };
}
