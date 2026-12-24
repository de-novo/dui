// What an Android animated vector (`<animated-vector>`) changes over time: the animators of each
// `<target>` run on the group, path or clip path of its vector that has that name. Facts from
// AnimatedVectorDrawable.java, VectorDrawable.java and AnimatorInflater.java of
// https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/graphics/java/android/graphics/drawable/
// and core/java/android/animation/; the code is dui's own.
//
// The fact has `targets`, each `{ name, animation }` with the animator resource of the target, and
// `nodes`: for each name the model node `id`, its `type` (`vector`, `group`, `path` or `clip-path`)
// and the `values` of its attributes, which an animator without `valueFrom` starts from. Named
// interpolators of the application are in `resources`. With `reversed` the drawable runs
// backwards from its end (AnimatedVectorDrawable.reverse).
import { setStarts } from "./motion-navigation.mjs";
import { gap, isRecord, own, ruleOf } from "./motion-table.mjs";
import { parsePathData } from "./path-data.mjs";

/** What each property of a node is in the model: an input of the motion table or a style input. */
const INPUTS = {
  vector: { alpha: "alpha" },
  group: {
    rotation: "rotation",
    scaleX: "scaleX",
    scaleY: "scaleY",
    translateX: "translationX",
    translateY: "translationY",
    pivotX: "R.attr.pivotX",
    pivotY: "R.attr.pivotY",
  },
  path: Object.fromEntries(
    ["pathData", "fillColor", "strokeColor", "strokeWidth", "strokeAlpha", "fillAlpha", "trimPathStart", "trimPathEnd", "trimPathOffset"].map((name) => [name, `R.attr.${name}`]),
  ),
  "clip-path": { pathData: "R.attr.pathData" },
};
/** What a group has without its attributes (VectorDrawable.VGroup). */
const GROUP = { rotation: 0, scaleX: 1, scaleY: 1, translateX: 0, translateY: 0 };
/** Two axes of a part of the transform, which one track of the model holds. */
const AXES = { scale: ["scaleX", "scaleY"], translate: ["translateX", "translateY"] };
/** ArgbEvaluator blends the channels at the power 2.2, the alpha apart. */
const ARGB = { space: { space: "srgb" }, separateAlpha: true, gamma: 2.2 };

/** An Android color literal, `#RGB`, `#ARGB`, `#RRGGBB` or `#AARRGGBB`, as red, green, blue and
 * alpha from 0 to 255; a resolved tuple stays as it is. */
export function colorOf(value) {
  if (Array.isArray(value) && value.length === 4) return value;
  const digits = typeof value === "string" && /^#([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.exec(value)?.[1];
  if (!digits) gap("The color of the animator is not known", value);
  const full = digits.length <= 4 ? [...digits].map((digit) => digit + digit).join("") : digits;
  const argb = full.length === 8 ? full : "ff" + full;
  return [2, 4, 6, 0].map((at) => parseInt(argb.slice(at, at + 2), 16));
}

/** Whether two path data can morph into each other: the same commands, one by one
 * (PathParser.canMorph). An arc is converted to curves after it blends, which the model's
 * blending of segments does not do, so arcs that change stay a gap. */
function morphable(from, to) {
  const [a, b] = [from, to].map((text) => parsePathData(text));
  const same = a.length === b.length && a.every((node, index) => node.op === b[index].op);
  if (!same) gap("The path data of the animator cannot morph: Android refuses the drawable", `${from} → ${to}`);
  const arcs = a.some((node, index) => /arc/i.test(node.op) && JSON.stringify(node) !== JSON.stringify(b[index]));
  if (arcs) gap("An arc of a morphing path blends by its own numbers in Android, which the model's segments do not");
}

/** The interpolator of an animator: a name of the framework, or one of the application. */
function interpolatorOf(fact, name) {
  if (name === undefined || !(typeof name === "string")) return name;
  const own = name.match(/^@(?:android:)?(?:interpolator|anim)\/(\w+)$/);
  if (!own) return name;
  const framework = name.startsWith("@android:") && ruleOf(fact.platform, "curves", own[1]);
  if (framework) return own[1];
  return fact.resources?.[own[1]] ?? gap("The interpolator is a resource of the application", name);
}

