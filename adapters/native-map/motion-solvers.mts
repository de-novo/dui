// Typed calls to Rust motion solvers. The host projects SDK values and
// preserves shared easing, trigger and phase objects by reference.
import { motion, prepare, isRecord, listOf, solverValues } from "./motion-table.mts";

type Data = Record<string, any>;
type SpringOptions = { speed?: number; rest?: number; critical?: boolean };

// Two properties follow the two coordinates of the same path at constant speed.
export const framesAlong = (segments: unknown) => motion({ solve: "along" }, segments);

// Shared with the window transition proofs.
export const approximated = (value: unknown, near: number) =>
  motion("approximate", { value, near });

// The layer's coordinates and optional rotation along its path.
export const alongPath = ({ segments, times, paced, rotationMode }: Data) =>
  motion(
    { solve: "layer" },
    {
      segments,
      times,
      paced: !!paced,
      rotationMode: rotationMode == null ? undefined : String(rotationMode),
    },
  );

// Explicit coordinate pairs are already resolved SDK values.
export function pointOf(value: any, rtl?: boolean) {
  if (Array.isArray(value)) return value;
  return prepare("point", { value: isRecord(value) ? value : String(value), rtl: !!rtl });
}

// The application supplies the time/share pairs. The solver checks and
// normalizes the clock, including any final jump to the endpoint.
export function sampledTiming({ platform, rule, values }: Data, unit: string) {
  const samples = listOf(values, rule.samples).map(([time, share]: number[]) => [time, share]);
  return motion({ solve: { sample: "samples" } }, { platform, samples, unit });
}

export const stretchFilter = (axis: string, strength: number) =>
  motion({ solve: { sample: "filter" } }, { axis, strength });

export function stretchMotion(moves: Data, { side, trigger, velocity, length, pulled }: Data) {
  const run = motion({ solve: { sample: "stretch" } }, { moves, side, velocity, length, pulled });
  return { trigger, ...run };
}

// The Rust plan names a phase for each frame. A phase can hold an opaque
// SDK value, including one shared between the entry and exit frames.
export function scrolled({ platform, configuration, size, viewport, axis, values }: Data) {
  const plan = motion({ scroll: "transition" }, { platform, configuration, size, viewport, axis });
  plan.frames = plan.frames.map(({ phase, offset, ...rest }: Data) => ({
    offset,
    value: values[phase],
    ...rest,
  }));
  return plan;
}

// Pass only the duration tree. The element itself can own source handles.
function durations({ type, arguments: given, children }: Data): Data {
  return { type, arguments: { duration: given?.duration }, children: children?.map(durations) };
}

export function layoutStart(platform: string, controller: Data, place: Data, animation: Data) {
  const offset = animation.arguments?.startOffset ?? 0;
  const plan = motion(
    { assemble: "layoutStart" },
    {
      platform,
      controller,
      place,
      animation: durations(animation),
      offset: Number.isFinite(offset) ? offset : undefined,
    },
  );
  return plan.start ?? plan.wait + offset;
}

// A fling reuses the easing object that the source supplied.
export const decayOf = ({ platform, rule, values }: Data) =>
  motion(
    { solve: "decay" },
    {
      platform,
      rule,
      values: solverValues(rule, values),
      steady: !!(rule.steady && values[rule.steady]),
    },
  );

export function flingOf({ platform, rule, values }: Data, curve: unknown) {
  const { timing, distance, moving } = motion(
    { solve: "fling" },
    { platform, rule, values: solverValues(rule, values) },
  );
  if (moving) timing.easing = curve;
  return { timing, distance };
}

// Motion solvers take numeric observations. SDK calls and the animation
// containing a spring stay with the host.
export const dampedFrequency = (seconds: number, ratio: number, speed: number, rest: number) =>
  motion({ solve: "frequency" }, { seconds, ratio, speed, rest });

export const settlingSpring = (
  seconds: number,
  ratio: number,
  { speed, rest, critical }: SpringOptions = {},
) => motion({ solve: "settle" }, { seconds, ratio, speed, rest, critical });

export const springOf = (platform: string, rule: Data, values: Data, seconds: number) =>
  motion({ solve: "spring" }, { platform, rule, values: solverValues(rule, values), seconds });

export const springAt = (spring: Data, place: number, speed: number, seconds: number) =>
  motion({ solve: "at" }, { spring, place, speed, seconds });

export const creeps = (spring: Data) => motion({ solve: "creeps" }, spring);

export const restingAfter = (spring: Data, way: number, speed: number) =>
  motion({ solve: "resting" }, { spring, way, speed });

export const restSeconds = (spring: Data, { distance, speed }: Data, threshold: number) =>
  motion({ solve: "reach" }, { spring, distance, speed, threshold });

