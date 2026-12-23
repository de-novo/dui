// The glow at the edge of a scroller that a fling runs into (source model §9). The platform
// paints a slice of a large circle over the content. It is a node of its own at that edge: as
// long as the edge, cut to the slice, and it grows from the edge as the glow does.
import { opaque } from "./motion-colors.mjs";
import { curveOf } from "./motion-curves.mjs";
import { argumentsOf, gap, own } from "./motion-table.mjs";
import { transform } from "./motion-tracks.mjs";

// EdgeEffect of Android, whose numbers Flutter took over. Speeds are per second.
const SPEED = { least: 100, most: 10000 };
const OPACITY_PER_SPEED = 0.00006;
const RECEDE_MS = 600;
const sizeAt = (speed) => Math.min(0.025 + 7.5e-7 * speed * speed, 1);
const lengthAt = (speed) => 0.15 + 0.02 * speed;
/** How deep the slice is as a share of the circle's radius: its chord takes 30° to each side. */
const DEPTH = 1 - Math.sqrt(3) / 2;

const OPPOSITE = { top: "bottom", bottom: "top", left: "right", right: "left" };
const between = (value, low, high) => Math.min(Math.max(value, low), high);
const keyword = (value) => ({ kind: "keyword", value });
const number = (value) => ({ kind: "number", value });
const percent = (value) => ({ kind: "length", value: value * 100, unit: "percent" });
const pixels = (value) => ({ kind: "length", value, unit: "px" });

/** The side of the box that the fling ran into. The leading one is where scrolling starts. */
function sideOf({ glow }, values, side) {
  if (!glow.direction || !(side in glow.shown)) return own(OPPOSITE, side) ? side : gap("The side is not known", side);
  const towards = String(values[glow.direction]).replace(/^.*\./, "");
  const end = { down: "bottom", up: "top" }[towards] ?? towards;
  return own(OPPOSITE, end) ? (side === "leading" ? OPPOSITE[end] : end) : gap("A motion value is not known", glow.direction);
}

/** The node of the glow at its full size. In a container that is wider than high along the
 * edge, the platform makes the glow flatter by that ratio. */
function sliceOf({ side, radius, color, inset }) {
  const across = side === "left" || side === "right";
  const reach = radius * DEPTH;
  const [ahead, behind] = across ? ["x", "y"] : ["y", "x"];
  const isFar = side === "bottom" || side === "right";
  const radii = { [ahead]: 1 / DEPTH, [behind]: radius };
  const middle = { [ahead]: isFar ? 1 / DEPTH : 1 - 1 / DEPTH, [behind]: 0.5 };
  const share = (value) => ({ value: value * 100, unit: "percent" });
  const ellipse = { radiusX: share(radii.x), radiusY: share(radii.y), center: { x: { alignment: middle.x }, y: { alignment: middle.y } } };
  const style = {
    position: keyword("absolute"),
    [side]: pixels(inset),
    [across ? "top" : "left"]: pixels(0),
    // A length of its own: one that follows from two edges would shrink with the largest depth.
    [across ? "height" : "width"]: percent(1),
    aspectRatio: number(across ? reach : 1 / reach),
    [across ? "maxWidth" : "maxHeight"]: percent(reach),
    background: { kind: "color", value: color },
    clipShape: { kind: "clipShape", clips: [{ shape: { ellipse } }] },
    [across ? "transformOriginX" : "transformOriginY"]: percent(isFar ? 1 : 0),
    opacity: number(0),
  };
  return Object.entries(style).map(([property, value]) => ({ property, value }));
}

/** Android glows before version 12 (API level 31) and stretches the content since. */
function checkGlows({ before }, apiLevel) {
  if (before && apiLevel === undefined) gap("overscrollKind");
  if (before && apiLevel >= before) gap("edgeStretch");
}

/** The animations of the glow of a rule. `impact` is the `velocity` of the fling and the `side`
 * that it reached. The glow of a finger that pulls depends on its whole way. */
export function glowMotion(platform, rule, given, { impact, apiLevel, trigger = { kind: "gesture" } }) {
  const values = argumentsOf(rule, given);
  const { glow } = rule;
  checkGlows(glow, apiLevel);
  if (!impact) gap("The speed that the glow takes up is known only in playback");
  if (glow.shown && values[glow.shown[impact.side]] === false) return [];
  const side = sideOf(rule, values, impact.side);
  const speed = between(Math.abs(impact.velocity), SPEED.least, SPEED.most);
  const exact = lengthAt(speed);
  const length = glow.wholeMs ? Math.round(exact) : exact;
  const [least, most] = glow.opacity;
  const easing = curveOf(platform, glow.curve);
  const frames = (value) => [
    { offset: 0, value: value(0, least), easing },
    { offset: length / (length + RECEDE_MS), value: value(sizeAt(speed), between(speed * OPACITY_PER_SPEED, least, most)), easing },
    { offset: 1, value: value(0, 0) },
  ];
  const across = side === "left" || side === "right";
  const inset = values[glow.inset]?.[side] ?? 0;
  const part = { id: `glow-${side}`, place: "inside", style: sliceOf({ side, radius: glow.radius, color: opaque(values[glow.color], glow.color), inset }) };
  return [{
    trigger,
    part,
    timing: { durationMs: length + RECEDE_MS, fill: "none" },
    tracks: [
      { property: "transform", keyframes: frames((size) => transform({ scale: across ? { x: size, y: 1 } : { x: 1, y: size } })) },
      { property: "opacity", keyframes: frames((_, opacity) => number(opacity)) },
    ],
  }];
}
