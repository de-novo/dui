type Data = Record<string, any>;
// The values an animation writes: one track per style property (source model §9).
import { added, placed } from "./motion-layers.mts";
import { inputWrites } from "./style-facts.mjs";
import { stretchFilter } from "./motion-solvers.mts";
import { gap, prepare, numberOf, ruleOf } from "./motion-table.mts";

export const transform = (...operations: any[]) => ({ kind: "transforms", operations });

// Only transform observations are transported. A property rule may also
// hold SDK callbacks that have no part in the numeric conversion.
const fields = ({ part, axis, radians, turns, about, fraction }: Data) => ({
  part,
  axis,
  radians,
  turns,
  about,
  fraction,
});

export function partValue(platform: string, rule: Data, value: any, unit: string) {
  return prepare("part", { platform, rule: fields(rule), value, unit });
}

const frame = ({ offset, easing }: Data, value?: any) => ({
  offset,
  ...(value === undefined ? {} : { value }),
  ...(easing ? { easing } : {}),
});

// UIKit's keyframes start from whatever value was there before.
function withPrevious(frames: Data[]) {
  // Destructure once. A getter may produce a fresh host object on each read.
  const flags: boolean[] = [];
  const rows = frames.map(({ previous, ...rest }) => {
    flags.push(!!previous);
    return rest;
  });
  if (!flags.includes(true)) return rows;
  const sources: (number | null)[] = prepare("previous", flags);
  for (const [i, at] of sources.entries()) {
    if (flags[i]) rows[i].value = at === null ? undefined : rows[at].value;
  }
  return rows;
}

/** A transform part changes only its own amounts, so parts and axes with other timing add
 * up. A frame without a value has the amount the node has without the animation. */
export function partTrack(platform: string, rule: Data, frames: any[], unit?: string) {
  const values = prepare("track", {
    platform,
    rule: fields(rule),
    unit,
    frames: frames.map(({ value, previous }: Data) => ({ value, previous })),
  });
  const keyframes = frames.map((entry: any, i: number) =>
    values[i] === null ? frame(entry) : { ...frame(entry, values[i]), composition: "accumulate" },
  );
  return { property: "transform", part: rule.part, keyframes };
}

// Any other input has its conversion in the registry of style inputs.
function convertedTracks({ platform, input, unit, from }: Data, frames: any[], convert: any) {
  const tracks = new Map();
  for (const entry of withPrevious(frames)) {
    if (entry.value === undefined) continue;
    const { style, unresolvedStyle } = convert([
      { platform, path: input, value: entry.value, ...(unit ? { unit } : {}), from },
    ]);
    if (unresolvedStyle.length) gap(unresolvedStyle[0].reason, input);
    for (const { property, value } of style) {
      if (!tracks.has(property)) tracks.set(property, []);
      tracks.get(property).push(frame(entry, value));
    }
  }
  if (!tracks.size) gap("The input writes no style value", input);
  return [...tracks].map(([property, keyframes]: any) => ({ property, keyframes }));
}

/** The tracks of an input that is no part of the transform. */
function valueTracks(fact: Data, rule: Data, frames: any[], convert: any) {
  const { platform, input } = fact;
  const written = (property: any, valueOf: any) => [
    {
      property,
      keyframes: withPrevious(frames).map((entry: any) =>
        frame(
          entry,
          entry.value === undefined ? undefined : valueOf(numberOf(platform, entry.value, input)),
        ),
      ),
    },
  ];
  if (rule?.stretch) {
    const axis =
      { horizontal: "x", vertical: "y" }[String(fact.axis).replace(/^.*\./, "")] ??
      gap("A motion value is not known", "axis");
    return written("filter", (value: any) => stretchFilter(axis, value));
  }
  if (rule?.property === "opacity")
    return written("opacity", (value: any) => ({ kind: "number", value }));
  return convertedTracks(fact, frames, convert);
}

/** The tracks that give `input` the values of `frames`. */
export function tracksOf(fact: Data, all: any[], { convert, ownTransform, additive }: Data) {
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
  return tracks.map((track: any) => ({
    ...track,
    keyframes: track.keyframes.map((keyframe: any) => ({ ...keyframe, composition: "add" })),
  }));
}

/** The properties that a change of these inputs moves, without values: the two states of
 * the change give them. */
export function changedProperties(platform: string, inputs: any[]) {
  const properties = new Set();
  for (const input of inputs) {
    const rule = ruleOf(platform, "properties", input);
    const writes = rule?.property
      ? [rule]
      : rule?.part
        ? [{ property: "transform" }]
        : inputWrites(platform + "/" + input);
    if (!writes.length) gap("The input writes no style value", input);
    for (const { property } of writes) properties.add(property);
  }
  return [...properties];
}
