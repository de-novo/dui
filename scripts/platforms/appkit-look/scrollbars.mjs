// The scroller of a scroll view: a slot with a knob as long as the share of the content that shows.
import { round, sized } from "./facts.mjs";

const OVERLAY = "variant:overlay";
const caseOf = (style, size) => `scrollbar.${style}-${size === "mini" || size === "small" ? "small" : "regular"}`;

/// AppKit makes the knob no shorter than it is in the case `least`, however little shows.
export function scrollbar(facts) {
  const least = facts.probe("scrollbar.legacy-least-regular", "knob").height;
  const { value, extent } = facts.case("scrollbar.legacy-regular").numbers;
  const [knob, slot] = ["knob", "knobSlot"].map((name) => facts.case("scrollbar.legacy-regular").parts[name]);
  if (Math.floor(extent * slot.height) !== knob.height || round(knob.y - slot.y) !== round((slot.height - knob.height) * value)) throw new Error("the knob is not where its share and value put it");
  const both = (style) => {
    const [legacy, overlay] = ["legacy", "overlay"].map((name) => sized((size) => style(facts.case(caseOf(name, size)))));
    return { style: legacy.regular, when: [...legacy.entries, { if: [OVERLAY], style: overlay.regular }, ...overlay.entries.map((entry) => ({ ...entry, if: [OVERLAY, ...entry.if] }))] };
  };
  const box = both(({ geometry: { frame } }) => ({ width: frame.width }));
  const track = both(({ parts: { knobSlot } }) => ({ left: knobSlot.x, width: knobSlot.width, borderRadius: knobSlot.width / 2 }));
  const thumb = both(({ parts: { knobSlot } }) => ({ borderRadius: knobSlot.width / 2 }));
  const room = (name, times) => ({ name, style: { grow: { times }, flexBasis: 0 } });
  const colors = (name) => facts.color(`scroll${name[0].toUpperCase()}${name.slice(1)}`, "scrollbar.legacy-regular", name, "color");
  return {
    source: "scrollbar",
    defaults: { value: 0, extent: 0 },
    plain: ["legacy", "regular", "large", "extra-large"],
    open: [
      { what: "AppKit cuts the knob to whole points; it is drawn as long as its share" },
      { what: "A scroller that runs across: the app says so only by its frame, and it is drawn upright" },
    ],
    root: {
      name: "scroller",
      source: "measured",
      style: { position: "relative", height: "fill", ...box.style },
      when: box.when,
      parts: [
        {
          name: "slot",
          source: "measured",
          only: ["!disabled"],
          when: track.when,
          style: { position: "absolute", direction: "column", top: slot.y, height: { percent: 100, plus: -2 * slot.y }, background: colors("slot"), ...track.style },
          parts: [
            room("above", "value"),
            { name: "knob", source: "measured", style: { height: { times: "extent", percent: 100, }, minHeight: least, pixelSnapping: "none", shrink: 0, background: colors("knob"), ...thumb.style }, when: thumb.when },
            room("below", "rest"),
          ],
        },
        // Without anything to scroll the slot alone stays, and an overlay scroller is gone.
        { name: "slot", source: "measured", only: ["disabled", `!${OVERLAY}`], style: { position: "absolute", top: slot.y, height: { percent: 100, plus: -2 * slot.y }, background: colors("slot"), ...track.style }, when: track.when.filter((entry) => !entry.if.includes(OVERLAY)) },
      ],
    },
  };
}
