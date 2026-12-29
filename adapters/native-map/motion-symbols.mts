type Data = Record<string, any>;
import { paint } from "./rust.mts";
// The effects of Apple's symbols, such as `bounce`, `wiggle` and `replace`, as animations of the
// node of the symbol or of the nodes of its layers. The rules hold frames of 1/60 second, as
// measured with scripts/platforms/uikit-motion-host.
import { gap, isNode, motionTable, ruleOf } from "./motion-table.mts";
import { partTrack } from "./motion-tracks.mts";
const smooth = { kind: "cubicBezier", points: [0.33, 0, 0.67, 1] };

const FRAME = 1000 / 60;
/** Layers follow each other by up to 3 frames, and by 9 from the first to the last. */
const STEP = [3, 9];

const ORDERS: Record<string, number> = { late: 1, lateReversed: 2, early: 3, slower: 4 };
function waveRounds(rule: Data, { way, words, layer, rounds }: Data) {
  const low =
    rule.wave[words.findLast((word: any) => word in rule.wave)] ?? rule.wave.dimInactiveLayers;
  const reversing =
    words.findLast((word: any) => word === "reversing" || word === "nonReversing") === "reversing";
  const cumulative = way === "cumulative";
  const form = reversing ? rule.reversing : rule.iterative;
  const trail = cumulative ? 0 : (form.trails[layer.count] ?? gap("symbolCount"));
  const span = cumulative
    ? 0
    : reversing
      ? (form.halves[layer.count] ?? gap("symbolCount"))
      : form.share;
  const data = paint.wave(
    layer.index,
    layer.count,
    rule.fade,
    rule.spread,
    Number(cumulative),
    Number(reversing),
    trail,
    span,
    low,
    Number(rounds.isPaused),
    rounds.rest,
    rounds.count === "infinite" ? Infinity : rounds.count,
    rule.ending,
  );
  const result = [];
  let i = 1;
  while (i < data.length) {
    const frames = data[i++],
      count = data[i++],
      size = data[i++];
    const keyframes = [];
    for (let j = 0; j < size; j++) {
      const offset = data[i++],
        value = number(data[i++]),
        curve = data[i++];
      const easing = curve === 2 ? bezier([data[i++], data[i++], data[i++], data[i++]]) : smooth;
      keyframes.push(curve ? { offset, value, easing } : { offset, value });
    }
    result.push({
      frames,
      tracks: [{ property: "opacity", keyframes }],
      count: count === Infinity ? "infinite" : count,
    });
  }
  return result;
}
const bezier = (points: any) => ({ kind: "cubicBezier", points });
const number = (value: any) => ({ kind: "number", value });

/** The keyframes of values at `frames` of an animation that ends at `end`. */
function framed({ values, curves, frames }: Data, order: any, layer: any, end: any) {
  const inner = values.map((value: any, index: number) => ({
    offset: paint.symbol_offset(
      ORDERS[order] ?? 0,
      frames[index],
      end,
      frames.at(-1),
      Number(index === frames.length - 1),
      layer.index,
      layer.count,
      layer.step,
    ),
    value,
    ...(curves[index] ? { easing: bezier(curves[index]) } : {}),
  }));
  const first = inner[0].offset > 0 ? [{ offset: 0, value: values[0] }] : [];
  const last = inner.at(-1).offset < 1 ? [{ offset: 1, value: values.at(-1) }] : [];
  return [...first, ...inner, ...last];
}

/** The way of an effect that turns or moves the symbol: what its values of 0 to 1 stand for. */
function moverOf(rule: Data, way: any, { angle, pointSize }: Data, rtl: any) {
  const turn = rule.directions[way];
  if (typeof turn === "number")
    return [{ part: "rotate" }, (value: any) => value * turn * rule.degrees];
  const along = (degrees: any) => [
    Math.cos((degrees * Math.PI) / 180),
    Math.sin((degrees * Math.PI) / 180),
  ];
  const [x, y] = turn ?? along(angle ?? gap("A motion value is not known", "angle"));
  const side = rtl && (way === "forward" || way === "backward") ? -1 : 1;
  const distance = rule.distance * (pointSize ?? gap("A motion value is not known", "pointSize"));
  return [
    { part: "translate" },
    (value: any) => ({ x: value * x * side * distance, y: value * y * distance }),
  ];
}

