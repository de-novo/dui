type Data = Record<string, any>;
// Plays the animations of the model for the tests: where the corners of a box are, how opaque and
// blurred it is and how dark a shade lies over it at one moment. It knows what the converter writes for
// transitions; the model has its own sampler in crates/dui-core.

import { eased } from "../../adapters/native-map/eased-shares.mts";

import { play } from "../../adapters/native-map/rust.mts";
function sprung({ mass, stiffness, damping, velocity = 0 }: Data, time: number) {
  return play.spring(mass, stiffness, damping, velocity, time);
}
/** The two keyframes around a moment and how far it is from one to the other. */
function around(
  { keyframes }: Data,
  { durationMs, easing }: Data,
  time: number,
): [Data, Data, number] {
  const share =
    easing?.kind === "spring" ? sprung(easing, time) : eased(easing, play.share(time, durationMs));
  const next = Math.max(
    1,
    keyframes.findIndex(({ offset }: Data) => offset > share),
  );
  const index = share >= 1 ? keyframes.length - 1 : next;
  const [from, to] = [keyframes[index - 1], keyframes[index]];
  return [from, to, eased(from.easing, play.fraction(share, from.offset, to.offset))];
}

const mix = play.mix;
const NUMBERS: Record<string, number> = { opacity: 1, zIndex: 0 };

function number(track: Data, timing: Data, time: number) {
  const [from, to, share] = around(track, timing, time);
  const rest = NUMBERS[track.property];
  return mix(from.value?.value ?? rest, to.value?.value ?? rest, share);
}

const filterOf =
  (kind: string, field: string, rest: any) =>
  ({ value }: Data) =>
    value.operations.find((one: Data) => one.kind === kind)?.[field] ?? rest;
const radiusOf = (frame: Data) => filterOf("blur", "radius", { value: 0 })(frame).value;
const lightOf = filterOf("brightness", "amount", 1);
const cutOf = ({ value }: Data) => (value.clips?.[0].shape.inset?.top.value ?? 0) / 100;
const alphaOf = ({ value }: Data) =>
  value.value.length === 9 ? Number.parseInt(value.value.slice(7), 16) / 255 : 1;

const length = ({ value, unit }: Data, size: any = NaN) =>
  play.length(value, size, unit === "percent");

/** Resolve SDK operation records here and keep the homogeneous point in order. */
function moved(from: any, to: any, share: number, [x, y, z, w]: number[], box: Data) {
  const [name, one] = Object.entries<Data>(from ?? to)[0];
  const [, other] = Object.entries<Data>(to ?? from)[0];
  if (name === "perspective") {
    const { longerSides, distance } = one;
    return play.depth(
      x,
      y,
      z,
      w,
      longerSides ? 0 : length(distance),
      longerSides || 0,
      box?.width,
      box?.height,
    );
  }
  if (name === "scale")
    return play.scale(
      x,
      y,
      z,
      w,
      from?.scale.x ?? 1,
      from?.scale.y ?? 1,
      to?.scale.x ?? 1,
      to?.scale.y ?? 1,
      share,
    );
  const blend = (a: any, b: any) => play.blend(a, b, !!from, !!to, share);
  if (name === "translate") {
    const axis = (key: any, size: any) => blend(length(one[key], size), length(other[key], size));
    return play.translate(
      x,
      y,
      z,
      w,
      axis("x", box.width),
      axis("y", box.height),
      one.z ? axis("z", box.height) : 0,
    );
  }
  if (name === "rotate") return play.rotate(x, y, z, w, blend(one.degrees, other.degrees));
  if (name === "rotate3d") {
    const { x: u, y: v, z: r } = one;
    return play.axis(x, y, z, w, blend(one.degrees, other.degrees), u, v, r, Math.hypot(u, v, r));
  }
  throw new TypeError("MOVES[name] is not a function");
}

/** Where a list of operations puts a point around the middle of a box. */
export function pointAt(operations: Data[], point: number[], box: Data) {
  const [x, y, , w] = operations.reduce(
    (at: number[], operation: Data) => moved(operation, operation, 0, at, box),
    [...point, 0, 1],
  );
  return play.project(x, y, w);
}

