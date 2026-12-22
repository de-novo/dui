// Groups of inputs that fill one model value together: OpenType features, text decorations
// and background layers. Each input is one `part` of the group, a later value of a part
// replaces the earlier one, and a group with one unresolved part stays unresolved.
import { convertShape, hasOnly, hex, isColor, length } from "./native-shapes.mjs";

const lastFacts = (entries) => {
  const parts = new Map();
  for (const { fact, rule } of entries) parts.set(rule.part, { fact, rule });
  return parts;
};

// Features that high-level inputs turn on, such as small capitals or tabular figures. The
// entry's `values` give the features of each constant, and a list of constants combines
// them. A `*` part holds explicit settings, which win as in CSS Fonts 4 section 7.2.
function fontFeatureSet(entries) {
  const settings = {};
  const parts = lastFacts(entries);
  const explicit = parts.get("*");
  parts.delete("*");
  for (const { fact, rule } of parts.values()) {
    if (fact.unit !== undefined) return;
    for (const name of [fact.value].flat()) {
      if (!Object.hasOwn(rule.values, String(name))) return;
      Object.assign(settings, rule.values[String(name)]);
    }
  }
  if (explicit) {
    const given = convertShape("fontFeatures", explicit.fact.value, explicit.fact.unit, {});
    if (!given) return;
    for (const { tag, value } of given.settings ?? []) settings[tag] = value;
  }
  return [{ property: "fontFeatures", value: convertShape("fontFeatures", settings, undefined, {}) }];
}

const LINES = { underline: "underline", overline: "overline", strikethrough: "line-through" };
const same = (values) => values.every((v) => JSON.stringify(v) === JSON.stringify(values[0]));

// Text decorations that a toolkit sets with one switch, color or style per line. A line part
// holds a constant of `values` (`false`, or the line style) or a record of its color, its
// thickness and whether it is wavy. The model has one color, style and thickness for all
// lines, and a strikethrough color and style of its own.
function decorationSet(entries) {
  const drawn = {};
  const color = {};
  for (const [name, { fact, rule }] of lastFacts(entries)) {
    if (fact.unit !== undefined) return;
    const { value } = fact;
    if (name.endsWith("Color")) {
      if (value !== null && !isColor(value)) return;
      color[name.slice(0, -5)] = value === null ? undefined : { kind: "color", value: hex(value) };
    } else if (rule.values && Object.hasOwn(rule.values, String(value))) {
      const style = rule.values[String(value)];
      drawn[name] = style === false ? undefined : { style };
    } else if (rule.record && value === null) drawn[name] = undefined;
    else {
      if (!rule.record || !hasOnly(value, ["color", "thickness", "wavy"])) return;
      const thickness = value.thickness && length(value.thickness, { signed: false });
      if (!thickness || (value.color !== null && value.color !== undefined && !isColor(value.color))) return;
      if (![undefined, true, false].includes(value.wavy)) return;
      drawn[name] = { style: value.wavy ? "wavy" : "solid", thickness: { kind: "length", ...thickness } };
      if (value.color) color[name] = { kind: "color", value: hex(value.color) };
    }
  }
  const names = Object.keys(LINES).filter((name) => drawn[name]);
  const style = (property, value) => ({ property, value });
  if (names.length === 0) return [style("textDecorationLine", { kind: "keyword", value: "none" })];
  const lines = names.filter((name) => name !== "strikethrough");
  const thicknesses = names.map((name) => drawn[name].thickness ?? null);
  // Two lines that differ in a value the model holds once cannot be drawn together.
  if (!same(thicknesses) || !same(lines.map((name) => color[name] ?? null))) return;
  if (!same(lines.map((name) => drawn[name].style))) return;
  const output = [style("textDecorationLine", { kind: "keyword", value: names.map((n) => LINES[n]).join(" ") })];
  const main = lines[0] ?? "strikethrough";
  output.push(style("textDecorationStyle", { kind: "keyword", value: drawn[main].style }));
  if (color[main]) output.push(style("textDecorationColor", color[main]));
  if (lines.length && drawn.strikethrough) {
    if (color.strikethrough) output.push(style("lineThroughColor", color.strikethrough));
    // A strikethrough without a color of its own takes the text color, not the underline's.
    else if (color[main]) output.push(style("lineThroughColor", { kind: "keyword", value: "currentcolor" }));
    if (drawn.strikethrough.style !== drawn[main].style)
      output.push(style("lineThroughStyle", { kind: "keyword", value: drawn.strikethrough.style }));
  }
  if (thicknesses[0]) output.push(style("textDecorationThickness", thicknesses[0]));
  return output;
}

