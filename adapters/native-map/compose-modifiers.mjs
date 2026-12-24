// What a chain of Compose modifiers draws together.
//
// The first modifier is the outermost. Each one measures and draws around the ones after it,
// while one element's declarations have a fixed order: margin, background and outline, then
// padding, with clip, opacity and transform around all of it. This module rewrites the
// chains that the fixed order can express and leaves the rest unresolved with the reason.
import { layerOf, withLayerCuts } from "./layer-cuts.mjs";
import { withLayerShadows } from "./layer-shadows.mjs";
import { clipInside, filterInside } from "./moved-clips.mjs";
import { ruleFor } from "./style-facts.mjs";

const PAINTS = new Set(["background", "fillLayers", "boxShadow", "elevation", "outlineWidth"]);
const EFFECTS = new Set(["opacity", "filter", "transform", "clipShape", "blendMode"]);
const RADII = /^border(Top|Bottom)(Left|Right)Radius$|^corner(Top|Bottom)(Left|Right)Shape$/;
const SIDES = ["Top", "Bottom", "Start", "End"];
const ALONG = { width: ["Start", "End"], height: ["Top", "Bottom"] };

const INSIDE = "The element paints outside this effect, which needs a wrapper node";
const MOVED = "The element moves inside this effect, which needs a wrapper node";
const REDUCED = "The outer padding reduces this size by an amount that the facts do not give";

const outer = (result) => ruleFor(result.input ?? "")?.modifier === "outer-first";
const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const fixed = (value) => value.kind === "length" && value.unit !== "percent";
const unresolved = (result, reason) => ({
  unresolvedStyle: { ...result.style.from, reason },
  index: result.index,
  input: result.input,
  properties: [result.style.property],
});

// Adds up lengths of one unit, or gives up.
function sum(values) {
  if (!values.every((v) => fixed(v) && v.unit === values[0].unit)) return;
  return {
    ...values[0],
    value: Number(values.reduce((total, v) => total + v.value, 0).toFixed(6)),
  };
}

// Joins the results of one property into the last of them.
function join(list, value) {
  return new Map(
    list.map((r) => [r, r === list.at(-1) ? { ...r, style: { ...r.style, value } } : undefined]),
  );
}

const HALF = { value: 50, unit: "percent" };

/** What an effect outside of a transform is inside of it, by its property. The clip of a layer
 * whose shadow or blur is not cut (`overflow`) has no other rectangle than the box. */
const INSIDE_OF = {
  clipShape: clipInside,
  filter: filterInside,
  overflowX: () => undefined,
  overflowY: () => undefined,
};

/** The results with each effect outside a transform as it is inside of it. One layer clips
 * first and moves then, in whatever order its values are set. */
function withSettledEffects(results) {
  const all = (property) => results.filter(({ style }) => style?.property === property);
  const about = (axis) => all("transformOrigin" + axis).at(-1)?.style.value ?? HALF;
  const settled = (effect) => {
    const layer = layerOf(effect);
    const inner = all("transform").filter((transform) => {
      const own = layerOf(transform);
      const isModifier = outer(transform) || own === "block";
      return isModifier && transform.index > effect.index && (own === undefined || own !== layer);
    });
    if (inner.length === 0) return effect;
    const operations = inner.toReversed().flatMap(({ style }) => style.value.operations);
    const value = INSIDE_OF[effect.style.property](effect.style.value, operations, { x: about("X"), y: about("Y") });
    return value ? { ...effect, style: { ...effect.style, value } } : unresolved(effect, MOVED);
  };
  return results.map((result) => (Object.hasOwn(INSIDE_OF, result.style?.property ?? "") && outer(result) ? settled(result) : result));
}

