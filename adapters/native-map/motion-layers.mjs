// What Core Animation does with the values of an animation besides running through them: adds
// them to those of the layer, builds one repetition on the one before, follows a path, and runs
// several animations by the clock of a group (measured with scripts/platforms/uikit-motion-host).
import { curveOf, flipped } from "./motion-curves.mjs";
import { pacedFrames } from "./motion-splines.mjs";
import { gap, isRecord } from "./motion-table.mjs";

const combined = (value, other, join) => {
  if (value === undefined || other === undefined) gap("The value is added to one that only the running application has");
  if (typeof value === "number" && typeof other === "number") return join(value, other);
  if (!isRecord(value) || !isRecord(other)) return gap("Only numbers and points add up");
  return Object.fromEntries(Object.entries(value).map(([name, part]) => [name, combined(part, other[name], join)]));
};
const sum = (value, other) => combined(value, other, (one, two) => one + two);
const times = (value, count) => combined(value, value, (one) => one * count);

/** The input whose values are the numbers of an animation. A value function (`makes`) turns numbers
 * into a transform: those of `CAValueFunctionName.scaleX` are the values of `transform.scaleX`. */
export function madeInput({ input }, { makes }) {
  if (makes === undefined) return input;
  if (input !== "transform") gap("A value function makes values of a transform only", input);
  return `transform.${String(makes).replace(/^.*\./, "")}`;
}

/** Places in the parent as distances from `place`, where layout puts the node by itself. An
 * additive value is a distance already. */
export function placed(frames, { place, axis, additive }) {
  if (additive) return frames;
  const less = (value, one) => (Number.isFinite(place?.[one]) ? value - place[one] : gap("absolutePlace"));
  const distance = (value) => (isRecord(value) ? { x: less(value.x, "x"), y: less(value.y, "y") } : less(value, axis));
  return frames.map((frame) => (frame.value === undefined ? frame : { ...frame, value: distance(frame.value) }));
}

/** Keyframes that write their values over those of the layer add to them instead. A scale of 1
 * and a scale of 0 more are the same. */
export function added(frames, rule) {
  if (frames.some(({ value }) => value === undefined)) gap("The value is added to one that only the running application has");
  if (rule?.part !== "scale") return frames;
  return frames.map((frame) => ({ ...frame, value: sum(frame.value, typeof frame.value === "number" ? 1 : { x: 1, y: 1 }) }));
}

/** The curve of a whole iteration on its keyframes. */
function eased(frames, easing) {
  if (!easing) return frames;
  if (easing.kind === "spring") gap("A spring inside other repetitions has no length of its own");
  if (frames.length !== 2 || frames[0].easing) gap("A curve over keyframes that have curves of their own has no form in the model");
  return [{ ...frames[0], easing }, frames[1]];
}

const backwards = (frames) =>
  frames.toReversed().map(({ offset, value }, index, all) => {
    const easing = frames[frames.length - 2 - index]?.easing;
    return { offset: 1 - offset, value, ...(easing && index < all.length - 1 ? { easing: flipped(easing) } : {}) };
  });

const squeezed = (frames, start, length) => frames.map((frame) => ({ ...frame, offset: start + frame.offset * length }));

/** The keyframes of one repetition, of the way there and back where the animation has both. */
function cycleOf({ easing, direction }, frames) {
  const way = eased(frames, easing);
  return direction ? { legs: 2, frames: [...squeezed(way, 0, 0.5), ...squeezed(backwards(way), 0.5, 0.5)] } : { legs: 1, frames: way };
}