// Background longhands, one list per part, each in CSS order with the top layer first. A
// list shorter than the images repeats (CSS Backgrounds 3 section 3.1). The color lies under the
// last layer and is clipped by the last box of `clip`.
const BOXES = { "border-box": "borderBox", "padding-box": "paddingBox", "content-box": "contentBox" };
const REPEATS = { repeat: "repeat", "no-repeat": "noRepeat", space: "space", round: "round" };
const BLENDS = new Set([
  "normal", "multiply", "screen", "overlay", "darken", "lighten", "color-dodge", "color-burn",
  "hard-light", "soft-light", "difference", "exclusion", "hue", "saturation", "color", "luminosity",
]);
const camel = (name) => name.replace(/-./g, (m) => m[1].toUpperCase());

function axis(value) {
  if (hasOnly(value, ["alignment"]) && Number.isFinite(value.alignment)) return { alignment: value.alignment };
  const at = length(value, { percent: true });
  if (!at) return;
  return at.unit === "percent" ? { alignment: at.value / 100 } : { alignment: 0, offset: at };
}
const LAYER_PARTS = {
  size: (v) => {
    if (["auto", "cover", "contain"].includes(v)) return { kind: v };
    if (!hasOnly(v, ["width", "height"])) return;
    const size = { kind: "explicit" };
    for (const name of ["width", "height"]) {
      if (v[name] === undefined || v[name] === "auto") continue;
      size[name] = length(v[name], { signed: false, percent: true });
      if (!size[name]) return;
    }
    return size.width || size.height ? size : { kind: "auto" };
  },
  position: (v) => {
    const [x, y] = [axis(v?.x), axis(v?.y)];
    return hasOnly(v, ["x", "y"]) && x && y ? { x, y } : undefined;
  },
  repeat: (v) => {
    const word = { "repeat-x": { x: "repeat", y: "no-repeat" }, "repeat-y": { x: "no-repeat", y: "repeat" } }[v];
    const { x, y } = word ?? (typeof v === "string" ? { x: v, y: v } : (v ?? {}));
    return Object.hasOwn(REPEATS, x) && Object.hasOwn(REPEATS, y) ? { x: REPEATS[x], y: REPEATS[y] } : undefined;
  },
  clip: (v) => BOXES[v],
  origin: (v) => BOXES[v],
  blendMode: (v) => (BLENDS.has(v) ? camel(v) : undefined),
};
function fillLayerSet(entries) {
  const lists = {};
  let layers = [];
  for (const [name, { fact }] of lastFacts(entries)) {
    if (fact.unit !== undefined) return;
    if (name === "image") {
      if (fact.value === null || fact.value === "none") continue;
      const fills = convertShape("fills", fact.value, undefined, {});
      if (!fills) return;
      layers = fills.layers;
      continue;
    }
    if (!Array.isArray(fact.value) || fact.value.length === 0) return;
    lists[name] = fact.value.map(LAYER_PARTS[name]);
    if (lists[name].includes(undefined)) return;
  }
  layers = layers.map((layer, k) => {
    const members = Object.entries(lists).map(([name, values]) => [name, values[k % values.length]]);
    return { ...layer, ...Object.fromEntries(members) };
  });
  const output = [{ property: "fillLayers", value: { kind: "fillLayers", layers } }];
  if (lists.clip) {
    const box = lists.clip[(Math.max(layers.length, 1) - 1) % lists.clip.length];
    const value = Object.keys(BOXES).find((name) => BOXES[name] === box);
    output.push({ property: "backgroundClip", value: { kind: "keyword", value } });
  }
  return output;
}

