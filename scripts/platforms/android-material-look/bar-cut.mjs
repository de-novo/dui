import { android } from "../../../adapters/native-map/rust.mts";
// The bar below a page that paints its own shadow, and the cut it has for a floating button. The
// outline is that of `BottomAppBarTopEdgeTreatment`: an arc around the button, or two with a
// line between them for a button with corners, and a small arc on each side up to the edge.
// https://github.com/material-components/material-components-android/blob/1.14.0/lib/java/com/google/android/material/bottomappbar/BottomAppBarTopEdgeTreatment.java
const { rule } = android.material;

const round = (value) => Math.round(value * 1000) / 1000;
/// Half the width of the piece of the bar that holds the cut.
const HALF = 48;
/// With `fabAlignmentMode="end"` the middle of the button is this far from the end of the bar.
const FROM_END = 60;
const BUTTON = "slot:floating-button";

/// The cut for a button of `size` with `room` around it: the radius of its arcs, half the line
/// between them, and where the small arcs of `edge` begin and end. `lift` is how far the middle
/// of the button stands above the edge of the bar.
export function cutFor({ size, corner = size / 2, room, edge, lift = 0 }) {
  const radius = corner + room;
  const line = size / 2 - corner;
  const across = Math.sqrt((radius + edge) ** 2 - edge ** 2);
  const [side, down] = [across * (1 - edge / (radius + edge)), (edge * radius) / (radius + edge)];
  return { radius, line, edge, start: line + across, meet: { side: line + side, down }, top: -lift - size / 2, size };
}

/// The top of the bar with the cut, as a picture that is as high as the cut is deep.
export function cutGlyph({ radius, line, edge, start, meet }) {
  const at = (x, y) => `${round(HALF + x)} ${round(y)}`;
  const small = (x, y) => `A${edge} ${edge} 0 0 1 ${at(x, y)}`;
  const large = (x, y) => `A${radius} ${radius} 0 0 0 ${at(x, y)}`;
  return {
    viewBox: `0 0 ${2 * HALF} ${radius}`,
    d: `M0 0H${round(HALF - start)}${small(-meet.side, meet.down)}${large(-line, radius)}H${HALF + line}${large(meet.side, meet.down)}${small(start, 0)}H${2 * HALF}V${radius}H0Z`,
    source: "drawn",
  };
}

/// `shift` from the middle of the button, which stands in the middle of the bar or at its end.
const fromMiddle = (shift) => ({ percent: 50, dp: round(shift) });
const atEnd = (shift) => ({ percent: 100, dp: round(shift - FROM_END) });
const END = ["is:button-end=1"];
/// The room before the actions, which stand at the start of the bar when the button is at its end.
export const beforeActions = (only) => ({ name: "space", only: [...only, `!${END[0]}`], style: { grow: 1 } });
/// A part whose sides follow the middle of the button; `sides` gives how far they are from it.
function following(one, sides) {
  const style = (from) => Object.fromEntries(Object.entries(sides).map(([side, shift]) => [side, from(shift)]));
  return { ...one, style: { ...one.style, ...style(fromMiddle) }, when: [...(one.when ?? []), rule(END, style(atEnd))] };
}

/// The library's own shadow is black, `down` lower than the bar and fainter over `reach`.
const SHADE = [["#00000044", 0], ["#00000014", 0.5], ["#00000000", 1]];
const stopsOf = (place) =>
  SHADE.map(([color, share]) => ({ color, start: { value: round(100 * place(share)), unit: "percent" } }));
const painted = (style, paint) => ({
  name: "shade",
  style: { position: "absolute", ...style, fillLayers: { kind: "fillLayers", layers: [{ paint }] } },
});
const strip = (angle, style) =>
  painted(style, { kind: "linearGradient", angle, stops: stopsOf((share) => share) });
/// A piece of a disc of `radius` around the corner `x`, `y` of its box.
const disc = (style, [x, y], radius, stops) =>
  painted(style, {
    kind: "radialGradient",
    shape: "circle",
    extent: "farthestSide",
    radius: { x: { value: radius, unit: "dp" }, y: { value: radius, unit: "dp" } },
    center: { x: { alignment: x }, y: { alignment: y } },
    stops,
  });