// SwiftUI targets and resize anchors. Only coordinates, never the target
// widget, the timing object or the gesture callback, cross the boundary.
function point(value: any) {
  if (!isRecord(value)) return value;
  return { x: value.x ?? value.arguments?.x, y: value.y ?? value.arguments?.y };
}

export function scrollToMotion(fact: Data, timing: unknown) {
  const {
    platform,
    axis,
    offset,
    viewport,
    content,
    target,
    becomes,
    holds,
    arguments: given = {},
    trigger,
  } = fact;
  const plan = motion(
    { scroll: "move" },
    {
      platform,
      axis,
      offset,
      viewport,
      content,
      becomes,
      holds: point(holds),
      target: target ? { start: target.start, size: target.size } : undefined,
      anchor: point(given.scrollTargetAnchor ?? undefined),
      behavior: given.scrollContentOffsetAdjustmentBehavior,
    },
  );
  if (trigger !== undefined) plan.trigger = trigger;
  if (timing !== undefined) plan.timing = timing;
  return [plan];
}

// A plan depends only on the kind. Never cache the easing handle.
const flips = new Map<string, string>();
export function flipped(easing: Data) {
  const kind = typeof easing.kind === "string" ? easing.kind : "";
  let source = flips.get(kind);
  if (source === undefined) {
    source = prepare("flip", kind) as string;
    if (flips.size >= 64) flips.clear();
    if (kind.length <= 128) flips.set(kind, source);
  }
  if (source === "self") return easing;
  if (source === "child") return easing.easing;
  return { kind: "flipped", easing };
}

export const curveOf = (platform: string, value: unknown) => motion("curve", { platform, value });

// JSON drops nonfinite numbers. Preserve the host's numeric coercion
// and its radix conversion beyond the exact integer range.
function wireShare(value: number) {
  const share = +value;
  return Number.isFinite(share) ? share : String(share);
}
function readFade(result: string | { prefix: string; alpha: number }, share: number) {
  return typeof result === "string"
    ? result
    : result.prefix + (result.alpha * share).toString(16).toLowerCase();
}

// Frames often repeat a color and share. Cache only successful strings,
// so failures retain the name of the current source field.
const colors = new Map<string, Map<number, string>>();
function rgba(color: unknown, share: number, what: string, opaque: boolean) {
  const raw = String(color);
  share = +share;
  const known = opaque ? undefined : colors.get(raw)?.get(share);
  if (known !== undefined) return known;
  const result = prepare("fade", {
    color: raw,
    share: wireShare(share),
    what,
    opaque,
  });
  if (!opaque && typeof result === "string") {
    if (colors.size >= 64) colors.clear();
    const entries = colors.get(raw) ?? new Map<number, string>();
    if (entries.size >= 64) entries.clear();
    entries.set(share, result);
    colors.set(raw, entries);
  }
  return readFade(result, share);
}

export const faded = (color: unknown, share: number, what: string) =>
  rgba(color, share, what, false);
export const opaque = (color: unknown, what: string) => rgba(color, 1, what, true);

export function glowMotion(
  platform: string,
  glow: Data,
  values: Data,
  { side, trigger, velocity }: Data,
) {
  const color = opaque(values[glow.color], glow.color);
  const inset = values[glow.inset]?.[side] ?? undefined;
  return {
    trigger,
    ...motion({ solve: { sample: "glow" } }, { platform, glow, color, inset, side, velocity }),
  };
}

// Keep the property handle out of the numeric solver.
export function momentum(fact: Data, rule: Data) {
  const { stiffness, dampingRatio, threshold } = rule;
  const scalar = (value: unknown) => (value === Infinity ? "infinite" : value);
  const { timing, frames } = motion(
    { solve: { sample: "sharedMomentum" } },
    {
      platform: fact.platform,
      velocity: scalar(fact.velocity),
      frameMs: scalar(fact.frameMs),
      stiffness,
      dampingRatio,
      threshold,
    },
  );
  return { timing, property: fact.input, frames };
}

export const COVERING = prepare("covering", {});

export function veilEffect(rule: Data, values: Data, phase: string) {
  const { place, places, veil, shares, fill } = rule;
  const named = typeof veil !== "string";
  const effect = prepare("veil", {
    place,
    places: places || undefined,
    placeKey: places ? String(values[places.of]) : undefined,
    veil: named ? veil : undefined,
    color: String(values[named ? veil.of : veil]),
    shares: shares?.map(wireShare),
    enter: phase === "enter",
    fill: fill || undefined,
  });
  effect.part.style = COVERING;
  if (shares) {
    for (const frame of effect.tracks[0].keyframes) {
      frame.value.value = readFade(frame.value.value, shares[frame.offset]);
    }
  }
  return effect;
}