/** What a group of tracks shows on one layer, `rest` frames longer than it moves. */
function shown(
  platform: string,
  { layers: order, tracks }: Data,
  layer: any,
  { rest = 0, mover }: Data = {},
) {
  const length = Math.max(...tracks.map(({ frames }: Data) => frames.at(-1)));
  const end = length + rest;
  return {
    frames: end,
    tracks: tracks.map((track: any) => {
      const keyframes = framed(track, order, layer, end);
      if (track.property)
        return {
          property: track.property,
          keyframes: keyframes.map((frame: any) => ({ ...frame, value: number(frame.value) })),
        };
      const [rule, measure] = mover ?? [track, (value: any) => value];
      return partTrack(
        platform,
        rule,
        keyframes.map((frame: any) => ({ ...frame, value: measure(frame.value) })),
        "pt",
      );
    }),
  };
}

/** The name of an effect, `bounce.up.byLayer`, as its parts: `{ rule, way, words }`. */
function effectOf(platform: string, effect: any, phase: any) {
  const [type, ...words] = (isNode(effect) ? effect.type : effect).split(".");
  const name =
    type === "automatic" && phase ? ({ enter: "appear", exit: "disappear" } as Data)[phase] : type;
  const rule = ruleOf(platform, "symbols", name) ?? gap("The effect is not known", type);
  if (rule.open) gap(rule.open, name);
  const ways = words.filter((word: any) => rule.ways?.includes(word));
  const known = [
    ...ways,
    "byLayer",
    "wholeSymbol",
    ...(rule.wave ? ["reversing", "nonReversing", ...Object.keys(rule.wave)] : []),
  ];
  const other = words.find((word: any) => !known.includes(word));
  if (other) gap(other === "magic" ? "symbolMagic" : "The effect is not known", other);
  if (rule.chosen && !ways.length) gap("symbolWay", name);
  return {
    rule,
    name,
    way: ways.at(-1) ?? rule.ways?.[0],
    words,
    arguments: { ...effect.arguments },
  };
}

/** The layers that move by themselves. A symbol that moves as a whole is one. */
function layersOf({ rule, words, name }: Data, layers: any) {
  if (words.includes("wholeSymbol")) return [{ index: 0, count: 1, step: 0 }];
  if (rule.wave && !layers) gap("symbolLayers", name);
  const nodes = layers ?? [undefined];
  if (rule.grouped && nodes.length > 1) gap("symbolGroups", name);
  const [most, all] = rule.step ?? STEP;
  return nodes.map((node: any, index: number) => ({
    node,
    index,
    count: nodes.length,
    step: nodes.length > 1 ? Math.min(most, all / (nodes.length - 1)) : 0,
  }));
}

/** How often the effect runs: `count`, the `rest` in frames between two rounds, or `continuous`.
 * In SwiftUI a new value runs one round, and a switch keeps the effect going while it is on. */
function roundsOf(
  platform: string,
  { rule, way, name }: Data,
  { speed = 1, repeat, delay }: Data,
  runs: any,
) {
  if (!(speed > 0)) gap("A motion value is not known", "speed");
  const chosen =
    repeat ??
    ({ value: "none", active: "continuous" } as Data)[runs] ??
    motionTable(platform).symbolViews.repeats[name] ??
    "none";
  const count = typeof chosen === "number" ? chosen : chosen === "none" ? 1 : "infinite";
  // A pause keeps its length at any speed.
  const rest = (delay === undefined ? (rule.pause ?? 0) : (delay * 1000) / FRAME) * speed;
  return {
    speed,
    count,
    rest,
    isPaused: delay !== undefined,
    isContinuous: chosen === "continuous" && !!(rule[way] ?? rule).then,
  };
}

