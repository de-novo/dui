type Data = Record<string, any>;
import { clock } from "./rust.mts";
// Animation specs of the platforms as the `timing` of a model animation (source model §9).
// A result is `{ timing, frames }`: `frames` holds the values and curves a spec writes
// between the two ends.
import {
  curveOf,
  flipped,
  decayOf,
  flingOf,
  sampledTiming,
  settlingSpring,
  springOf,
} from "./motion-solvers.mts";
import { trackFrames } from "./motion-keys.mts";
import { layerFrames } from "./motion-layers.mts";
import {
  animatorState,
  besideTiming,
  drivenTiming,
  stillTiming,
  zoomTiming,
} from "./motion-running.mts";
import {
  argumentsOf,
  gap,
  isNode,
  isRecord,
  listOf,
  motion,
  motionTable,
  numberOf,
  own,
  prepare,
  ruleOf,
} from "./motion-table.mts";

const UNITS: Data = { ms: 1, s: 1000 };

export function milliseconds(platform: string, value: any, unit: string, what: string) {
  const n = motion("time", {
    platform,
    value: value === Infinity ? "infinite" : value,
    unit,
    what,
  });
  return n === "infinite" ? Infinity : n;
}

const clean = (record: Data): Data =>
  Object.fromEntries(Object.entries(record).filter(([, value]: any) => value !== undefined));
const some = (value: any) => (value ? value : undefined);
/** A curve of the model, which leaves out the straight line. */
export const curved = (easing: any) => (easing?.kind === "linear" ? undefined : easing);

// Frame values may be SDK objects. Only their clocks and easings change.
function faster({ timing, frames }: Data, speed: number) {
  const result = motion("faster", {
    timing,
    speed,
    curves: frames?.map((frame: any) => frame.easing),
  });
  return {
    timing: result.timing,
    frames: frames?.map((frame: any, i: number) =>
      clean({ ...frame, easing: result.curves[i] ?? undefined }),
    ),
  };
}

function repeated(
  { timing, frames }: Data,
  count: number,
  { alternate, mirrored, reversedDelay }: Data = {},
) {
  const clock = motion("repeat", {
    timing,
    count: count === Infinity ? "infinite" : count,
    alternate,
    mirrored,
    reversedDelay: !!reversedDelay,
    frames: !!frames,
  });
  return { timing: clock, frames };
}

// Compose, Android and Flutter name the mode; SwiftUI, UIKit and XAML have a switch.
function alternates(platform: string, rule: Data, values: Data) {
  if (rule.alternate && values[rule.alternate]) return true;
  const mode = rule.mode && values[rule.mode];
  return mode !== undefined && (motionTable(platform).reverse ?? []).includes(String(mode));
}

/** The number of times the way is run: Android counts the repeats after the first, and in
 * XAML the way there and back is one. */
function legs(platform: string, rule: Data, values: Data, alternate: boolean, durationMs = NaN) {
  const value = values[rule.count];
  if (rule.unit === "timeSpan" && typeof value === "string" && value.includes(":"))
    return milliseconds(platform, value, rule.unit, rule.count) / durationMs;
  const count = numberOf(platform, value === -1 ? "infinite" : value, rule.count);
  if (rule.counting === "again") return count + 1;
  return rule.counting === "cycles" && alternate ? count * 2 : count;
}

function base(platform: string, rule: Data, values: Data) {
  const time = (field: string) =>
    rule[field] && values[rule[field]] !== undefined
      ? milliseconds(platform, values[rule[field]], rule.unit, rule[field])
      : undefined;
  return { delayMs: some(time("delay")), durationMs: time("duration") };
}

// UIKit lists the curve and the repeat switches in one option set.
function optionsOf(platform: string, rule: Data, value: any) {
  const list = [value].flat().map((option: any) => String(option).replace(/^\./, ""));
  const flag = (name: string) => list.some((option: any) => option.split(".").at(-1) === name);
  const isCurve = (option: any) =>
    ruleOf(platform, "curves", option) ??
    ruleOf(platform, "curves", "UIView.AnimationOptions." + option);
  const curve = list.find(isCurve);
  const named =
    curve && (ruleOf(platform, "curves", curve) ? curve : "UIView.AnimationOptions." + curve);
  return { repeat: flag(rule.flags.repeat), alternate: flag(rule.flags.alternate), curve: named };
}

