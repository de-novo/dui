// Animation specs of the platforms as the `timing` of a model animation (source model §9).
// A result is `{ timing, frames }`: `frames` holds the values and curves a spec writes
// between the two ends.
import { curveOf, flipped } from "./motion-curves.mjs";
import { decayOf, flingOf } from "./motion-decay.mjs";
import { trackFrames } from "./motion-keys.mjs";
import { layerFrames } from "./motion-layers.mjs";
import { animatorState, besideTiming, drivenTiming, stillTiming, zoomTiming } from "./motion-running.mjs";
import { sampledTiming } from "./motion-samples.mjs";
import { settlingSpring, springOf } from "./motion-springs.mjs";
import { argumentsOf, gap, isNode, isRecord, listOf, motionTable, numberOf, own, ruleOf } from "./motion-table.mjs";

const UNITS = { ms: 1, s: 1000 };
const DURATION = { days: 864e5, hours: 36e5, minutes: 6e4, seconds: 1000, milliseconds: 1, microseconds: 0.001 };

// `0:0:0.3` in XAML: hours, minutes and seconds.
function timeSpan(text) {
  const parts = text.split(":").map(Number);
  if (parts.length !== 3 || !parts.every(Number.isFinite)) gap("The duration is not known", text);
  return (parts[0] * 3600 + parts[1] * 60 + parts[2]) * 1000;
}

/** A time of the source in milliseconds. */
export function milliseconds(platform, value, unit, what) {
  if (isNode(value) && value.type === "Duration")
    return Object.entries(value.arguments ?? {}).reduce((sum, [name, count]) => sum + count * (own(DURATION, name) ?? gap("The duration is not known", name)), 0);
  if (unit === "timeSpan" && typeof value === "string") return timeSpan(value);
  return numberOf(platform, value, what) * (UNITS[unit] ?? 1);
}

const clean = (record) => Object.fromEntries(Object.entries(record).filter(([, value]) => value !== undefined));
const some = (value) => (value ? value : undefined);
/** A curve of the model, which leaves out the straight line. */
export const curved = (easing) => (easing?.kind === "linear" ? undefined : easing);

/** The timing at another speed. A spring runs faster by its constants. */
function faster({ timing, frames }, speed) {
  if (!(speed > 0)) gap("A speed that is not positive has no timing in the model");
  const time = (value) => (value === undefined ? undefined : value / speed);
  const curve = (easing) => (easing ? fasterCurve(easing, speed) : undefined);
  const { delayMs, durationMs, easing, reverseEasing } = timing;
  return {
    timing: clean({ ...timing, delayMs: time(delayMs), durationMs: time(durationMs), easing: curve(easing), reverseEasing: curve(reverseEasing) }),
    frames: frames?.map((frame) => clean({ ...frame, easing: curve(frame.easing) })),
  };
}

function fasterCurve(easing, speed) {
  if (easing.kind === "spring") {
    const { stiffness, damping, velocity, stepMs } = easing;
    return clean({ ...easing, stiffness: stiffness * speed ** 2, damping: damping * speed, velocity: velocity && velocity * speed, stepMs: stepMs && stepMs / speed });
  }
  if (easing.kind === "decay") return { ...easing, rate: easing.rate * speed };
  const inner = ["easing", "first", "second"].filter((field) => easing[field]);
  return { ...easing, ...Object.fromEntries(inner.map((field) => [field, fasterCurve(easing[field], speed)])) };
}

/** The timing `count` times over. Every repetition waits for the delay again. */
function repeated({ timing, frames }, count, { alternate, mirrored, reversedDelay } = {}) {
  if (timing.iterations !== undefined) gap("nestedRepeat");
  if (timing.durationMs === undefined) gap("springLength");
  const delay = timing.delayMs ?? 0;
  if (delay && alternate && reversedDelay) gap("reversedDelay");
  if (delay && frames) gap("The delay before repeated keyframes has no place in the model");
  const total = delay + timing.durationMs;
  const easing = delay
    ? { kind: "interval", start: delay / total, end: 1, easing: timing.easing ?? { kind: "linear" } }
    : timing.easing;
  return {
    timing: clean({
      ...timing,
      delayMs: undefined,
      durationMs: total,
      iterations: count === Infinity ? "infinite" : count,
      direction: alternate ? "alternate" : undefined,
      easing,
      reverseEasing: alternate && mirrored && easing ? flipped(easing) : timing.reverseEasing,
    }),
    frames,
  };
}