/** The parts of a transform in the order in which they apply. */
const PARTS = ["functions", "scale", "rotate", "translate"];

/** Where the transforms of the tracks put a corner of the box around its middle. */
function placed(tracks: Data[], timing: Data, time: number, corner: number[], box: Data) {
  let point = [...corner, 0, 1];
  for (const track of tracks
    .slice()
    .sort((one: Data, other: any) => PARTS.indexOf(one.part) - PARTS.indexOf(other.part))) {
    const [from, to, share] = around(track, timing, time);
    const [one, other] = [from, to].map(({ value }: Data) => value?.operations ?? []);
    for (let index = 0; index < Math.max(one.length, other.length); index += 1)
      point = moved(one[index], other[index], share, point, box);
  }
  const [x, y, , w] = point;
  return play.project(x, y, w);
}

/** How far the box of an animation is on its way. */
export function progressAt({ timing }: Data, time: number) {
  const way = { keyframes: [{ offset: 0 }, { offset: 1 }] };
  const local = play.progress(
    time,
    timing.delayMs ?? 0,
    timing.durationMs,
    !!timing.paused,
    timing.direction === "reverse",
  );
  return timing.durationMs === 0 ? local : around(way, timing, local)[2];
}

/** The keyframes around a time and how far it is from one to the other. */
export const between = (track: Data, timing: Data, time: number) => around(track, timing, time);

/** The value of the only track of a repeated animation: its `alpha` or `length`, or the value
 * at the `start` of the step that is under way. */
export function valueAt({ timing, tracks: [track] }: Data, time: number) {
  const repeats = timing.iterations !== undefined;
  const [from, to, share] = around(
    track,
    timing,
    repeats ? play.repeat(time, timing.durationMs) : time,
  );
  if (from.value.kind === "length") return { length: mix(from.value.value, to.value.value, share) };
  return from.value.kind === "color"
    ? { alpha: mix(alphaOf(from), alphaOf(to), share) }
    : { start: from.value };
}

/** What the box looks like `time` milliseconds after the change. */
export function shownAt(animations: Data[], time: number, box: Data) {
  const running = animations.filter(
    ({ timing: { durationMs, delayMs = 0, iterations, fill } }: Data) =>
      ["both", "forwards"].includes(fill) || iterations || time <= durationMs + delayMs,
  );
  const tracks = running.flatMap(({ target, timing, tracks: all }: Data) =>
    all.map((track: Data) => ({ target, timing, track })),
  );
  const own = tracks.filter(({ target }: Data) => target === "card");
  const opacity = own
    .filter(({ track }: Data) => track.property === "opacity")
    .reduce((all: number, { track, timing }: Data) => all * number(track, timing, time), 1);
  const transforms = own
    .filter(({ track }: Data) => track.property === "transform")
    .map(({ track }: Data) => track);
  const [x, y] = [box.width / 2, box.height / 2];
  const corners = [
    [-x, -y],
    [x, -y],
    [x, y],
    [-x, y],
  ].map((corner: number[]) => placed(transforms, own[0]?.timing, time, corner, box));
  const veil = tracks.find(({ track }: Data) => track.property === "background");
  const shade = () => {
    if (!veil) return 0;
    const [from, to, share] = around(veil.track, veil.timing, time);
    return mix(alphaOf(from), alphaOf(to), share);
  };
  /** A value of the only track of a property. */
  const single = (property: string, read: (frame: Data) => number, rest: number) => {
    const found = own.find(({ track }: Data) => track.property === property);
    if (!found) return rest;
    const [one, other, way] = around(found.track, found.timing, time);
    return mix(read(one), read(other), way);
  };
  const shadow = own.find(({ track }: Data) => track.property === "boxShadow")?.track.keyframes[0]
    .value.value;
  return {
    corners,
    opacity,
    blur: single("filter", radiusOf, 0),
    brightness: single("filter", lightOf, 1),
    // How much of its top is cut off, in pixels.
    cut: single("clipShape", cutOf, 0) * box.height,
    shade: shade(),
    ...(shadow ? { shadow } : {}),
  };
}