const FILLS: Data = {
  "true,true": "both",
  "true,false": "forwards",
  "false,true": "backwards",
  "false,false": undefined,
};

// A property animator takes a spring in place of a curve. One with only a damping ratio
// fits the animator's duration; any other keeps the length of its own.
function animatorSpring(
  platform: string,
  rule: Data,
  values: Data,
  written: any,
  durationMs: number,
) {
  if (!rule.spring) return undefined;
  const parameters = isNode(written) ? (written.arguments ?? {}) : {};
  const ratio = values[rule.spring] ?? parameters[rule.spring];
  if (ratio !== undefined)
    return {
      kind: "spring",
      ...settlingSpring(durationMs / 1000, numberOf(platform, ratio, rule.spring)),
    };
  return isNode(written) && ruleOf(platform, "timings", written.type)?.kind === "spring"
    ? timingOf(platform, written).timing.easing
    : undefined;
}

const KINDS: Data = {
  tween({ platform, rule, values }: Data) {
    const { delayMs, durationMs } = base(platform, rule, values);
    if (durationMs === undefined) gap("noDuration");
    const spring = animatorSpring(platform, rule, values, values[rule.easing], durationMs);
    if (spring) return { timing: clean({ delayMs, easing: spring }) };
    const options = rule.flags && optionsOf(platform, rule, values[rule.easing]);
    const written = options
      ? (options.curve ?? rule.defaults[rule.easing])
      : (values[rule.points] ?? values[rule.easing]);
    // A curve of the keyboard is a spring with a length of its own, whatever the application says.
    const whole =
      options && typeof written === "string" && ruleOf(platform, "curves", written)?.timing;
    if (whole) return { timing: clean({ ...timingOf(platform, whole).timing, delayMs }) };
    const easing = written === undefined ? undefined : curved(curveOf(platform, written));
    const result = { timing: clean({ delayMs, durationMs, easing }) };
    if (rule.fill)
      result.timing.fill =
        FILLS[
          [rule.fill.after, rule.fill.before]
            .map((name: string) => values[name] === true || values[name] === "true")
            .join()
        ];
    if (rule.paused && values[rule.paused]) result.timing.paused = true;
    const alternate = options ? options.alternate : alternates(platform, rule, values);
    const count = options
      ? options.repeat
        ? Infinity
        : 1
      : rule.count
        ? legs(platform, rule, values, alternate, durationMs)
        : 1;
    if (count === 1) return result;
    const { delayMs: once, ...timing } = result.timing;
    const again = repeated({ timing }, count, { alternate, mirrored: rule.mirrored });
    return { timing: clean({ delayMs: once, ...again.timing }) };
  },
  spring({ platform, rule, values }: Data) {
    const { delayMs } = base(platform, { ...rule, duration: undefined }, values);
    const seconds = (UNITS[rule.unit] ?? 1000) / 1000;
    const inner = values[rule.nested];
    if (inner === undefined)
      return { timing: clean({ delayMs, easing: springOf(platform, rule, values, seconds) }) };
    // A `Spring` value has only the constants; how it moves is up to the animation.
    const { mass, stiffness, damping } = timingOf(platform, inner).timing.easing;
    const velocity = values[rule.velocity] || undefined;
    return {
      timing: {
        easing: clean({ kind: "spring", mass, stiffness, damping, velocity, ...rule.fixed }),
      },
    };
  },
  keyframes({ platform, rule, values }: Data) {
    const easing = rule.easing && curved(curveOf(platform, values[rule.easing]));
    const timing = clean({ ...base(platform, rule, values), easing });
    return clean({
      timing,
      frames: framesOf(platform, values[rule.frames], rule.framesUnit, timing.durationMs),
      smooth: rule.smooth,
    });
  },
  running(call: Data) {
    const { timing } = KINDS.tween(call);
    return { timing: animatorState(call.platform, call.values, timing, timingOf) ?? timing };
  },
  driven: (call: Data) => drivenTiming(call, timingOf),
  beside: (call: Data) => besideTiming(call, timingOf),
  still: stillTiming,
  zoomed: (call: Data) => zoomTiming(call, { easing: curveOf(call.platform, call.rule.easing) }),
  samples: (call: Data) => sampledTiming(call, UNITS[call.rule.unit]),
  decay: decayOf,
  fling: (call: Data) => flingOf(call, curveOf(call.platform, call.rule.easing)),
  segments: segmentsOf,
  weights: weightsOf,
  repeat({ platform, rule, values }: Data) {
    const alternate = alternates(platform, rule, values);
    const inner = timingOf(platform, values[rule.of]);
    const { offsetMillis = 0, offsetType = "Delay" } = values[rule.offset] ?? {};
    const again = repeated(inner, legs(platform, rule, values, alternate), {
      alternate,
      mirrored: !!inner.mirrored,
      reversedDelay: rule.reversedDelay,
    });
    const forward = String(offsetType).endsWith("FastForward");
    if (offsetMillis) again.timing.delayMs = forward ? -offsetMillis : offsetMillis;
    return again;
  },
  delay({ platform, rule, values }: Data) {
    const inner = timingOf(platform, values[rule.of]);
    const wait = milliseconds(platform, values[rule.by], rule.unit, rule.by);
    return { ...inner, timing: { ...inner.timing, delayMs: (inner.timing.delayMs ?? 0) + wait } };
  },
  speed({ platform, rule, values }: Data) {
    const inner = timingOf(platform, values[rule.of]);
    return { ...inner, ...faster(inner, numberOf(platform, values[rule.by], rule.by)) };
  },
  layer: layerOf,
};