// Compose, Android and Flutter name the mode; SwiftUI, UIKit and XAML have a switch.
function alternates(platform, rule, values) {
  if (rule.alternate && values[rule.alternate]) return true;
  const mode = rule.mode && values[rule.mode];
  return mode !== undefined && (motionTable(platform).reverse ?? []).includes(String(mode));
}

/** The number of times the way is run: Android counts the repeats after the first, and in
 * XAML the way there and back is one. */
function legs(platform, rule, values, alternate, durationMs) {
  const value = values[rule.count];
  if (rule.unit === "timeSpan" && typeof value === "string" && value.includes(":")) return timeSpan(value) / durationMs;
  const count = numberOf(platform, value === -1 ? "infinite" : value, rule.count);
  if (rule.counting === "again") return count + 1;
  return rule.counting === "cycles" && alternate ? count * 2 : count;
}

function base(platform, rule, values) {
  const time = (field) => (rule[field] && values[rule[field]] !== undefined ? milliseconds(platform, values[rule[field]], rule.unit, rule[field]) : undefined);
  return { delayMs: some(time("delay")), durationMs: time("duration") };
}

// UIKit lists the curve and the repeat switches in one option set.
function optionsOf(platform, rule, value) {
  const list = [value].flat().map((option) => String(option).replace(/^\./, ""));
  const flag = (name) => list.some((option) => option.split(".").at(-1) === name);
  const isCurve = (option) => ruleOf(platform, "curves", option) ?? ruleOf(platform, "curves", "UIView.AnimationOptions." + option);
  const curve = list.find(isCurve);
  const named = curve && (ruleOf(platform, "curves", curve) ? curve : "UIView.AnimationOptions." + curve);
  return { repeat: flag(rule.flags.repeat), alternate: flag(rule.flags.alternate), curve: named };
}

const FILLS = { "true,true": "both", "true,false": "forwards", "false,true": "backwards", "false,false": undefined };

// A property animator takes a spring in place of a curve. One with only a damping ratio
// fits the animator's duration; any other keeps the length of its own.
function animatorSpring(platform, rule, values, written, durationMs) {
  if (!rule.spring) return undefined;
  const parameters = isNode(written) ? written.arguments ?? {} : {};
  const ratio = values[rule.spring] ?? parameters[rule.spring];
  if (ratio !== undefined) return { kind: "spring", ...settlingSpring(durationMs / 1000, numberOf(platform, ratio, rule.spring)) };
  return isNode(written) && ruleOf(platform, "timings", written.type)?.kind === "spring" ? timingOf(platform, written).timing.easing : undefined;
}

