// The segmented control: a capsule track of equal segments, with a capsule behind the selected
// one. The labels' font is UIKit's answer; the track, the capsule and the disabled opacity come
// from the host's pictures.
import { round } from "../look-facts.mjs";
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

const PICTURES = "slot:segment-background|segment-background-selected";

/// The pictures behind each segment: that of the chosen one, or the one for all. The control is as
/// high as they are, and has neither a track nor a capsule.
function pictures() {
  const picture = (name, slot, ...only) => ({ name, only: [`slot:${slot}`, ...only], slot, copies: true, style: { width: "100%", height: "100%", direction: "column", alignItems: "stretch" } });
  return [
    picture("picture", "segment-background", "!item:selected or !slot:segment-background-selected"),
    picture("picture-chosen", "segment-background-selected", "item:selected"),
  ];
}

/// Each segment has the width of its own words with some room around them, and all share the rest.
function byContent(facts) {
  const at = "segmented-control.by-content-same";
  const words = Math.max(...facts.case(at).parts.labels.map(({ frame }) => frame.width));
  const [{ width }] = facts.case(at).parts.pictures;
  return { if: ["has:by-content"], style: { flexBasis: "auto", paddingX: round((width - words) / 2) } };
}

/// Around a divider of the application the track is in pieces, one behind each segment. The first and
/// the last one have the round ends.
function piece(facts, background) {
  const { height } = facts.frame("segmented-control");
  const [start, end] = [["TopLeft", "BottomLeft"], ["TopRight", "BottomRight"]].map((corners) => Object.fromEntries(corners.map((corner) => [`border${corner}Radius`, height / 2])));
  return [
    { if: ["has:divider"], style: { background } },
    { if: ["has:divider", "first"], style: start },
    { if: ["has:divider", "last"], style: end },
  ];
}

export function segmentedControl(facts) {
  const { height } = facts.frame("segmented-control");
  const { inset } = selection(facts);
  const ground = facts.color("segmentedTrack", "segmented-control", "trackColor");
  const track = seen(facts, "segmented-control", "trackColor");
  const dimmed = seen(facts, "segmented-control-disabled", "trackColor");
  return {
    source: "segmented",
    open: [
      { what: "The selected capsule's shadow" },
      { if: ["has:by-content"], what: "The room that is left, which UIKit shares out by the widths of the segments; the look gives each the same" },
    ],
    // A segment in front of a picture has no capsule of its own.
    hands: [`number:pictured=1 if ${PICTURES}`],
    root: {
      name: "track",
      source: "measured",
      style: {
        height,
        borderRadius: height / 2,
        background: ground,
        color: "$label",
      },
      when: [
        { if: ["disabled"], style: { opacity: opacity(track, dimmed, facts.system.window.light) } },
        // The application's divider is not drawn; UIKit only keeps its room.
        { if: ["has:divider"], style: { gap: { times: "divider" }, background: "#00000000" } },
        { if: [PICTURES], style: { height: "auto", borderRadius: 0, background: "#00000000" } },
      ],
      parts: [
        {
          name: "segment",
          only: [`!${PICTURES}`],
          // The segments share the whole track; the capsule lies inside its segment.
          style: { grow: 1, shrink: 1, flexBasis: 0, minWidth: 0, direction: "column", padding: inset },
          when: [byContent(facts), ...piece(facts, ground)],
          repeat: "slot:content",
          slot: "item",
        },
        {
          name: "pictured",
          only: [PICTURES],
          style: { grow: 1, shrink: 1, flexBasis: 0, minWidth: 0, direction: "overlay", alignItems: "center", justifyContent: "center" },
          // The title of the chosen segment has the color of the window.
          when: [byContent(facts), { if: ["item:selected"], style: { color: "$systemBackground" } }],
          repeat: "slot:content",
          parts: [...pictures(), { name: "segment", slot: "item", style: { position: "relative", padding: inset } }],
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
        { if: ["selected", "has:pictured"], style: { background: "#00000000" } },
        { if: ["has:off"], style: { color: ink(facts, "segmentOff", label(facts, "segmented-control.part-disabled", "Two")) } },
      ],
      parts: [{ name: "icon", slot: "icon" }, text("label", "label"), text("content", "content")],
    },
  };
}
