// Controls that show a value: the switch, the slider and the progress view. Their sizes are
// UIKit's answers (the frame, `trackRect`, `thumbRect`); their colors and the knob come from
// the host's pictures. A knob or thumb is a capsule: its corner is half its height.
import { minus, plus } from "../shapes.mjs";
import { opacity, pair, seen, text, unmeasured } from "./shared.mjs";

/// A switch: a capsule track with a capsule knob at the start, or at the end when it is on.
/// A disabled switch is the same switch at the opacity its pictures show.
export function toggle(facts) {
  const { width, height } = facts.frame("switch");
  const off = facts.probe("switch", "knob");
  const on = facts.probe("switch-checked", "knob");
  const track = seen(facts, "switch", "track").color;
  const dimmed = seen(facts, "switch-disabled", "track").color;
  return {
    source: "switch",
    open: [unmeasured("The space between a label and the switch", "slot:label|content"), { what: "The knob's shadow" }],
    root: {
      name: "root",
      source: "measured",
      style: { alignItems: "center", color: "$label" },
      parts: [
        text("label", "label", { grow: 1 }),
        text("content", "content", { grow: 1 }),
        {
          name: "box",
          style: { width, height },
          when: [{ if: ["disabled"], style: { opacity: opacity(track, dimmed, facts.system.window.light) } }],
          parts: [
            {
              name: "track",
              style: {
                position: "absolute",
                left: 0,
                top: 0,
                width,
                height,
                borderRadius: height / 2,
                background: facts.color("switchTrack", "switch", "track", "color"),
              },
              when: [{ if: ["checked"], style: { background: facts.color("switchTrackOn", "switch-checked", "track", "color") } }],
            },
            {
              name: "knob",
              style: {
                position: "absolute",
                left: off.x,
                top: off.y,
                width: off.width,
                height: off.height,
                borderRadius: off.height / 2,
                background: facts.color("switchKnob", "switch", "knob", "color"),
              },
              when: [{ if: ["checked"], style: { left: on.x } }],
            },
          ],
        },
      ],
    },
  };
}

/// A slider: the track UIKit's `trackRect` gives, filled up to the thumb, and the thumb at
/// `thumbRect`, which moves over the width less its own.
export function slider(facts) {
  const { height } = facts.frame("slider");
  const { trackRect: track, thumbRect: thumb } = facts.case("slider").parts;
  const dimmed = seen(facts, "slider-disabled", "filled").color;
  const filled = seen(facts, "slider", "filled").color;
  const bar = { position: "absolute", left: 0, top: track.y, height: track.height, borderRadius: track.height / 2 };
  return {
    source: "slider",
    defaults: { value: 0 },
    open: [{ what: "The thumb's shadow" }],
    root: {
      name: "root",
      source: "measured",
      style: { width: "fill", height },
      when: [{ if: ["disabled"], style: { opacity: opacity(filled, dimmed, facts.system.window.light) } }],
      parts: [
        { name: "track", style: { ...bar, right: 0, background: facts.color("sliderTrack", "slider", "empty", "color") } },
        {
          name: "space",
          style: { position: "absolute", left: 0, right: thumb.width, top: 0, height },
          parts: [
            {
              name: "fill",
              style: { ...bar, width: { times: "value", percent: 100, dp: thumb.width / 2 }, background: facts.color("sliderFill", "slider", "filled", "color") },
            },
            {
              name: "thumb",
              style: {
                position: "absolute",
                left: { times: "value", percent: 100 },
                top: thumb.y,
                width: thumb.width,
                height: thumb.height,
                borderRadius: thumb.height / 2,
                background: facts.color("sliderThumb", "slider", "thumb", "color"),
              },
            },
          ],
        },
      ],
    },
  };
}

/// A progress view: a capsule track filled up to the value.
export function progress(facts) {
  const { height } = facts.frame("progress-bar");
  const bar = { height, borderRadius: height / 2 };
  return {
    source: "progress",
    open: [unmeasured("A progress view without a value", "indeterminate")],
    root: {
      name: "track",
      source: "measured",
      style: { width: "fill", ...bar, overflow: "hidden", background: facts.color("progressTrack", "progress-bar", "track") },
      parts: [
        {
          name: "fill",
          only: ["has:value"],
          style: { ...bar, width: { times: "value", percent: 100 }, background: facts.color("progressFill", "progress-bar", "progress") },
        },
      ],
    },
  };
}

/// A stepper: a capsule split by a divider, a minus on the left half and a plus on the right,
/// each where the host measured it. The minus is dimmed at the minimum, where the host's case
/// sits; elsewhere it takes the plus's color.
export function stepper(facts) {
  const id = "stepper";
  const { width, height } = facts.frame(id);
  const fill = pair(facts, id, "fill");
  const mark = (name, draw) => {
    const box = facts.probe(id, name);
    facts.glyph(`stepper-${name}`, draw(box, "drawn"));
    return { position: "absolute", left: box.x, top: box.y, width: box.width, height: box.height };
  };
  const divider = facts.probe(id, "divider");
  const plusColor = facts.color("stepperSymbol", id, "plus", "color", fill);
  return {
    source: "stepper",
    defaults: { value: 0 },
    open: [
      { what: "The minus and plus are our own drawing from plain geometry at the measured box and stroke; the symbols UIKit draws have their own ends" },
      unmeasured("The plus at the maximum"),
    ],
    root: {
      name: "bezel",
      source: "measured",
      style: { position: "relative", width, height, borderRadius: height / 2, background: facts.color("stepperFill", id, "fill") },
      parts: [
        {
          name: "minus",
          glyph: "stepper-minus",
          style: { ...mark("minus", minus), color: plusColor },
          when: [{ if: ["!above:0"], style: { color: facts.color("stepperSymbolDimmed", id, "minus", "color", fill) } }],
        },
        {
          name: "divider",
          style: {
            position: "absolute",
            left: divider.x,
            top: divider.y,
            width: divider.width,
            height: divider.height,
            background: facts.color("stepperDivider", id, "divider", "color", fill),
          },
        },
        { name: "plus", glyph: "stepper-plus", style: { ...mark("plus", plus), color: plusColor } },
      ],
    },
  };
}
