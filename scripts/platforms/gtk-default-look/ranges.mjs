// Controls of GTK's own theme that show a number as a length.
import { look } from "../gtk-look/shared.mjs";
import { CELL, CORNERS, INVERTED, cellBar, cellHeight, fromEnd, ring as plainRing, slider as plainSlider } from "../gtk-look/ranges.mjs";
import { round } from "../../../target/look-tools/look-facts.cjs";
import { EDGE, box, ring } from "./boxes.mjs";

const share = { times: "value", percent: 100 };

/// A knob that points at marks: a round one of 18 points with one sharp corner, turned by an
/// eighth, a point farther from the marks' side of the trough. Its fill is graded along the
/// diagonal that stands upright then, between the shares of it where the pictures begin and end.
/// This is the shape at two pixels a point, where every fact is read. GTK draws it from another
/// picture at one pixel a point, two points larger, so those pictures differ here.
const POINTED = 18;
const TURN = 45;
const GRADED = [26, 74];
const at = (value) => ({ value, unit: "percent" });
function pointed(facts, sides, corner, id) {
  const up = corner === "borderTopLeftRadius";
  // The round end lies a radius away from the middle of the knob.
  const [from, to] = facts.probe(id, "pointed");
  const top = up ? to - POINTED : from;
  const [trough, knob] = [facts.node(id, "trough"), facts.node("slider", "slider")];
  const beside = (knob.width - POINTED) / 2;
  const plain = trough.y + (trough.height - knob.height) / 2;
  const [start, end] = GRADED;
  const down = round(Math.SQRT1_2);
  facts.paint("slider-marks", "indicator", "$text/0.55");
  return {
    if: sides,
    style: {
      square: POINTED,
      margin: [top - plain, 0, 0, beside],
      [corner]: 0,
      transform: { rotate: TURN },
      borderColor: "$knobLine",
      background: "$knobLow",
      fillLayers: { kind: "fillLayers", layers: [{ paint: { kind: "linearGradient", angle: 180 - TURN, stops: [{ color: "$knobTop", start: at(start) }, { color: "$knobLow", start: at(end) }] } }] },
      boxShadow: `${down}px ${down}px 1px 0px #00000011`,
    },
  };
}

/// The ring of a slider lies around the whole of it.
const RING = { margin: 12, radius: 13 };

function paint(facts) {
  const trough = facts.node("slider", "trough");
  const knob = (id, edge, fill) => box(facts, id, { edge, fill, at: "knobColumn", round: true });
  facts.shown("slider-disabled", { "column.edge.0": "$dimLine", "column.fill.1": "$dim", highlight: "$dim" });
  // The pointer changes nothing.
  for (const state of ["hovered", "pressed"]) knob(`slider-${state}`, "$line", "$raised");
  return {
    trough: { style: { background: facts.paint("slider", "trough", "$trough") }, when: [{ if: ["disabled"], style: { background: "$dim", border: EDGE, borderColor: "$dimLine" } }] },
    level: { style: { background: facts.paint("slider-fill", "level", "$trough") }, when: [{ if: ["disabled"], style: { background: "#00000000" } }] },
    fill: { style: { background: facts.paint("slider", "highlight", "$accent") }, when: [{ if: ["disabled"], style: { background: "#00000000" } }] },
    knob: {
      style: { border: EDGE, ...knob("slider", "$line", "$raised") },
      when: [
        { if: ["disabled"], style: knob("slider-disabled", "$dimLine", "$dim") },
        ...CORNERS.map(([sides]) => ({ if: ["disabled", ...sides], style: { borderColor: "$knobDimLine" } })),
      ],
      pointed: CORNERS.map(([sides, corner]) => pointed(facts, sides, corner, sides[0].includes("before") ? "slider-marks-before" : "slider-marks")),
    },
    ring: (top) => ring("$ring", RING.radius, ["focused"], { inset: undefined, position: "absolute", left: -RING.margin, right: -RING.margin, top: top - RING.margin, height: trough.height + 2 * RING.margin }),
    off: [],
  };
}

export const slider = (facts) => plainSlider(facts, paint(facts));

