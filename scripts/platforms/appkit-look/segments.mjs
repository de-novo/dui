// A segmented control: a track, and segments of which the chosen ones are filled.
import { shapeRadius } from "./buttons.mjs";
import { round, SIZES, sized, sizeName } from "./facts.mjs";
import { plain, text } from "./shared.mjs";

const id = (size, part, ...states) => ["segmented-control", part, size, ...states].filter(Boolean).join("-");
const height = (facts, size) => facts.frame(id(size)).height;
const corner = (facts, size) => Math.min(shapeRadius(facts, id(size, "none")), height(facts, size) / 2);

/// The track, with a line before each segment that neither is chosen nor follows a chosen one.
export function segmentedControl(facts) {
  const { regular, entries } = sized((size) => ({ height: height(facts, size), borderRadius: corner(facts, size) }));
  const line = sized((size) => ({ height: facts.probe(id(size, "none"), "line").height }));
  return {
    source: "segmented",
    hands: ["size", "disabled", "inactive"],
    plain: plain([...entries, ...line.entries]),
    root: {
      name: "track",
      source: "measured",
      style: { ...regular, alignItems: "stretch", background: facts.color("segmentTrack", id("regular"), "track") },
      when: entries,
      parts: [
        {
          name: "place",
          repeat: "slot:content",
          style: { grow: 1, alignItems: "center" },
          parts: [
            {
              name: "line",
              source: "measured",
              only: ["!first"],
              style: { width: 1, ...line.regular, background: facts.color("segmentLine", id("regular", "none"), "line", "color") },
              when: [...line.entries, ...["item", "previous"].map((one) => ({ if: [`${one}:selected`], style: { background: "#00000000" } }))],
            },
            { name: "segment", style: { grow: 1, direction: "column", alignSelf: "stretch" }, slot: "item", stretch: true },
          ],
        },
      ],
    },
  };
}

/// One segment. A picture alone stands in the middle of a square; with a label it stands
/// closer to the edge than the label does.
export function segment(facts) {
  const width = (size, part) => facts.frame(id(size, part)).width;
  const edges = (size) => Math.floor(facts.probe(id(size), "chosenInk").x);
  const before = (size) => facts.probe(id(size, "picture"), "picture");
  const { regular, entries } = sized((size) => ({
    minWidth: height(facts, size),
    borderRadius: corner(facts, size),
    fontSize: facts.cell(id(size)).font.pointSize,
  }));
  const labelled = sized((size) => ({ paddingX: edges(size) }));
  const pictured = SIZES.map((size) => ({
    if: ["slot:icon", "slot:label", ...(size === "regular" ? [] : [`size:${sizeName(size)}`])],
    style: { paddingStart: before(size).x },
  })).sort((a, b) => a.if.length - b.if.length);
  // What the picture adds to the control is itself and the gap, less what the label gives up.
  const gap = (size) => width(size, "picture") - width(size) - before(size).width + edges(size) - before(size).x;
  const ink = (token, part, name, ...states) => facts.color(token, id("regular", part, ...states), name, "color");
  return {
    source: "segmented",
    plain: plain([...entries, ...labelled.entries]),
    root: {
      name: "segment",
      source: "measured",
      style: { alignItems: "center", justifyContent: "center", grow: 1, gap: round(gap("regular")), ...regular, color: ink("segmentText", "none", "ink") },
      when: [
        ...entries,
        { if: ["slot:label"], style: labelled.regular },
        ...labelled.entries.map((entry) => ({ ...entry, if: ["slot:label", ...entry.if] })),
        ...pictured,
        { if: ["disabled"], style: { color: ink("segmentTextDisabled", null, "ink", "disabled") } },
        { if: ["selected"], style: { background: facts.color("segmentFill", id("regular"), "chosen"), color: ink("segmentOnFill", null, "chosenInk") } },
        {
          if: ["selected", "disabled"],
          style: { background: facts.color("segmentFillDisabled", id("regular", null, "disabled"), "chosen"), color: ink("segmentOnFillDisabled", null, "chosenInk", "disabled") },
        },
      ],
      parts: [{ name: "icon", slot: "icon" }, text("label", "label"), text("content", "content")],
    },
  };
}
