// The ruler over a scroll view: a line with ticks and numbers, the markers of the app that
// stand on it, and a view of the app over both.
import { round } from "../../../target/look-tools/look-facts.cjs";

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

/// What a ruler measures unless the app says otherwise: its thickness and the room for markers.
const DEFAULTS = { "rule-thickness": 17, "marker-room": 15, "accessory-room": 0, "origin-offset": 0 };
/// How far the longest tick ends above the lower edge of the ruler.
const UNDER = 6;

/// How long a tick is: a number of twelfths of the longest, which AppKit cuts to half a point.
function twelfths(height) {
  const longest = DEFAULTS["rule-thickness"] - UNDER;
  const part = Array.from({ length: 12 }, (_, at) => at + 1).find((one) => Math.floor((one * longest) / 6) / 2 === height);
  if (!part) throw new Error(`no share of ${longest} points is ${height}`);
  return part;
}

/// The part between two numbers in one unit, repeated: its ticks at the whole points AppKit
/// rounds them to, and the number beside the exact place of the first. The scale goes on `before`
/// its origin where that is not at the start of the ruler.
function scale(facts, unit, before = false) {
  const { step, by } = UNITS[unit];
  const [ticks, digit] = ["ticks", "digit"].map((name) => facts.probe(id(unit), name));
  const one = ticks.filter(({ x }) => x < Math.round(step));
  const times = Array.from({ length: Math.ceil(LENGTH / step) }, (_, at) => String(before ? -(at + 1) * by : at * by));
  const place = { times: "item", dp: before ? -step : step };
  const from = before ? -step : 0;
  const at = (index) => ({ ...place, plus: round(from + (index * step) / one.length + 0.5), floor: true });
  const tick = ({ height }, index) => {
    const part = twelfths(height + 1);
    return {
      name: "tick",
      source: "measured",
      style: { position: "absolute", left: at(index), top: 0, width: 1, height: height + 1, background: "$rulerLine", pixelSnapping: "none" },
      when: [{ if: ["has:rule-thickness"], style: { height: { times: "rule-thickness", dp: part / 12, plus: (-UNDER * part) / 12 } } }],
    };
  };
  return {
    name: before ? `${unit}-before` : unit,
    only: [...(before ? ["has:origin-offset"] : []), unit === DEFAULT ? `!variant:${others.join("|")}` : `variant:${unit}`],
    repeat: times.length,
    parts: [
      ...one.map(tick),
      {
        name: "number",
        source: "measured",
        texts: times,
        style: {
          position: "absolute", left: { ...place, plus: round(from + Math.floor(digit.x)) }, top: { times: "rule-thickness", dp: 1, plus: 4 - DEFAULTS["rule-thickness"] },
          whiteSpace: "nowrap", fontSize: 9, lineHeight: 12, color: "$label",
        },
      },
    ],
  };
}

export function ruler(facts) {
  const color = (token, probe) => facts.color(token, "ruler", probe, "color");
  const edge = facts.probe("ruler", "edge");
  const across = { position: "absolute", left: 0, right: 0 };
  const room = (name) => ({ times: name, dp: 1 });
  return {
    source: "ruler",
    defaults: DEFAULTS,
    open: [
      { if: ["has:vertical"], what: "A vertical ruler: its numbers are turned, and it counts from the end where its view begins" },
      { if: ["slot:markers"], what: "The room for markers grows with a picture that is higher than it" },
    ],
    root: {
      name: "ruler",
      source: "measured",
      style: { direction: "column", width: "fill", overflow: "hidden" },
      parts: [
        { name: "accessory", style: { width: "fill", minHeight: room("accessory-room"), direction: "column", alignItems: "stretch" }, parts: [{ name: "view", style: { direction: "column", alignItems: "stretch" }, slot: "accessory", stretch: true }] },
        { name: "markers", style: { position: "relative", width: "fill", height: room("marker-room") }, parts: [{ name: "marks", style: { position: "absolute", inset: 0 }, slot: "markers" }] },
        {
          name: "rule",
          source: "measured",
          style: { position: "relative", width: "fill", height: room("rule-thickness") },
          parts: [
            { name: "line", source: "measured", style: { ...across, top: 0, height: 1, background: color("rulerLine", "line") } },
            { name: "edge", source: "measured", style: { ...across, bottom: 0, height: edge.height, background: color("rulerEdge", "edge") } },
            { name: "scale", style: { position: "absolute", top: 0, left: room("origin-offset") }, parts: [false, true].flatMap((before) => Object.keys(UNITS).map((unit) => scale(facts, unit, before))) },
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
