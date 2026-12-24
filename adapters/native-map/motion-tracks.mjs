// The values an animation writes: one track per style property (source model §9).
import { added, placed } from "./motion-layers.mjs";
import { inputWrites } from "./style-facts.mjs";
import { stretchFilter } from "./motion-stretch.mjs";
import { gap, isRecord, motionTable, numberOf, ruleOf } from "./motion-table.mjs";

/** The operation a transform part of one or two axes has with this value. */
const PARTS = {
  translate: (x, y, z) => ({ translate: { x, y, ...z } }),
  scale: (x, y, z) => ({ scale: { x, y, ...z } }),
  rotate: (degrees) => ({ rotate: { degrees } }),
};

export const transform = (...operations) => ({ kind: "transforms", operations });

function lengthOf(platform, value, unit) {
  if (isRecord(value) && ("container" in value || Number.isFinite(value.fraction))) return { value: (value.fraction ?? 0) * 100, unit: "percent" };
  if (isRecord(value) && Number.isFinite(value.value)) return { value: value.value, unit: value.unit };
  const known = unit ?? motionTable(platform).unit;
  const number = numberOf(platform, value, "distance");
  if (!known && number !== 0) gap("noUnit");
  return { value: number, unit: known ?? "px" };
}

const DEGREES = { radians: 180 / Math.PI, turns: 360 };

/** The axes of a value: a list of two or three, a record with `x` and `y` or the names of a size, or one value for both. */
function axesOf(value) {
  if (Array.isArray(value)) return value;
  if (isRecord(value) && ("x" in value || "dx" in value)) return [value.x ?? value.dx, value.y ?? value.dy];
  if (isRecord(value) && "width" in value) return [value.width, value.height];
  return [value, value];
}

const inContainer = (value) => axesOf(value).map((one) => (isRecord(one) ? (one.container ?? 0) : 0));

/** A move by the size of the container, before the one that every keyframe has. */
function withContainer(value, moved) {
  const [x, y] = inContainer(value).map((share) => share * 100);
  return transform({ translateInContainer: { x, y } }, ...moved.operations);
}

/** The value of one part of the transform. `axis` leaves the other axis at rest. */
export function partValue(platform, { part, axis, ...rule }, value, unit) {
  if (part === "rotate") {
    const factor = rule.radians ? DEGREES.radians : rule.turns ? DEGREES.turns : 1;
    const degrees = numberOf(platform, value, "angle") * factor;
    if (!rule.about) return transform(PARTS.rotate(degrees));
    const [x, y, z] = rule.about;
    return transform({ rotate3d: { x, y, z, degrees } });
  }
  const translate = part === "translate";
  const one = (number) => (translate ? lengthOf(platform, rule.fraction ? { fraction: number } : number, unit) : numberOf(platform, number, part));
  const rest = translate ? { value: 0, unit: "px" } : 1;
  // Depth shows where a node above gives a perspective, and otherwise only through a turn.
  if (axis === "z") return transform(PARTS[part](rest, rest, { z: one(value) }));
  const [x, y, z] = axesOf(value);
  return transform(PARTS[part](axis === "y" ? rest : one(x), axis === "x" ? rest : one(y), z === undefined ? undefined : { z: one(z) }));
}

const frame = ({ offset, easing }, value) => ({ offset, ...(value === undefined ? {} : { value }), ...(easing ? { easing } : {}) });

// UIKit's keyframes start from whatever value was there before.
function withPrevious(frames) {
  let last;
  return frames.map(({ previous, ...rest }) => {
    const value = previous ? last : rest.value;
    last = value;
    return { ...rest, value };
  });
}

/** A transform part changes only its own amounts, so parts and axes with other timing add
 * up. A frame without a value has the amount the node has without the animation. */
export function partTrack(platform, rule, frames, unit) {
  // Keyframes blend only where they list the same operations.
  const byContainer = rule.part === "translate" && frames.some(({ value }) => inContainer(value).some(Boolean));
  const valueOf = (value) => {
    const moved = partValue(platform, rule, value, unit);
    return byContainer ? withContainer(value, moved) : moved;
  };
  return {
    property: "transform",
    part: rule.part,
    keyframes: withPrevious(frames).map((entry) =>
      entry.value === undefined ? frame(entry) : { ...frame(entry, valueOf(entry.value)), composition: "accumulate" },
    ),
  };
}

// Any other input has its conversion in the registry of style inputs.
function convertedTracks({ platform, input, unit, from }, frames, convert) {
  const tracks = new Map();
  for (const entry of withPrevious(frames)) {
    if (entry.value === undefined) continue;
    const { style, unresolvedStyle } = convert([{ platform, path: input, value: entry.value, ...(unit ? { unit } : {}), from }]);
    if (unresolvedStyle.length) gap(unresolvedStyle[0].reason, input);
    for (const { property, value } of style) {
      if (!tracks.has(property)) tracks.set(property, []);
      tracks.get(property).push(frame(entry, value));
    }
  }
  if (!tracks.size) gap("The input writes no style value", input);
  return [...tracks].map(([property, keyframes]) => ({ property, keyframes }));
}

/** The tracks of an input that is no part of the transform. */
function valueTracks(fact, rule, frames, convert) {
  const { platform, input } = fact;
  const written = (property, valueOf) => [
    { property, keyframes: withPrevious(frames).map((entry) => frame(entry, entry.value === undefined ? undefined : valueOf(numberOf(platform, entry.value, input)))) },
  ];
  if (rule?.stretch) {
    const axis = { horizontal: "x", vertical: "y" }[String(fact.axis).replace(/^.*\./, "")] ?? gap("A motion value is not known", "axis");
    return written("filter", (value) => stretchFilter(axis, value));
  }
  if (rule?.property === "opacity") return written("opacity", (value) => ({ kind: "number", value }));
  return convertedTracks(fact, frames, convert);
}

/** The tracks that give `input` the values of `frames`. */
export function tracksOf(fact, all, { convert, ownTransform, additive }) {
  const { platform, input, unit, place } = fact;
  const rule = ruleOf(platform, "properties", input);
  if (rule?.open) gap(rule.open, input);
  const own = rule?.placed ? placed(all, { place, axis: rule.axis, additive }) : all;
  const frames = additive ? added(own, rule) : own;
  if (rule?.part) {
    if (ownTransform) gap("mixedTransform", input);
    return [partTrack(platform, rule, frames, unit)];
  }
  const tracks = valueTracks(fact, rule, frames, convert);
  if (!additive) return tracks;
  return tracks.map((track) => ({ ...track, keyframes: track.keyframes.map((keyframe) => ({ ...keyframe, composition: "add" })) }));
}

/** The properties that a change of these inputs moves, without values: the two states of
 * the change give them. */
export function changedProperties(platform, inputs) {
  const properties = new Set();
  for (const input of inputs) {
    const rule = ruleOf(platform, "properties", input);
    const writes = rule?.property ? [rule] : rule?.part ? [{ property: "transform" }] : inputWrites(platform + "/" + input);
    if (!writes.length) gap("The input writes no style value", input);
    for (const { property } of writes) properties.add(property);
  }
  return [...properties];
}
