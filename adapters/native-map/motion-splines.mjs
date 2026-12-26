// Smooth curves through given points as the Bézier curves of the model (source model §9).
import { gap, motion } from "./motion-table.mjs";

const point = ({ offset, value }) => [offset, value];

// Preserve host fields and reference identity for an unchanged frame.
function restore(from, [first, ...extra]) {
  return [first.easing ? { ...from, easing: first.easing } : from, ...extra];
}

export function cubicSegment(from, to, speeds) {
  return restore(from, motion({ solve: "segment" }, { from: point(from), to: point(to), speeds }));
}

/** Keyframes joined by one smooth curve: each segment gets the easing that has its slopes.
 * `weights` are those of a Kochanek-Bartels spline; without them the curve never overshoots. */
export function smoothFrames(all, weights) {
  const frames = all.filter(({ offset, value }, index) => index === 0 || offset !== all[index - 1].offset || value !== all[index - 1].value);
  if (!frames.every(({ value }) => Number.isFinite(value))) gap("A smooth curve through keyframes needs numbers at all of them");
  if (frames.some(({ easing }) => easing)) gap("A curve of its own inside a smooth curve through keyframes has no form in the model");
  const segments = motion({ solve: "smooth" }, { points: frames.map(point), weights });
  return [...segments.flatMap((part, index) => restore(frames[index], part)), frames.at(-1)];
}

/** Keyframes at offsets that keep the speed the same, as far as numbers or points are apart. */
export function pacedFrames(frames) {
  const coordinates = ({ value }) => (typeof value === "number" ? [value] : Array.isArray(value) ? value : Object.values(value ?? {}));
  const all = frames.map(coordinates);
  if (!all.every((point) => point.length === all[0].length && point.length > 0 && point.every(Number.isFinite))) gap("The distance between keyframes is known for numbers and points only");
  let way = 0;
  const ways = all.map((point, index) => (way += index ? Math.hypot(...point.map((value, axis) => value - all[index - 1][axis])) : 0));
  return way ? frames.map((frame, index) => ({ ...frame, offset: ways[index] / way })) : frames;
}
