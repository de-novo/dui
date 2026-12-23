// The ruler over a scroll view: a line with ticks and numbers, the markers of the app that
// stand on it, and a view of the app over both.
import { round } from "./facts.mjs";

/// The points between two numbers and how much the number grows there, as AppKit counts in
/// each of its units.
const UNITS = {
  inches: { step: 72, by: 1 },
  points: { step: 100, by: 100 },
  centimeters: { step: 2 * 28.35, by: 2 },
  picas: { step: 120, by: 10 },
};
/// The unit of a ruler that names none.
const DEFAULT = "inches";
/// How far the ticks go: wider than any screen.
const LENGTH = 2600;
const id = (unit) => (unit === DEFAULT ? "ruler" : `ruler.${unit}`);
const others = Object.keys(UNITS).filter((unit) => unit !== DEFAULT);

/// The part between two numbers in one unit, repeated: its ticks at the whole points AppKit
/// rounds them to, and the number beside the exact place of the first.
function scale(facts, unit) {
  const { step, by } = UNITS[unit];
  const [line, ticks, digit] = ["line", "ticks", "digit"].map((name) => facts.probe(id(unit), name));
  const one = ticks.filter(({ x }) => x < Math.round(step));
  const times = Array.from({ length: Math.ceil(LENGTH / step) }, (_, at) => String(at * by));
  const at = (index) => ({ times: "item", dp: step, plus: round((index * step) / one.length + 0.5), floor: true });
  const tick = ({ height }, index) => ({
    name: "tick",
    source: "measured",
    style: { position: "absolute", left: at(index), top: line.y, width: 1, height: height + 1, background: "$rulerLine", pixelSnapping: "none" },
  });
  return {
    name: unit,
    only: [unit === DEFAULT ? `!variant:${others.join("|")}` : `variant:${unit}`],
    repeat: times.length,
    parts: [
      ...one.map(tick),
      {
        name: "number",
        source: "measured",
        texts: times,
        style: { position: "absolute", left: { times: "item", dp: step, plus: Math.floor(digit.x) }, top: line.y + 4, whiteSpace: "nowrap", fontSize: 9, lineHeight: 12, color: "$label" },
      },
    ],
  };
}

export function ruler(facts) {
  const color = (token, probe) => facts.color(token, "ruler", probe, "color");
  const [line, edge] = [facts.probe("ruler", "line"), facts.probe("ruler", "edge")];
  const { height } = facts.frame("ruler");
  const across = { position: "absolute", left: 0, right: 0 };
  return {
    source: "ruler",
    open: [{ if: ["has:vertical"], what: "A vertical ruler: its numbers are turned, and it counts from the end where its view begins" }],
    root: {
      name: "ruler",
      source: "measured",
      style: { direction: "column", width: "fill", overflow: "hidden" },
      parts: [
        { name: "accessory", style: { width: "fill" }, slot: "accessory", stretch: true },
        {
          name: "rule",
          source: "measured",
          style: { position: "relative", width: "fill", height },
          parts: [
            { name: "line", source: "measured", style: { ...across, top: line.y, height: 1, background: color("rulerLine", "line") } },
            { name: "edge", source: "measured", style: { ...across, top: edge.y, height: edge.height, background: color("rulerEdge", "edge") } },
            ...Object.keys(UNITS).map((unit) => scale(facts, unit)),
            { name: "markers", style: { ...across, top: 0, height: line.y }, slot: "markers" },
          ],
        },
      ],
    },
  };
}

/// A picture that stands on the line, with the point of it that marks the place there.
export function rulerMarker() {
  return {
    source: "ruler",
    defaults: { origin: 0, lift: 0 },
    open: [{ if: ["!has:location"], what: "The place of a marker unless the app gives one" }],
    root: {
      name: "marker",
      source: "measured",
      style: { position: "absolute", bottom: { times: "lift", dp: -1 } },
      when: [{ if: ["has:location"], style: { left: { times: "location", dp: 1, plus: { times: "origin", by: -1 } } } }],
      parts: [{ name: "icon", only: ["has:location"], slot: "icon" }],
    },
  };
}
