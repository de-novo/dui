// The scroller of a scroll view: a slot with a knob as long as the share of the content that shows.
import { channels, round, sized } from "../../../target/look-tools/look-facts.cjs";
import { hexByte } from "./paint.mjs";

const OVERLAY = "variant:overlay";
const caseOf = (style, size) => `scrollbar.${style}-${size === "mini" || size === "small" ? "small" : "regular"}`;

const ACROSS = "has:across";
/// The knobs that an application asks for: AppKit draws them, and the slot, as in the appearance where they are usual.
const KNOBS = { "dark-knob": "Dark", "light-knob": "Light" };
const TURNED = { left: "top", top: "left", right: "bottom", bottom: "right", width: "height", height: "width", minHeight: "minWidth", direction: "direction" };
/// The same style for a scroller that runs across: what goes down goes to the right.
const turned = (style) => Object.fromEntries(Object.entries(style).map(([name, value]) => (name === "direction" ? [name, "row"] : [TURNED[name] ?? name, value])));

/// The slot and the knob let the ground through: black on a light one, white on a dark one. The share
/// of it is read from the plain picture, and the dark knob on a dark ground has to show the same.
function veils(facts) {
  const ground = (scheme) => channels(facts.colors.windowBackgroundColor[scheme])[0];
  const seen = (id, part, scheme) => channels(facts.probe(id, part, scheme).color)[0];
  const [ink, base] = [{ light: 0, dark: 255 }, { light: "#000000", dark: "#ffffff" }];
  const share = (part, scheme) => (seen("scrollbar.legacy-regular", part, scheme) - ground(scheme)) / (ink[scheme] - ground(scheme));
  const on = seen("scrollbar.legacy-dark-knob-regular", "knob", "dark");
  if (Math.abs(ground("dark") * (1 - share("knob", "light")) - on) > 1) throw new Error("the dark knob is another one on a dark ground");
  for (const part of ["knob", "slot"]) {
    const [light, dark] = ["light", "dark"].map((scheme) => base[scheme] + hexByte(share(part, scheme)));
    const name = part[0].toUpperCase() + part.slice(1);
    facts.add(`scroll${name}`, { light, dark, source: "measured" });
    for (const [one, scheme] of [["Dark", light], ["Light", dark]]) facts.add(`scroll${name}${one}`, { light: scheme, dark: scheme, source: "measured" });
  }
}

/// The numbers of the plain case, which every rule below takes for granted.
function checked(facts, least) {
  const { parts, numbers: { value, extent } } = facts.case("scrollbar.legacy-regular");
  const { knob, knobSlot: slot } = parts;
  if (Math.floor(extent * slot.height) !== knob.height || round(knob.y - slot.y) !== round((slot.height - knob.height) * value)) throw new Error("the knob is not where its share and value put it");
  for (const style of ["legacy", "overlay"]) {
    const [down, across] = [`scrollbar.${style}-regular`, `scrollbar.${style}-across-regular`].map((id) => facts.case(id).parts.knobSlot);
    if (across.y !== down.x || across.height !== down.width) throw new Error(`the ${style} scroller that runs across is no turned one`);
  }
  return { slot, least };
}

/// AppKit makes the knob no shorter than it is in the case `least`, however little shows.
export function scrollbar(facts) {
  const { slot, least } = checked(facts, facts.probe("scrollbar.legacy-least-regular", "knob").height);
  const both = (style) => {
    const [legacy, overlay] = ["legacy", "overlay"].map((name) => sized((size) => style(facts.case(caseOf(name, size)))));
    return { style: legacy.regular, when: [...legacy.entries, { if: [OVERLAY], style: overlay.regular }, ...overlay.entries.map((entry) => ({ ...entry, if: [OVERLAY, ...entry.if] }))] };
  };
  const box = both(({ geometry: { frame } }) => ({ width: frame.width }));
  const track = both(({ parts: { knobSlot } }) => ({ left: knobSlot.x, width: knobSlot.width, borderRadius: knobSlot.width / 2 }));
  const thumb = both(({ parts: { knobSlot } }) => ({ borderRadius: knobSlot.width / 2 }));
  const room = (name, times) => ({ name, style: { grow: { times }, flexBasis: 0 } });
  veils(facts);
  const asked = (part) => Object.entries(KNOBS).map(([name, one]) => ({ if: [`has:${name}`], style: { background: `$scroll${part}${one}` } }));
  const [knobs, slots] = [asked("Knob"), asked("Slot")];

  /// The slot with the knob, and without anything to scroll the slot alone; an overlay scroller is gone then.
  const parts = (isAcross) => {
    const way = isAcross ? turned : (style) => style;
    const turn = (entries) => entries.map((entry) => ({ ...entry, style: way(entry.style) }));
    const only = [isAcross ? ACROSS : `!${ACROSS}`];
    const place = { position: "absolute", top: slot.y, bottom: slot.y, background: "$scrollSlot", ...track.style };
    return [
      {
        name: "slot",
        source: "measured",
        only: [...only, "!disabled"],
        when: [...turn(track.when), ...slots],
        style: way({ ...place, direction: "column" }),
        parts: [
          room("above", "value"),
          { name: "knob", source: "measured", style: way({ height: { times: "extent", percent: 100 }, minHeight: least, pixelSnapping: "none", shrink: 0, background: "$scrollKnob", ...thumb.style }), when: [...thumb.when, ...knobs] },
          room("below", "rest"),
        ],
      },
      { name: "slot", source: "measured", only: [...only, "disabled", `!${OVERLAY}`], style: way(place), when: [...turn(track.when.filter((entry) => !entry.if.includes(OVERLAY))), ...slots] },
    ];
  };
  return {
    source: "scrollbar",
    defaults: { value: 0, extent: 0 },
    plain: ["legacy", "regular", "large", "extra-large"],
    open: [{ what: "AppKit cuts the knob to whole points; it is drawn as long as its share" }],
    root: {
      name: "scroller",
      source: "measured",
      style: { position: "relative", height: "fill", ...box.style },
      when: [...box.when, ...[{ if: [], style: { height: "fill", ...box.style } }, ...box.when].map((entry) => ({ if: [ACROSS, ...entry.if], style: turned(entry.style) }))],
      parts: [...parts(false), ...parts(true)],
    },
  };
}
