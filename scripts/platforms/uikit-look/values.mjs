// Controls that show a value: the switch, the slider and the progress view. Their sizes are
// UIKit's answers (the frame, `trackRect`, `thumbRect`); their colors and the knob come from
// the host's pictures. A knob or thumb is a capsule: its corner is half its height.
import { opacity, seen, text, unmeasured } from "./shared.mjs";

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
