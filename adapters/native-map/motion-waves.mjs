// The wave that `variableColor` sends through the layers of a symbol: each goes out and lights up
// again in its turn. All times are frames of 1/60 second.
import { gap } from "./motion-table.mjs";

const SMOOTH = { kind: "cubicBezier", points: [0.33, 0, 0.67, 1] };

/** How one layer changes, as `[start, end, lit]`, in a round of `length` frames. */
const WAVES = {
  cumulative({ fade, spread }, { index, count }) {
    const step = count > 1 ? Math.min(fade, spread / (count - 1)) : 0;
    const last = step * (count - 1) + fade;
    return { length: last + 2 * fade, changes: [[index * step, index * step + fade, true], [last + fade, last + 2 * fade, false]] };
  },
  cumulativeReversing({ fade, spread }, { index, count }) {
    const step = count > 1 ? Math.min(fade, spread / (count - 1)) : 0;
    const last = step * (count - 1) + fade;
    const out = last + fade + (count - 1 - index) * step;
    return { length: 2 * last + fade, changes: [[index * step, index * step + fade, true], [out, out + fade, false]] };
  },
  iterative({ iterative: { share, trails } }, { index, count }) {
    const trail = trails[count] ?? gap("symbolCount");
    const step = share / (count + trail);
    const lit = (index + 1) * step;
    return { length: share, changes: [[lit - step, lit, true], [lit, lit + trail * step, false]] };
  },
  iterativeReversing({ reversing: { halves, trails } }, { index, count }) {
    const [half, trail] = [halves[count] ?? gap("symbolCount"), trails[count]];
    const step = half / (count - 2 + trail);
    const [there, back] = [index * step, half + (count - 1 - index) * step];
    const away = (at) => [at, at + trail * step, false];
    const lit = (at) => [at - step, at, true];
    // The first and the last layer are lit once in a round, and stay so until the way turns.
    const round = { length: 2 * half, isEven: true };
    if (index === 0) return { ...round, changes: [away(0), lit(back)] };
    if (index === count - 1) return { ...round, changes: [lit(there), away(half)] };
    return { ...round, changes: [lit(there), away(there), lit(back), away(back)] };
  },
};

const number = (value) => ({ kind: "number", value });
const mix = (one, other, share) => one + (other - one) * share;

/** The first part of a curve, up to `share` of its time: where it is then, and the part as a
 * curve of its own. */
function firstPart([x1, y1, x2, y2], share) {
  const at = (way) => {
    const between = (points) => (points.length > 1 ? between(points.slice(1).map((point, index) => mix(points[index], point, way))) : points[0]);
    const [x, y] = [[0, x1, x2, 1], [0, y1, y2, 1]].map((line) => [line.slice(0, 2), line.slice(0, 3), line].map(between));
    return [x[2], y[2], [x[0] / x[2], y[0] / y[2], x[1] / x[2], y[1] / y[2]]];
  };
  let [low, high] = [0, 1];
  for (let step = 0; step < 40; step++) {
    const way = (low + high) / 2;
    if (at(way)[0] < share) low = way;
    else high = way;
  }
  const [, value, points] = at(high);
  return { value, easing: { kind: "cubicBezier", points } };
}

/** Keyframes of the opacity through `changes`, from `start` on. A change that goes on after the
 * `end` is cut there. */
function faded(changes, start, low, end) {
  const frames = [{ at: 0, value: start }];
  for (const [from, to, isLit] of changes) {
    const now = frames.at(-1);
    if (from > now.at) frames.push({ at: from, value: now.value });
    const { value, easing } = to > end ? firstPart(SMOOTH.points, (end - from) / (to - from)) : { value: 1, easing: SMOOTH };
    frames.at(-1).easing = easing;
    frames.push({ at: Math.min(to, end), value: mix(now.value, isLit ? 1 : low, value) });
  }
  if (frames.at(-1).at < end - 1e-6) frames.push({ at: end, value: frames.at(-1).value });
  return [{ property: "opacity", keyframes: frames.map(({ at, value, easing }) => ({ offset: Math.min(at / end, 1), value: number(value), ...(easing ? { easing } : {}) })) }];
}

/** The rounds of one layer: at first every layer goes out, and then the wave runs. After a pause
 * they would all light up together, but the effect ends some time after its last round. */
export function waveRounds(rule, { way, words, layer, rounds }) {
  const low = rule.wave[words.findLast((word) => word in rule.wave)] ?? rule.wave.dimInactiveLayers;
  const isBack = words.findLast((word) => word === "reversing" || word === "nonReversing") === "reversing";
  const { length, changes, isEven } = WAVES[way + (isBack ? "Reversing" : "")](rule, layer);
  const rest = isEven && !rounds.isPaused ? 0 : rounds.rest;
  const start = changes.at(-1)[2] ? 1 : low;
  const round = (more, end, count) => ({ frames: end, tracks: faded([...changes, ...more], start, low, end), count });
  const first = { frames: rule.fade, tracks: faded([[0, rule.fade, false]], 1, low, rule.fade), count: 1 };
  if (rounds.count === "infinite") return [first, round([], length + rest, "infinite")];
  const [begin, end] = [length + rest, length + rule.ending];
  // One that is lit already goes out at once for it.
  const again = [...(start === 1 ? [[begin, begin, false]] : []), [begin, begin + rule.fade, true]];
  const last = begin < end ? round(again, Math.min(end, begin + rule.fade), 1) : round([], end, 1);
  return [first, ...(rounds.count > 1 ? [round([], length + rest, rounds.count - 1)] : []), last];
}
