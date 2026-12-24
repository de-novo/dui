// The scrubber: a strip of items over a background of the app, with an outline around the chosen
// one and buttons at both ends.
import { sideChevron } from "../shapes.mjs";
import { round } from "./facts.mjs";
import { DRAWN, placed } from "./marks.mjs";
import { text } from "./shared.mjs";

const [CHOSEN, BACKED, ARROWS] = ["carousel-chosen", "carousel.outlined-backed", "carousel.outlined-arrows"];
const HAS_ARROWS = "has:arrows";
/// The font of the Touch Bar, in which AppKit writes the items of a scrubber wherever it stands.
export const FONT = "\".SF Compact\", system-ui";

/// The strip cuts what stands at its ends to a round corner.
const corner = (facts) => Math.round(facts.probe(BACKED, "corner", "dark"));

/// The button at one end of the strip: its fill, the line beside it and the arrow it draws.
function button(facts, side) {
  const [line, mark] = [facts.probe(ARROWS, "arrowLine"), facts.probe(ARROWS, side === "left" ? "arrowInk" : "arrowEndInk")];
  const { width } = facts.frame(ARROWS);
  const from = { x: side === "left" ? 0 : width - line.x - line.width, y: 0 };
  const color = (token, probe) => facts.color(token, ARROWS, probe, "color");
  const glyph = `scrubber-${side}`;
  const [edge, outer] = side === "left" ? ["right", "Left"] : ["left", "Right"];
  return {
    name: `${side}-button`,
    source: "measured",
    only: [HAS_ARROWS],
    style: {
      position: "absolute", [side]: 0, top: 0, bottom: 0, width: line.x + line.width,
      background: color("scrubberButton", "arrow"), [`borderTop${outer}Radius`]: corner(facts), [`borderBottom${outer}Radius`]: corner(facts),
    },
    parts: [
      { name: `${side}-line`, source: "measured", style: { position: "absolute", [edge]: 0, top: 0, bottom: 0, width: line.width, background: color("scrubberLine", "arrowLine") } },
      { name: `${side}-mark`, source: "measured", glyph, style: { ...placed(facts, glyph, mark, sideChevron(mark, side, "drawn"), from), color: color("scrubberMark", "arrowInk") } },
    ],
  };
}

export function scrubber(facts) {
  const { x, width } = facts.probe(ARROWS, "arrowLine");
  return {
    source: "scrubber",
    hands: ["variant", "number:item-width", "number:share"],
    // The items draw the outline of the chosen one.
    plain: ["outlined"],
    // The spacing of a new flow layout.
    defaults: { gap: 0 },
    open: [
      { if: [HAS_ARROWS], ...DRAWN("The arrow of a button") },
      { what: "The strip of a scrubber that is not at its start is not modelled: its first item stands at the start" },
      { if: ["variant:filled"], what: "AppKit draws nothing for a rounded selection background outside of the Touch Bar" },
    ],
    root: {
      name: "strip",
      source: "measured",
      style: { position: "relative", overflow: "hidden", alignItems: "stretch", width: "fill", height: facts.frame(CHOSEN).height },
      parts: [
        { name: "background", style: { position: "absolute", left: 0, top: 0, right: 0, bottom: 0, overflow: "hidden", borderRadius: corner(facts) }, slot: "background" },
        {
          name: "items",
          style: { alignItems: "stretch", gap: { times: "gap", dp: 1 } },
          when: [
            { if: ["has:share"], style: { grow: 1, minWidth: 0 } },
            { if: [HAS_ARROWS], style: { marginStart: x + width, marginEnd: x + width, overflow: "hidden" } },
          ],
          slot: "content",
        },
        button(facts, "left"),
        button(facts, "right"),
      ],
    },
  };
}

/// An item, with a white line inside two black ones around the chosen one.
export function scrubberItem(facts) {
  // On a white window only the dark picture shows where the white line ends.
  const [white, inside, outside] = ["ring", "ringInside", "ringOutside"].map((name) => facts.probe(BACKED, name, "dark"));
  const color = (token, probe) => facts.color(token, BACKED, probe, "color");
  // The straight part of the line begins where its round corner ends.
  const radius = Math.round(facts.probe(BACKED, "ringStart", "dark") - (outside.x + outside.width));
  const [light, dark] = [color("scrubberRing", "ring"), color("scrubberRingEdge", "ringInside")];
  // Each line begins with a border of a whole point, whose round corners are smooth on both sides.
  const line = (name, border, inset, borderColor, rest = {}) => ({
    name,
    source: "measured",
    only: ["variant:outlined", "selected"],
    style: { position: "absolute", left: inset, top: inset, right: inset, bottom: inset, border, borderColor, borderRadius: radius - inset, ...rest },
  });
  const more = round(white.height - 1);
  return {
    source: "scrubber",
    // The size of an item of a new flow layout.
    defaults: { "item-width": 50 },
    root: {
      name: "item",
      source: "measured",
      style: { position: "relative", alignItems: "center", justifyContent: "center", height: "fill", width: { times: "item-width", dp: 1 }, color: "$onAccent", fontFamily: FONT, fontSize: 15, lineHeight: "normal" },
      // As many items as the layout asks for fill the strip.
      when: [{ if: ["has:share"], style: { width: { times: "share", percent: 100 }, shrink: 0 } }],
      parts: [
        text("label", "content"),
        line("edge", outside.width, -outside.width, dark),
        line("ring", 1, 0, light, { boxShadow: `inset 0px 0px 0px ${more}px ${light}, inset 0px 0px 0px ${round(more + inside.height)}px ${dark}` }),
      ],
    },
  };
}