// `GridTrackSize.Percentage` counts from the space that the gaps leave: `value × (size −
// gap × (tracks − 1))`. The model's percentage is of the whole box, so each track gives up
// its share of the gaps.
// https://android.googlesource.com/platform/frameworks/support/+/refs/heads/androidx-main/compose/foundation/foundation-layout/src/commonMain/kotlin/androidx/compose/foundation/layout/Grid.kt
const GAPS = { gridTemplateColumns: "columnGap", gridTemplateRows: "rowGap" };
function withoutGaps(tracks, gap) {
  const lost = gap?.kind === "length" ? gap.value * (tracks.length - 1) : 0;
  if (!lost || !tracks.some((track) => track.unit === "percent")) return tracks;
  return tracks.map((track) => {
    if (track.unit !== "percent" || !track.value) return track;
    const less = Number(((-lost * track.value) / 100).toFixed(6));
    return { sum: [track, { value: less, unit: gap.unit }] };
  });
}

// Each call of an entry marked `appends`, such as `GridConfigurationScope.column`, adds
// tracks to the ones before it.
function appended(results) {
  const lists = new Map();
  for (const result of results) {
    if (result.style?.value.kind !== "tracks" || !ruleFor(result.input ?? "")?.appends) continue;
    const { property } = result.style;
    lists.set(property, [...(lists.get(property) ?? []), result]);
  }
  for (const [property, list] of lists) {
    const tracks = list.flatMap((r) => r.style.value.tracks);
    const gap = results.findLast((r) => r.style?.property === GAPS[property])?.style.value;
    const value = { kind: "tracks", tracks: withoutGaps(tracks, gap) };
    if (list.length < 2 && value.tracks === tracks) continue;
    const next = join(list, value);
    results = results.map((r) => (next.has(r) ? next.get(r) : r)).filter(Boolean);
  }
  return results;
}

// A size modifier inside an outer exact size, with the name of its function.
const REQUIRED = /\.required(Size|Width|Height|SizeIn|WidthIn|HeightIn)$/;
const WRAPPED = /\.wrapContent(Size|Width|Height)$/;
const OVERFLOWS =
  "The content keeps this size and overflows the outer size, which needs a wrapper node";
const PLACED =
  "The content keeps its own size and is placed in the outer size, which needs a wrapper node";

