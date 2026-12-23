// Elements that are drawn above their screen while they move over it.
import { gap, isNode, own } from "./motion-table.mjs";

const RELATIVE = ["topStart", "topEnd", "bottomEnd", "bottomStart"];
const PHYSICAL = ["topLeft", "topRight", "bottomRight", "bottomLeft"];
const SHAPES = { RoundedCornerShape: RELATIVE, AbsoluteRoundedCornerShape: PHYSICAL };
const nameOf = (value) => String(value).replace(/^.*\./, "");

/** The element painted over the screen as long as `timing` runs. */
export function raised(timing, order = 0) {
  const { fill: _, ...running } = timing;
  const held = (property, value) => ({ property, keyframes: [{ offset: 0, value }, { offset: 1, value }] });
  const tracks = [held("topLayer", { kind: "keyword", value: "painted" })];
  if (order) tracks.push(held("zIndex", { kind: "number", value: order }));
  return { trigger: { kind: "change" }, timing: running, tracks };
}

const radius = (corner) => {
  if (typeof corner === "number") return { value: corner, unit: "percent" };
  if (!Number.isFinite(corner?.value) || !["dp", "px", "percent"].includes(corner.unit)) gap("The shape of the cut is not known");
  return { value: corner.value, unit: corner.unit === "percent" ? "percent" : "px" };
};

/** The cut that the overlay makes: at the moving box by a shape, with its corners, or the one
 * of the shared element `cutBy` around it. */
export function overlayCut(cut, rtl, cutBy) {
  if (!isNode(cut)) return nameOf(cut) === "ParentClip" ? (cutBy ? { clipWithin: cutBy } : {}) : gap("The shape of the cut is not known", nameOf(cut));
  const { clipShape } = cut.arguments ?? {};
  const name = nameOf(clipShape?.shape ?? clipShape);
  if (name === "RectangleShape") return { clip: true };
  const names = name === "CircleShape" ? RELATIVE : (own(SHAPES, name) ?? gap("The shape of the cut is not known", name));
  const corners = name === "CircleShape" ? 50 : clipShape.corners;
  const radii = names.map((corner) => radius(typeof corners === "number" ? corners : corners?.[corner]));
  // The start is on the right where the text runs from there.
  const [first, second, third, fourth] = radii;
  return { clip: true, clipRadii: rtl && names === RELATIVE ? [second, first, fourth, third] : radii };
}