/** The value of an attribute of a node before the animators run. */
function ownValue(node, name, type) {
  const value = node.values?.[name] ?? (node.type === "group" ? GROUP[name] : undefined);
  if (value === undefined) gap("An animator without valueFrom starts from the node's own value, which the fact does not give", name);
  return type === "colorType" ? colorOf(value) : value;
}

/** The kind of value of an animator: as written, or what AnimatorInflater infers from it. */
function typeOf(given) {
  if (given.valueType) return given.valueType;
  if (given.propertyName === "pathData") return "pathType";
  const sample = given.valueFrom ?? given.valueTo;
  return typeof sample === "string" && sample.startsWith("#") ? "colorType" : "floatType";
}

/** The values from and to which one animator runs. */
function valuesOf(node, given, earlier) {
  const type = typeOf(given);
  if (given.valueTo === undefined) gap("An animator without valueTo is not read");
  if (given.valueFrom === undefined && earlier) gap("An animator without valueFrom starts where another animator of the set left the value");
  const read = (value) => (type === "colorType" ? colorOf(value) : type === "pathType" ? value : Number(value));
  const from = given.valueFrom === undefined ? ownValue(node, given.propertyName, type) : read(given.valueFrom);
  const to = read(given.valueTo);
  if (type === "pathType") morphable(from, to);
  if (type !== "colorType" && type !== "pathType" && ![from, to].every(Number.isFinite)) gap("The value of the animator is not known", given.valueFrom ?? given.valueTo);
  return { type, from, to };
}

/** The animators of one target with the times their sets start them. */
function leavesOf(resource, offset = 0) {
  const { type, arguments: given = {}, children = [] } = resource;
  if (type === "set") return setStarts(given, children).flatMap(({ start, child }) => leavesOf(child, offset + start));
  if (type !== "objectAnimator") return gap("The animator of the target is not known", type);
  if (children.length) gap("An animator with value holders or keyframes is not read yet");
  if (given.pathData !== undefined || given.propertyXName !== undefined) gap("An animator along a path of an animated vector is not read");
  return [{ given, start: offset + (given.startOffset ?? 0) }];
}

/** The animate facts of all targets, each with its node and what it animates. */
function animateFacts(fact) {
  if (!Array.isArray(fact.targets) || !isRecord(fact.nodes)) gap("vectorNodes");
  const seen = new Set();
  return fact.targets.flatMap(({ name, animation }) => {
    const node = own(fact.nodes, name) ?? gap("The target names no node of the vector", name);
    const inputs = own(INPUTS, node.type) ?? gap("The node of the vector is not known", node.type);
    return leavesOf(animation).map(({ given, start }) => {
      const input = own(inputs, given.propertyName) ?? gap("The animator changes no property of the node", `${node.type}.${given.propertyName}`);
      const key = `${name}.${given.propertyName}`;
      const values = valuesOf(node, given, seen.has(key));
      seen.add(key);
      const times = Object.fromEntries(["duration", "repeatCount", "repeatMode"].filter((field) => given[field] !== undefined).map((field) => [field, Number(given[field])]));
      if (given.repeatMode !== undefined) times.repeatMode = given.repeatMode;
      const interpolator = interpolatorOf(fact, given.interpolator);
      const spec = { type: "objectAnimator", arguments: { ...times, ...(interpolator === undefined ? {} : { interpolator }), startOffset: start } };
      const animate = { platform: fact.platform, from: fact.from, motion: "animate", input, values: { from: values.from, to: values.to }, spec };
      return { node, name: given.propertyName, type: values.type, start, animate: input.startsWith("translation") ? { ...animate, unit: "px" } : animate };
    });
  });
}

/** The value of a part of the transform that a group has of its own. */
function partValue(node, part) {
  const value = (name) => Number(node.values?.[name] ?? GROUP[name]);
  if (part === "rotate") return { rotate: { degrees: value("rotation") } };
  if (part === "scale") return { scale: { x: value("scaleX"), y: value("scaleY") } };
  return { translate: { x: { value: value("translateX"), unit: "px" }, y: { value: value("translateY"), unit: "px" } } };
}

const PARTS = ["translate", "rotate", "scale"];
const sameClock = (a, b) => JSON.stringify(a.timing) === JSON.stringify(b.timing);

