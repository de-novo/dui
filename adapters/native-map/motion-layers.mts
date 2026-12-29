type Data = Record<string, any>;
import { clock } from "./rust.mts";
// What Core Animation does with the values of an animation besides running through them: adds
// them to those of the layer, builds one repetition on the one before, follows a path, and runs
// several animations by the clock of a group (measured with scripts/platforms/uikit-motion-host).
import { curveOf, flipped } from "./motion-solvers.mts";
import { pacedFrames } from "./motion-outlines.mts";
import { gap, prepare } from "./motion-table.mts";

const amounts = (frames: any[]) => frames.map(({ value }: Data) => ({ value }));
const moved = (frames: any[], values: Data) =>
  frames.map((frame: any, i: number) =>
    values[i] === null ? frame : { ...frame, value: values[i] },
  );

/** The input whose values are the numbers of an animation. A value function (`makes`) turns numbers
 * into a transform: those of `CAValueFunctionName.scaleX` are the values of `transform.scaleX`. */
export function madeInput({ input }: Data, { makes }: Data) {
  if (makes === undefined) return input;
  if (input !== "transform") gap("A value function makes values of a transform only", input);
  return `transform.${String(makes).replace(/^.*\./, "")}`;
}

/** Places in the parent as distances from `place`, where layout puts the node by itself. An
 * additive value is a distance already. */
export function placed(frames: any[], { place, axis, additive }: Data) {
  if (additive) return frames;
  const values = prepare("placed", { frames: amounts(frames), place, axis });
  return moved(frames, values);
}

export function added(frames: any[], rule: Data) {
  const scale = rule?.part === "scale";
  const inputs = scale
    ? amounts(frames)
    : frames.map(({ value }: Data) => ({ value: value === undefined ? undefined : true }));
  const values = prepare("added", { frames: inputs, scale });
  return values ? moved(frames, values) : frames;
}

/** The curve of a whole iteration on its keyframes. */
function eased(frames: any[], easing: any) {
  if (!easing) return frames;
  if (easing.kind === "spring") gap("A spring inside other repetitions has no length of its own");
  if (frames.length !== 2 || frames[0].easing)
    gap("A curve over keyframes that have curves of their own has no form in the model");
  return [{ ...frames[0], easing }, frames[1]];
}

// The plan refers to the original values and curves by index. Only a
// cumulative repetition needs the amounts themselves.
function repeated(timing: any, frames: any[], group?: Data) {
  const { delayMs, durationMs, iterations, fill, direction, easing } = timing;
  const source = eased(frames, easing);
  const plan = prepare(group ? "group" : "pile", {
    timing: { delayMs, durationMs, iterations, fill },
    alternate: !!direction,
    total: group?.durationMs,
    frames: source.map(({ offset, value }: Data) => (group ? { offset } : { offset, value })),
  });
  if (!plan) return { timing, frames };
  const flippedCurves = new Map();
  const expanded = plan.frames.map(({ index, offset, back, held, value }: Data) => {
    const frame = source[index];
    if (held !== undefined) return { offset, ...(held ? { value: frame.value } : {}) };
    if (!back) return group ? { ...frame, offset } : { ...frame, offset, value };
    const curve = source[index - 1]?.easing;
    if (curve && !flippedCurves.has(index)) flippedCurves.set(index, flipped(curve));
    return {
      offset,
      value: group ? frame.value : value,
      ...(curve ? { easing: flippedCurves.get(index) } : {}),
    };
  });
  if (group) return { timing: group, frames: expanded };
  const {
    iterations: _runs,
    durationMs: _duration,
    easing: _curve,
    direction: _direction,
    reverseEasing: _reverse,
    ...rest
  } = timing;
  return { timing: { ...rest, ...plan.timing }, frames: expanded };
}

export function piledUp({ timing, frames }: Data) {
  return repeated(timing, frames);
}

/** The timing and keyframes of a child of a group, both on the clock of the group. */
export function grouped({ timing, frames }: Data, group: Data) {
  const { delayMs: begin = 0, iterations = 1, durationMs, easing, direction, fill: _fill } = timing;
  if (!begin && iterations === 1 && !direction && durationMs === group.durationMs)
    return {
      timing: {
        ...group,
        ...(easing
          ? {
              easing: group.easing
                ? gap(
                    "A curve over keyframes that have curves of their own has no form in the model",
                  )
                : easing,
            }
          : {}),
      },
      frames,
    };
  if (group.easing)
    gap("A curve over keyframes that have curves of their own has no form in the model");
  return repeated(timing, frames, group);
}

const curved = (easing: any) => (easing.kind === "linear" ? {} : { easing });
const HOLD = { kind: "steps", count: 1, position: "jumpEnd" };

/** The keyframes of a layer animation, and `weights` where a spline joins them. */
export function layerFrames(platform: string, rule: Data, values: Data) {
  const list = values[rule.values];
  if (!Array.isArray(list)) gap("The keyframes are not known");
  const mode = String(values[rule.mode]).replace(/^.*\./, "");
  if (!MODES.includes(mode)) gap("The calculation mode has no form in the model", mode);

  const times = values[rule.times];
  // A paced animation that has times runs by them.
  const paced = mode.toLowerCase().endsWith("paced") && !times;
  const curves = mode === "paced" ? undefined : values[rule.curves];
  const easingOf = (index: number) =>
    mode === "discrete" ? { easing: HOLD } : curved(curveOf(platform, curves?.[index] ?? "linear"));
  const frames = list.map((value: any, index: number) => ({
    offset: times?.[index] ?? clock.layer_offset(index, list.length, mode === "discrete"),
    value,
    ...(index < list.length - 1 ? easingOf(index) : {}),
  }));
  if (mode === "discrete" && frames.at(-1)!.offset < 1)
    frames.push({ offset: 1, value: list.at(-1) });
  const [tension, continuity, bias] = rule.weights.map((name: string) => values[name]);
  return {
    frames: paced ? pacedFrames(frames) : frames,
    ...(mode.startsWith("cubic") ? { smooth: { tension, continuity, bias } } : {}),
  };
}
const MODES = ["linear", "discrete", "paced", "cubic", "cubicPaced"];
