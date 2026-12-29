// The color well of an iPhone: a wheel of hues that fades to its middle, and over it the chosen
// color in a ring of the window's own color. Without a color the wheel is all there is.
import { MIDDLE, layers, percent, wheel } from "../appkit-look/colors.mjs";
import { channels, round } from "../../../target/look-tools/look-facts.cjs";
import { text, unmeasured } from "./shared.mjs";

const ID = "color-button";
const EMPTY = "color-button.empty";
const HUES = 24;
/// How far from the middle the host reads the hues.
const READ = 12.5;

/// A hue at the edge of the wheel, from the color a little inside, where some of the middle shows.
function hueOf(facts, at, middle, radius) {
  const inside = 1 - READ / radius;
  const [read, under] = [facts.probe(EMPTY, `hue${at}`), middle].map((color) => channels(color).slice(0, 3));
  const edge = read.map((value, channel) => Math.min(Math.max(Math.round((value - inside * under[channel]) / (1 - inside)), 0), 255));
  return `#${edge.map((value) => value.toString(16).padStart(2, "0")).join("")}`;
}

function hues(facts, middle, radius) {
  const around = Array.from({ length: HUES }, (_, at) => {
    const token = `colorWellHue${String.fromCharCode(65 + at)}`;
    const hue = hueOf(facts, at, middle, radius);
    facts.add(token, { light: hue, dark: hue, source: "measured" });
    return `$${token}`;
  });
  const stops = [{ color: middle, start: percent(0) }, { color: `${middle}00`, start: percent(100) }];
  const fade = { kind: "radialGradient", shape: "circle", extent: "closestSide", center: MIDDLE, stops };
  return { kind: "fillLayers", layers: [wheel(around), ...layers(fade).layers] };
}

export function colorButton(facts) {
  const { width } = facts.frame(ID);
  // The host leaves out the first pixel, in which the edge mixes both colors.
  const [ring, color] = ["ring", "color"].map((name) => Math.floor(facts.probe(ID, name).x));
  const word = facts.probe(`${ID}.label`, "words.label");
  const circle = (inset) => ({ position: "absolute", left: inset, top: inset, width: round(width - 2 * inset), height: round(width - 2 * inset), borderRadius: round(width / 2 - inset) });
  return {
    source: "colorWell",
    open: [{ what: "The color of a well that is off, which UIKit draws like one that is on" }, unmeasured("A color that is partly clear")],
    root: {
      name: "row",
      source: "measured",
      style: { alignItems: "center", color: "$label" },
      when: [{ if: ["slot:label"], style: { width: "fill" } }],
      parts: [
        text("label", "label", { fontSize: word.fontSize, grow: 1, shrink: 1, minWidth: 0 }),
        {
          name: "well",
          style: { position: "relative", width, height: width, shrink: 0, borderRadius: width / 2, fillLayers: hues(facts, facts.probe(EMPTY, "color").color, width / 2) },
          parts: [
            { name: "ring", only: ["accent:any"], style: { ...circle(ring), background: facts.color("colorWellRing", ID, "ring", "color") } },
            { name: "color", only: ["accent:any"], style: { ...circle(color), background: { author: "accentColor", else: "#ffffff" } } },
          ],
        },
      ],
    },
  };
}