const KINDS = {
  tween({ platform, rule, values }) {
    const { delayMs, durationMs } = base(platform, rule, values);
    if (durationMs === undefined) gap("noDuration");
    const spring = animatorSpring(platform, rule, values, values[rule.easing], durationMs);
    if (spring) return { timing: clean({ delayMs, easing: spring }) };
    const options = rule.flags && optionsOf(platform, rule, values[rule.easing]);
    const written = options ? (options.curve ?? rule.defaults[rule.easing]) : (values[rule.points] ?? values[rule.easing]);
    // A curve of the keyboard is a spring with a length of its own, whatever the application says.
    const whole = options && typeof written === "string" && ruleOf(platform, "curves", written)?.timing;
    if (whole) return { timing: clean({ ...timingOf(platform, whole).timing, delayMs }) };
    const easing = written === undefined ? undefined : curved(curveOf(platform, written));
    const result = { timing: clean({ delayMs, durationMs, easing }) };
    if (rule.fill) result.timing.fill = FILLS[[rule.fill.after, rule.fill.before].map((name) => values[name] === true || values[name] === "true").join()];
    if (rule.paused && values[rule.paused]) result.timing.paused = true;
    const alternate = options ? options.alternate : alternates(platform, rule, values);
    const count = options ? (options.repeat ? Infinity : 1) : rule.count ? legs(platform, rule, values, alternate, durationMs) : 1;
    if (count === 1) return result;
    const { delayMs: once, ...timing } = result.timing;
    const again = repeated({ timing }, count, { alternate, mirrored: rule.mirrored });
    return { timing: clean({ delayMs: once, ...again.timing }) };
  },
  spring({ platform, rule, values }) {
    const { delayMs } = base(platform, { ...rule, duration: undefined }, values);
    const seconds = (UNITS[rule.unit] ?? 1000) / 1000;
    const inner = values[rule.nested];
    if (inner === undefined) return { timing: clean({ delayMs, easing: springOf(platform, rule, values, seconds) }) };
    // A `Spring` value has only the constants; how it moves is up to the animation.
    const { mass, stiffness, damping } = timingOf(platform, inner).timing.easing;
    const velocity = values[rule.velocity] || undefined;
    return { timing: { easing: clean({ kind: "spring", mass, stiffness, damping, velocity, ...rule.fixed }) } };
  },
  keyframes({ platform, rule, values }) {
    const easing = rule.easing && curved(curveOf(platform, values[rule.easing]));
    const timing = clean({ ...base(platform, rule, values), easing });
    return clean({ timing, frames: framesOf(platform, values[rule.frames], rule.framesUnit, timing.durationMs), smooth: rule.smooth });
  },
  running(call) {
    const { timing } = KINDS.tween(call);
    return { timing: animatorState(call.platform, call.values, timing, timingOf) ?? timing };
  },
  driven: (call) => drivenTiming(call, timingOf),
  beside: (call) => besideTiming(call, timingOf),
  still: stillTiming,
  zoomed: (call) => zoomTiming(call, { easing: curveOf(call.platform, call.rule.easing) }),
  samples: (call) => sampledTiming(call, UNITS[call.rule.unit]),
  decay: decayOf,
  fling: (call) => flingOf(call, curveOf(call.platform, call.rule.easing)),
  segments: segmentsOf,
  weights: weightsOf,
  repeat({ platform, rule, values }) {
    const alternate = alternates(platform, rule, values);
    const inner = timingOf(platform, values[rule.of]);
    const { offsetMillis = 0, offsetType = "Delay" } = values[rule.offset] ?? {};
    const again = repeated(inner, legs(platform, rule, values, alternate), { alternate, mirrored: !!inner.mirrored, reversedDelay: rule.reversedDelay });
    const forward = String(offsetType).endsWith("FastForward");
    if (offsetMillis) again.timing.delayMs = forward ? -offsetMillis : offsetMillis;
    return again;
  },
  delay({ platform, rule, values }) {
    const inner = timingOf(platform, values[rule.of]);
    const wait = milliseconds(platform, values[rule.by], rule.unit, rule.by);
    return { ...inner, timing: { ...inner.timing, delayMs: (inner.timing.delayMs ?? 0) + wait } };
  },
  speed({ platform, rule, values }) {
    const inner = timingOf(platform, values[rule.of]);
    return { ...inner, ...faster(inner, numberOf(platform, values[rule.by], rule.by)) };
  },
  layer: layerOf,
};

/** The values between the two ends. `ms` frames stand at a time, `spans` take a part of the
 * duration, and an `atFraction` is a share of it. */
function framesOf(platform, list, unit, durationMs) {
  if (!Array.isArray(list)) gap("The keyframes are not known");
  const offsetOf = ({ at, atFraction }) => atFraction ?? at / durationMs;
  const frames = list.flatMap((frame) => {
    const easing = frame.using === undefined ? undefined : curved(curveOf(platform, frame.using));
    if (unit !== "spans") return clean({ offset: offsetOf(frame), value: frame.value, easing });
    const { relativeStartTime: start, relativeDuration: length } = frame;
    return [clean({ offset: start, previous: true }), clean({ offset: start + length, value: frame.value })];
  });
  if (frames.some(({ offset }) => !(offset >= 0 && offset <= 1))) gap("A keyframe lies outside the duration");
  return frames.sort((a, b) => a.offset - b.offset);
}

/** Keyframes that each say how long they take. */
function segmentsOf({ platform, rule, values }) {
  const list = listOf(values, rule.segments);
  if (rule.steps && list.some(({ type }) => own(rule.types, type) === undefined)) return trackFrames(platform, rule, list, values[rule.initial], { milliseconds, timingOf });
  const steps = list.map(({ type, arguments: given = {} }) => {
    const curve = own(rule.types, type) ?? gap("The keyframe kind is not known", type);
    if (isRecord(curve) && curve.open) gap(curve.open, type);
    const jump = curve === "jump";
    const length = jump ? 0 : milliseconds(platform, given[rule.duration], rule.unit, rule.duration);
    return { jump, length, value: given[rule.value], easing: jump ? undefined : curved(curveOf(platform, given[rule.easing] ?? curve)) };
  });
  const durationMs = steps.reduce((sum, { length }) => sum + length, 0);
  if (!durationMs) gap("noDuration");
  const frames = [{ offset: 0 }];
  let time = 0;
  for (const { length, value, easing } of steps) {
    if (easing) frames.at(-1).easing = easing;
    time += length;
    frames.push({ offset: time / durationMs, value });
  }
  return { timing: { durationMs }, frames };
}

