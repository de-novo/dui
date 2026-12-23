// A veil: one color that a transition lays over or under the content of a screen. The platform
// paints it itself, so it is a node beside the ones of the application, with one track.
import { faded } from "./motion-colors.mjs";
import { gap, own } from "./motion-table.mjs";

const EDGES = ["top", "right", "bottom", "left"];

/** The style of a node that covers the box it is laid out in. */
export const COVERING = [
  { property: "position", value: { kind: "keyword", value: "absolute" } },
  ...EDGES.map((property) => ({ property, value: { kind: "length", value: 0, unit: "px" } })),
];

/** Where the node goes: `inside` the target as its last node, or `before` or `after` it. */
const PLACES = ["inside", "before", "after"];

function placeOf({ place = "inside", places }, values) {
  if (!places) return place;
  return own(places.names, String(values[places.of])) ?? gap("A motion value is not known", places.of);
}

/** The argument with the color, or the one that chooses among the colors of the platform. */
function colorOf({ veil }, values) {
  if (typeof veil === "string") return values[veil];
  return own(veil.names, String(values[veil.of])) ?? gap("A motion value is not known", veil.of);
}

/** The color comes or goes in one phase of the transition, with `shares` of its opacity. */
export function veilEffect(rule, values, phase) {
  const place = placeOf(rule, values);
  if (!PLACES.includes(place)) gap("The motion table has an unknown place", place);
  const shares = rule.shares ?? (phase === "enter" ? [1, 0] : [0, 1]);
  const color = colorOf(rule, values);
  const keyframes = shares.map((share, offset) => ({ offset, value: { kind: "color", value: faded(color, share, "color") } }));
  return {
    part: { id: `veil-${place}`, place, style: COVERING },
    ...(rule.fill ? { fill: rule.fill } : {}),
    tracks: [{ property: "background", keyframes }],
  };
}
