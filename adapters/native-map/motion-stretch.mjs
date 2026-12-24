// The stretch at the edge of a scroller that a fling runs into, or that a finger lets go of
// (source model §9). A spring takes it back; the filter `edgeStretch` draws it.
import { sampled, springFrom } from "./motion-simulations.mjs";

// EdgeEffect of Android, whose numbers Flutter took over. Times are in seconds.
const FREQUENCY = 24.657;
const DAMPING_RATIO = 0.98;
const ANDROID = { speed: 13, straightSpeed: 200, straightDistance: 8 };
// What Flutter changes: a slower spring, and speeds that move the strength itself.
const FLUTTER = { slower: 0.8, impact: { per: 3000, most: 1.25 }, release: { per: 6000, most: 0.5 } };

/** A change of the strength that no one sees: a twentieth of a pixel on a side of 1000. */
const REST = 5e-5;
const STEP = 0.001;
const LONGEST = 5;

const between = (value, low, high) => Math.min(Math.max(value, low), high);

/** How strong the stretch is when the content is pulled `distance` past the edge, as a share
 * of the length of the box. */
const strengthAt = (distance) => 0.016 * (distance + 1 - Math.exp((-distance * Math.E) / 0.33));

function springBack(frequency, away, speed) {
  return springFrom({ stiffness: frequency * frequency, damping: 2 * DAMPING_RATIO * frequency }, away, speed);
}

/** The first time at which `holds`, by steps of a millisecond. */
function firstTime(holds) {
  for (let step = 1; step * STEP <= LONGEST; step++) if (holds(step * STEP)) return step * STEP;
  return Infinity;
}

const MOVEMENTS = {
  // The spring moves the distance. It stops at the length of the box, and near the edge a
  // straight way with a least speed takes over.
  distance({ velocity, length, pulled }) {
    const falling = springBack(FREQUENCY, pulled ?? 0, pulled === undefined ? (velocity * ANDROID.speed) / length : 0);
    const full = firstTime((time) => falling(time) > 1);
    const fromFull = springBack(FREQUENCY, 1, 0);
    const sprung = (time) => (time < full ? falling(time) : fromFull(time - full));
    const [slow, near] = [ANDROID.straightSpeed / length, ANDROID.straightDistance / length];
    const straight = firstTime((time) => {
      const back = (sprung(time) - sprung(time + STEP)) / STEP;
      return back > 0 && back <= slow && sprung(time) < near;
    });
    const last = sprung(straight);
    return (time) => strengthAt(time < straight ? sprung(time) : Math.max(last - slow * (time - straight), 0));
  },
  // The spring moves the strength.
  strength({ velocity, pulled }) {
    const { per, most } = pulled === undefined ? FLUTTER.impact : FLUTTER.release;
    const speed = between(velocity / per, -most, most) * FLUTTER.slower;
    const falling = springBack(FREQUENCY * FLUTTER.slower, pulled === undefined ? 0 : strengthAt(pulled), speed);
    return (time) => between(falling(time), -1, 1);
  },
};

/** The filter of a stretch along `x` or `y`. A positive strength holds the start edge. */
export const stretchFilter = (axis, strength) => ({ kind: "filters", operations: [{ kind: "edgeStretch", x: 0, y: 0, [axis]: strength }] });

const HOLDS_START = { top: ["y", 1], bottom: ["y", -1], left: ["x", 1], right: ["x", -1] };

/** The animation of the stretch at `side`. `moves` says what the spring of the platform moves;
 * the speed is away from the content. */
export function stretchMotion(moves, { side, trigger, ...impact }) {
  const { timing, frames } = sampled({ at: MOVEMENTS[moves](impact), end: 0 }, REST);
  const [axis, sign] = HOLDS_START[side];
  // Zero has no sign.
  const keyframes = frames.map(({ offset, value }) => ({ offset, value: stretchFilter(axis, value && sign * value) }));
  return { trigger, timing: { ...timing, fill: "none" }, tracks: [{ property: "filter", keyframes }] };
}