// Returns the rewritten results and the facts that `padding` and size order still read.
export function arrangeModifiers(results, facts) {
  results = withSettledEffects(withLayerShadows(withLayerCuts(appended(results))));
  const chain = results.filter((r) => r.style && !r.placeholder && outer(r));
  if (!chain.length) return { results, facts };
  const replaced = new Map();
  const current = (r) => (replaced.has(r) ? replaced.get(r) : r);
  const of = (property) =>
    chain.filter((r) => current(r)?.style?.property === property).map(current);
  const swap = (from, to) => {
    const original = chain.find((r) => current(r) === from);
    replaced.set(original, to);
  };
  const joined = (list, value) => {
    for (const [from, to] of join(list, value)) swap(from, to);
  };

  // Padding outside anything drawn moves the drawn box, which is a margin.
  const drawn = chain.filter(
    (r) =>
      PAINTS.has(r.style.property) || EFFECTS.has(r.style.property) || RADII.test(r.style.property),
  );
  const last = Math.max(-1, ...drawn.map((r) => r.index));
  const outside = new Set();
  const margins = { Top: [], Bottom: [], Start: [], End: [] };
  for (const result of chain) {
    const side = SIDES.find((name) => result.style.property === "padding" + name);
    if (!side || result.index > last) continue;
    outside.add(result.index);
    // A padding between two drawn layers separates them.
    if (drawn.some((r) => r.index < result.index)) {
      replaced.set(
        result,
        unresolved(result, "A padding between two drawn modifiers needs a wrapper node"),
      );
      continue;
    }
    const next = { ...result, style: { ...result.style, property: "margin" + side } };
    replaced.set(result, next);
    margins[side].push(next);
  }
  // A size outside that padding holds the margin too.
  for (const [size, sides] of Object.entries(ALONG))
    for (const property of [
      size,
      "min" + size[0].toUpperCase() + size.slice(1),
      "max" + size[0].toUpperCase() + size.slice(1),
    ])
      for (const result of of(property)) {
        const inner = sides.flatMap((side) => margins[side].filter((m) => m.index > result.index));
        if (!inner.length || result.style.value.kind === "keyword") continue;
        const taken = sum([
          result.style.value,
          ...inner.map((m) => ({ ...m.style.value, value: -m.style.value.value })),
        ]);
        swap(
          result,
          taken
            ? {
                ...result,
                style: { ...result.style, value: { ...taken, value: Math.max(0, taken.value) } },
              }
            : unresolved(result, REDUCED),
        );
      }
  // Paddings add up.
  for (const property of SIDES.flatMap((side) => ["padding" + side, "margin" + side])) {
    const list = of(property);
    const total = list.length > 1 && sum(list.map((r) => r.style.value));
    if (total) joined(list, total);
  }
  // An outer exact size fixes the constraints that an inner size gets: "the incoming
  // measurement Constraints may override this value". `required` sizes ignore them and
  // `wrapContent` ones loosen them, so both need a node of their own inside the outer size.
  for (const property of ["width", "height"]) {
    const name = property[0].toUpperCase() + property.slice(1);
    const list = [property, "min" + name, "max" + name].flatMap(of);
    const exact = of(property).find(
      ({ style: { value } }) => fixed(value) || value.unit === "percent" || value.value === "fill",
    );
    for (const inner of exact ? list.filter((r) => r.index > exact.index && r.style) : []) {
      if (inner.style.value.kind === "unresolved") continue;
      const path = facts[inner.index].path;
      if (REQUIRED.test(path)) {
        if (!same(inner.style.value, exact.style.value)) swap(inner, unresolved(inner, OVERFLOWS));
      } else if (WRAPPED.test(path)) swap(inner, unresolved(inner, PLACED));
      else swap(inner, undefined);
    }
  }
  // Repeated opacity multiplies. Transforms nest in the order of the chain, so the last one
  // applies first.
  const opacity = of("opacity");
  if (opacity.length > 1)
    joined(opacity, {
      kind: "number",
      value: Number(opacity.reduce((n, r) => n * r.style.value.value, 1).toFixed(6)),
    });
  const transforms = of("transform");
  if (
    transforms.length > 1 &&
    !chain.some(
      (r) =>
        r.index > transforms[0].index &&
        r.index < transforms.at(-1).index &&
        !EFFECTS.has(r.style.property),
    )
  )
    joined(transforms, {
      kind: "transforms",
      operations: transforms.toReversed().flatMap((r) => r.style.value.operations),
    });
  // Clips cut one after the other.
  const clips = of("clipShape").filter((r) => r.style.value.kind === "clipShape");
  if (clips.length > 1) {
    const each = clips.flatMap((r) => r.style.value.clips);
    joined(clips, { kind: "clipShape", clips: each.filter((clip, k) => each.findIndex((other) => same(other, clip)) === k) });
  }
  // The same outline said twice, as by a clip, a background and a border.
  for (const property of new Set(chain.map((r) => r.style.property).filter((p) => RADII.test(p)))) {
    const list = of(property);
    if (list.length > 1 && list.every((r) => same(r.style.value, list[0].style.value)))
      for (const inner of list.slice(1)) swap(inner, undefined);
  }
  // An effect only reaches what comes after it in the chain.
  for (const property of EFFECTS)
    for (const result of of(property))
      if (chain.some((r) => PAINTS.has(r.style.property) && r.index < result.index)) {
        const paint = chain.find((r) => PAINTS.has(r.style.property) && r.index < result.index);
        if (paint.index !== result.index && result.input !== paint.input)
          swap(result, unresolved(result, INSIDE));
      }
  return {
    results: results.map((r) => (replaced.has(r) ? replaced.get(r) : r)).filter(Boolean),
    facts: facts.map((fact, index) =>
      outside.has(index) ? { ...fact, path: "outer padding" } : fact,
    ),
  };
}
