// Controls that show a value: the switch, the slider and the progress view. Their sizes are
// UIKit's answers (the frame, `trackRect`, `thumbRect`); their colors and the knob come from
// the host's pictures. A knob or thumb is a capsule: its corner is half its height.
import { round } from "../look-facts.mjs";
import { reachingOver } from "./in-row.mjs";
import { chosen, opacity, seen, text, unmeasured, WEIGHTS } from "./shared.mjs";

/// How far the switch at the end of a row of a list reaches over the content of the row.
const SWITCH_OVER_ROW = 2;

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
    open: [{ what: "The knob's shadow" }],
    root: {
      name: "root",
      source: "measured",
      style: { alignItems: "center", color: "$label" },
      when: [{ if: ["slot:label|content"], style: { width: "fill" } }],
      parts: [
        text("label", "label", { grow: 1 }),
        text("content", "content", { grow: 1 }),
        {
          name: "box",
          style: { width, height },
          when: [
            { if: ["disabled"], style: { opacity: opacity(track, dimmed, facts.system.window.light) } },
            { if: ["has:inRow"], style: { marginEnd: -SWITCH_OVER_ROW, ...reachingOver(facts, "switch", height) } },
          ],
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

/// A progress view with pictures of the application, which UIKit stretches over the bar and over what
/// is done, and the style of a bar, which has no track and square ends.
function progressForms(facts) {
  const { height } = facts.frame("progress-bar.bar");
  const picture = (slot, style, ...only) => ({ name: `${slot}-picture`, only: [`slot:${slot}`, ...only], slot, style: { position: "absolute", left: 0, top: 0, bottom: 0, alignItems: "stretch", ...style } });
  const bare = { overflow: "visible", borderRadius: 0 };
  return {
    track: [
      { if: ["slot:track|progress"], style: bare },
      { if: ["slot:track"], style: { background: "#00000000" } },
      { if: ["variant:bar"], style: { ...bare, height: round(height), background: "#00000000" } },
    ],
    fill: [{ if: ["variant:bar"], style: { height: round(height), borderRadius: 0 } }],
    pictures: [picture("track", { right: 0 }), picture("progress", { width: { times: "value", percent: 100 } }, "has:value")],
  };
}

/// A progress view: a capsule track filled up to the value. SwiftUI puts a label over it and
/// the value in words under it.
export function progress(facts) {
  const { height } = facts.frame("progress-bar");
  const bar = { height, borderRadius: height / 2 };
  const labelled = "progress-bar.value";
  const track = facts.case(labelled).parts.pictures[0];
  const [label, value] = ["label", "value"].map((name) => facts.probe(labelled, `words.${name}`));
  const word = (slot, one, style) => text(slot, slot, { fontSize: one.fontSize, fontWeight: WEIGHTS[one.weight], lineHeight: one.lineHeight, ...style });
  const top = (one) => one.y - one.top;
  const forms = progressForms(facts);
  // The tint, which it keeps in an inactive window too.
  facts.add("progressFill", { ...facts.system.tokens.tint, source: "elementColors" });
  return {
    source: "progress",
    open: [unmeasured("A progress view without a value", "indeterminate")],
    root: {
      name: "progress",
      source: "measured",
      style: { direction: "column", width: "fill" },
      parts: [
        word("label", label, { marginTop: round(top(label)), marginBottom: round(track.y - top(label) - label.lineHeight), color: "$label" }),
        {
          name: "track",
          style: { position: "relative", width: "fill", ...bar, shrink: 0, overflow: "hidden", background: chosen("controlTrackColor", facts.color("progressTrack", "progress-bar", "track")) },
          when: forms.track,
          parts: [
            ...forms.pictures,
            {
              name: "fill",
              only: ["has:value", "!slot:progress"],
              style: { position: "relative", ...bar, width: { times: "value", percent: 100 }, background: "$progressFill" },
              when: forms.fill,
            },
          ],
        },
        word("value-label", value, { marginTop: round(top(value) - track.y - track.height), color: "$secondaryLabel" }),
      ],
    },
  };
}
