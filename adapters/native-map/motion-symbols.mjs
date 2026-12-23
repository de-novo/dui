// The effects of Apple's symbols, such as `bounce`, `wiggle` and `replace`, as animations of the
// node of the symbol or of the nodes of its layers. The rules hold frames of 1/60 second, as
// measured with scripts/platforms/uikit-motion-host.
import { gap, isNode, motionTable, ruleOf } from "./motion-table.mjs";
import { partTrack } from "./motion-tracks.mjs";
import { waveRounds } from "./motion-waves.mjs";

const FRAME = 1000 / 60;
/** Layers follow each other by up to 3 frames, and by 9 from the first to the last. */
const STEP = [3, 9];

/** When the keyframes of layer `index` of `count` are, `step` frames apart from the next one. */
const ORDERS = {
  together: (frames) => frames,
  late: (frames, { index, step }) => [...frames.slice(0, -1).map((at) => at + index * step), frames.at(-1)],
  lateReversed: (frames, { index, count, step }) => ORDERS.late(frames, { index: count - 1 - index, step }),
  early: (frames, { index, count, step }) => [...frames.slice(0, -1), frames.at(-1) - (count - 1 - index) * step],
  slower: (frames, { index, count, step }) => frames.map((at) => at * (1 - ((count - 1) * step) / frames.at(-1)) + index * step),
};

const bezier = (points) => ({ kind: "cubicBezier", points });
const number = (value) => ({ kind: "number", value });

/** The keyframes of values at `frames` of an animation that ends at `end`. */
function framed({ values, curves }, frames, end) {
  const inner = values.map((value, index) => ({ offset: Math.min(frames[index] / end, 1), value, ...(curves[index] ? { easing: bezier(curves[index]) } : {}) }));
  const first = inner[0].offset > 0 ? [{ offset: 0, value: values[0] }] : [];
  const last = inner.at(-1).offset < 1 ? [{ offset: 1, value: values.at(-1) }] : [];
  return [...first, ...inner, ...last];
}

/** The way of an effect that turns or moves the symbol: what its values of 0 to 1 stand for. */
function moverOf(rule, way, { angle, pointSize }, rtl) {
  const turn = rule.directions[way];
  if (typeof turn === "number") return [{ part: "rotate" }, (value) => value * turn * rule.degrees];
  const along = (degrees) => [Math.cos((degrees * Math.PI) / 180), Math.sin((degrees * Math.PI) / 180)];
  const [x, y] = turn ?? along(angle ?? gap("A motion value is not known", "angle"));
  const side = rtl && (way === "forward" || way === "backward") ? -1 : 1;
  const distance = rule.distance * (pointSize ?? gap("A motion value is not known", "pointSize"));
  return [{ part: "translate" }, (value) => ({ x: value * x * side * distance, y: value * y * distance })];
}

/** What a group of tracks shows on one layer, `rest` frames longer than it moves. */
function shown(platform, { layers: order, tracks }, layer, { rest = 0, mover } = {}) {
  const length = Math.max(...tracks.map(({ frames }) => frames.at(-1)));
  const end = length + rest;
  return {
    frames: end,
    tracks: tracks.map((track) => {
      const keyframes = framed(track, ORDERS[order](track.frames, layer), end);
      if (track.property) return { property: track.property, keyframes: keyframes.map((frame) => ({ ...frame, value: number(frame.value) })) };
      const [rule, measure] = mover ?? [track, (value) => value];
      return partTrack(platform, rule, keyframes.map((frame) => ({ ...frame, value: measure(frame.value) })), "pt");
    }),
  };
}

/** The name of an effect, `bounce.up.byLayer`, as its parts: `{ rule, way, words }`. */
function effectOf(platform, effect, phase) {
  const [type, ...words] = (isNode(effect) ? effect.type : effect).split(".");
  const name = type === "automatic" && phase ? { enter: "appear", exit: "disappear" }[phase] : type;
  const rule = ruleOf(platform, "symbols", name) ?? gap("The effect is not known", type);
  if (rule.open) gap(rule.open, name);
  const ways = words.filter((word) => rule.ways?.includes(word));
  const known = [...ways, "byLayer", "wholeSymbol", ...(rule.wave ? ["reversing", "nonReversing", ...Object.keys(rule.wave)] : [])];
  const other = words.find((word) => !known.includes(word));
  if (other) gap(other === "magic" ? "symbolMagic" : "The effect is not known", other);
  if (rule.chosen && !ways.length) gap("symbolWay", name);
  return { rule, name, way: ways.at(-1) ?? rule.ways?.[0], words, arguments: { ...effect.arguments } };
}

