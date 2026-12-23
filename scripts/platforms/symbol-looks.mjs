// What the animations of a symbol give it at a time, next to what a host saw of it.
import { between } from "./play-motion.mjs";

const mix = (one, other, share) => one + (other - one) * share;

/** What an animation gives its node at `time`, or nothing while it does not run. */
function given({ timing, tracks }, time) {
  const { durationMs, delayMs = 0, iterations = 1, fill } = timing;
  const rounds = iterations === "infinite" ? Infinity : iterations;
  const past = time - delayMs;
  if ((past < -1e-6 || past >= durationMs * rounds - 1e-6) && fill !== "both") return {};
  const inside = past >= durationMs * rounds ? durationMs : Math.max(past, 0) % durationMs;
  const found = {};
  for (const track of tracks) {
    const [one, other, share] = between(track, { durationMs }, inside);
    if (track.property === "opacity") found.opacity = mix(one.value.value, other.value.value, share);
    else {
      const [[name, start], [, end]] = [one, other].map(({ value }) => Object.entries(value.operations[0])[0]);
      if (name === "scale") found.scale = mix(start.x, end.x, share);
      if (name === "rotate") found.degrees = mix(start.degrees, end.degrees, share);
      if (name === "translate") Object.assign(found, { x: mix(start.x.value, end.x.value, share), y: mix(start.y.value, end.y.value, share) });
    }
  }
  return found;
}

/** A picture shows no more than the line that a shape lies along. */
const turned = (degrees) => Math.abs(((((degrees + 90) % 180) + 180) % 180) - 90);
/** How far each value may be off: the picture has 8 bits and pixels, and slow effects are drawn
 * only every third frame, or every sixth at half the speed. */
const NEAR = { scale: 0.005, opacity: 0.075, degrees: 0.8, x: 0.045, y: 0.045 };
/** The layers of a symbol scale around one middle, so that they come into each other's columns. */
const NEAR_LAYERS = { scale: 0.016, opacity: 0.12 };
/** A view of SwiftUI goes by the time of the machine, which passes while it is drawn. */
const NEAR_VIEWS = { scale: 0.03, opacity: 0.12 };
const STILL = { scale: 1, opacity: 1, degrees: 0, x: 0, y: 0 };
const apart = (name, one, other) => (name === "degrees" ? turned(one - other) : Math.abs(one - other));

const fewest = (lists) => lists.sort((one, other) => one.length - other.length)[0];
const quarters = (first, last) => Array.from({ length: (last - first) * 4 + 1 }, (_, index) => first + index / 4);

/** What is off when the effect began `late` frames after the first one. A picture may be of a
 * turn of the display link up to `behind` frames ago. */
function off({ facts: [{ layers, runs }], at }, animations, late, near = runs ? NEAR_VIEWS : layers ? NEAR_LAYERS : NEAR, behind = 0) {
  const offAt = (frame, parts) =>
    (layers ?? ["symbol"]).flatMap((node, index) => {
      const own = animations.filter(({ target }) => target === node).map((animation) => given(animation, (frame * 1000) / 60));
      const values = Object.assign({}, STILL, ...own);
      const seen = parts[index];
      // The shape of a part that is hardly there cannot be read.
      const names = Object.keys(near).filter((name) => name === "opacity" || seen.opacity > 0.2);
      return names.filter((name) => apart(name, values[name], seen[name]) > near[name]).map((name) => `${node}: ${name} ${values[name]}, not ${seen[name]}`);
    });
  return at.flatMap(([frame, parts]) => fewest(quarters(0, behind).map((ago) => offAt(frame - late - ago, parts).map((text) => `${text} (frame ${frame})`))));
}

/** An effect begins with a turn of the display link: between `first` and `last` of its own frames
 * after the first picture. */
export function symbolDifferences(row, animations, { first = 0, last = 5 / Math.min(row.facts[0].options?.speed ?? 1, 1), near, behind } = {}) {
  return fewest(quarters(first, last).map((late) => off(row, animations, late, near, behind)));
}