/** The values between the two ends. `ms` frames stand at a time, `spans` take a part of the
 * duration, and an `atFraction` is a share of it. */
function framesOf(platform: string, list: any, unit: string, durationMs: number) {
  if (!Array.isArray(list)) gap("The keyframes are not known");
  const spans = unit === "spans";
  const easings = list.map(({ using }: Data) =>
    using === undefined ? undefined : curved(curveOf(platform, using)),
  );
  const frames = list.map(({ at, atFraction, relativeStartTime, relativeDuration }: Data) => ({
    at,
    atFraction,
    relativeStartTime,
    relativeDuration,
  }));
  return prepare("offsets", { frames, spans, durationMs }).map(
    ({ index, offset, previous }: Data) =>
      previous
        ? { offset, previous }
        : clean({ offset, value: list[index].value, easing: spans ? undefined : easings[index] }),
  );
}

/** Keyframes that each say how long they take. */
function segmentsOf({ platform, rule, values }: Data) {
  const list = listOf(values, rule.segments);
  if (rule.steps && list.some(({ type }: Data) => own(rule.types, type) === undefined))
    return trackFrames(platform, rule, list, values[rule.initial], { milliseconds, timingOf });
  const steps = list.map(({ type, arguments: given = {} }: Data) => {
    const curve = own(rule.types, type) ?? gap("The keyframe kind is not known", type);
    if (isRecord(curve) && curve.open) gap(curve.open, type);
    const jump = curve === "jump";
    const length = jump
      ? 0
      : milliseconds(platform, given[rule.duration], rule.unit, rule.duration);
    return {
      jump,
      length,
      value: given[rule.value],
      easing: jump ? undefined : curved(curveOf(platform, given[rule.easing] ?? curve)),
    };
  });
  const { total: durationMs, offsets } = prepare(
    "durations",
    steps.map(({ length }: Data) => length),
  );
  const frames: Data[] = [{ offset: 0 }];
  steps.forEach(({ value, easing }: Data, index: number) => {
    if (easing) frames.at(-1)!.easing = easing;
    frames.push({ offset: offsets[index + 1], value });
  });
  return { timing: { durationMs }, frames };
}

/** Tweens one after another, each with a share of the duration by its weight. */
function weightsOf({ platform, rule, values }: Data) {
  const timing = clean({
    ...base(platform, rule, values),
    easing: curved(curveOf(platform, values[rule.easing])),
  });
  const items = listOf(values, rule.items);
  const { offsets } = prepare(
    "durations",
    items.map(({ weight }: Data) => weight),
  );
  const frames = items.flatMap(
    ({ tween: { begin, end = begin, curve = "linear" } }: Data, i: number) => [
      clean({ offset: offsets[i], value: begin, easing: curved(curveOf(platform, curve)) }),
      { offset: offsets[i + 1], value: end },
    ],
  );
  return { timing, frames };
}