export function progress(facts) {
  const [label, trough] = [facts.label("progress-bar-text").frame, facts.node("progress-bar", "trough")];
  const radius = trough.height / 2;
  facts.shown("progress-bar-disabled", { "column.edge.0": "$dimLine", "column.fill.1": "$dim", fill: "$dimText" });
  const off = (style) => [{ if: ["disabled"], style }];
  return {
    ...look(
      {
        name: "box",
        style: { direction: "column", width: "fill", minWidth: 150, color: "$text" },
        when: [{ if: [CELL], style: { width: "auto", grow: 1, minWidth: 0, minHeight: cellHeight(facts), color: "$viewText", marginX: facts.probe("tree-progress-natural", "bar.start") - TREE_CELL } }],
        parts: [
          { name: "text", only: [`!${CELL}`], type: "small", style: { justifyContent: "center", height: label.height, color: facts.ink("progress-bar-text", "text", "$text/0.4") }, slot: "text" },
          {
            name: "track",
            only: [`!${CELL}`],
            style: { height: trough.height, borderRadius: radius, background: facts.paint("progress-bar", "track", "$trough") },
            when: [...off({ background: "$dim", boxShadow: `inset 0px 0px 0px ${EDGE}px $dimLine` }), fromEnd],
            parts: [{ name: "fill", only: ["has:value", "!indeterminate"], style: { height: trough.height, width: share, borderRadius: radius, background: facts.paint("progress-bar", "fill", "$accent") }, when: off({ background: "$dimText" }) }],
          },
          ...cellBar(facts),
        ],
      },
      [{ if: ["indeterminate"], what: "The moving block of an unknown progress is motion" }],
    ),
    defaults: { maximum: 1, textX: 0.5, textY: 0.5 },
  };
}
/// The padding of a cell of a tree (lists.mjs).
const TREE_CELL = 4;

/// A gauge of whole steps is a row of blocks in a trough, each a point inside its share. The
/// shares are whole points, and the first ones get one more of what is left.
function blocks(facts, full) {
  const id = "gauge-discrete";
  const [trough, first] = [facts.node(id, "trough"), facts.node(id, "block")];
  const inside = first.y;
  return {
    name: "blocks",
    only: ["variant:discrete"],
    style: { height: trough.height },
    when: [{ if: [INVERTED], style: { direction: "row-reverse" } }],
    parts: [{
      name: "step",
      style: { width: { times: "unit", percent: 100, plus: { times: "later" }, floor: true }, padding: inside, direction: "column" },
      repeat: "maximum",
      parts: [{ name: "block", style: { height: first.height, background: facts.paint(id, "track", "$gaugeTrough") }, when: [{ if: ["filled"], style: { background: facts.paint(id, "fill", "$accent") } }, { ...full, if: ["filled", ...full.if] }] }],
    }],
  };
}

export function gauge(facts) {
  const id = "gauge-20";
  const { height } = facts.node(id, "trough");
  const radius = facts.radius(id);
  const full = { if: ["is:value=1"], style: { background: facts.paint("gauge-100", "fill", "$success") } };
  return look(
    {
      name: "box",
      style: { direction: "column", width: "fill", minWidth: 150, gap: 4, color: "$text" },
      parts: [
        { name: "text", type: "body", style: { justifyContent: "center" }, slot: "text" },
        {
          name: "track",
          only: ["!variant:discrete"],
          style: { height, borderRadius: radius, background: facts.paint(id, "track", "$gaugeTrough"), overflow: "hidden" },
          when: [fromEnd],
          parts: [{ name: "fill", only: ["has:value"], style: { height, width: share, borderRadius: radius, background: facts.paint(id, "fill", "$accent") }, when: [full] }],
        },
        blocks(facts, full),
      ],
    },
    [{ if: ["!has:value"], what: "The level is not known" }],
  );
}

/// The moment the host drew: a quarter of the ring, from the bottom to the left.
export const spinner = (facts) => plainRing(facts, { from: 0.5, to: 0.75, ends: "flat", trackInk: "$text/0.2" });

export function scrollbar(facts) {
  const id = "scrollbar";
  const [frame, thumb] = [facts.size(id), facts.case(id).parts.nodes.find(({ name }) => name === "slider").content];
  return look(
    {
      name: "box",
      style: { width: "fill", direction: "column" },
      parts: [
        { name: "content", style: { direction: "column" }, slot: "content" },
        {
          name: "trough",
          only: ["has:extent"],
          style: { position: "absolute", right: 0, top: 0, bottom: 0, width: frame.width, background: facts.paint(id, "trough", "$scrollTrough") },
          parts: [{ name: "thumb", style: { position: "absolute", left: thumb.x, top: thumb.y, width: thumb.width, minHeight: 40, height: { times: "extent", percent: 100, plus: -2 * thumb.y }, borderRadius: facts.radius(id), background: facts.paint(id, "thumb", "$thumb") } }],
        },
      ],
    },
    ["Where the thumb stands follows the scroll position"],
  );
}
