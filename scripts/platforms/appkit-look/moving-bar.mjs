// The bar of an unknown progress. A pill runs through the bar, then through its mirror image.
// The host records the animations that AppKit gives Core Animation; this turns them into the
// timing and the keyframes of the model.
import { SIZES, round, sizeName, sized } from "../../../target/look-tools/look-facts.cjs";

const id = (size) => (size === "regular" ? "progress-bar-at-60-regular-indeterminate" : `progress-bar-at-350-${size}-indeterminate`);
const LINEAR = JSON.stringify([0, 0, 1, 1]);
const share = (value) => Math.round(value * 1e6) / 1e6;
const easing = (curve) => (curve && JSON.stringify(curve) !== LINEAR ? { easing: { kind: "cubicBezier", points: curve } } : {});
const scaled = ({ scaleX, scaleY }) => ({ transform: { kind: "transforms", operations: [{ scale: { x: scaleX, y: scaleY } }] } });

/// The animations inside a group, each with the group's repeated length around it.
function leaves(animation, round = animation.duration) {
  if (!animation.animations) return [{ ...animation, round }];
  return animation.animations.flatMap((one) => leaves(one, animation.repeats ? animation.duration : round));
}

/// The animation of a size whose key ends so. `sublayers.@index(0)` is the pill.
function track(facts, size, key) {
  const found = leaves(facts.case(id(size)).motion.animation).filter((one) => one.key.replaceAll("sublayers.@index(0)", "").replaceAll(".", "") === key);
  if (!found.length) throw new Error(`no motion of ${key}`);
  return found;
}

/// Keyframes of one or more animations that follow each other, as shares of the time after which
/// all of it repeats.
function moves(tracks, style, only = []) {
  const { round: length } = tracks[0];
  const keyframes = tracks.flatMap(({ begin = 0, duration, values, times = [0, 1], curve, mode }) =>
    values.map((value, at) => ({
      offset: share((begin + times[at] * duration) / length),
      style: style(value),
      ...(mode === "discrete" ? { easing: { kind: "steps", count: 1, position: "jumpEnd" } } : easing(curve)),
    })),
  );
  return { ...(only.length ? { only } : {}), timing: { durationMs: round(length * 1000), iterations: "infinite" }, keyframes };
}

/// The sizes that share a value, each group with the condition that picks it.
function groups(of) {
  const own = SIZES.filter((size) => JSON.stringify(of(size)) !== JSON.stringify(of("regular")));
  const names = `size:${own.map(sizeName).join("|")}`;
  return own.length ? [{ size: "regular", only: [`!${names}`] }, { size: own[0], only: [names] }] : [{ size: "regular", only: [] }];
}

/// The parts of the moving bar, over its track. `place` has the track's box in each size.
export function movingBar(facts, place, color) {
  const [pill] = facts.case(id("regular")).motion.layers;
  const [glow] = pill.layers;
  const across = ([, to], size) => (value) => ({ left: value === to ? { percent: 100, plus: round(value - facts.frame(id(size)).width) } : value });
  const start = sized((size) => ({ left: track(facts, size, "positionx")[0].values[0] }));
  // The gradient runs from the pill's right end to its left.
  const fill = ([first, last]) => ({
    fillLayers: {
      kind: "fillLayers",
      layers: [{ paint: { kind: "linearGradient", angle: 270, stops: [first, last].map((opacity, at) => ({ color: `${color}/${opacity}`, start: { value: glow.stops[at] * 100, unit: "percent" } })) } }],
    },
  });
  const width = track(facts, "regular", "boundssizewidth");
  const colors = track(facts, "regular", "colors");
  // The mirror turns over once in the whole time, the pill changes its shape in each run.
  const [mirror, shape] = track(facts, "regular", "transform").toSorted((a, b) => b.round - a.round);
  return {
    name: "way",
    source: "measured",
    only: ["indeterminate"],
    style: { position: "absolute", left: 0, right: 0, overflow: "hidden", ...place.regular },
    when: place.entries,
    moves: [moves([mirror], scaled)],
    parts: [
      {
        name: "pill",
        source: "measured",
        style: { position: "absolute", top: 0, bottom: 0, width: pill.width, borderRadius: "inherit", transformOriginX: "0%", ...scaled(shape.values[0]), ...start.regular },
        when: start.entries,
        moves: [
          moves([shape], scaled),
          ...groups((size) => track(facts, size, "positionx")[0].values).map(({ size, only }) => {
            const [along] = track(facts, size, "positionx");
            return moves([along], across(along.values, size), only);
          }),
        ],
        parts: [
          {
            name: "glow",
            source: "measured",
            style: { position: "absolute", top: 0, bottom: 0, left: 0, width: glow.width, borderRadius: "inherit", ...fill(colors[0].values[0]) },
            moves: [moves(width, (value) => ({ width: value })), moves(colors, fill)],
          },
        ],
      },
    ],
  };
}