/** A part of a group sets its amount, which the model's parts add to: each keyframe replaces the
 * part, the axes of a part move in one track, and every animation of the group's transform holds
 * the group's own amounts of its other parts, which take the place of its own transform then. */
function groupParts(converted) {
  const byNode = new Map();
  for (const item of converted) {
    const part = item.animation.tracks[0]?.part;
    if (!part) continue;
    item.part = part;
    if (!byNode.has(item.node.id)) byNode.set(item.node.id, []);
    byNode.get(item.node.id).push(item);
  }
  const dropped = new Set();
  for (const items of byNode.values()) {
    const node = items[0].node;
    for (const [part, [x, y]] of Object.entries(AXES)) {
      const [xs, ys] = [x, y].map((name) => items.filter((item) => item.name === name));
      if (xs.length && ys.length && (xs.length !== ys.length || xs.some((item, index) => !sameClock(item.animation, ys[index].animation))))
        gap("The two axes of a group's part move on different clocks, which one part of the model's transform holds", part);
      xs.forEach((item, index) => {
        if (ys[index]) dropped.add(ys[index]);
        item.axes = ys[index];
      });
    }
    const all = items.filter((item) => !dropped.has(item));
    for (const item of all) item.animation = { ...item.animation, tracks: partTracks(node, item) };
  }
  return converted.filter((item) => !dropped.has(item));
}

/** The tracks of one animation of a group's transform. */
function partTracks(node, { part, animation, axes, name }) {
  const own = partValue(node, part);
  const [track] = animation.tracks;
  // Android sets a group's value outright, so the sampler's accumulate composition is left out.
  const keyframes = track.keyframes.map((keyframe, index) => {
    const replaced = { ...keyframe, value: { kind: "transforms", operations: [axisValue(part, own, keyframe.value.operations[0], axes?.animation.tracks[0].keyframes[index].value.operations[0], name)] } };
    delete replaced.composition;
    return replaced;
  });
  const held = PARTS.filter((other) => other !== part).map((other) => ({ property: "transform", part: other, base: { kind: "transforms", operations: [partValue(node, other)] }, keyframes: [] }));
  return [{ ...track, keyframes, base: { kind: "transforms", operations: [own] } }, ...held];
}

/** One keyframe of a part: the animated axis, the other axis from its own track or the group. */
function axisValue(part, own, written, other, name) {
  if (part === "rotate") return written;
  const [x, y] = AXES[part];
  const pick = (axis, source) => source[part][axis];
  const first = name === x ? written : other ?? own;
  const second = name === y ? written : other ?? own;
  return { [part]: { x: pick("x", first), y: pick("y", second) } };
}

/** The drawable backwards from its end: each animator in reverse, ending where it began. */
function reversedTiming(timing, total) {
  const runs = timing.iterations ?? 1;
  if (runs === "infinite") gap("An animated vector that repeats without end cannot run backwards: Android does not reverse it");
  const end = (timing.delayMs ?? 0) + timing.durationMs * runs;
  const direction = timing.direction === "alternate" ? (runs % 2 === 0 ? "alternate" : "alternate-reverse") : "reverse";
  return { ...timing, delayMs: total - end, direction };
}

/** The animations of an animated vector, each on its node. `animate` converts one animate fact. */
export function vectorMotion(fact, options, animate) {
  const converted = animateFacts(fact).map((item) => {
    const [animation] = animate(item.animate, options);
    if (item.type === "colorType") animation.tracks = animation.tracks.map((track) => ({ ...track, interpolation: ARGB }));
    return { ...item, animation };
  });
  const items = groupParts(converted);
  const ends = items.map(({ animation: { timing } }) => (timing.delayMs ?? 0) + timing.durationMs * (timing.iterations === "infinite" ? Infinity : (timing.iterations ?? 1)));
  const total = Math.max(...ends);
  const placed = items.map(({ node, animation }) => ({ ...animation, node: node.id, ...(fact.trigger ? { trigger: fact.trigger } : {}), ...(fact.reversed ? { timing: reversedTiming(animation.timing, total) } : {}) }));
  // Of two animators of one property, the one that started last sets it.
  return placed.map((animation, index) => ({ animation, index })).sort((a, b) => (a.animation.timing.delayMs ?? 0) - (b.animation.timing.delayMs ?? 0) || a.index - b.index).map(({ animation }) => animation);
}