const FILL_MODES: Data = {
  removed: undefined,
  forwards: "forwards",
  backwards: "backwards",
  both: "both",
};

/** Core Animation: a layer's own clock with a begin time, a speed and a repeat count that
 * counts the way there and back as one. */
function layerOf({ platform, rule, values }: Data) {
  const number = (name: string) => numberOf(platform, values[name], name);
  const [begin, offset] = [number("beginTime"), number("timeOffset")];
  if (begin && offset) gap("beginOffset");
  const { durationMs } = base(platform, rule, values);
  const spring = rule.spring && springOf(platform, rule.spring, values, 1);
  const along = rule.along && values[rule.along];
  const { frames, smooth } = rule.values && !along ? layerFrames(platform, rule, values) : {};
  const easing =
    spring ??
    ((frames || along) && values.timingFunction === undefined
      ? undefined
      : curved(curveOf(platform, values[rule.easing])));
  const alternate = values.autoreverses === true;
  const repeat = number("repeatDuration");
  const count = clock.layer_count(
    durationMs,
    repeat,
    repeat ? 0 : number("repeatCount"),
    alternate,
  );
  const once = { timing: clean({ durationMs, easing }), frames };
  const again =
    count === 1 && !alternate ? once : repeated(once, count * (alternate ? 2 : 1), { alternate });
  const run = faster(again, number("speed"));
  const mode = String(values.fillMode).replace(/^.*\./, "");
  if (!Object.hasOwn(FILL_MODES, mode)) gap("The fill mode is not known", mode);
  const delayMs = some(clock.layer_delay(begin, offset, number("speed")));
  const [additive, cumulative] = [rule.additive, rule.cumulative].map(
    (name: string) => values[name] === true,
  );
  return clean({
    ...run,
    timing: clean({ ...run.timing, delayMs, fill: FILL_MODES[mode] ?? "none" }),
    makes: values[rule.makes],
    smooth,
    additive,
    cumulative,
    along: along && { path: along, ...alongArguments(rule, values) },
  });
}

function alongArguments(rule: Data, values: Data) {
  if (values[rule.curves]) gap("A curve for each part of a path has no form in the model");
  return {
    times: values[rule.times],
    paced: String(values[rule.mode]).endsWith("aced"),
    rotationMode: values[rule.rotation],
  };
}

/** The timing of the way back. A controller that runs backwards reads its curve from the end
 * to the start, so the way from the end is the curve turned around. */
export function timingBack(platform: string, spec: any): Data {
  const rule = ruleOf(platform, "timings", spec.type);
  const values = argumentsOf(rule, spec.arguments);
  const { duration, easing } = rule.back;
  const back = values[easing] ?? values[rule.easing];
  const way = {
    [rule.duration]: values[duration] ?? values[rule.duration],
    [rule.easing]: "linear",
  };
  const { timing } = timingOf(platform, { type: spec.type, arguments: way });
  return { timing: clean({ ...timing, easing: curved(flipped(curveOf(platform, back))) }) };
}

/** Whether a spec has a way back of its own. */
export const hasWayBack = (platform: string, spec: any) =>
  isNode(spec) && !!ruleOf(platform, "timings", spec.type)?.back;

/** The timing of a change in the direction it runs. */
export function changeTiming(platform: string, spec: any, backwards: any): Data {
  if (!hasWayBack(platform, spec)) return timingOf(platform, spec);
  if (backwards === undefined) gap("direction");
  return backwards ? timingBack(platform, spec) : timingOf(platform, spec);
}

/** The timing of a spec: a name such as `default`, or a call with its arguments. */
export function timingOf(platform: string, spec: any): Data {
  if (isRecord(spec) && spec.open) gap(spec.open);
  const name = isNode(spec) ? spec.type : spec;
  if (typeof name !== "string") gap("The animation is not known");
  const rule = ruleOf(platform, "timings", name.replace(/^\./, ""));
  if (!rule) gap("The animation is not known", name);
  if (typeof rule.open === "string") gap(rule.open, name);
  const values = argumentsOf(rule, spec.arguments);
  const result = KINDS[rule.kind]({ platform, rule, values });
  return {
    ...result,
    ...(rule.mirrored ? { mirrored: true } : {}),
    ...(rule.path ? { path: values[rule.path] } : {}),
  };
}
