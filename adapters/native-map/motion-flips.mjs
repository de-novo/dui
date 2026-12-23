// A flip: the content turns over around the middle of its box and shows its other side. The new
// content is on the back of the old one (measured with scripts/platforms/uikit-motion-host).
import { transform } from "./motion-tracks.mjs";
import { COVERING } from "./motion-veils.mjs";
import { faded } from "./motion-colors.mjs";
import { gap, own } from "./motion-table.mjs";

/** The axis it turns around and the way, by the side it comes from. */
const SIDES = { left: ["y", 1], right: ["y", -1], top: ["x", 1], bottom: ["x", -1] };
/** Places for a quarter turn. The edge in front goes along an arc, which straight lines between
 * these miss by less than a tenth of a point on a phone. */
const STEPS = 12;
const BLACK = "#000000";

const HIDE = { kind: "steps", count: 1, position: "jumpEnd" };

/** The half of the flip in which this content is seen: a quarter turn away, or the last one.
 * The turn begins `late`, a share of the whole. */
function quarter(phase, frame, late) {
  const all = Array.from({ length: STEPS + 1 }, (_, index) => index / STEPS);
  const at = (offset, share) => ({ offset: Math.min(offset + late, 1), value: frame(share) });
  if (phase === "enter") return [{ offset: 0, value: frame(1) }, ...all.map((share) => at(0.5 + share / 2, 1 - share))];
  const first = late ? [{ offset: 0, value: frame(0) }] : [];
  return [...first, ...all.map((share) => at(share / 2, share)), { offset: 1, value: frame(1) }];
}

/** The effects of one phase: the turn, and the shade that `rule.shade` lays over the content.
 * The edge in front stays in the plane of the screen. `rule.distance` is that of the eye, in
 * points or as `perSize` of width and height together. */
export function flipEffects(rule, phase, size) {
  const [axis, way] = own(SIDES, rule.flip) ?? gap("The side is not known", rule.flip);
  if (![size?.width, size?.height].every(Number.isFinite)) gap("The size of the element is not known");
  const distance = rule.distance.perSize ? rule.distance.perSize * (size.width + size.height) : rule.distance;
  const late = rule.late ?? 0;
  const half = (axis === "y" ? size.width : size.height) / 2;
  const sign = phase === "exit" ? way : -way;
  const px = (value) => ({ value, unit: "px" });
  const turn = (share) =>
    transform(
      { rotate3d: { x: axis === "x" ? 1 : 0, y: axis === "y" ? 1 : 0, z: 0, degrees: sign * share * 90 } },
      { translate: { x: px(0), y: px(0), z: px(-half * Math.sin((share * Math.PI) / 2)) } },
      { perspective: { distance: px(distance) } },
    );
  const shown = (offset, value, easing) => ({ offset, value: { kind: "number", value }, ...(easing ? { easing } : {}) });
  const seen = phase === "exit" ? [1, 0, 0] : [0, 1, 1];
  const turned = {
    tracks: [
      { property: "transform", part: "functions", keyframes: quarter(phase, turn, late).map((frame) => ({ ...frame, composition: "add" })) },
      { property: "opacity", keyframes: [shown(0, seen[0], HIDE), shown(0.5 + late, seen[1]), shown(1, seen[2])] },
    ],
  };
  if (!rule.shade) return [turned];
  const color = (share) => ({ kind: "color", value: faded(BLACK, share * rule.shade, "shade") });
  const shades = phase === "exit" ? [0, 1, 1] : [1, 1, 0];
  const veil = { property: "background", keyframes: shades.map((share, index) => ({ offset: index / 2, value: color(share) })) };
  return [turned, { part: { id: "veil-inside", place: "inside", style: COVERING }, tracks: [veil] }];
}