// React Native iOS shadow properties. `BaseViewProps` defaults the offset to (0, -3), the
// radius to 3 and the opacity to 0. Under an opaque background the view casts the shadow of
// its rounded border box (`RCTViewComponentView` sets the shadow path); otherwise the drawn
// content casts it, which a box shadow does not show. The radius is a standard deviation, as
// for the CALayer it sets.
function viewShadow(entries) {
  const parts = lastFacts(entries);
  const value = (name, fallback) => (parts.has(name) ? parts.get(name).fact.value : fallback);
  const number = (name, unit, fallback) => {
    const fact = parts.get(name)?.fact;
    if (!fact) return fallback;
    return fact.unit === unit && Number.isFinite(fact.value) && fact.value >= 0 ? fact.value : undefined;
  };
  const opacity = number("opacity", undefined, 0);
  const radius = number("radius", "dp", 3);
  const color = value("color", [0, 0, 0, 255]);
  const offset = value("offset", { width: { value: 0, unit: "dp" }, height: { value: -3, unit: "dp" } });
  if (opacity === undefined || opacity > 1 || radius === undefined || !isColor(color)) return;
  if (!hasOnly(offset, ["width", "height"])) return;
  const [x, y] = [offset.width, offset.height].map((v) => length(v ?? { value: 0 }));
  if (!x || !y || ![x, y].every((v) => v.unit === "dp" || v.value === 0)) return;
  const none = opacity === 0 || color[3] === 0;
  const surface = entries[0].fact.siblings?.(entries[0].rule.surface, { own: true })?.value;
  if (!none && !(isColor(surface) && surface[3] === 255)) return;
  const ink = [...color.slice(0, 3), Math.round(color[3] * opacity)];
  const layers = none ? [] : [{ x: x.value, y: y.value, blur: radius, color: ink }];
  return [{ property: "boxShadow", value: convertShape("boxShadows", layers, undefined, { blur: "sigma" }) }];
}

// The transform properties of a WinUI element apart from `RenderTransform`. The center point
// is a pivot in layout units, (0, 0, 0) by default. Rotation and a non-uniform scale, or a
// matrix next to them, compose in an order that the reference does not state.
function facadeTransform(entries) {
  const parts = lastFacts(entries);
  const vector = (name, fallback) => {
    const { fact } = parts.get(name) ?? {};
    if (!fact) return fallback;
    const { value, unit } = fact;
    if (unit !== undefined || !hasOnly(value, ["x", "y", "z"])) return;
    const v = { ...fallback, ...value };
    return Object.values(v).every(Number.isFinite) ? v : undefined;
  };
  const zero = { x: 0, y: 0, z: 0 };
  const move = vector("translation", zero);
  const scale = vector("scale", { x: 1, y: 1, z: 1 });
  const pivot = vector("centerPoint", zero);
  const axis = vector("rotationAxis", { x: 0, y: 0, z: 1 });
  const angle = parts.get("rotation")?.fact ?? { value: 0 };
  if (!move || !scale || !pivot || !axis || angle.unit !== undefined || !Number.isFinite(angle.value)) return;
  const matrix = parts.get("matrix")?.fact.value;
  const turns = angle.value !== 0;
  const scales = scale.x !== 1 || scale.y !== 1 || scale.z !== 1;
  if (turns && scales && !(scale.x === scale.y && scale.y === scale.z)) return;
  if (matrix && (turns || scales || Object.values(move).some(Boolean))) return;
  const dp = (value) => ({ value, unit: "dp" });
  const by = (v, sign = 1) => {
    const [x, y, z] = [v.x, v.y, v.z].map((n) => n * sign || 0);
    return { translate: { x: dp(x), y: dp(y), ...(z ? { z: dp(z) } : {}) } };
  };
  const inner = [];
  if (turns) {
    const flat = axis.x === 0 && axis.y === 0 && axis.z > 0;
    const spin = { value: angle.value, unit: "deg" };
    inner.push(flat ? { rotate: spin } : { rotate3d: { ...axis, angle: spin } });
  }
  if (scales) inner.push({ scale: scale.z === 1 ? { x: scale.x, y: scale.y } : scale });
  if (matrix) inner.push({ matrix });
  const pivoted = inner.length && Object.values(pivot).some(Boolean);
  const moved = Object.values(move).some(Boolean) || !inner.length;
  const list = [...(moved ? [by(move)] : []), ...(pivoted ? [by(pivot), ...inner, by(pivot, -1)] : inner)];
  const value = convertShape("transforms", list, undefined, {});
  const origin = { kind: "length", value: 0, unit: "px" };
  return (
    value && [
      { property: "transform", value },
      { property: "transformOriginX", value: origin },
      { property: "transformOriginY", value: origin },
    ]
  );
}