/** Repetitions that each start from the last value of the one before, one after another. */
export function piledUp({ timing, frames }) {
  const { iterations = 1, durationMs, easing: _easing, direction: _direction, reverseEasing: _reverse, ...rest } = timing;
  const { legs, frames: cycle } = cycleOf(timing, frames);
  const last = cycle.at(-1).value;
  const [length, count] = [durationMs * legs, iterations === "infinite" ? Infinity : iterations / legs];
  if (count <= 1) return { timing, frames };
  if (count === Infinity) gap("The value grows with every repetition and never ends");
  const whole = Math.ceil(count);
  const all = Array.from({ length: whole }, (_, index) => squeezed(cycle, index / whole, 1 / whole).map((frame) => ({ ...frame, value: sum(frame.value, times(last, index)) })));
  return { timing: { ...rest, durationMs: length * whole, ...(count < whole ? { iterations: count / whole } : {}) }, frames: all.flat() };
}

/** An animation of a group in one run of the group, which lasts `durationMs`. */
function childFrames(timing, frames, durationMs) {
  const { delayMs: begin = 0, iterations = 1, fill = "none" } = timing;
  const { legs, frames: cycle } = cycleOf(timing, frames);
  const length = (timing.durationMs * legs) / durationMs;
  const start = begin / durationMs;
  const room = (1 - start) / length;
  const count = Math.min(iterations === "infinite" ? Infinity : iterations / legs, room);
  if (start < 0 || !Number.isInteger(Math.round(count * 1e6) / 1e6)) gap("The group cuts one of its animations in the middle");
  const whole = Math.round(count);
  const runs = Array.from({ length: whole }, (_, index) => squeezed(cycle, start + index * length, length)).flat();
  const [first, last] = [runs[0], runs.at(-1)];
  const rest = (offset, held, value) => ({ offset, ...(held ? { value } : {}) });
  const before = start > 0 ? [0, start].map((offset) => rest(offset, ["backwards", "both"].includes(fill), first.value)) : [];
  const after = last.offset < 1 - 1e-9 ? [last.offset, 1].map((offset) => rest(offset, ["forwards", "both"].includes(fill), last.value)) : [];
  return [...before, ...runs, ...after];
}

/** The timing and keyframes of a child of a group, both on the clock of the group. */
export function grouped({ timing, frames }, group) {
  const { delayMs: begin = 0, iterations = 1, durationMs, easing, direction, fill: _fill } = timing;
  if (!begin && iterations === 1 && !direction && durationMs === group.durationMs) return { timing: { ...group, ...(easing ? { easing: group.easing ? gap("A curve over keyframes that have curves of their own has no form in the model") : easing } : {}) }, frames };
  if (group.easing) gap("A curve over keyframes that have curves of their own has no form in the model");
  return { timing: group, frames: childFrames(timing, frames, group.durationMs) };
}

const curved = (easing) => (easing.kind === "linear" ? {} : { easing });
const HOLD = { kind: "steps", count: 1, position: "jumpEnd" };

/** The keyframes of a layer animation, and `weights` where a spline joins them. */
export function layerFrames(platform, rule, values) {
  const list = values[rule.values];
  if (!Array.isArray(list)) gap("The keyframes are not known");
  const mode = String(values[rule.mode]).replace(/^.*\./, "");
  if (!MODES.includes(mode)) gap("The calculation mode has no form in the model", mode);
  const steps = mode === "discrete" ? list.length : list.length - 1;
  const times = values[rule.times];
  // A paced animation that has times runs by them.
  const paced = mode.toLowerCase().endsWith("paced") && !times;
  const curves = mode === "paced" ? undefined : values[rule.curves];
  const easingOf = (index) => (mode === "discrete" ? { easing: HOLD } : curved(curveOf(platform, curves?.[index] ?? "linear")));
  const frames = list.map((value, index) => ({ offset: times?.[index] ?? index / steps, value, ...(index < list.length - 1 ? easingOf(index) : {}) }));
  if (mode === "discrete" && frames.at(-1).offset < 1) frames.push({ offset: 1, value: list.at(-1) });
  const [tension, continuity, bias] = rule.weights.map((name) => values[name]);
  return { frames: paced ? pacedFrames(frames) : frames, ...(mode.startsWith("cubic") ? { smooth: { tension, continuity, bias } } : {}) };
}
const MODES = ["linear", "discrete", "paced", "cubic", "cubicPaced"];
