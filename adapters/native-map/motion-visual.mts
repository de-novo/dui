type Data = Record<string, any>;
import { extentOf } from "./motion-geometry.mts";
import { transform } from "./motion-tracks.mts";
import { marqueeClock, windowEdge, transitionOffset } from "./rust.mts";
// Pictures that follow a level from nothing to full, which an endless progress bar runs through
// again and again: turned, or cut so that only a part of them shows (source model §9).
import {
  argumentsOf,
  prepare,
  gap,
  isRecord,
  isNode,
  numberOf,
  own,
  ruleOf,
} from "./motion-table.mts";
import { timingOf } from "./motion-timing.mts";

function cutTracks(rule: Data, values: Data, rtl: boolean) {
  const orientation = values.clipOrientation;
  if (!own(rule.sides, orientation))
    gap("How the picture follows its level is not known", orientation);
  return prepare("progressClip", {
    sides: rule.sides,
    orientation,
    gravity: String(values.gravity),
    rtl: !!rtl,
  });
}

function turnTracks(
  platform: string,
  values: Data,
  origin: any,
  rotateTracks: (platform: string, frames: Data[], pivot: number[], origin: unknown) => Data[],
) {
  const [from, to, x, y] = ["fromDegrees", "toDegrees", "pivotX", "pivotY"].map((name: string) =>
    numberOf(platform, values[name], name),
  );
  return rotateTracks(
    platform,
    [
      { offset: 0, value: from },
      { offset: 1, value: to },
    ],
    [x, y],
    origin,
  );
}

/** The endless animation of the node that draws `picture`, a drawable that follows its level. */
export function levelMotion(
  platform: string,
  rule: Data,
  given: any,
  { picture, filled, origin, rtl, rotateTracks }: Data,
) {
  const values = argumentsOf(rule, given);
  if (!isNode(picture)) gap("The picture that shows the progress is not known");
  const follows =
    ruleOf(platform, "levels", picture.type) ??
    gap("How the picture follows its level is not known", picture.type);
  const drawn = argumentsOf(follows, picture.arguments);
  const repeatMode =
    own(rule.repeats, String(values[rule.behavior])) ??
    gap("A motion value is not known", rule.behavior);
  const { timing } = timingOf(platform, filled(rule.level, { ...values, repeatMode }));
  return {
    timing,
    tracks: follows.sides
      ? cutTracks(follows, drawn, rtl)
      : turnTracks(platform, drawn, origin, rotateTracks),
  };
}

// Content too long for its box that runs past it, followed by a copy of itself. The target is
// the node around the content, inside the box that cuts it: `repeatedCopies` draws its children
// once more, and both move together. The widths decide how far and how long it runs.

const px = (value: any) => ({ kind: "length", value, unit: "px" });
const constant = (property: any, value: any) => ({
  property,
  discrete: true,
  keyframes: [0, 1].map((offset: any) => ({ offset, value })),
});
const moved = (x: any) =>
  transform({ translate: { x: { value: x, unit: "px" }, y: { value: 0, unit: "px" } } });

function spaceOf(platform: string, given: any, box: any) {
  const { fraction, spacing } = isRecord(given) ? (given.arguments ?? {}) : { spacing: given };
  return Number.isFinite(fraction) ? fraction * box : numberOf(platform, spacing, "spacing");
}

/** The wait at the start: its own length, or that of the other waits unless the marquee
 * starts at once. */
function firstWait(platform: string, { start, mode, atOnce }: Data, values: Data, pause: any) {
  if (values[start] !== undefined) return numberOf(platform, values[start], start);
  return mode && String(values[mode]).endsWith(atOnce) ? 0 : pause;
}