// The border image of CSS Backgrounds 3 section 5, whose initial values are a slice of 100%, a width
// of 1 and `stretch`. GTK has no outset property. Slice and width hold the four sides, where
// a slice number counts image pixels and a width number counts border widths.
const SIDES = ["top", "right", "bottom", "left"];
const FILLS = new Set(["stretch", "repeat", "round", "space"]);
function nineSlice(entries) {
  const parts = lastFacts(entries);
  if ([...parts.values()].some(({ fact }) => fact.unit !== undefined)) return;
  const value = (name, fallback) => (parts.has(name) ? parts.get(name).fact.value : fallback);
  const image = value("source", null);
  if (image === null || image === "none") return [{ property: "borderImage", value: { kind: "keyword", value: "none" } }];
  const source = convertShape("fills", [image], undefined, {})?.layers[0].paint;
  if (!source || source.kind === "solid") return;
  const edges = (given, allowed) => {
    const converted = SIDES.map((side) => {
      const amount = given?.[side];
      if (Number.isFinite(amount)) return amount >= 0 ? amount : undefined;
      if (amount === "auto" && allowed.auto) return amount;
      const size = length(amount, { signed: false, percent: true });
      return size && (allowed.length || size.unit === "percent") ? size : undefined;
    });
    return converted.includes(undefined) ? undefined : Object.fromEntries(SIDES.map((side, k) => [side, converted[k]]));
  };
  const four = (amount) => Object.fromEntries(SIDES.map((side) => [side, amount]));
  const sliced = value("slice", four({ value: 100, unit: "percent" }));
  const wide = value("width", four(1));
  const repeat = value("repeat", { x: "stretch", y: "stretch" });
  if (!hasOnly(sliced, [...SIDES, "fill"]) || !hasOnly(wide, SIDES) || !hasOnly(repeat, ["x", "y"])) return;
  if (![undefined, true, false].includes(sliced.fill) || !FILLS.has(repeat.x) || !FILLS.has(repeat.y)) return;
  const slice = edges(sliced, {});
  const width = edges(wide, { length: true, auto: true });
  if (!slice || !width) return;
  const fill = sliced.fill ? { fill: true } : {};
  const nine = { kind: "nineSlice", source, slice, ...fill, width, outset: four(0), repeat: { ...repeat } };
  return [{ property: "borderImage", value: nine }];
}

// The effects of a GTK icon. `gtk_css_style_snapshot_icon` casts the shadow of the drawing
// first and filters the result. Several shadows each show the drawing alone, but a second
// drop shadow would also show the first one.
function iconEffect(entries) {
  const parts = lastFacts(entries);
  const shadows = parts.get("shadow")?.fact ?? { value: null };
  const filter = parts.get("filter")?.fact ?? { value: null };
  if (shadows.unit !== undefined || filter.unit !== undefined) return;
  const none = (value) => value === null || value === "none";
  const cast = none(shadows.value) ? [] : shadows.value;
  if (!Array.isArray(cast) || cast.length > 1) return;
  const before = convertShape("filters", cast.map((dropShadow) => ({ dropShadow })), undefined, {});
  const after = convertShape("filters", none(filter.value) ? [] : filter.value, undefined, {});
  if (!before || !after) return;
  return [{ property: "filter", value: { kind: "filters", operations: [...before.operations, ...after.operations] } }];
}

export const SET_GROUPS = {
  nineSlice: [nineSlice, "A border image is invalid or names an image that needs resolution"],
  iconEffect: [iconEffect, "An icon effect is invalid, or several shadows overlap"],
  facadeTransform: [facadeTransform, "The transform properties are invalid or compose in an undocumented order"],
  fontFeatureSet: [fontFeatureSet, "A font feature is unknown or invalid"],
  decorationSet: [decorationSet, "A text decoration is invalid, or two lines differ in a value the model holds once"],
  fillLayerSet: [fillLayerSet, "A background layer list is invalid or names an image that needs resolution"],
  viewShadow: [viewShadow, "A view shadow is invalid, or its background is not known to be opaque"],
};
