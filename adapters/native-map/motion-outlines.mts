// SDK callbacks own the path parser and the original keyframe and view handles.
// Only numeric coordinates and declared path arguments cross the Wasm boundary.
import {
  argumentsOf,
  gap,
  isNode,
  motion,
  numberOf,
  observedNumber,
  ruleOf,
} from "./motion-table.mts";
import { pacedOffsets } from "./rust.mts";
type Data = Record<string, any>;

export function roundsEffect(
  { rounds }: Data,
  values: Data,
  phase: string,
  { platform, size }: Data,
) {
  if (![size?.width, size?.height].every(Number.isFinite))
    gap("The size of the element is not known");
  const { room } = rounds.device;
  const radius = numberOf(platform, values[room], room);
  if (!Number.isFinite(radius)) throw new Error("Invalid native-map tool request");
  const result = motion(
    { solve: "rounds" },
    {
      rounds,
      phase,
      width: size.width,
      height: size.height,
      room: radius,
    },
  );
  if (result === null) throw new TypeError("Cannot read properties of undefined (reading 'x')");
  return result;
}

export function thinned<T>(rows: T[], seen: number) {
  return motion({ solve: "thin" }, { rows, seen }).map((index: number) => rows[index]);
}

const rectangle = (value: Data) =>
  value && {
    x: value.x,
    y: value.y,
    width: value.width,
    height: value.height,
  };

export function zoomEffects(rule: Data, values: Data, phase: string, context: Data) {
  const { size, source, origin, background, cornerRadius, colorScheme } = context;
  const effect = values[rule.effect];
  const { timing, effects } = motion(
    { solve: "zoom" },
    {
      phase,
      rule,
      origin,
      background,
      cornerRadius,
      colorScheme,
      size: rectangle(size),
      source: {
        ...rectangle(source),
        cornerRadius: source?.cornerRadius,
        background: source?.background,
      },
      node: !!source?.node,
      aligned: rectangle(values[rule.aligned]),
      shade: values[rule.shade],
      effect: effect ? { type: effect.type, style: String(effect.arguments?.style) } : undefined,
    },
  );
  return effects.map((item: Data) => {
    if (item.part?.id.startsWith("zoom-element-")) item.part.copyOf = source.node;
    return { phase, timing, ...item };
  });
}
export const cubicOf = (segment: Data, from: Data) => motion({ solve: "cubic" }, { segment, from });

/** The `path` of a geometry change for a name or call of the source, or nothing for a
 * straight way. `segments` gives the segments of path data, or the reason why there are none. */
export function pathOf(
  platform: string,
  call: any,
  { segments }: { segments?: (data: string) => unknown } = {},
) {
  if (call === undefined || call === null) return undefined;
  const name = isNode(call) ? call.type : call;
  const rule =
    (typeof name === "string" && ruleOf(platform, "paths", name)) ||
    gap("The way the box takes is not known", typeof name === "string" ? name : undefined);
  if (rule.open) gap(rule.open, name);
  if (rule.straight) return undefined;
  const values = argumentsOf(rule, call.arguments);

  if (rule.data) {
    const data = values[rule.data];
    if (typeof data !== "string") gap("A motion value is not known", rule.data);
    return motion({ solve: "geometryPath" }, { rule, segments: segments!(data) });
  }
  const selected: Data = {};
  for (const value of Object.values(rule.curve)) {
    if (typeof value === "string" && value.startsWith("$")) {
      const key = value.slice(1);
      selected[key] = observedNumber(values[key]);
    }
  }
  const result = motion({ solve: "geometryPath" }, { rule, platform, values: selected });
  for (const key of Object.keys(result.curve))
    if (result.curve[key] === "infinite") result.curve[key] = Infinity;
  return result;
}

const point = ({ offset, value }: Data) => [offset, value];

// Preserve host fields and reference identity for an unchanged frame.
function restore(from: Data, [first, ...extra]: Data[]) {
  return [first.easing ? { ...from, easing: first.easing } : from, ...extra];
}

export function cubicSegment(from: Data, to: Data, speeds: number[]) {
  return restore(from, motion({ solve: "segment" }, { from: point(from), to: point(to), speeds }));
}

/** Keyframes joined by one smooth curve: each segment gets the easing that has its slopes.
 * `weights` are those of a Kochanek-Bartels spline; without them the curve never overshoots. */
export function smoothFrames(all: Data[], weights?: Data) {
  const frames = all.filter(
    ({ offset, value }, index) =>
      index === 0 || offset !== all[index - 1].offset || value !== all[index - 1].value,
  );
  if (!frames.every(({ value }) => Number.isFinite(value)))
    gap("A smooth curve through keyframes needs numbers at all of them");
  if (frames.some(({ easing }) => easing))
    gap("A curve of its own inside a smooth curve through keyframes has no form in the model");
  const segments = motion({ solve: "smooth" }, { points: frames.map(point), weights });
  return [
    ...segments.flatMap((part: Data[], index: number) => restore(frames[index], part)),
    frames.at(-1),
  ];
}

/** Keyframes at offsets that keep the speed the same, as far as numbers or points are apart. */
export function pacedFrames(frames: Data[]) {
  const coordinates = ({ value }: Data) =>
    typeof value === "number"
      ? [value]
      : Array.isArray(value)
        ? value.slice()
        : Object.values(value ?? {});
  const all = frames.map(coordinates);
  if (!all.length) return frames;
  const offsets = pacedOffsets(all);
  if (offsets === undefined)
    gap("The distance between keyframes is known for numbers and points only");
  return offsets ? frames.map((frame, index) => ({ ...frame, offset: offsets[index] })) : frames;
}