/// The shadow around the cut: outside the small arcs, and inside the large ones.
function cutShadow({ reach, down }, { radius, line, edge, start, meet }) {
  const out = edge + reach;
  const outside = stopsOf((share) => (edge + share * reach) / out);
  const inside = stopsOf((share) => (radius - share * reach) / radius).toReversed();
  const above = (side) => ({
    name: "clip",
    style: { position: "absolute", top: down - reach, height: reach + meet.down, width: out, overflow: "hidden", [side]: round(HALF - start) },
    parts: [disc({ top: 0, left: 0, square: out }, [side === "left" ? 0 : 1, 1], out, outside)],
  });
  const below = (side) => ({
    name: "clip",
    style: { position: "absolute", top: down + meet.down, height: radius - meet.down, width: radius, overflow: "hidden", [side]: HALF - line - radius },
    parts: [disc({ top: -meet.down, left: 0, square: radius }, [side === "left" ? 1 : 0, 0], radius, inside)],
  });
  const flat = strip(0, { left: HALF - line, right: HALF - line, top: down + radius - reach, height: reach });
  const around = { name: "cut", only: [BUTTON], style: { position: "absolute", top: 0, bottom: 0, width: 2 * HALF } };
  const parts = [...["left", "right"].flatMap((side) => [above(side), below(side)]), ...(line ? [flat] : [])];
  return following({ ...around, parts }, { left: -HALF });
}

/// The shadow of the bar, the same on all sides, and around its cut.
export function barShadow(shadow, cut, only) {
  const { reach, down } = shadow;
  const [above, below] = [
    { top: down - reach, height: reach },
    { bottom: -down - reach, height: reach },
  ];
  const upright = { width: reach, top: down, bottom: -down };
  const corner = (style, x, y) => disc({ ...style, width: reach }, [x, y], reach, stopsOf((share) => share));
  const over = strip(0, { left: 0, right: 0, ...above });
  const beside = strip(0, above);
  return {
    name: "shadow",
    only,
    style: { inset: 0 },
    parts: [
      { ...over, only: [`!${BUTTON}`] },
      following({ ...beside, only: [BUTTON], style: { ...beside.style, left: 0 } }, { width: -cut.start }),
      following({ ...beside, only: [BUTTON], style: { ...beside.style, right: 0 } }, { left: cut.start }),
      cutShadow(shadow, cut),
      strip(180, { left: 0, right: 0, ...below }),
      strip(270, { left: -reach, ...upright }),
      strip(90, { right: -reach, ...upright }),
      corner({ left: -reach, ...above }, 1, 1),
      corner({ right: -reach, ...above }, 0, 1),
      corner({ left: -reach, ...below }, 1, 0),
      corner({ right: -reach, ...below }, 0, 0),
      {
        name: "shade",
        style: { position: "absolute", left: 0, right: 0, bottom: -down, height: down, background: SHADE[0][0] },
      },
    ],
  };
}

/// The ground of the bar in `paint`, whole or in pieces around the cut that `glyph` draws.
/// `others` are the colors of its other forms, by their conditions.
export function barGround(paint, others, { radius }, glyph, only) {
  const filled = (one, property) => ({
    ...one,
    style: { ...one.style, [property]: paint },
    when: others.map(([when, color]) => rule(when, { [property]: color })),
  });
  const piece = (style) => filled({ name: "piece", style: { position: "absolute", top: 0, bottom: 0, ...style } }, "background");
  const middle = {
    name: "piece",
    style: { position: "absolute", top: 0, bottom: 0, width: 2 * HALF },
    parts: [
      filled({ name: "cut", style: { position: "absolute", top: 0, left: 0, width: 2 * HALF, height: radius }, glyph }, "color"),
      piece({ left: 0, right: 0, top: radius }),
    ],
  };
  return [
    filled({ name: "ground", only: [...only, `!${BUTTON}`], style: { inset: 0 } }, "background"),
    {
      name: "ground",
      only: [...only, BUTTON],
      style: { inset: 0 },
      parts: [
        following(piece({ left: 0 }), { width: -HALF }),
        following(middle, { left: -HALF }),
        following(piece({ right: 0 }), { left: HALF }),
      ],
    },
  ];
}

/// The button in the cut.
export const buttonInCut = ({ size, top }, only) =>
  following({ name: "floating-button", only: [...only, BUTTON], style: { position: "absolute", top }, slot: "floating-button" }, { left: -size / 2 });