/** Tweens one after another, each with a share of the duration by its weight. */
function weightsOf({ platform, rule, values }) {
  const timing = clean({ ...base(platform, rule, values), easing: curved(curveOf(platform, values[rule.easing])) });
  const items = listOf(values, rule.items);
  const total = items.reduce((sum, { weight }) => sum + weight, 0);
  let done = 0;
  const frames = items.flatMap(({ tween: { begin, end = begin, curve = "linear" }, weight }) => {
    const start = done;
    done += weight;
    return [clean({ offset: start / total, value: begin, easing: curved(curveOf(platform, curve)) }), { offset: done / total, value: end }];
  });
  return { timing, frames };
}

const FILL_MODES = { removed: undefined, forwards: "forwards", backwards: "backwards", both: "both" };

/** Core Animation: a layer's own clock with a begin time, a speed and a repeat count that
 * counts the way there and back as one. */
function layerOf({ platform, rule, values }) {
  const number = (name) => numberOf(platform, values[name], name);
  const [begin, offset] = [number("beginTime"), number("timeOffset")];
  if (begin && offset) gap("beginOffset");
  const { durationMs } = base(platform, rule, values);
  const spring = rule.spring && springOf(platform, rule.spring, values, 1);
  const along = rule.along && values[rule.along];
  const { frames, smooth } = rule.values && !along ? layerFrames(platform, rule, values) : {};
  const easing = spring ?? ((frames || along) && values.timingFunction === undefined ? undefined : curved(curveOf(platform, values[rule.easing])));
  const alternate = values.autoreverses === true;
  const length = durationMs * (alternate ? 2 : 1);
  const count = number("repeatDuration") ? (number("repeatDuration") * 1000) / length : number("repeatCount") || 1;
  const once = { timing: clean({ durationMs, easing }), frames };
  const again = count === 1 && !alternate ? once : repeated(once, count * (alternate ? 2 : 1), { alternate });
  const run = faster(again, number("speed"));
  const mode = String(values.fillMode).replace(/^.*\./, "");
  if (!Object.hasOwn(FILL_MODES, mode)) gap("The fill mode is not known", mode);
  const delayMs = some(begin * 1000 - (offset * 1000) / number("speed"));
  const [additive, cumulative] = [rule.additive, rule.cumulative].map((name) => values[name] === true);
  return clean({ ...run, timing: clean({ ...run.timing, delayMs, fill: FILL_MODES[mode] ?? "none" }), makes: values[rule.makes], smooth, additive, cumulative, along: along && { path: along, ...alongArguments(rule, values) } });
}

function alongArguments(rule, values) {
  if (values[rule.curves]) gap("A curve for each part of a path has no form in the model");
  return { times: values[rule.times], paced: String(values[rule.mode]).endsWith("aced"), rotationMode: values[rule.rotation] };
}

/** The timing of the way back. A controller that runs backwards reads its curve from the end
 * to the start, so the way from the end is the curve turned around. */
export function timingBack(platform, spec) {
  const rule = ruleOf(platform, "timings", spec.type);
  const values = argumentsOf(rule, spec.arguments);
  const { duration, easing } = rule.back;
  const back = values[easing] ?? values[rule.easing];
  const way = { [rule.duration]: values[duration] ?? values[rule.duration], [rule.easing]: "linear" };
  const { timing } = timingOf(platform, { type: spec.type, arguments: way });
  return { timing: clean({ ...timing, easing: curved(flipped(curveOf(platform, back))) }) };
}

/** Whether a spec has a way back of its own. */
export const hasWayBack = (platform, spec) => isNode(spec) && !!ruleOf(platform, "timings", spec.type)?.back;

/** The timing of a change in the direction it runs. */
export function changeTiming(platform, spec, backwards) {
  if (!hasWayBack(platform, spec)) return timingOf(platform, spec);
  if (backwards === undefined) gap("direction");
  return backwards ? timingBack(platform, spec) : timingOf(platform, spec);
}

/** The timing of a spec: a name such as `default`, or a call with its arguments. */
export function timingOf(platform, spec) {
  if (isRecord(spec) && spec.open) gap(spec.open);
  const name = isNode(spec) ? spec.type : spec;
  if (typeof name !== "string") gap("The animation is not known");
  const rule = ruleOf(platform, "timings", name.replace(/^\./, ""));
  if (!rule) gap("The animation is not known", name);
  if (typeof rule.open === "string") gap(rule.open, name);
  const values = argumentsOf(rule, spec.arguments);
  const result = KINDS[rule.kind]({ platform, rule, values });
  return { ...result, ...(rule.mirrored ? { mirrored: true } : {}), ...(rule.path ? { path: values[rule.path] } : {}) };
}