const timingFor = (frames: number, { speed }: Data, more: any) => ({
  durationMs: paint.symbol_time(frames, speed),
  ...more,
});

/** The rounds of one layer, one after the other: how it begins and what repeats. */
function roundsFor(platform: string, { rule, way, words, mover }: Data, layer: any, rounds: any) {
  if (rule.wave) return waveRounds(rule, { way, words, layer, rounds });
  const forms = {
    ...rule,
    ...(typeof rule.directions?.[way] === "number" ? rule.turned : rule[way]),
  };
  if (!rounds.isContinuous)
    return [
      {
        ...shown(platform, forms.once, layer, {
          rest: rounds.count === 1 ? 0 : rounds.rest,
          mover,
        }),
        count: rounds.count,
      },
    ];
  // Here a layer that is late stays so: it runs the whole effect by a clock of its own.
  const alone = { index: 0, count: 1, step: 0 };
  return [
    { ...shown(platform, forms.first, alone, { mover }), count: 1, late: layer.index * layer.step },
    { ...shown(platform, forms.then, alone, { mover }), count: "infinite" },
  ];
}

function replaced(platform: string, { rule, way }: Data, layer: any, phase: any, speed: number) {
  const form = rule[way][phase ?? gap("The fact does not say whether the symbol comes or goes")];
  // The old symbol of `offUp` goes at once.
  if (!form) return [];
  const { frames, tracks } = shown(platform, form, layer);
  if (form.begin) {
    const hidden = { kind: "steps", count: 1, position: "jumpEnd" };
    tracks.push({
      property: "opacity",
      keyframes: [
        { offset: 0, value: number(0), easing: hidden },
        { offset: form.begin / frames, value: number(1) },
        { offset: 1, value: number(1) },
      ],
    });
  }
  return [{ timing: timingFor(frames, { speed }, { fill: "both" }), tracks }];
}

/** The animations of `effect`. `options` are those of the effect (`speed`, `repeat`: a number,
 * `none`, `periodic` or `continuous`, and `delay`), `layers` the nodes of the symbol's layers from
 * the first to the last, each with the box of the symbol, and `removed` that the effect ends.
 * `runs` is how a view of SwiftUI starts it: by a new `value`, or `active` while a switch is on. */
export function symbolMotion(
  { platform, effect, options = {}, pointSize, layers, phase, removed, runs }: Data,
  { direction }: Data,
) {
  const found: Data = effectOf(platform, effect, phase);
  const { rule, way } = found;
  const rounds = roundsOf(platform, found, options, runs);
  if (rule.directions)
    found.mover = moverOf(rule, way, { pointSize, ...found.arguments }, direction === "rtl");
  // An effect that is removed goes back only where it stays; another ends its round.
  if (removed && (!rule[way]?.removed || !(runs || motionTable(platform).symbolViews.goesBack)))
    return [];
  return layersOf(found, layers).flatMap((layer: any) => {
    const named = (animation: any) => ({
      ...animation,
      ...(layer.node ? { node: layer.node } : {}),
    });
    if (found.name === "replace")
      return replaced(platform, found, layer, phase, rounds.speed).map(named);
    if (removed) {
      const { frames, tracks } = shown(platform, rule[way].removed, layer);
      return [named({ timing: timingFor(frames, rounds, { fill: "both" }), tracks })];
    }
    let begin = 0;
    return roundsFor(platform, found, layer, rounds).map(
      ({ frames, tracks, count, late = 0 }: Data) => {
        begin += late;
        const delayMs = paint.symbol_time(begin, rounds.speed);
        begin += count === "infinite" ? 0 : frames * count;
        const repeated = count === 1 ? {} : { iterations: count };
        return named({
          timing: timingFor(frames, rounds, {
            ...(delayMs ? { delayMs } : {}),
            ...repeated,
            ...(rule.stays ? { fill: "both" } : {}),
          }),
          tracks,
        });
      },
    );
  });
}