/** The rounds of a marquee: a wait before or after each run at a constant speed. */
export function marqueeMotion(
  platform: string,
  rule: Data,
  given: any,
  { sizes, trigger }: Data,
  rtl: boolean,
) {
  const values = argumentsOf(rule, given);
  const { marquee } = rule;
  const read = (name: string) => {
    const raw = values[marquee[name]] ?? marquee[name];
    // Already numeric host fields need no lookup of platform constants.
    return Number.isFinite(raw) && !Object.is(raw, -0) ? raw : numberOf(platform, raw, name);
  };
  const [content, box] = ["content", "container"].map((name: string) => extentOf(sizes, name, "x"));
  const rounds = read("rounds");
  if (content <= box || rounds === 0) return [];
  const space = spaceOf(platform, values[marquee.spacing] ?? marquee.spacing, box);
  const speed = read("speed");
  const pause = read("pause");
  const before = marquee.waits === "before";
  const first = before ? firstWait(platform, marquee, values, pause) : 0;
  const [durationMs, distance, offset, delayMs] = marqueeClock(
    content,
    space,
    speed,
    pause,
    first,
    !!marquee.whole,
    !!rtl,
    before,
  );
  const end = moved(distance);
  const keyframes = [
    { offset: 0, value: moved(0) },
    ...(offset ? [{ offset, value: before ? moved(0) : end }] : []),
    { offset: 1, value: end },
  ];
  return [
    {
      ...(trigger ? { trigger } : {}),
      timing: {
        durationMs,
        ...(delayMs ? { delayMs } : {}),
        iterations: rounds === Infinity || rounds < 0 ? "infinite" : rounds,
        fill: "none",
      },
      tracks: [
        {
          property: "transform",
          part: "translate",
          keyframes: keyframes.map((frame: any) => ({ ...frame, composition: "accumulate" })),
        },
        constant("repeatedCopies", { kind: "number", value: 2 }),
        constant("repeatedCopyOffsetX", px(-distance)),
      ],
    },
  ];
}

// A transition that begins or ends partway (`CATransition.startProgress` and `endProgress`).

/** The value of plain numbers and shares of two ends at a share of the way between them. */
function between(from: any, to: any, share: number): any {
  if (typeof from === "number") return windowEdge(from, to, share);
  if (!isRecord(from)) return from;
  const result: Data = {};
  for (const name of Object.keys(from)) {
    const field = between(from[name], to[name], share);
    if (name === "__proto__")
      Object.defineProperty(result, name, {
        value: field,
        writable: true,
        configurable: true,
        enumerable: true,
      });
    else result[name] = field;
  }
  return result;
}

/** The part of a transition between two shares of its way. */
export function partway(effect: any, start: any, end: any) {
  const rest = (property: any) =>
    property === "opacity"
      ? { kind: "number", value: 1 }
      : transform({
          translate: { x: { value: 0, unit: "percent" }, y: { value: 0, unit: "percent" } },
        });
  const cut = ({ keyframes, ...track }: Data) => {
    const all = keyframes.map(({ offset, value = rest(track.property) }: Data) => ({
      offset,
      value: isRecord(value) ? percent(value) : value,
    }));
    const at = (share: number) => {
      const next = Math.max(
        1,
        all.findIndex(({ offset }: Data) => offset >= share),
      );
      const [a, b] = [all[next - 1], all[next]];
      return { value: value(a.value, b.value, transitionOffset(a.offset, b.offset, share)) };
    };
    const inner = all.filter(({ offset }: Data) => offset > start && offset < end);
    const frames = [
      { offset: 0, ...at(start) },
      ...inner.map(({ offset, value: inside }: Data) => ({
        offset: transitionOffset(start, end, offset),
        value: inside,
      })),
      { offset: 1, ...at(end) },
    ];
    return {
      ...track,
      keyframes: track.part
        ? frames.map((frame: any) => ({ ...frame, composition: "accumulate" }))
        : frames,
    };
  };
  const value = (a: any, b: any, share: number) =>
    a.operations
      ? {
          ...a,
          operations: a.operations.map((one: any, index: number) =>
            between(one, b.operations[index], share),
          ),
        }
      : between(a, b, share);
  return { ...effect, tracks: effect.tracks.map(cut) };
}

/** A length of nothing as a percentage, so that it mixes with others. */
function percent(value: any) {
  if (!value.operations) return value;
  const length = (one: any) => (one.value === 0 ? { value: 0, unit: "percent" } : one);
  return {
    ...value,
    operations: value.operations.map(({ translate }: Data) => ({
      translate: { x: length(translate.x), y: length(translate.y) },
    })),
  };
}
