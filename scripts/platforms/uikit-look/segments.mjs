// The segmented control: a capsule track of equal segments, with a capsule behind the selected
// one. The labels' font is UIKit's answer; the track, the capsule and the disabled opacity come
// from the host's pictures.
import { ink, label, opacity, seen, text, unmeasured, WEIGHTS } from "./shared.mjs";

/// The selected capsule from its extent on the row the host read it at: the run there is
/// narrower than the capsule by what its corner leaves out.
function selection(facts) {
  const { height } = facts.frame("segmented-control");
  const run = facts.probe("segmented-control", "selected");
  const inset = run.y;
  const radius = (height - 2 * inset) / 2;
  const depth = run.at.y - inset;
  const cut = radius - Math.sqrt(radius * radius - (radius - depth) ** 2);
  return { inset, radius, start: run.x - cut };
}

export function segmentedControl(facts) {
  const { height } = facts.frame("segmented-control");
  const { inset } = selection(facts);
  const track = seen(facts, "segmented-control", "trackColor");
  const dimmed = seen(facts, "segmented-control-disabled", "trackColor");
  return {
    source: "segmented",
    open: [{ what: "The selected capsule's shadow" }],
    root: {
      name: "track",
      source: "measured",
      style: {
        height,
        borderRadius: height / 2,
        background: facts.color("segmentedTrack", "segmented-control", "trackColor"),
        color: "$label",
      },
      when: [{ if: ["disabled"], style: { opacity: opacity(track, dimmed, facts.system.window.light) } }],
      parts: [
        {
          name: "segment",
          // The segments share the whole track; the capsule lies inside its segment.
          style: { grow: 1, shrink: 1, flexBasis: 0, minWidth: 0, direction: "column", padding: inset },
          repeat: "slot:content",
          slot: "item",
        },
      ],
    },
  };
}

/// One segment: its label centered, in the font UIKit answers for the segment labels. The
/// selected title is drawn heavier than its label's font says; its weight is the one the host
/// matched in the light picture, where the candidates are drawn the same way, dark on light.
/// A segment that alone cannot be chosen (`off`) shows no selection either; in a disabled control
/// the whole control fades instead.
export function segment(facts) {
  const { radius, start, inset } = selection(facts);
  const fonts = facts.case("segmented-control").parts.labels.map((label) => label.font.pointSize);
  if (new Set(fonts).size !== 1) throw new Error(`the segment labels differ in size: ${fonts}`);
  if (Math.abs(start - inset) > 0.5) throw new Error(`the selected capsule starts at ${start}, not at the track's inset`);
  return {
    source: "segmented",
    open: [unmeasured("The space between an image and the label", "slot:icon")],
    root: {
      name: "segment",
      source: "measured",
      style: { alignItems: "center", justifyContent: "center", width: "fill", height: "fill", borderRadius: radius, fontSize: fonts[0] },
      when: [
        {
          if: ["selected", "!has:off"],
          style: {
            background: facts.color("segmentSelected", "segmented-control", "selected", "color"),
            fontWeight: WEIGHTS[facts.probe("segmented-control", "selectedWeight").weight],
          },
        },
        { if: ["has:off"], style: { color: ink(facts, "segmentOff", label(facts, "segmented-control.part-disabled", "Two")) } },
      ],
      parts: [{ name: "icon", slot: "icon" }, text("label", "label"), text("content", "content")],
    },
  };
}
