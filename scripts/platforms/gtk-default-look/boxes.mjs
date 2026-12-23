// The boxes of GTK's own theme: an edge of one point, a fill graded from top to bottom, one
// line of shadow below, and a ring that lies on the edge while the control has the focus.
export const EDGE = 1;
export const SHADOW = "0px 1px 0px 0px #00000011";
export const NONE = "none";

/// A fill of one color.
export const flat = (color) => ({ background: color, fillLayers: { kind: "fillLayers", layers: [] } });

/// A graded fill: `name` at the top, and its last point ends in a color of its own.
export const graded = (name) => ({
  background: `$${name}Low`,
  fillLayers: {
    kind: "fillLayers",
    layers: [{
      paint: {
        kind: "linearGradient",
        angle: 180,
        stops: [{ color: `$${name}` }, { color: `$${name}Low`, start: { sum: [{ value: 100, unit: "percent" }, { value: -1, unit: "dp" }] } }, { color: `$${name}End` }],
      },
    }],
  },
});

/// The style of a fill by its word: graded when the theme has an end for it.
export const fillOf = (facts, fill) => (facts.colors[`${fill.slice(1)}End`] ? graded(fill.slice(1)) : flat(fill));

/// The style of a box that the facts show with this edge, fill and line below it. The first and
/// the last pixels of a `round` box mix with its edge, so its fill is compared in the middle.
export function box(facts, id, { edge, fill, below = SHADOW, at, inactive = false, round = false }) {
  const paint = below === NONE ? "#00000000" : below.split(" ").at(-1);
  facts.box(id, { edge, fill: round ? undefined : fill, at, ...(inactive ? {} : { below: paint }) }, { inactive });
  return { ...fillOf(facts, fill), borderColor: edge, boxShadow: below };
}

/// The ring of a focused control: it covers the edge and one point of the fill.
const RING = 2;
export const ring = (color, radius, conditions = ["focused"], more = {}) => ({
  name: "ring",
  only: conditions,
  style: { inset: -EDGE, border: RING, borderColor: color, borderRadius: radius, ...more },
});
/// The same ring on a control without an edge.
export const innerRing = (facts, id = "button-flat-focused") => ({ boxShadow: `inset 0px 0px 0px ${RING}px ${facts.paint(id, "ring", "$ring")}` });

export const disabled = { if: ["disabled"], style: { color: "$dimText" } };
