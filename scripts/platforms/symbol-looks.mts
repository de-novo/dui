type Data = Record<string, any>;
import { play } from "../../adapters/native-map/rust.mts";
// What the animations of a symbol give it at a time, next to what a host saw of it.
import { between } from "./play-motion.mts";

const mix = play.mix;

/** What an animation gives its node at `time`, or nothing while it does not run. */
function given({ timing, tracks }: Data, time: number) {
  const { durationMs, delayMs = 0, iterations = 1, fill } = timing;
  const rounds = iterations === "infinite" ? Infinity : iterations;
  const inside = play.symbol(time, delayMs, durationMs, rounds, fill === "both");
  if (inside === -Infinity) return {};
  const found: Record<string, number> = {};
  for (const track of tracks) {
    const [one, other, share] = between(track, { durationMs }, inside);
    if (track.property === "opacity")
      found.opacity = mix(one.value.value, other.value.value, share);
    else {
      const [[name, start], [, end]] = [one, other].map(
        ({ value }: Data) => Object.entries<Data>(value.operations[0])[0],
      );
      if (name === "scale") found.scale = mix(start.x, end.x, share);
      if (name === "rotate") found.degrees = mix(start.degrees, end.degrees, share);
      if (name === "translate")
        Object.assign(found, {
          x: mix(start.x.value, end.x.value, share),
          y: mix(start.y.value, end.y.value, share),
        });
    }
  }
  return found;
}

/** How far each value may be off: the picture has 8 bits and pixels, and slow effects are drawn
 * only every third frame, or every sixth at half the speed. */
const NEAR = { scale: 0.005, opacity: 0.075, degrees: 0.8, x: 0.045, y: 0.045 };
/** The layers of a symbol scale around one middle, so that they come into each other's columns. */
const NEAR_LAYERS = { scale: 0.016, opacity: 0.12 };
/** A view of SwiftUI goes by the time of the machine, which passes while it is drawn. */
const NEAR_VIEWS = { scale: 0.03, opacity: 0.12 };
const STILL = { scale: 1, opacity: 1, degrees: 0, x: 0, y: 0 };
const apart = (name: string, one: any, other: any) =>
  play.difference(one, other, name === "degrees");

const fewest = (lists: any) => lists.sort((one: any, other: any) => one.length - other.length)[0];
const quarters = (first: number, last: number) =>
  Array.from({ length: (last - first) * 4 + 1 }, (_: any, index: number) => first + index / 4);

/** What is off when the effect began `late` frames after the first one. A picture may be of a
 * turn of the display link up to `behind` frames ago. */
function off(
  { facts: [{ layers, runs }], at }: Data,
  animations: any,
  late: any,
  near: any = runs ? NEAR_VIEWS : layers ? NEAR_LAYERS : NEAR,
  behind: any = 0,
) {
  const offAt = (frame: any, parts: any) =>
    (layers ?? ["symbol"]).flatMap((node: any, index: number) => {
      const own = animations
        .filter(({ target }: Data) => target === node)
        .map((animation: any) => given(animation, (frame * 1000) / 60));
      const values = Object.assign({}, STILL, ...own);
      const seen = parts[index];
      // The shape of a part that is hardly there cannot be read.
      const names = Object.keys(near).filter(
        (name: string) => name === "opacity" || seen.opacity > 0.2,
      );
      return names
        .filter((name: string) => apart(name, values[name], seen[name]) > near[name])
        .map((name: string) => `${node}: ${name} ${values[name]}, not ${seen[name]}`);
    });
  return at.flatMap(([frame, parts]: any) =>
    fewest(
      quarters(0, behind).map((ago: any) =>
        offAt(frame - late - ago, parts).map((text: any) => `${text} (frame ${frame})`),
      ),
    ),
  );
}

/** An effect begins with a turn of the display link: between `first` and `last` of its own frames
 * after the first picture. */
export function symbolDifferences(
  row: any,
  animations: any,
  { first = 0, last = 5 / Math.min(row.facts[0].options?.speed ?? 1, 1), near, behind }: Data = {},
) {
  return fewest(quarters(first, last).map((late: any) => off(row, animations, late, near, behind)));
}