/** The layers that move by themselves. A symbol that moves as a whole is one. */
function layersOf({ rule, words, name }, layers) {
  if (words.includes("wholeSymbol")) return [{ index: 0, count: 1, step: 0 }];
  if (rule.wave && !layers) gap("symbolLayers", name);
  const nodes = layers ?? [undefined];
  if (rule.grouped && nodes.length > 1) gap("symbolGroups", name);
  const [most, all] = rule.step ?? STEP;
  return nodes.map((node, index) => ({ node, index, count: nodes.length, step: nodes.length > 1 ? Math.min(most, all / (nodes.length - 1)) : 0 }));
}

/** How often the effect runs: `count`, the `rest` in frames between two rounds, or `continuous`.
 * In SwiftUI a new value runs one round, and a switch keeps the effect going while it is on. */
function roundsOf(platform, { rule, way, name }, { speed = 1, repeat, delay }, runs) {
  if (!(speed > 0)) gap("A motion value is not known", "speed");
  const chosen = repeat ?? { value: "none", active: "continuous" }[runs] ?? motionTable(platform).symbolViews.repeats[name] ?? "none";
  const count = typeof chosen === "number" ? chosen : chosen === "none" ? 1 : "infinite";
  // A pause keeps its length at any speed.
  const rest = (delay === undefined ? (rule.pause ?? 0) : (delay * 1000) / FRAME) * speed;
  return { speed, count, rest, isPaused: delay !== undefined, isContinuous: chosen === "continuous" && !!(rule[way] ?? rule).then };
}

const timingFor = (frames, { speed }, more) => ({ durationMs: (frames * FRAME) / speed, ...more });

/** The rounds of one layer, one after the other: how it begins and what repeats. */
function roundsFor(platform, { rule, way, words, mover }, layer, rounds) {
  if (rule.wave) return waveRounds(rule, { way, words, layer, rounds });
  const forms = { ...rule, ...(typeof rule.directions?.[way] === "number" ? rule.turned : rule[way]) };
  if (!rounds.isContinuous) return [{ ...shown(platform, forms.once, layer, { rest: rounds.count === 1 ? 0 : rounds.rest, mover }), count: rounds.count }];
  // Here a layer that is late stays so: it runs the whole effect by a clock of its own.
  const alone = { index: 0, count: 1, step: 0 };
  return [
    { ...shown(platform, forms.first, alone, { mover }), count: 1, late: layer.index * layer.step },
    { ...shown(platform, forms.then, alone, { mover }), count: "infinite" },
  ];
}

function replaced(platform, { rule, way }, layer, phase, speed) {
  const form = rule[way][phase ?? gap("The fact does not say whether the symbol comes or goes")];
  // The old symbol of `offUp` goes at once.
  if (!form) return [];
  const { frames, tracks } = shown(platform, form, layer);
  if (form.begin) {
    const hidden = { kind: "steps", count: 1, position: "jumpEnd" };
    tracks.push({ property: "opacity", keyframes: [{ offset: 0, value: number(0), easing: hidden }, { offset: form.begin / frames, value: number(1) }, { offset: 1, value: number(1) }] });
  }
  return [{ timing: timingFor(frames, { speed }, { fill: "both" }), tracks }];
}

/** The animations of `effect`. `options` are those of the effect (`speed`, `repeat`: a number,
 * `none`, `periodic` or `continuous`, and `delay`), `layers` the nodes of the symbol's layers from
 * the first to the last, each with the box of the symbol, and `removed` that the effect ends.
 * `runs` is how a view of SwiftUI starts it: by a new `value`, or `active` while a switch is on. */
export function symbolMotion({ platform, effect, options = {}, pointSize, layers, phase, removed, runs }, { direction }) {
  const found = effectOf(platform, effect, phase);
  const { rule, way } = found;
  const rounds = roundsOf(platform, found, options, runs);
  if (rule.directions) found.mover = moverOf(rule, way, { pointSize, ...found.arguments }, direction === "rtl");
  // An effect that is removed goes back only where it stays; another ends its round.
  if (removed && (!rule[way]?.removed || !(runs || motionTable(platform).symbolViews.goesBack))) return [];
  return layersOf(found, layers).flatMap((layer) => {
    const named = (animation) => ({ ...animation, ...(layer.node ? { node: layer.node } : {}) });
    if (found.name === "replace") return replaced(platform, found, layer, phase, rounds.speed).map(named);
    if (removed) {
      const { frames, tracks } = shown(platform, rule[way].removed, layer);
      return [named({ timing: timingFor(frames, rounds, { fill: "both" }), tracks })];
    }
    let begin = 0;
    return roundsFor(platform, found, layer, rounds).map(({ frames, tracks, count, late = 0 }) => {
      begin += late;
      const delayMs = (begin * FRAME) / rounds.speed;
      begin += count === "infinite" ? 0 : frames * count;
      const repeated = count === 1 ? {} : { iterations: count };
      return named({ timing: timingFor(frames, rounds, { ...(delayMs ? { delayMs } : {}), ...repeated, ...(rule.stays ? { fill: "both" } : {}) }), tracks });
    });
  });
}
